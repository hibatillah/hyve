//! Embeds the icon (resource 1, used by the window and the tray) and version info into `hyve.exe`.

use std::{env, fs, path::PathBuf};

fn main() {
    let manifest_directory = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("set by Cargo"));
    let icon = manifest_directory.join("../../assets/brand/hyve.ico");
    println!("cargo:rerun-if-changed={}", icon.display());
    println!("cargo:rerun-if-changed=build.rs");

    let version = env::var("CARGO_PKG_VERSION").expect("set by Cargo");
    let mut parts = version.split('.').map(|part| part.parse::<u16>().unwrap_or(0));
    let [major, minor, patch, build] = [(); 4].map(|()| parts.next().unwrap_or(0));
    let icon = icon.display().to_string().replace('\\', "/");
    let resource = format!(
        r#"1 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {major},{minor},{patch},{build}
PRODUCTVERSION {major},{minor},{patch},{build}
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "ProductName", "Hyve"
      VALUE "FileDescription", "Hyve"
      VALUE "OriginalFilename", "hyve.exe"
      VALUE "InternalName", "hyve"
      VALUE "ProductVersion", "{version}"
      VALUE "FileVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0409, 0x04B0
  END
END
"#
    );
    let resource_path = PathBuf::from(env::var("OUT_DIR").expect("set by Cargo")).join("hyve.rc");
    fs::write(&resource_path, resource).expect("write the resource script");
    // The application manifest comes from GPUI.
    embed_resource::compile(&resource_path, embed_resource::NONE).manifest_required().expect("compile resources");
}
