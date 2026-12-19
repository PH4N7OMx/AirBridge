use crate::settings::VideoMode;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use ffmpeg_next as ff;
use rust_airplay::{
    AudioCodec, AudioConfig, AudioFrame, AudioStream, RenderError, Renderer, VideoCodec,
    VideoConfig, VideoFrame, VideoStream, Volume,
};
use std::{
    collections::VecDeque,
    fmt,
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicU32, AtomicU64, Ordering},
    },
};

pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
fn fail(e: impl fmt::Display) -> RenderError {
    RenderError::Failed(e.to_string())
}
/// RGBA pixels, row by row, rotated clockwise by `rotation` degrees.
#[derive(Debug)]
pub struct Picture {
    pub gpu: Option<crate::gpu_video::Surface>,
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    pub rotation: u32,
}
impl AsRef<[u8]> for Picture {
    fn as_ref(&self) -> &[u8] {
        &self.pixels
    }
}
#[derive(Debug, Default)]
pub struct Model {
    pub picture: Option<Arc<Picture>>,
    pub adapter_index: Option<u32>,
    pub graphics_ready: bool,
    pub gpu_path: bool,
    pub received: Option<std::time::Instant>,
    pub artwork: Option<Arc<Picture>>,
    pub frames: u64,
    pub decoded_frames: u64,
    pub video_bytes: u64,
    pub source_size: (u32, u32),
    pub audio_frames: u64,
    /// An audio stream is open. The frame counters only ever grow, so they
    /// cannot tell whether something is playing now.
    pub audio_active: bool,
    pub status: String,
    pub metadata: String,
    pub generation: u64,
    pub rotation: u32,
    pub display_size: (u32, u32),
    pub display: std::sync::Weak<crate::video_display::Mailbox>,
    pub unfiltered_scaling: bool,
    pub recorder: Option<Arc<crate::recording::Recorder>>,
}
#[derive(Debug)]
pub struct Playback {
    pub model: Arc<Mutex<Model>>,
    gain: Arc<AtomicU32>,
    video_generation: AtomicU64,
    next_audio: AtomicU64,
    audio_generation: Arc<AtomicU64>,
    pub video_mode: VideoMode,
}
impl Playback {
    pub fn new(model: Arc<Mutex<Model>>) -> Self {
        Self {
            model,
            gain: Arc::new(AtomicU32::new(1f32.to_bits())),
            video_generation: AtomicU64::new(0),
            next_audio: AtomicU64::new(0),
            audio_generation: Arc::new(AtomicU64::new(0)),
            video_mode: VideoMode::Auto,
        }
    }
}
impl Renderer for Playback {
    fn open_video(&self, cfg: VideoConfig) -> Result<Box<dyn VideoStream>, RenderError> {
        let id = match cfg.codec {
            VideoCodec::H264 => ff::codec::Id::H264,
            VideoCodec::H265 => ff::codec::Id::HEVC,
            _ => return Err(fail("Unsupported video codec")),
        };
        let codec = ff::decoder::find(id).ok_or_else(|| fail("Video decoder missing"))?;
        let mut context = ff::codec::Context::new_with_codec(codec);
        unsafe {
            (*context.as_mut_ptr()).max_pixels = crate::settings::MAX_VIDEO_PIXELS as i64;
        }
        context.set_threading(ff::codec::threading::Config {
            kind: ff::codec::threading::Type::Slice,
            count: 2,
        });
        let hardware = match self.video_mode {
            VideoMode::Auto => {
                let m = lock(&self.model);
                m.gpu_path && !m.unfiltered_scaling && m.rotation == 0 && m.recorder.is_none()
            }
            VideoMode::Gpu => true,
            VideoMode::Cpu => false,
        };
        log::info!(
            "video processing {:?}, requesting {}",
            self.video_mode,
            if hardware { "D3D11VA" } else { "CPU" }
        );
        if hardware {
            unsafe {
                let mut device = std::ptr::null_mut();
                let index = lock(&self.model)
                    .adapter_index
                    .map(|n| std::ffi::CString::new(n.to_string()).unwrap());
                let result = ff::ffi::av_hwdevice_ctx_create(
                    &mut device,
                    ff::ffi::AVHWDeviceType::AV_HWDEVICE_TYPE_D3D11VA,
                    index.as_ref().map_or(std::ptr::null(), |s| s.as_ptr()),
                    std::ptr::null_mut(),
                    0,
                );
                if result >= 0 {
                    (*context.as_mut_ptr()).hw_device_ctx = device;
                    (*context.as_mut_ptr()).get_format = Some(hardware_format);
                    log::info!("D3D11VA hardware decoding available");
                } else {
                    log::warn!("D3D11VA unavailable; using software decoder");
                }
            }
        }
        let decoder = context.decoder().video().map_err(fail)?;
        let generation = self.video_generation.fetch_add(1, Ordering::Relaxed) + 1;
        {
            let mut m = lock(&self.model);
            if generation < m.generation {
                return Err(fail("Video stream superseded during startup"));
            }
            m.generation = generation;
            m.picture = None;
            m.status = format!("Receiving {} video", cfg.codec.name());
        }
        log::info!(
            "video opened generation={generation} codec={}",
            cfg.codec.name()
        );
        Ok(Box::new(Video {
            state: Mutex::new(VideoState {
                decoder,
                clock: std::time::Instant::now(),
                closed: false,
            }),
            display: crate::video_display::Display::new(self.model.clone(), generation),
            model: self.model.clone(),
            generation,
        }))
    }
    fn open_audio(&self, cfg: AudioConfig) -> Result<Box<dyn AudioStream>, RenderError> {
        if !(1..=2).contains(&cfg.channels) || !(8000..=96000).contains(&cfg.sample_rate) {
            return Err(fail("Invalid audio format"));
        }
        let (id, extra) = match cfg.codec {
            AudioCodec::AacEld => (
                ff::codec::Id::AAC,
                aac_eld_config(cfg.sample_rate, cfg.channels, cfg.samples_per_frame)?,
            ),
            AudioCodec::Alac => (
                ff::codec::Id::ALAC,
                alac_config(cfg.sample_rate, cfg.channels, cfg.samples_per_frame),
            ),
            _ => return Err(fail("Unsupported audio codec")),
        };
        let codec = ff::decoder::find(id).ok_or_else(|| fail("Audio decoder missing"))?;
        let mut ctx = ff::codec::Context::new_with_codec(codec);
        unsafe {
            let p = ctx.as_mut_ptr();
            (*p).sample_rate = cfg.sample_rate as i32;
            ff::ffi::av_channel_layout_default(&mut (*p).ch_layout, cfg.channels.into());
            let buffer =
                ff::ffi::av_mallocz(extra.len() + ff::ffi::AV_INPUT_BUFFER_PADDING_SIZE as usize)
                    as *mut u8;
            if buffer.is_null() {
                return Err(fail("Out of memory allocating audio configuration"));
            }
            std::ptr::copy_nonoverlapping(extra.as_ptr(), buffer, extra.len());
            (*p).extradata = buffer;
            (*p).extradata_size = extra.len() as i32;
        }
        let decoder = ctx.decoder().audio().map_err(fail)?;
        let device = cpal::default_host()
            .default_output_device()
            .ok_or_else(|| fail("No audio output device"))?;
        let supported = device.default_output_config().map_err(fail)?;
        let output: cpal::StreamConfig = supported.clone().into();
        if output.channels > 8 {
            return Err(fail("Audio output has too many channels"));
        }
        let generation = self.next_audio.fetch_add(1, Ordering::Relaxed) + 1;
        let queue = Arc::new(Mutex::new(AudioQueue::new(
            output.sample_rate,
            output.channels,
        )));
        let stream = match supported.sample_format() {
            cpal::SampleFormat::F32 => audio_device::<f32>(
                &device,
                &output,
                queue.clone(),
                self.gain.clone(),
                self.audio_generation.clone(),
                generation,
            ),
            cpal::SampleFormat::I16 => audio_device::<i16>(
                &device,
                &output,
                queue.clone(),
                self.gain.clone(),
                self.audio_generation.clone(),
                generation,
            ),
            cpal::SampleFormat::U16 => audio_device::<u16>(
                &device,
                &output,
                queue.clone(),
                self.gain.clone(),
                self.audio_generation.clone(),
                generation,
            ),
            other => return Err(fail(format!("Unsupported output format: {other}"))),
        }?;
        stream.play().map_err(fail)?;
        // Keep the previous stream audible if building or starting its replacement fails.
        {
            let mut m = lock(&self.model);
            if self
                .audio_generation
                .fetch_max(generation, Ordering::AcqRel)
                > generation
            {
                return Err(fail("Audio stream superseded during startup"));
            }
            m.audio_active = true;
        }
        crate::receiver::wake();
        let rate = output.sample_rate;
        log::info!(
            "audio opened {:?} {}Hz {}ch, output {}Hz {}ch generation={generation}",
            cfg.codec,
            cfg.sample_rate,
            cfg.channels,
            rate,
            output.channels
        );
        Ok(Box::new(Audio {
            state: Mutex::new(AudioState {
                decoder,
                resampler: None,
                queue,
                _device: stream,
                output,
                closed: false,
                frames: 0,
            }),
            model: self.model.clone(),
            active_generation: self.audio_generation.clone(),
            generation,
        }))
    }
    fn set_volume(&self, volume: Volume) -> Result<(), RenderError> {
        self.gain
            .store((volume.level() as f32).to_bits(), Ordering::Relaxed);
        Ok(())
    }
}

