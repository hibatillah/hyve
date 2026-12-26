//! Windows Credential Manager. Secrets are stored there and nowhere else.

use std::path::Path;

use anyhow::{Context, Result};
use windows::{
    Win32::{
        Foundation::ERROR_NOT_FOUND,
        Security::Credentials::{
            CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW, CredWriteW,
        },
    },
    core::{HRESULT, PCWSTR, PWSTR},
};

use crate::wide;

/// Name of the stored R2 connection.
pub const R2: &str = "Hyve/R2";
/// Name of the token the browser extension is paired with.
pub const PAIRING_TOKEN: &str = "Hyve/extension";

/// The name used for `kind`; a library outside the real data folder never touches the real entries.
pub fn target(kind: &str, data_folder: &Path) -> String {
    let folder = data_folder.to_string_lossy().to_lowercase();
    let real =
        std::env::var_os("LOCALAPPDATA").map(|local| Path::new(&local).join("Hyve").to_string_lossy().to_lowercase());
    if real.as_deref() == Some(folder.trim_end_matches(['\\', '/'])) {
        return kind.to_string();
    }
    let mark =
        folder.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| (hash ^ byte as u64).wrapping_mul(0x100_0000_01b3));
    format!("{kind}/test-{mark:016x}")
}

pub fn write(target: &str, secret: &str) -> Result<()> {
    let mut name = wide(target);
    let mut user = wide("Hyve");
    let mut blob = secret.as_bytes().to_vec();
    let credential = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(name.as_mut_ptr()),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        UserName: PWSTR(user.as_mut_ptr()),
        ..Default::default()
    };
    unsafe { CredWriteW(&credential, 0) }.context("Windows did not store the secret")
}

pub fn read(target: &str) -> Result<Option<String>> {
    let name = wide(target);
    let mut pointer: *mut CREDENTIALW = std::ptr::null_mut();
    if let Err(error) = unsafe { CredReadW(PCWSTR(name.as_ptr()), CRED_TYPE_GENERIC, None, &mut pointer) } {
        return if is_missing(&error) { Ok(None) } else { Err(error).context("Windows did not return the secret") };
    }
    let secret = unsafe {
        let credential = &*pointer;
        let blob = std::slice::from_raw_parts(credential.CredentialBlob, credential.CredentialBlobSize as usize);
        String::from_utf8_lossy(blob).into_owned()
    };
    unsafe { CredFree(pointer.cast()) };
    Ok(Some(secret))
}

pub fn delete(target: &str) -> Result<()> {
    let name = wide(target);
    match unsafe { CredDeleteW(PCWSTR(name.as_ptr()), CRED_TYPE_GENERIC, None) } {
        Err(error) if !is_missing(&error) => Err(error).context("Windows did not remove the secret"),
        _ => Ok(()),
    }
}

fn is_missing(error: &windows::core::Error) -> bool {
    error.code() == HRESULT::from_win32(ERROR_NOT_FOUND.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_real_data_folder_uses_the_real_entry() {
        let real = Path::new(&std::env::var_os("LOCALAPPDATA").unwrap()).join("Hyve");
        assert_eq!(target(R2, &real), R2);
        assert!(target(R2, Path::new("C:/somewhere/else")).starts_with("Hyve/R2/test-"));
    }
}
