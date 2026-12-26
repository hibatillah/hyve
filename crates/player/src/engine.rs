use std::sync::{
    Arc, OnceLock,
    atomic::{AtomicU32, Ordering},
};

use anyhow::{Context, Result, bail};
use windows::{
    Win32::{
        Foundation::{HMODULE, RECT},
        Graphics::{
            Direct3D::D3D_DRIVER_TYPE_HARDWARE,
            Direct3D11::*,
            Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC},
        },
        Media::MediaFoundation::*,
        System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx},
    },
    core::{BSTR, Interface, implement},
};

use crate::{Frame, fit};

#[implement(IMFMediaEngineNotify)]
struct Notify {
    /// 0 until the engine reports an error, then its MF_MEDIA_ENGINE_ERR code.
    failure: Arc<AtomicU32>,
}

impl IMFMediaEngineNotify_Impl for Notify_Impl {
    fn EventNotify(&self, event: u32, first: usize, _second: u32) -> windows::core::Result<()> {
        if event == MF_MEDIA_ENGINE_EVENT_ERROR.0 as u32 {
            self.failure.store(first.max(1) as u32, Ordering::Release);
        }
        Ok(())
    }
}

struct Surfaces {
    width: u32,
    height: u32,
    /// Where the engine draws.
    target: ID3D11Texture2D,
    /// A copy the CPU can read.
    staging: ID3D11Texture2D,
}

/// One playing video. Dropping it stops playback and frees the decoder.
pub struct Player {
    engine: IMFMediaEngine,
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    surfaces: Option<Surfaces>,
    last_timestamp: Option<i64>,
    failure: Arc<AtomicU32>,
}

fn start_media_foundation() -> Result<()> {
    static STARTED: OnceLock<bool> = OnceLock::new();
    // A thread already initialized as single-threaded keeps that; the engine works either way.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    if !*STARTED.get_or_init(|| unsafe { MFStartup(MF_VERSION, MFSTARTUP_FULL) }.is_ok()) {
        bail!("Windows Media Foundation is not available");
    }
    Ok(())
}

fn create_device() -> Result<(ID3D11Device, ID3D11DeviceContext)> {
    let mut device = None;
    let mut context = None;
    unsafe {
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut context),
        )
    }
    .context("no graphics device for video")?;
    let device = device.context("no graphics device")?;
    // Decoder threads and this thread share the device.
    let _ = unsafe { device.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true) };
    Ok((device, context.context("no graphics context")?))
}

