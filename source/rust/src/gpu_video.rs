//! D3D11VA decode surface -> video processor -> shared DX12 texture.
//! The graphics queue and the video context exchange ownership using a GPU fence.
use ffmpeg_next as ff;
use rust_glass::wgpu::{self, hal::api::Dx12};
use std::mem::ManuallyDrop;
use windows::{
    Win32::{
        Foundation::{CloseHandle, RECT},
        Graphics::{
            Direct3D11::*,
            Direct3D12::*,
            Dxgi::{Common::*, *},
        },
    },
    core::{Error, Interface, Result},
};

pub struct Surface(ff::frame::Video);
impl std::fmt::Debug for Surface {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("D3D11VA")
    }
}
impl Surface {
    pub fn reference(src: &ff::frame::Video) -> Option<Self> {
        if src.format() != ff::format::Pixel::D3D11 {
            return None;
        }
        let mut frame = ff::frame::Video::empty();
        // Hold the array slice in the decoder pool until the GPU work is queued.
        let result = unsafe { ff::ffi::av_frame_ref(frame.as_mut_ptr(), src.as_ptr()) };
        (result >= 0).then_some(Self(frame))
    }
}
pub struct Bridge {
    pub index: u32,
    device: wgpu::Device,
    dx: ID3D12Device,
    queue: ID3D12CommandQueue,
    processor: Option<Processor>,
}

impl Bridge {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        unsafe {
            let dx = device.as_hal::<Dx12>()?.raw_device().clone();
            let queue = queue.as_hal::<Dx12>()?.as_raw().clone();
            let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
            for index in 0..32 {
                let info = factory.EnumAdapters1(index).ok()?.GetDesc1().ok()?;
                if info.AdapterLuid == dx.GetAdapterLuid() {
                    let name = String::from_utf16_lossy(&info.Description);
                    log::info!(
                        "DX12 render adapter {} D3D11VA index={index}",
                        name.trim_end_matches(char::from(0))
                    );
                    return Some(Self {
                        index,
                        device: device.clone(),
                        dx,
                        queue,
                        processor: None,
                    });
                }
            }
        }
        None
    }

    pub fn convert(&mut self, src: &Surface, w: u32, h: u32) -> Result<wgpu::Texture> {
        unsafe {
            let frame = &src.0;
            let data = &(*frame.as_ptr()).data;
            let raw = data[0].cast();
            let input = ID3D11Texture2D::from_raw_borrowed(&raw).ok_or_else(Error::empty)?;
            let device = input.GetDevice()?;
            let key = (frame.width(), frame.height(), w, h);
            if self
                .processor
                .as_ref()
                .is_none_or(|p| p.key != key || p.device != device)
            {
                self.processor = Some(Processor::new(self, device, key)?);
            }
            let p = self.processor.as_mut().unwrap();
            p.draw(&self.queue, input, data[1] as usize as u32, frame)?;
            Ok(p.texture.clone())
        }
    }
}

struct Processor {
    key: (u32, u32, u32, u32),
    device: ID3D11Device,
    context: ID3D11DeviceContext4,
    video: ID3D11VideoContext1,
    engine: ID3D11VideoDevice,
    enumerator: ID3D11VideoProcessorEnumerator,
    processor: ID3D11VideoProcessor,
    output: ID3D11VideoProcessorOutputView,
    texture: wgpu::Texture,
    fence11: ID3D11Fence,
    fence12: ID3D12Fence,
    serial: u64,
}