struct VideoState {
    clock: std::time::Instant,
    decoder: ff::decoder::Video,
    closed: bool,
}
struct Video {
    state: Mutex<VideoState>,
    display: crate::video_display::Display,
    model: Arc<Mutex<Model>>,
    generation: u64,
}
impl fmt::Debug for Video {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("VideoStream")
    }
}
impl Video {
    fn drain(&self, state: &mut VideoState) -> Result<(), RenderError> {
        let mut decoded = ff::frame::Video::empty();
        loop {
            match state.decoder.receive_frame(&mut decoded) {
                Ok(()) => {}
                Err(ff::Error::Other { errno: 11 }) | Err(ff::Error::Eof) => break,
                Err(e) => return Err(fail(e)),
            }
            let w = decoded.width();
            let h = decoded.height();
            if w == 0
                || h == 0
                || w > 8192
                || h > 8192
                || u64::from(w) * u64::from(h) > crate::settings::MAX_VIDEO_PIXELS
            {
                return Err(fail("Video dimensions exceed safe limit"));
            }
            {
                let mut m = lock(&self.model);
                if m.generation != self.generation {
                    return Ok(());
                }
                m.decoded_frames += 1;
                m.source_size = (w, h);
            }
            let received = decoded.pts().map(|ns| {
                if ns < 0 {
                    state.clock - std::time::Duration::from_nanos(ns.unsigned_abs())
                } else {
                    state.clock + std::time::Duration::from_nanos(ns as u64)
                }
            });
            self.display.push_timed(decoded, received);
            decoded = ff::frame::Video::empty();
        }
        Ok(())
    }
}
unsafe extern "C" fn hardware_format(
    _ctx: *mut ff::ffi::AVCodecContext,
    formats: *const ff::ffi::AVPixelFormat,
) -> ff::ffi::AVPixelFormat {
    unsafe {
        let mut p = formats;
        while *p != ff::ffi::AVPixelFormat::AV_PIX_FMT_NONE {
            if *p == ff::ffi::AVPixelFormat::AV_PIX_FMT_D3D11 {
                return *p;
            }
            p = p.add(1);
        }
        ff::ffi::avcodec_default_get_format(_ctx, formats)
    }
}
impl VideoStream for Video {
    fn push(&self, frame: VideoFrame) -> Result<(), RenderError> {
        self.push_received(frame, std::time::Instant::now())
    }
    fn push_received(
        &self,
        frame: VideoFrame,
        received: std::time::Instant,
    ) -> Result<(), RenderError> {
        if frame.data.len() > 16 * 1024 * 1024 {
            return Err(fail("Oversized video packet"));
        }
        let mut s = lock(&self.state);
        if s.closed {
            return Ok(());
        }
        {
            let mut m = lock(&self.model);
            if m.generation != self.generation {
                return Ok(());
            }
            m.video_bytes += frame.data.len() as u64;
        }
        let mut packet = ff::Packet::copy(&frame.data);
        // Local monotonic PTS follows the correct picture even across decoder reordering.
        let ns = if received < s.clock {
            -((s.clock - received).as_nanos() as i64)
        } else {
            (received - s.clock).as_nanos() as i64
        };
        packet.set_pts(Some(ns));
        match s.decoder.send_packet(&packet) {
            Err(ff::Error::Other { errno: 11 }) => {
                self.drain(&mut s)?;
                s.decoder.send_packet(&packet).map_err(fail)?;
            }
            Err(e) => return Err(fail(e)),
            Ok(()) => {}
        }
        self.drain(&mut s)
    }
    fn flush(&self) -> Result<(), RenderError> {
        let mut s = lock(&self.state);
        s.decoder.flush();
        self.display.flush();
        Ok(())
    }
    fn close(&self) -> Result<(), RenderError> {
        lock(&self.state).closed = true;
        self.display.close();
        let mut m = lock(&self.model);
        if m.generation == self.generation {
            m.picture = None;
            m.status = "Ready — select AirBridge in Screen Mirroring".into();
            crate::receiver::wake();
        }
        Ok(())
    }
}
impl Drop for Video {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

struct AudioState {
    decoder: ff::decoder::Audio,
    resampler: Option<ff::software::resampling::Context>,
    queue: Arc<Mutex<AudioQueue>>,
    _device: cpal::Stream,
    output: cpal::StreamConfig,
    closed: bool,
    frames: u64,
}
struct Audio {
    state: Mutex<AudioState>,
    model: Arc<Mutex<Model>>,
    active_generation: Arc<AtomicU64>,
    generation: u64,
}
impl fmt::Debug for Audio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AudioStream")
    }
}
impl Audio {
    fn drain(&self, state: &mut AudioState) -> Result<(), RenderError> {
        let mut decoded = ff::frame::Audio::empty();
        loop {
            match state.decoder.receive_frame(&mut decoded) {
                Ok(()) => {}
                Err(ff::Error::Other { errno: 11 }) | Err(ff::Error::Eof) => break,
                Err(e) => return Err(fail(e)),
            }
            let layout = decoded.channel_layout();
            let rate = decoded.rate();
            let format = decoded.format();
            if let Some(recorder) = lock(&self.model).recorder.clone() {
                recorder.audio(&decoded);
            }
            let changed = state.resampler.as_ref().is_none_or(|s| {
                s.input().format != format
                    || s.input().channel_layout != layout
                    || s.input().rate != rate
            });
            if changed {
                state.resampler = Some(
                    ff::software::resampling::Context::get(
                        format,
                        layout,
                        rate,
                        ff::format::Sample::F32(ff::format::sample::Type::Packed),
                        ff::ChannelLayout::default(state.output.channels as i32),
                        state.output.sample_rate,
                    )
                    .map_err(fail)?,
                );
            }
            let resampler = state.resampler.as_mut().unwrap();
            let correction = lock(&state.queue).correction(state.output.sample_rate);
            if let Some((delta, distance)) = correction {
                compensate(resampler, delta, distance);
            }
            let pcm = resample_audio(resampler, &decoded).map_err(fail)?;
            let samples = pcm.samples() * state.output.channels as usize;
            let bytes = &pcm.data(0)[..samples * 4];
            let values = bytes
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| f32::from_ne_bytes(*b));
            let progress = {
                let mut queue = lock(&state.queue);
                queue.push(values);
                state.frames += 1;
                (state.frames == 1 || state.frames.is_multiple_of(1000))
                    .then(|| (queue.samples.len(), queue.underruns, queue.skipped))
            };
            // Log after the queue is released: the output callback waits for it.
            if let Some((buffered, underruns, skipped)) = progress {
                let delay = state
                    .resampler
                    .as_ref()
                    .and_then(|s| s.delay())
                    .map_or(0, |d| d.output);
                log::info!(
                    "audio progress decoded={} buffered_ms={} resampler_samples={delay} underruns={underruns} skipped_samples={skipped}",
                    state.frames,
                    buffered * 1000
                        / state.output.channels as usize
                        / state.output.sample_rate as usize,
                );
            }
            lock(&self.model).audio_frames += 1;
        }
        Ok(())
    }
}
impl AudioStream for Audio {
    fn push(&self, frame: AudioFrame) -> Result<(), RenderError> {
        if frame.data.len() > 1024 * 1024 {
            return Err(fail("Oversized audio packet"));
        }
        if self.active_generation.load(Ordering::Acquire) != self.generation {
            return Ok(());
        }
        let mut s = lock(&self.state);
        if s.closed {
            return Ok(());
        }
        let packet = ff::Packet::copy(&frame.data);
        match s.decoder.send_packet(&packet) {
            Err(ff::Error::Other { errno: 11 }) => {
                self.drain(&mut s)?;
                s.decoder.send_packet(&packet).map_err(fail)?;
            }
            Err(e) => return Err(fail(e)),
            Ok(()) => {}
        }
        self.drain(&mut s)
    }
    fn flush(&self) -> Result<(), RenderError> {
        let mut s = lock(&self.state);
        s.decoder.flush();
        s.resampler = None;
        lock(&s.queue).clear();
        Ok(())
    }
    fn close(&self) -> Result<(), RenderError> {
        let mut s = lock(&self.state);
        if std::mem::replace(&mut s.closed, true) {
            return Ok(());
        }
        let mut m = lock(&self.model);
        if self.active_generation.load(Ordering::Acquire) == self.generation {
            // Cover art and track names belong to this session; a stale
            // cover would otherwise stay on screen after the phone stops.
            m.audio_active = false;
            m.artwork = None;
            m.metadata.clear();
        }
        drop(m);
        crate::receiver::wake();
        lock(&s.queue).clear();
        s._device.pause().map_err(fail)
    }
}
impl Drop for Audio {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

fn audio_device<T: cpal::SizedSample + cpal::FromSample<f32>>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    queue: Arc<Mutex<AudioQueue>>,
    gain: Arc<AtomicU32>,
    active: Arc<AtomicU64>,
    generation: u64,
) -> Result<cpal::Stream, RenderError> {
    device
        .build_output_stream(
            config,
            move |output: &mut [T], _| {
                let level = f32::from_bits(gain.load(Ordering::Relaxed));
                let current = active.load(Ordering::Acquire) == generation;
                // The decoder holds the queue only while it appends samples.
                // Skipping the buffer when it is busy played a whole period of
                // silence and left those samples to pile up as latency.
                let mut queue = lock(&queue);
                queue.prepare();
                for sample in output {
                    let value = if current { queue.next() } else { 0.0 };
                    *sample = T::from_sample((value * level).clamp(-1.0, 1.0));
                }
            },
            |e| log::error!("audio output: {e}"),
            None,
        )
        .map_err(fail)
}

