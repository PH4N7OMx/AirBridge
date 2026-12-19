//! Presentation skips stale decoded images, never compressed reference pictures.
use crate::media::{Model, Picture, lock};
use ffmpeg_next as ff;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

/// FFmpeg 9 frame API supports slice threading. One context per worker.
struct ParallelScaler(*mut ff::ffi::SwsContext);
impl Drop for ParallelScaler {
    fn drop(&mut self) {
        unsafe { ff::ffi::sws_free_context(&mut self.0) };
    }
}
impl ParallelScaler {
    fn new() -> Option<Self> {
        let threads = std::thread::available_parallelism()
            .ok()?
            .get()
            .saturating_sub(1)
            .min(4);
        if threads < 2 {
            return None;
        }
        unsafe {
            let ctx = ff::ffi::sws_alloc_context();
            if ctx.is_null() {
                return None;
            }
            (*ctx).threads = threads as i32;
            (*ctx).flags = (ff::software::scaling::Flags::LANCZOS
                | ff::software::scaling::Flags::ACCURATE_RND)
                .bits() as u32;
            Some(Self(ctx))
        }
    }

    fn run(
        &mut self,
        src: &mut ff::frame::Video,
        dst: &mut ff::frame::Video,
    ) -> Result<(), ff::Error> {
        use ff::color::{Range, Space};
        if src.color_space() == Space::Unspecified {
            src.set_color_space(if src.width().min(src.height()) >= 720 {
                Space::BT709
            } else {
                Space::SMPTE170M
            });
        }
        if src.color_range() == Range::Unspecified {
            src.set_color_range(Range::MPEG);
        }
        dst.set_color_range(Range::JPEG);
        dst.set_color_space(Space::RGB);
        let rc = unsafe { ff::ffi::sws_scale_frame(self.0, dst.as_mut_ptr(), src.as_ptr()) };
        if rc < 0 {
            return Err(ff::Error::from(rc));
        }
        Ok(())
    }
}

#[derive(Default)]
struct Pending {
    frame: Option<(ff::frame::Video, Option<std::time::Instant>)>,
    refresh: bool,
    closed: bool,
    epoch: u64,
    decoded: u64,
    skipped: u64,
}
pub(crate) struct Mailbox {
    state: Mutex<Pending>,
    ready: Condvar,
}
// Notify only after releasing Model: the worker publishes under the mailbox lock.
pub fn refresh(model: &Arc<Mutex<Model>>) {
    let target = lock(model).display.upgrade();
    if let Some(input) = target {
        let mut slot = lock(&input.state);
        slot.refresh = true;
        input.ready.notify_one();
    }
}

