use std::path::Path;

use anyhow::{Result, bail};
use windows::{
    Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    core::{PCWSTR, w},
};

use crate::wide;

/// Opens a file in the program Windows uses for it.
pub fn open_file(path: &Path) -> Result<()> {
    open(&path.to_string_lossy())
}

/// Opens a web address in the default browser. Anything that is not http or https is refused.
/// Opens File Explorer with the file selected.
pub fn show_in_explorer(path: &Path) -> Result<()> {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", path.display())).spawn()?;
    Ok(())
}

pub fn open_link(link: &str) -> Result<()> {
    let lower = link.trim().to_ascii_lowercase();
    if !lower.starts_with("https://") && !lower.starts_with("http://") {
        bail!("only web links can be opened");
    }
    open(link.trim())
}

fn open(target: &str) -> Result<()> {
    let target = wide(target);
    let result = unsafe { ShellExecuteW(None, w!("open"), PCWSTR(target.as_ptr()), None, None, SW_SHOWNORMAL) };
    // ShellExecute reports success with any value above 32.
    if result.0 as usize <= 32 {
        bail!("Windows could not open it");
    }
    Ok(())
}