// ffmpeg-next's empty-output convenience allocation uses input.samples(). That
// is too small when upsampling (480 samples at 44.1 kHz become ~522 at 48 kHz),
// accumulating unplayed sound inside swresample on every packet.
fn resample_audio(
    resampler: &mut ff::software::resampling::Context,
    decoded: &ff::frame::Audio,
) -> Result<ff::frame::Audio, ff::Error> {
    let capacity =
        unsafe { ff::ffi::swr_get_out_samples(resampler.as_mut_ptr(), decoded.samples() as i32) };
    if capacity < 0 {
        return Err(ff::Error::from(capacity));
    }
    let mut pcm = ff::frame::Audio::new(
        resampler.output().format,
        capacity.max(1) as usize,
        resampler.output().channel_layout,
    );
    resampler.run(decoded, &mut pcm)?;
    Ok(pcm)
}

fn compensate(resampler: &mut ff::software::resampling::Context, delta: i32, distance: i32) {
    // Negative compensation consumes the excess gradually instead of cutting PCM.
    let result = unsafe { ff::ffi::swr_set_compensation(resampler.as_mut_ptr(), delta, distance) };
    if result < 0 {
        log::warn!("audio compensation failed: {result}");
    }
}

struct AudioQueue {
    high_water_packets: u32,
    samples: VecDeque<f32>,
    playing: bool,
    preroll: usize,
    limit: usize,
    channels: usize,
    underruns: u64,
    skipped: u64,
}
impl AudioQueue {
    fn new(rate: u32, channels: u16) -> Self {
        let channels = channels as usize;
        Self {
            high_water_packets: 0,
            samples: VecDeque::with_capacity(rate as usize * channels / 5),
            playing: false,
            preroll: (rate as usize * 25 / 1000).max(1) * channels,
            limit: (rate as usize * 90 / 1000).max(1) * channels,
            channels,
            underruns: 0,
            skipped: 0,
        }
    }
    // Check *before* appending the next packet. Ignore brief network bursts.
    fn correction(&mut self, rate: u32) -> Option<(i32, i32)> {
        if !self.playing || self.samples.len() <= self.preroll {
            self.high_water_packets = 0;
            return None;
        }
        self.high_water_packets += 1;
        if self.high_water_packets < 10 {
            return None;
        }
        self.high_water_packets = 0;
        let excess = (self.samples.len() - self.preroll) / self.channels;
        let distance = (rate / 10) as i32;
        Some((-(excess as i32).min(distance / 200), distance))
    }
    fn push(&mut self, values: impl Iterator<Item = f32>) {
        self.samples.extend(values);
        if self.samples.len() > self.limit {
            // Skip complete interleaved frames, keeping left/right in phase.
            let excess = (self.samples.len() - self.preroll) / self.channels * self.channels;
            self.samples.drain(..excess);
            self.skipped += excess as u64;
        }
    }
    fn prepare(&mut self) {
        if self.samples.len() >= self.preroll {
            self.playing = true;
        }
    }
    fn next(&mut self) -> f32 {
        if !self.playing {
            return 0.0;
        }
        self.samples.pop_front().unwrap_or_else(|| {
            self.playing = false;
            self.underruns += 1;
            0.0
        })
    }
    fn clear(&mut self) {
        self.high_water_packets = 0;
        self.samples.clear();
        self.playing = false;
    }
}