pub struct Display {
    mailbox: Arc<Mailbox>,
    worker: Mutex<Option<JoinHandle<()>>>,
}
impl Display {
    pub fn new(model: Arc<Mutex<Model>>, generation: u64) -> Self {
        let mailbox = Arc::new(Mailbox {
            state: Mutex::new(Pending::default()),
            ready: Condvar::new(),
        });
        {
            let mut m = lock(&model);
            if m.generation == generation {
                m.display = Arc::downgrade(&mailbox);
            }
        }
        let input = mailbox.clone();
        let worker = std::thread::spawn(move || {
            let mut scaler: Option<ff::software::scaling::Context> = None;
            let mut last_options = None;
            let mut parallel = ParallelScaler::new();
            // Keep one CPU frame, never a D3D11 surface from the decoder pool.
            let mut cached = None;
            let mut displayed = 0u64;
            loop {
                let (mut decoded, epoch, fresh, received) = {
                    let mut slot = lock(&input.state);
                    while slot.frame.is_none() && !slot.refresh && !slot.closed {
                        slot = input.ready.wait(slot).unwrap_or_else(|p| p.into_inner());
                    }
                    if slot.closed {
                        return;
                    }
                    slot.refresh = false;
                    if let Some((frame, received)) = slot.frame.take() {
                        cached = None;
                        (frame, slot.epoch, true, received)
                    } else if let Some((frame, epoch)) = cached.take() {
                        if epoch != slot.epoch {
                            continue;
                        }
                        (frame, epoch, false, None)
                    } else {
                        continue;
                    }
                };
                let result = (|| -> Result<Picture, ff::Error> {
                    if decoded.format() == ff::format::Pixel::D3D11 {
                        {
                            let m = lock(&model);
                            if m.gpu_path
                                && m.rotation == 0
                                && !m.unfiltered_scaling
                                && m.recorder.is_none()
                                && let Some(surface) =
                                    crate::gpu_video::Surface::reference(&decoded)
                            {
                                let (width, height) = presentation_size(
                                    decoded.width(),
                                    decoded.height(),
                                    m.display_size,
                                );
                                return Ok(Picture {
                                    gpu: Some(surface),
                                    width,
                                    height,
                                    pixels: Vec::new(),
                                    rotation: 0,
                                });
                            }
                        }
                        let mut downloaded = ff::frame::Video::empty();
                        let result = unsafe {
                            ff::ffi::av_hwframe_transfer_data(
                                downloaded.as_mut_ptr(),
                                decoded.as_ptr(),
                                0,
                            )
                        };
                        if result < 0 {
                            return Err(ff::Error::from(result));
                        }
                        // Hardware transfer copies the planes but not their color description.
                        downloaded.set_color_range(decoded.color_range());
                        downloaded.set_color_space(decoded.color_space());
                        decoded = downloaded;
                    }
                    let (bounds, unfiltered, rotation, recorder) = {
                        let m = lock(&model);
                        if m.generation != generation {
                            return Err(ff::Error::Exit);
                        }
                        (
                            m.display_size,
                            m.unfiltered_scaling,
                            m.rotation,
                            m.recorder.clone(),
                        )
                    };
                    if fresh && let Some(recorder) = recorder {
                        recorder.video(&decoded);
                    }
                    let (width, height) = (decoded.width(), decoded.height());
                    let (out_width, out_height) = presentation_size(width, height, bounds);
                    let color = video_color(&decoded);
                    if scaler.as_ref().is_none_or(|s| {
                        s.input().width != width
                            || s.input().height != height
                            || s.input().format != decoded.format()
                            || s.output().width != out_width
                            || s.output().height != out_height
                            || last_options != Some((unfiltered, color))
                    }) {
                        let mut next = ff::software::scaling::Context::get(
                            decoded.format(),
                            width,
                            height,
                            ff::format::Pixel::RGBA,
                            out_width,
                            out_height,
                            (if unfiltered {
                                ff::software::scaling::Flags::POINT
                            } else {
                                ff::software::scaling::Flags::LANCZOS
                            }) | ff::software::scaling::Flags::ACCURATE_RND,
                        )?;
                        // YUV input -> full-range RGB. Reconfigure even if only metadata changed.
                        unsafe {
                            let coeff = ff::ffi::sws_getCoefficients(color.0);
                            let result = ff::ffi::sws_setColorspaceDetails(
                                next.as_mut_ptr(),
                                coeff,
                                i32::from(color.1),
                                coeff,
                                1,
                                0,
                                1 << 16,
                                1 << 16,
                            );
                            if result < 0 {
                                return Err(ff::Error::from(result));
                            }
                        }
                        scaler = Some(next);
                        last_options = Some((unfiltered, color));
                        log::info!(
                            "display video format {width}x{height} -> {out_width}x{out_height} scaling={}",
                            if unfiltered {
                                "unfiltered-nearest"
                            } else {
                                "standard-lanczos"
                            }
                        );
                    }
                    let mut rgba = ff::frame::Video::empty();
                    if !unfiltered
                        && width * height >= 1_000_000
                        && matches!(
                            decoded.format(),
                            ff::format::Pixel::NV12 | ff::format::Pixel::YUV420P
                        )
                        && let Some(fast) = parallel.as_mut()
                    {
                        let mut output =
                            ff::frame::Video::new(ff::format::Pixel::RGBA, out_width, out_height);
                        match fast.run(&mut decoded, &mut output) {
                            Ok(()) => rgba = output,
                            Err(e) => {
                                log::warn!("parallel video conversion unavailable: {e}");
                                parallel = None;
                            }
                        }
                    }
                    if rgba.width() == 0 {
                        scaler.as_mut().unwrap().run(&decoded, &mut rgba)?;
                    }
                    let row = out_width as usize * 4;
                    let mut pixels = Vec::with_capacity(row * out_height as usize);
                    for line in rgba
                        .data(0)
                        .chunks(rgba.stride(0))
                        .take(out_height as usize)
                    {
                        pixels.extend_from_slice(&line[..row]);
                    }
                    let picture = Picture {
                        gpu: None,
                        width: out_width,
                        height: out_height,
                        pixels,
                        rotation: 0,
                    };
                    // Turned here, off the window thread. The window size it
                    // was scaled for is already turned the same way.
                    Ok(if rotation % 360 == 0 {
                        picture
                    } else {
                        crate::media::rotate(&picture, rotation)
                    })
                })();
                match result {
                    Ok(picture) => {
                        let slot = lock(&input.state);
                        if slot.closed || slot.epoch != epoch {
                            continue;
                        }
                        let mut m = lock(&model);
                        if m.generation != generation {
                            return;
                        }
                        cached = Some((decoded, epoch));
                        if fresh {
                            m.received = received;
                            displayed += 1;
                            m.frames += 1;
                        }
                        m.picture = Some(Arc::new(picture));
                        crate::receiver::wake();
                        if fresh && (displayed == 1 || displayed.is_multiple_of(120)) {
                            log::info!(
                                "video progress generation={generation} decoded={} displayed={displayed} skipped_display={}",
                                slot.decoded,
                                slot.skipped
                            );
                        }
                    }
                    Err(ff::Error::Exit) => return,
                    Err(e) => log::warn!("display conversion failed: {e}"),
                }
            }
        });
        Self {
            mailbox,
            worker: Mutex::new(Some(worker)),
        }
    }
    #[cfg(test)]
    pub fn push(&self, frame: ff::frame::Video) {
        self.push_timed(frame, None);
    }
    pub fn push_timed(&self, frame: ff::frame::Video, received: Option<std::time::Instant>) {
        let mut slot = lock(&self.mailbox.state);
        if slot.closed {
            return;
        }
        slot.decoded += 1;
        if slot.frame.replace((frame, received)).is_some() {
            slot.skipped += 1;
        }
        self.mailbox.ready.notify_one();
    }
    pub fn flush(&self) {
        let mut slot = lock(&self.mailbox.state);
        slot.frame = None;
        slot.epoch += 1;
        slot.refresh = true;
        self.mailbox.ready.notify_one();
    }
    pub fn close(&self) {
        {
            let mut slot = lock(&self.mailbox.state);
            slot.closed = true;
            slot.frame = None;
            self.mailbox.ready.notify_all();
        }
        if let Some(worker) = lock(&self.worker).take() {
            let _ = worker.join();
        }
    }
}

