//! Windows settings Hyve follows or writes.

use std::path::Path;

use anyhow::{Context, Result};
use windows::{
    Win32::{
        Foundation::ERROR_FILE_NOT_FOUND,
        System::Registry::{
            HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW,
            RegSetKeyValueW,
        },
        UI::WindowsAndMessaging::{
            SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
        },
    },
    core::{BOOL, PCWSTR, w},
};

use crate::wide;

const PERSONALIZE: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const RUN_NAME: PCWSTR = w!("Hyve");

/// "Transparency effects" in Windows settings; on when it cannot be read.
pub fn transparency_enabled() -> bool {
    let mut value = 1u32;
    let mut size = size_of::<u32>() as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PERSONALIZE,
            w!("EnableTransparency"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut value).cast()),
            Some(&mut size),
        )
    };
    result.is_err() || value != 0
}

/// "Animation effects" in Windows settings.
pub fn animations_enabled() -> bool {
    let mut value = BOOL(1);
    let result = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut value).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    result.is_err() || value.as_bool()
}

/// Starts `executable` when the user signs in, or stops doing so.
pub fn set_open_at_login(executable: &Path, enabled: bool) -> Result<()> {
    if enabled {
        let command = wide(&format!("\"{}\" --minimized", executable.display()));
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN,
                RUN_NAME,
                REG_SZ.0,
                Some(command.as_ptr().cast()),
                (command.len() * 2) as u32,
            )
        }
        .ok()
        .context("Windows did not save the start-up entry")
    } else {
        let result = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, RUN_NAME) };
        if result == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        result.ok().context("Windows did not remove the start-up entry")
    }
}

pub fn opens_at_login() -> bool {
    let mut size = 0u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, RUN_NAME, RRF_RT_REG_SZ, None, None, Some(&mut size)) }.is_ok()
}

/// Hides or brings back a top-level window, for keeping Hyve in the tray.
#[cfg(windows)]
pub fn set_window_visible(window: isize, visible: bool) {
    use windows::Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{IsIconic, SW_HIDE, SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindow},
    };
    let window = HWND(window as *mut _);
    unsafe {
        let show = match (visible, IsIconic(window).as_bool()) {
            (false, _) => SW_HIDE,
            (true, true) => SW_RESTORE,
            (true, false) => SW_SHOW,
        };
        let _ = ShowWindow(window, show);
        if visible {
            let _ = SetForegroundWindow(window);
        }
    }
}