pub fn aac_eld_config(rate: u32, channels: u8, spf: u16) -> Result<Vec<u8>, RenderError> {
    let index = [
        96000, 88200, 64000, 48000, 44100, 32000, 24000, 22050, 16000, 12000, 11025, 8000, 7350,
    ]
    .iter()
    .position(|r| *r == rate)
    .ok_or_else(|| fail("Unsupported AAC sample rate"))?;
    if !(1..=2).contains(&channels) || ![480, 512].contains(&spf) {
        return Err(fail("Unsupported AAC-ELD channel/frame configuration"));
    }
    let mut bytes = vec![0u8; 4];
    let mut bit = 0;
    for (value, count) in [
        (31, 5),
        (7, 6),
        (index as u32, 4),
        (channels as u32, 4),
        (u32::from(spf == 480), 1),
        (0, 8),
    ] {
        for shift in (0..count).rev() {
            bytes[bit / 8] |= (((value >> shift) & 1) as u8) << (7 - bit % 8);
            bit += 1;
        }
    }
    Ok(bytes)
}
fn alac_config(rate: u32, channels: u8, spf: u16) -> Vec<u8> {
    let mut data = vec![0, 0, 0, 36, b'a', b'l', b'a', b'c', 0, 0, 0, 0];
    data.extend_from_slice(&u32::from(if spf == 0 { 352 } else { spf }).to_be_bytes());
    data.extend_from_slice(&[0, 16, 40, 10, 14, channels, 0, 255]);
    data.extend_from_slice(&[0; 8]);
    data.extend_from_slice(&rate.to_be_bytes());
    data
}