fn video_color(frame: &ff::frame::Video) -> (i32, bool) {
    use ff::color::{Range, Space};
    use ff::format::Pixel;
    let matrix = match frame.color_space() {
        Space::BT709 => ff::ffi::SWS_CS_ITU709,
        Space::BT2020NCL | Space::BT2020CL => ff::ffi::SWS_CS_BT2020,
        Space::SMPTE240M => ff::ffi::SWS_CS_SMPTE240M,
        Space::FCC => ff::ffi::SWS_CS_FCC,
        Space::Unspecified if frame.height().min(frame.width()) >= 720 => ff::ffi::SWS_CS_ITU709,
        _ => ff::ffi::SWS_CS_ITU601,
    };
    let full = frame.color_range() == Range::JPEG
        || matches!(
            frame.format(),
            Pixel::YUVJ420P | Pixel::YUVJ422P | Pixel::YUVJ444P
        );
    (matrix, full)
}

fn presentation_size(width: u32, height: u32, bounds: (u32, u32)) -> (u32, u32) {
    if bounds.0 == 0 || bounds.1 == 0 {
        return (width, height);
    }
    let scale = (bounds.0 as f64 / width as f64)
        .min(bounds.1 as f64 / height as f64)
        .min(1.0);
    (
        (width as f64 * scale).round().max(1.0) as u32,
        (height as f64 * scale).round().max(1.0) as u32,
    )
}

