//! Copying files, which GPUI's clipboard does not do.

use std::{os::windows::ffi::OsStrExt, path::Path};

use anyhow::{Context, Result};
use windows::Win32::{
    Foundation::{GlobalFree, HANDLE, HWND},
    System::{
        DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
        Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
        Ole::CF_HDROP,
    },
    UI::Shell::DROPFILES,
};

/// Puts files on the clipboard, so pasting in Explorer or a chat app gives the files themselves.
pub fn copy_files<P: AsRef<Path>>(paths: &[P]) -> Result<()> {
    // A DROPFILES header, then each path ending in zero, then one more zero.
    let mut names: Vec<u16> = Vec::new();
    for path in paths {
        names.extend(path.as_ref().as_os_str().encode_wide());
        names.push(0);
    }
    names.push(0);
    let header = DROPFILES { pFiles: size_of::<DROPFILES>() as u32, fWide: true.into(), ..Default::default() };
    let size = size_of::<DROPFILES>() + names.len() * 2;

    unsafe {
        let memory = GlobalAlloc(GMEM_MOVEABLE, size).context("out of memory")?;
        let pointer = GlobalLock(memory).cast::<u8>();
        if pointer.is_null() {
            let _ = GlobalFree(Some(memory));
            anyhow::bail!("out of memory");
        }
        std::ptr::copy_nonoverlapping((&raw const header).cast::<u8>(), pointer, size_of::<DROPFILES>());
        std::ptr::copy_nonoverlapping(
            names.as_ptr().cast::<u8>(),
            pointer.add(size_of::<DROPFILES>()),
            names.len() * 2,
        );
        let _ = GlobalUnlock(memory);

        if let Err(error) = OpenClipboard(Some(HWND::default())) {
            let _ = GlobalFree(Some(memory));
            return Err(error).context("the clipboard is busy");
        }
        let result = EmptyClipboard().and_then(|()| SetClipboardData(CF_HDROP.0 as u32, Some(HANDLE(memory.0))));
        let _ = CloseClipboard();
        // The clipboard owns the memory only when it accepted it.
        if result.is_err() {
            let _ = GlobalFree(Some(memory));
        }
        result.context("the clipboard did not take the files")?;
    }
    Ok(())
}