pub fn artwork(mime: &str, bytes: &[u8]) -> Result<Picture, RenderError> {
    decode_image(mime, bytes, None)
}

/// Decodes a PNG or JPEG into RGBA, scaled down to fit `fit` pixels square
/// when it is larger.
pub fn decode_image(mime: &str, bytes: &[u8], fit: Option<u32>) -> Result<Picture, RenderError> {
    if bytes.len() > 8 * 1024 * 1024 {
        return Err(fail("Artwork exceeds 8 MiB"));
    }
    let id = match mime {
        "image/png" => ff::codec::Id::PNG,
        "image/jpeg" => ff::codec::Id::MJPEG,
        _ => return Err(fail("Unsupported artwork type")),
    };
    let codec = ff::decoder::find(id).ok_or_else(|| fail("Artwork decoder missing"))?;
    let mut ctx = ff::codec::Context::new_with_codec(codec);
    unsafe {
        (*ctx.as_mut_ptr()).max_pixels = 16 * 1024 * 1024;
    }
    let mut decoder = ctx.decoder().video().map_err(fail)?;
    decoder
        .send_packet(&ff::Packet::copy(bytes))
        .map_err(fail)?;
    let mut frame = ff::frame::Video::empty();
    decoder.receive_frame(&mut frame).map_err(fail)?;
    if frame.width() == 0 || frame.height() == 0 || frame.width() > 4096 || frame.height() > 4096 {
        return Err(fail("Artwork dimensions exceed safe limit"));
    }
    let (source_width, source_height) = (frame.width(), frame.height());
    let (width, height) = fit.map_or((source_width, source_height), |side| {
        let scale = (side as f64 / source_width.max(source_height) as f64).min(1.0);
        (
            ((source_width as f64 * scale).round() as u32).max(1),
            ((source_height as f64 * scale).round() as u32).max(1),
        )
    });
    let mut scaler = ff::software::scaling::Context::get(
        frame.format(),
        source_width,
        source_height,
        ff::format::Pixel::RGBA,
        width,
        height,
        if (width, height) == (source_width, source_height) {
            ff::software::scaling::Flags::BILINEAR
        } else {
            ff::software::scaling::Flags::LANCZOS | ff::software::scaling::Flags::ACCURATE_RND
        },
    )
    .map_err(fail)?;
    let mut bgra = ff::frame::Video::empty();
    scaler.run(&frame, &mut bgra).map_err(fail)?;
    let mut pixels = Vec::with_capacity(width as usize * height as usize * 4);
    for row in bgra.data(0).chunks(bgra.stride(0)).take(height as usize) {
        pixels.extend_from_slice(&row[..width as usize * 4]);
    }
    Ok(Picture {
        gpu: None,
        width,
        height,
        pixels,
        rotation: 0,
    })
}

