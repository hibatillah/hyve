//! One frame and the duration of a video, through Media Foundation.

use std::{cell::Cell, os::windows::ffi::OsStrExt, path::Path, sync::OnceLock};

use anyhow::{Context, Result, bail};
use windows::{
    Win32::{
        Media::MediaFoundation::*,
        System::Com::{COINIT_MULTITHREADED, CoInitializeEx},
    },
    core::PCWSTR,
};

use crate::Picture;

pub(crate) struct Video {
    pub duration_millis: u64,
    /// A frame from the first tenth of the video, at full size.
    pub picture: Picture,
}

const VIDEO_STREAM: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
const ALL_STREAMS: u32 = MF_SOURCE_READER_ALL_STREAMS.0 as u32;
/// Media Foundation counts time in 100 nanosecond steps.
const TICKS_PER_MILLISECOND: u64 = 10_000;

fn start_media_foundation() -> Result<()> {
    thread_local!(static COM: Cell<bool> = const { Cell::new(false) });
    static STARTED: OnceLock<bool> = OnceLock::new();
    COM.with(|initialized| {
        if !initialized.replace(true) {
            // A thread already in another apartment keeps it; both work with the source reader.
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        }
    });
    let started = *STARTED.get_or_init(|| unsafe { MFStartup(MF_VERSION, MFSTARTUP_FULL) }.is_ok());
    if !started {
        bail!("Windows Media Foundation is not available");
    }
    Ok(())
}

fn open(path: &Path) -> Result<IMFSourceReader> {
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    unsafe {
        let mut attributes = None;
        MFCreateAttributes(&mut attributes, 1)?;
        let attributes = attributes.context("no attributes")?;
        // Lets the reader convert whatever the decoder produces to RGB.
        attributes.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)?;
        let reader = MFCreateSourceReaderFromURL(PCWSTR(wide.as_ptr()), &attributes)?;
        reader.SetStreamSelection(ALL_STREAMS, false)?;
        reader.SetStreamSelection(VIDEO_STREAM, true)?;
        let wanted = MFCreateMediaType()?;
        wanted.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        wanted.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
        reader.SetCurrentMediaType(VIDEO_STREAM, None, &wanted)?;
        Ok(reader)
    }
}

pub(crate) fn read(path: &Path) -> Result<Video> {
    start_media_foundation()?;
    let reader = open(path).context("the video could not be opened")?;
    unsafe {
        let duration = reader
            .GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION)
            .ok()
            .and_then(|value| u64::try_from(&value).ok())
            .unwrap_or(0);
        // A frame a little way in avoids the black first frame of many videos.
        let position = (duration / 10).min(1000 * TICKS_PER_MILLISECOND);
        if position > 0 {
            let position = windows::Win32::System::Com::StructuredStorage::PROPVARIANT::from(position as i64);
            reader.SetCurrentPosition(&windows::core::GUID::zeroed(), &position).ok();
        }
        let mut sample = None;
        for _ in 0..64 {
            let mut flags = 0;
            reader.ReadSample(VIDEO_STREAM, 0, None, Some(&mut flags), None, Some(&mut sample))?;
            if sample.is_some() || flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                break;
            }
        }
        let sample = sample.context("the video has no readable frame")?;
        let current = reader.GetCurrentMediaType(VIDEO_STREAM)?;
        let size = current.GetUINT64(&MF_MT_FRAME_SIZE)?;
        let (width, height) = ((size >> 32) as u32, size as u32);
        // A negative stride means the rows are stored bottom up.
        let stride = current.GetUINT32(&MF_MT_DEFAULT_STRIDE).map_or(width as i32 * 4, |value| value as i32);
        let rotation = current.GetUINT32(&MF_MT_VIDEO_ROTATION).unwrap_or(0);
        let display = display_size(&current, width, height);

        let buffer = sample.ConvertToContiguousBuffer()?;
        let mut data = std::ptr::null_mut();
        let mut length = 0;
        buffer.Lock(&mut data, None, Some(&mut length))?;
        let bytes = std::slice::from_raw_parts(data, length as usize);
        let picture = copy_rows(bytes, width, height, stride, display);
        buffer.Unlock()?;
        let picture = picture.context("the video frame is smaller than announced")?;
        Ok(Video { duration_millis: duration / TICKS_PER_MILLISECOND, picture: rotate(picture, rotation) })
    }
}

/// The visible part of the frame; decoders pad to a multiple of 16.
unsafe fn display_size(media_type: &IMFMediaType, width: u32, height: u32) -> (u32, u32) {
    let mut area = MFVideoArea::default();
    let bytes =
        unsafe { std::slice::from_raw_parts_mut((&raw mut area).cast::<u8>(), std::mem::size_of::<MFVideoArea>()) };
    match unsafe { media_type.GetBlob(&MF_MT_MINIMUM_DISPLAY_APERTURE, bytes, None) } {
        Ok(()) if area.Area.cx > 0 && area.Area.cy > 0 => {
            ((area.Area.cx as u32).min(width), (area.Area.cy as u32).min(height))
        }
        _ => (width, height),
    }
}

/// BGRX rows with any stride into tight, opaque RGBA.
fn copy_rows(bytes: &[u8], width: u32, height: u32, stride: i32, display: (u32, u32)) -> Option<Picture> {
    let row_bytes = stride.unsigned_abs() as usize;
    if row_bytes < width as usize * 4 || bytes.len() < row_bytes * height as usize {
        return None;
    }
    let (shown_width, shown_height) = display;
    let mut rgba = Vec::with_capacity(shown_width as usize * shown_height as usize * 4);
    for row in 0..shown_height {
        let source_row = if stride < 0 { height - 1 - row } else { row } as usize;
        let start = source_row * row_bytes;
        for pixel in bytes[start..start + shown_width as usize * 4].as_chunks::<4>().0 {
            rgba.extend_from_slice(&[pixel[2], pixel[1], pixel[0], 255]);
        }
    }
    Some(Picture { width: shown_width, height: shown_height, rgba })
}

/// Applies the container's rotation, given counterclockwise in degrees.
fn rotate(picture: Picture, degrees: u32) -> Picture {
    let quarter_turns = match degrees {
        90 => 3,
        180 => 2,
        270 => 1,
        _ => return picture,
    };
    crate::orient(&picture, hyve_core::Orientation { quarter_turns, ..Default::default() })
}