impl Drop for Display {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn threaded_nv12_respects_range_and_odd_window_height() {
        ff::init().unwrap();
        let Some(mut scale) = ParallelScaler::new() else {
            return;
        };
        for (range, expected) in [(ff::color::Range::MPEG, 0i16), (ff::color::Range::JPEG, 16)] {
            let mut src = ff::frame::Video::new(ff::format::Pixel::NV12, 1884, 4096);
            src.data_mut(0).fill(16);
            src.data_mut(1).fill(128);
            src.set_color_range(range);
            let mut dst = ff::frame::Video::new(ff::format::Pixel::RGBA, 464, 1009);
            scale.run(&mut src, &mut dst).unwrap();
            for row in dst.data(0).chunks(dst.stride(0)).take(1009) {
                assert!(
                    (i16::from(row[0]) - expected).abs() <= 2,
                    "{range:?}: {:?}",
                    &row[..4]
                );
            }
        }
    }
    #[test]
    fn video_range_changes_without_a_resolution_change() {
        use ff::color::{Range, Space};
        ff::init().unwrap();
        let model = Arc::new(Mutex::new(Model::default()));
        let display = Display::new(model.clone(), 0);
        for (range, expected) in [(Range::MPEG, 0i16), (Range::JPEG, 16), (Range::MPEG, 0)] {
            let mut frame = ff::frame::Video::new(ff::format::Pixel::YUV420P, 96, 128);
            frame.set_color_space(Space::BT709);
            frame.set_color_range(range);
            frame.data_mut(0).fill(16);
            frame.data_mut(1).fill(128);
            frame.data_mut(2).fill(128);
            lock(&model).picture = None;
            display.push(frame);
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
            while lock(&model).picture.is_none() && std::time::Instant::now() < deadline {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            let p = lock(&model).picture.clone().unwrap();
            assert!(
                (i16::from(p.pixels[0]) - expected).abs() <= 2,
                "{range:?}: {:?}",
                &p.pixels[..4]
            );
        }
    }

    #[test]
    fn scaling_choice_updates_live_without_changing_stream_dimensions() {
        ff::init().unwrap();
        let model = Arc::new(Mutex::new(Model {
            generation: 1,
            display_size: (43, 57),
            ..Default::default()
        }));
        let display = Display::new(model.clone(), 1);
        let mut images = Vec::new();
        for (index, unfiltered) in [false, true, false].into_iter().enumerate() {
            {
                let mut m = lock(&model);
                m.unfiltered_scaling = unfiltered;
                m.picture = None;
            }
            if index == 0 {
                let mut frame = ff::frame::Video::new(ff::format::Pixel::YUV420P, 96, 128);
                let stride = frame.stride(0);
                for row in frame.data_mut(0).chunks_mut(stride).take(128) {
                    for (x, value) in row.iter_mut().take(96).enumerate() {
                        *value = if (x / 3) % 2 == 0 { 16 } else { 235 };
                    }
                }
                frame.data_mut(1).fill(128);
                frame.data_mut(2).fill(128);
                display.push(frame);
            } else {
                refresh(&model);
            }
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while lock(&model).picture.is_none() && std::time::Instant::now() < deadline {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            images.push(lock(&model).picture.clone().unwrap());
        }
        assert_ne!(
            images[0].pixels, images[1].pixels,
            "live filter did not change"
        );
        assert_eq!(
            images[0].pixels, images[2].pixels,
            "sharp filter was not restored"
        );
        assert_eq!((images[0].width, images[0].height), (43, 57));
        assert_eq!(lock(&model).frames, 1, "refresh counted as a new frame");
        display.close();
    }
    #[test]
    fn phone_fine_details_downscale_without_pixel_aliasing() {
        ff::init().unwrap();
        let model = Arc::new(Mutex::new(Model {
            generation: 1,
            display_size: (434, 943),
            ..Default::default()
        }));
        let display = Display::new(model.clone(), 1);
        let mut frame = ff::frame::Video::new(ff::format::Pixel::YUV420P, 1884, 4096);
        let stride = frame.stride(0);
        for row in frame.data_mut(0).chunks_mut(stride).take(4096) {
            for (x, value) in row.iter_mut().take(1884).enumerate() {
                *value = if x % 2 == 0 { 16 } else { 235 };
            }
        }
        frame.data_mut(1).fill(128);
        frame.data_mut(2).fill(128);
        display.push(frame);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while lock(&model).picture.is_none() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let picture = lock(&model).picture.clone().unwrap();
        let row = &picture.pixels[(picture.height / 2 * picture.width * 4) as usize..];
        let values: Vec<_> = row
            .as_chunks::<4>()
            .0
            .iter()
            .take(picture.width as usize - 10)
            .skip(10)
            .map(|p| p[0])
            .collect();
        let spread = *values.iter().max().unwrap() as i32 - *values.iter().min().unwrap() as i32;
        assert!(
            spread < 64,
            "fine details aliased into visible blocks: brightness spread {spread}"
        );
        display.close();
    }
    #[test]
    fn conversion_matches_window_and_never_upscales() {
        assert_eq!(presentation_size(1884, 4096, (500, 1000)), (460, 1000));
        assert_eq!(presentation_size(1884, 4096, (3840, 2160)), (994, 2160));
        assert_eq!(presentation_size(64, 96, (500, 1000)), (64, 96));
        assert_eq!(presentation_size(1884, 4096, (0, 0)), (1884, 4096));
    }
    #[test]
    fn large_video_conversion_tracks_window_resize() {
        ff::init().unwrap();
        let model = Arc::new(Mutex::new(Model {
            generation: 1,
            display_size: (500, 1000),
            ..Default::default()
        }));
        let display = Display::new(model.clone(), 1);
        for (size, expected) in [((500, 1000), (460, 1000)), ((3840, 2160), (994, 2160))] {
            {
                let mut m = lock(&model);
                m.display_size = size;
                m.picture = None;
            }
            if size == (500, 1000) {
                let mut frame = ff::frame::Video::new(ff::format::Pixel::YUV420P, 1884, 4096);
                for plane in 0..3 {
                    frame.data_mut(plane).fill(128);
                }
                display.push(frame);
            } else {
                refresh(&model);
            }
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while lock(&model).picture.is_none() && std::time::Instant::now() < deadline {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            let picture = lock(&model).picture.clone().unwrap();
            assert_eq!((picture.width, picture.height), expected);
            assert_eq!(picture.pixels.len(), (expected.0 * expected.1 * 4) as usize);
        }
        display.close();
    }
}