/// Turns a picture clockwise by `degrees` (90, 180 or 270).
pub fn rotate(p: &Picture, degrees: u32) -> Picture {
    let degrees = degrees % 360;
    let (w, h) = if degrees == 180 {
        (p.width, p.height)
    } else {
        (p.height, p.width)
    };
    let mut pixels = vec![0; p.pixels.len()];
    for y in 0..p.height {
        for x in 0..p.width {
            let (dx, dy) = match degrees {
                90 => (p.height - 1 - y, x),
                180 => (p.width - 1 - x, p.height - 1 - y),
                _ => (y, p.width - 1 - x),
            };
            let src = ((y * p.width + x) * 4) as usize;
            let dst = ((dy * w + dx) * 4) as usize;
            pixels[dst..dst + 4].copy_from_slice(&p.pixels[src..src + 4]);
        }
    }
    Picture {
        gpu: None,
        width: w,
        height: h,
        pixels,
        rotation: (p.rotation + degrees) % 360,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn upsampling_does_not_accumulate_seconds_of_audio() {
        ff::init().unwrap();
        let format = ff::format::Sample::F32(ff::format::sample::Type::Packed);
        for (input_rate, output_rate) in [(44100, 48000), (48000, 44100), (44100, 44100)] {
            let mut resampler = ff::software::resampling::Context::get(
                format,
                ff::ChannelLayout::STEREO,
                input_rate,
                format,
                ff::ChannelLayout::STEREO,
                output_rate,
            )
            .unwrap();
            let mut input = ff::frame::Audio::new(format, 480, ff::ChannelLayout::STEREO);
            input.set_rate(input_rate);
            input.data_mut(0).fill(0);
            let mut output_samples = 0;
            for _ in 0..1000 {
                output_samples += resample_audio(&mut resampler, &input).unwrap().samples();
            }
            let expected = 480000u64 * output_rate as u64 / input_rate as u64;
            assert!(
                expected.abs_diff(output_samples as u64) < 64,
                "{input_rate} -> {output_rate}: expected {expected}, got {output_samples}"
            );
            assert!(resampler.delay().is_none_or(|d| d.output < 64));
        }
    }
    #[test]
    fn sustained_audio_backlog_drains_without_dropping_packets() {
        ff::init().unwrap();
        let fmt = ff::format::Sample::F32(ff::format::sample::Type::Packed);
        let mut swr = ff::software::resampling::Context::get(
            fmt,
            ff::ChannelLayout::STEREO,
            48000,
            fmt,
            ff::ChannelLayout::STEREO,
            48000,
        )
        .unwrap();
        let mut frame = ff::frame::Audio::new(fmt, 480, ff::ChannelLayout::STEREO);
        frame.set_rate(48000);
        frame.data_mut(0).fill(0);
        let mut q = AudioQueue::new(48000, 2);
        q.push(std::iter::repeat_n(0.0, 5760));
        q.prepare();
        for _ in 0..900 {
            if let Some((delta, distance)) = q.correction(48000) {
                compensate(&mut swr, delta, distance);
            }
            let n = resample_audio(&mut swr, &frame).unwrap().samples();
            q.push(std::iter::repeat_n(0.0, n * 2));
            for _ in 0..960 {
                q.next();
            }
        }
        assert!(
            (2200..=2500).contains(&q.samples.len()),
            "{}",
            q.samples.len()
        );
        assert_eq!((q.underruns, q.skipped), (0, 0));
    }
    #[test]
    fn audio_jitter_preroll_and_overflow_preserve_stereo() {
        let mut queue = AudioQueue::new(48000, 2);
        let stereo = |frames| (0..frames).flat_map(|_| [0.25, -0.25]);
        queue.push(stereo(480));
        queue.prepare();
        assert_eq!(queue.next(), 0.0, "do not start with only 10ms buffered");
        assert_eq!(queue.samples.len(), 960);
        queue.push(stereo(1440));
        queue.prepare();
        for _ in 0..480 {
            assert_eq!(queue.next(), 0.25);
            assert_eq!(queue.next(), -0.25);
        }
        queue.push(stereo(10000));
        assert_eq!(
            queue.samples.len(),
            2400,
            "overflow returns to 25ms latency"
        );
        for _ in 0..1200 {
            assert_eq!(queue.next(), 0.25);
            assert_eq!(queue.next(), -0.25);
        }
        assert_eq!(queue.next(), 0.0);
        assert!(!queue.playing);
        queue.push(stereo(480));
        queue.prepare();
        assert_eq!(queue.next(), 0.0, "underrun must refill before restarting");
        queue.clear();
        assert!(queue.samples.is_empty());
        assert!(!queue.playing);
    }
    #[test]
    fn eld_matches_reference_bitstream() {
        assert_eq!(
            aac_eld_config(44100, 2, 480).unwrap(),
            [0xf8, 0xe8, 0x50, 0x00]
        );
        assert!(aac_eld_config(12345, 2, 480).is_err());
    }
    #[test]
    fn alac_cookie_uses_actual_frame_size_and_full_sample_rate() {
        let c = alac_config(96000, 2, 4096);
        assert_eq!(c.len(), 36);
        assert_eq!(&c[12..16], &4096u32.to_be_bytes());
        assert_eq!(&c[32..36], &96000u32.to_be_bytes());
    }
    #[test]
    fn actual_h264_and_hevc_decode_and_reconnect_without_stale_pictures() {
        ff::init().unwrap();
        let model = Arc::new(Mutex::new(Model::default()));
        let mut renderer = Playback::new(model.clone());
        renderer.video_mode = VideoMode::Cpu;
        for (file, codec) in [
            ("test.h264", VideoCodec::H264),
            ("test.hevc", VideoCodec::H265),
        ] {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("fixtures")
                .join(file);
            let mut input = ff::format::input(&path).unwrap();
            let old = renderer
                .open_video(VideoConfig {
                    width: Some(64),
                    height: Some(96),
                    codec,
                })
                .unwrap();
            let current = renderer
                .open_video(VideoConfig {
                    width: Some(64),
                    height: Some(96),
                    codec,
                })
                .unwrap();
            let before = lock(&model).decoded_frames;
            for (_, packet) in input.packets() {
                current
                    .push(VideoFrame {
                        data: packet.data().unwrap().to_vec(),
                        timestamp: 0,
                        keyframe: packet.is_key(),
                    })
                    .unwrap();
            }
            assert!(lock(&model).decoded_frames >= before + 8);
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
            while lock(&model).picture.is_none() && std::time::Instant::now() < deadline {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            let p = lock(&model).picture.clone().unwrap();
            assert_eq!((p.width, p.height), (64, 96));
            old.close().unwrap();
            assert!(
                lock(&model).picture.is_some(),
                "stale stream erased new picture"
            );
            current.close().unwrap();
            assert!(lock(&model).picture.is_none());
        }
    }
    #[test]
    fn bundled_codecs_include_modern_d3d11_hardware_backends() {
        ff::init().unwrap();
        for id in [ff::codec::Id::H264, ff::codec::Id::HEVC] {
            let codec = ff::decoder::find(id).expect("required video decoder");
            let mut modern_backend = false;
            for index in 0..64 {
                let config = unsafe { ff::ffi::avcodec_get_hw_config(codec.as_ptr(), index) };
                if config.is_null() {
                    break;
                }
                let config = unsafe { &*config };
                modern_backend |= config.pix_fmt == ff::ffi::AVPixelFormat::AV_PIX_FMT_D3D11
                    && config.device_type == ff::ffi::AVHWDeviceType::AV_HWDEVICE_TYPE_D3D11VA;
            }
            assert!(modern_backend, "{id:?} lacks the D3D11 frame backend");
        }
    }
    #[test]
    fn high_resolution_hevc_burst_keeps_decoding_after_first_frame() {
        ff::init().unwrap();
        let model = Arc::new(Mutex::new(Model::default()));
        let renderer = Playback::new(model.clone());
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/burst-4k.hevc");
        let mut input = ff::format::input(&path).unwrap();
        let stream = renderer
            .open_video(VideoConfig {
                width: None,
                height: None,
                codec: VideoCodec::H265,
            })
            .unwrap();
        let mut packets = input.packets();
        let (_, first) = packets.next().unwrap();
        stream
            .push(VideoFrame {
                data: first.data().unwrap().to_vec(),
                timestamp: 0,
                keyframe: first.is_key(),
            })
            .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while lock(&model).picture.is_none() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let first_picture = lock(&model).picture.clone().expect("first frame");
        let mut keyframes = usize::from(first.is_key());
        let mut count = 1;
        for (_, packet) in packets {
            keyframes += usize::from(packet.is_key());
            count += 1;
            stream
                .push(VideoFrame {
                    data: packet.data().unwrap().to_vec(),
                    timestamp: 0,
                    keyframe: packet.is_key(),
                })
                .unwrap();
        }
        assert_eq!(
            keyframes, 1,
            "regression must not recover through a second keyframe"
        );
        assert_eq!(lock(&model).decoded_frames, count);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while lock(&model).frames < 2 && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let latest = lock(&model).picture.clone().unwrap();
        assert_eq!((latest.width, latest.height), (1884, 4096));
        assert_ne!(
            latest.pixels, first_picture.pixels,
            "display remained on first picture"
        );
        stream.close().unwrap();
    }
    #[test]
    fn artwork_is_decoded_with_bounds_and_invalid_images_are_rejected() {
        ff::init().unwrap();
        let image = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/cover.png"),
        )
        .unwrap();
        let p = artwork("image/png", &image).unwrap();
        assert_eq!((p.width, p.height, p.pixels.len()), (64, 96, 64 * 96 * 4));
        assert!(artwork("image/png", b"invalid").is_err());
        assert!(artwork("application/octet-stream", &image).is_err());
    }
    #[test]
    fn rotations_preserve_all_pixels() {
        let p = Picture {
            gpu: None,
            width: 2,
            height: 3,
            pixels: (0..24).collect(),
            rotation: 0,
        };
        let once = rotate(&p, 90);
        assert_eq!((once.width, once.height, once.rotation), (3, 2, 90));
        let p = rotate(&rotate(&rotate(&once, 90), 90), 90);
        assert_eq!((p.width, p.height, p.rotation), (2, 3, 0));
        assert_eq!(p.pixels, (0..24).collect::<Vec<_>>());
    }
}