impl Processor {
    fn new(bridge: &Bridge, device: ID3D11Device, key: (u32, u32, u32, u32)) -> Result<Self> {
        unsafe {
            let dx = &bridge.dx;
            let info = device.cast::<IDXGIDevice>()?.GetAdapter()?.GetDesc()?;
            let name = String::from_utf16_lossy(&info.Description);
            log::info!(
                "D3D11VA decoder adapter {}",
                name.trim_end_matches(char::from(0))
            );
            if info.AdapterLuid != dx.GetAdapterLuid() {
                return Err(Error::empty());
            }
            let dev: ID3D11Device5 = device.cast()?;
            let context: ID3D11DeviceContext4 = device.GetImmediateContext()?.cast()?;
            let guard: ID3D11Multithread = context.cast()?;
            let _ = guard.SetMultithreadProtected(true);
            let video: ID3D11VideoContext1 = context.cast()?;
            let engine: ID3D11VideoDevice = device.cast()?;
            let (iw, ih, w, h) = key;
            let rate = DXGI_RATIONAL {
                Numerator: 60,
                Denominator: 1,
            };
            let enumerator =
                engine.CreateVideoProcessorEnumerator(&D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
                    InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
                    InputFrameRate: rate,
                    InputWidth: iw,
                    InputHeight: ih,
                    OutputFrameRate: rate,
                    OutputWidth: w,
                    OutputHeight: h,
                    Usage: D3D11_VIDEO_USAGE_OPTIMAL_SPEED,
                })?;
            let processor = engine.CreateVideoProcessor(&enumerator, 0)?;
            video.VideoProcessorSetStreamAutoProcessingMode(&processor, 0, false);
            video.VideoProcessorSetStreamFrameFormat(
                &processor,
                0,
                D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
            );
            video.VideoProcessorSetStreamSourceRect(
                &processor,
                0,
                true,
                Some(&RECT {
                    left: 0,
                    top: 0,
                    right: iw as i32,
                    bottom: ih as i32,
                }),
            );
            video.VideoProcessorSetOutputColorSpace1(
                &processor,
                DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709,
            );
            let desc = D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                Width: w.into(),
                Height: h,
                DepthOrArraySize: 1,
                MipLevels: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET
                    | D3D12_RESOURCE_FLAG_ALLOW_SIMULTANEOUS_ACCESS,
                ..Default::default()
            };
            let mut resource: Option<ID3D12Resource> = None;
            dx.CreateCommittedResource(
                &D3D12_HEAP_PROPERTIES {
                    Type: D3D12_HEAP_TYPE_DEFAULT,
                    CreationNodeMask: 1,
                    VisibleNodeMask: 1,
                    ..Default::default()
                },
                D3D12_HEAP_FLAG_SHARED,
                &desc,
                D3D12_RESOURCE_STATE_COMMON,
                None,
                &mut resource,
            )?;
            let resource = resource.ok_or_else(Error::empty)?;
            let handle = dx.CreateSharedHandle(&resource, None, 0x10000000, None)?;
            let opened = dev.OpenSharedResource1::<ID3D11Texture2D>(handle);
            let _ = CloseHandle(handle);
            let shared = opened?;
            let mut view = None;
            engine.CreateVideoProcessorOutputView(
                &shared,
                &enumerator,
                &D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC {
                    ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D,
                    ..Default::default()
                },
                Some(&mut view),
            )?;
            let output = view.ok_or_else(Error::empty)?;
            let fence12: ID3D12Fence = dx.CreateFence(0, D3D12_FENCE_FLAG_SHARED)?;
            let handle = dx.CreateSharedHandle(&fence12, None, 0x10000000, None)?;
            let mut opened = None;
            let status = dev.OpenSharedFence::<ID3D11Fence>(handle, &mut opened);
            let _ = CloseHandle(handle);
            status?;
            let fence11 = opened.ok_or_else(Error::empty)?;
            let size = wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            };
            let format = wgpu::TextureFormat::Bgra8Unorm;
            let dimension = wgpu::TextureDimension::D2;
            // A committed heap starts zeroed. Simultaneous access permits implicit
            // promotion from COMMON and decay at the end of each submission.
            let hal =
                wgpu::hal::dx12::Device::texture_from_raw(resource, format, dimension, size, 1, 1);
            let texture = bridge.device.create_texture_from_hal::<Dx12>(
                hal,
                &wgpu::TextureDescriptor {
                    label: Some("AirBridge shared video"),
                    size,
                    format,
                    dimension,
                    mip_level_count: 1,
                    sample_count: 1,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
                wgpu::TextureUses::empty(),
            );
            Ok(Self {
                key,
                device,
                context,
                video,
                engine,
                enumerator,
                processor,
                output,
                texture,
                fence11,
                fence12,
                serial: 0,
            })
        }
    }
    fn draw(
        &mut self,
        queue: &ID3D12CommandQueue,
        input: &ID3D11Texture2D,
        slice: u32,
        frame: &ff::frame::Video,
    ) -> Result<()> {
        unsafe {
            let mut view = None;
            self.engine.CreateVideoProcessorInputView(
                input,
                &self.enumerator,
                &D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC {
                    FourCC: 0,
                    ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D,
                    Anonymous: D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC_0 {
                        Texture2D: D3D11_TEX2D_VPIV {
                            MipSlice: 0,
                            ArraySlice: slice,
                        },
                    },
                },
                Some(&mut view),
            )?;
            let full = frame.color_range() == ff::color::Range::JPEG;
            let space = match (frame.color_space(), full) {
                (ff::color::Space::BT470BG | ff::color::Space::SMPTE170M, true) => {
                    DXGI_COLOR_SPACE_YCBCR_FULL_G22_LEFT_P601
                }
                (ff::color::Space::BT470BG | ff::color::Space::SMPTE170M, false) => {
                    DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P601
                }
                (ff::color::Space::BT2020NCL | ff::color::Space::BT2020CL, _) => {
                    return Err(Error::empty());
                }
                (_, true) => DXGI_COLOR_SPACE_YCBCR_FULL_G22_LEFT_P709,
                _ => DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709,
            };
            self.video
                .VideoProcessorSetStreamColorSpace1(&self.processor, 0, space);
            // Do not overwrite a frame still sampled by the previous UI draw.
            queue.Signal(&self.fence12, self.serial + 1)?;
            self.context.Wait(&self.fence11, self.serial + 1)?;
            let mut stream = D3D11_VIDEO_PROCESSOR_STREAM {
                Enable: true.into(),
                pInputSurface: ManuallyDrop::new(view),
                ..Default::default()
            };
            let result = self.video.VideoProcessorBlt(
                &self.processor,
                &self.output,
                0,
                std::slice::from_ref(&stream),
            );
            ManuallyDrop::drop(&mut stream.pInputSurface);
            result?;
            self.context.Signal(&self.fence11, self.serial + 2)?;
            self.context.Flush();
            queue.Wait(&self.fence12, self.serial + 2)?;
            if self.serial == 0 {
                log::info!(
                    "GPU video shared D3D11VA -> DX12 {}x{} -> {}x{} (no CPU readback)",
                    self.key.0,
                    self.key.1,
                    self.key.2,
                    self.key.3
                );
            }
            self.serial += 2;
            Ok(())
        }
    }
}