impl Player {
    /// Opens a local path or an http(s) URL. Playback starts only after `play`.
    pub fn open(source: &str) -> Result<Self> {
        start_media_foundation()?;
        let (device, context) = create_device()?;
        let failure = Arc::new(AtomicU32::new(0));
        let notify: IMFMediaEngineNotify = Notify { failure: failure.clone() }.into();
        let engine = unsafe {
            let mut token = 0;
            let mut manager = None;
            MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
            let manager = manager.context("no device manager")?;
            manager.ResetDevice(&device, token)?;
            let mut attributes = None;
            MFCreateAttributes(&mut attributes, 3)?;
            let attributes = attributes.context("no attributes")?;
            attributes.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &notify)?;
            attributes.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &manager)?;
            attributes.SetUINT32(&MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32)?;
            let factory: IMFMediaEngineClassFactory =
                CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)?;
            let engine = factory.CreateInstance(0, &attributes)?;
            engine.SetAutoPlay(false)?;
            engine.SetPreload(MF_MEDIA_ENGINE_PRELOAD_AUTOMATIC)?;
            engine.SetSource(&BSTR::from(source))?;
            engine
        };
        Ok(Self { engine, device, context, surfaces: None, last_timestamp: None, failure })
    }

    /// Why the video cannot be played, when it cannot.
    pub fn error(&self) -> Option<&'static str> {
        match self.failure.load(Ordering::Acquire) {
            0 => None,
            2 => Some("The connection was lost while loading the video."),
            3 => Some("The video is damaged and cannot be decoded."),
            4 => Some("This video format cannot be played on this computer."),
            _ => Some("The video could not be played."),
        }
    }

    pub fn play(&self) {
        let _ = unsafe { self.engine.Play() };
    }

    pub fn pause(&self) {
        let _ = unsafe { self.engine.Pause() };
    }

    pub fn is_paused(&self) -> bool {
        unsafe { self.engine.IsPaused().as_bool() }
    }

    pub fn is_ended(&self) -> bool {
        unsafe { self.engine.IsEnded().as_bool() }
    }

    pub fn is_seeking(&self) -> bool {
        unsafe { self.engine.IsSeeking().as_bool() }
    }

    /// Seconds from the start.
    pub fn position(&self) -> f64 {
        finite(unsafe { self.engine.GetCurrentTime() })
    }

    /// Seconds; 0 until the file's header has been read.
    pub fn duration(&self) -> f64 {
        finite(unsafe { self.engine.GetDuration() })
    }

    /// Keep calling `frame` afterwards, also when paused: the seek finishes as frames are taken.
    pub fn seek(&self, seconds: f64) {
        let end = self.duration();
        let target = if end > 0.0 { seconds.clamp(0.0, end) } else { seconds.max(0.0) };
        let _ = unsafe { self.engine.SetCurrentTime(target) };
    }

    pub fn set_volume(&self, volume: f32) {
        let _ = unsafe { self.engine.SetVolume(volume.clamp(0.0, 1.0) as f64) };
    }

    pub fn set_muted(&self, muted: bool) {
        let _ = unsafe { self.engine.SetMuted(muted) };
    }

    pub fn set_looping(&self, looping: bool) {
        let _ = unsafe { self.engine.SetLoop(looping) };
    }

    /// The parts already downloaded, in seconds.
    pub fn buffered(&self) -> Vec<(f64, f64)> {
        let Ok(ranges) = (unsafe { self.engine.GetBuffered() }) else { return Vec::new() };
        (0..unsafe { ranges.GetLength() })
            .filter_map(|index| unsafe { Some((ranges.GetStart(index).ok()?, ranges.GetEnd(index).ok()?)) })
            .collect()
    }

    /// Width and height of the video, once known.
    pub fn video_size(&self) -> Option<(u32, u32)> {
        let (mut width, mut height) = (0, 0);
        unsafe { self.engine.GetNativeVideoSize(Some(&mut width), Some(&mut height)).ok()? };
        (width > 0 && height > 0).then_some((width, height))
    }

    /// The current picture, scaled to fit `limit`, when it changed since the last call.
    pub fn frame(&mut self, limit: (u32, u32)) -> Result<Option<Frame>> {
        let Some(video) = self.video_size() else { return Ok(None) };
        let (width, height) = fit(video, limit);
        let resized = self.surfaces.as_ref().is_none_or(|s| (s.width, s.height) != (width, height));
        // Before the first frame the tick fails; a repeated timestamp means nothing new.
        let timestamp = unsafe { self.engine.OnVideoStreamTick() }.ok().filter(|timestamp| *timestamp >= 0);
        let Some(timestamp) = timestamp else { return Ok(None) };
        if !resized && self.last_timestamp == Some(timestamp) {
            return Ok(None);
        }
        if resized {
            self.surfaces = Some(self.create_surfaces(width, height)?);
        }
        let surfaces = self.surfaces.as_ref().context("no surfaces")?;
        let area = RECT { left: 0, top: 0, right: width as i32, bottom: height as i32 };
        let border = MFARGB { rgbBlue: 0, rgbGreen: 0, rgbRed: 0, rgbAlpha: 255 };
        unsafe {
            if self.engine.TransferVideoFrame(&surfaces.target, None, &area, Some(&border)).is_err() {
                return Ok(None);
            }
            self.context.CopyResource(&surfaces.staging, &surfaces.target);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.context.Map(&surfaces.staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            let row = width as usize * 4;
            let mut bgra = Vec::with_capacity(row * height as usize);
            for index in 0..height as usize {
                let start = mapped.pData.cast::<u8>().add(index * mapped.RowPitch as usize);
                bgra.extend_from_slice(std::slice::from_raw_parts(start, row));
            }
            self.context.Unmap(&surfaces.staging, 0);
            bgra.as_chunks_mut::<4>().0.iter_mut().for_each(|pixel| pixel[3] = 255);
            self.last_timestamp = Some(timestamp);
            Ok(Some(Frame { width, height, bgra }))
        }
    }

    fn create_surfaces(&self, width: u32, height: u32) -> Result<Surfaces> {
        let mut description = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let mut target = None;
        unsafe { self.device.CreateTexture2D(&description, None, Some(&mut target))? };
        description.Usage = D3D11_USAGE_STAGING;
        description.BindFlags = 0;
        description.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
        let mut staging = None;
        unsafe { self.device.CreateTexture2D(&description, None, Some(&mut staging))? };
        Ok(Surfaces {
            width,
            height,
            target: target.context("no video texture")?,
            staging: staging.context("no staging texture")?,
        })
    }
}

fn finite(value: f64) -> f64 {
    if value.is_finite() { value.max(0.0) } else { 0.0 }
}

impl Drop for Player {
    fn drop(&mut self) {
        let _ = unsafe { self.engine.Shutdown() };
    }
}
