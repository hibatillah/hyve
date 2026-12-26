# Release

## Build the installer

Needs the build tools in [README](../README.md#run), plus WiX 6:

```
dotnet tool install --global wix --version 6.0.2
wix extension add --global WixToolset.Util.wixext/6.0.2
bash scripts/package-msi.sh
bash scripts/test-msi.sh
```

`package-msi.sh` builds without the test driver and writes `dist/hyve-windows-x64.msi`. `test-msi.sh` installs and uninstalls it, and checks that user data is kept. It refuses to run when Hyve is already installed.

## What the MSI does

Installs `hyve.exe` for the current user, adds a Start menu shortcut, and keeps the library and database when uninstalled.

It is not signed, so Windows may warn on first install.

## Publish

Push a tag `v<version>` that matches the version in `Cargo.toml`, on a commit that is on `main`. `.github/workflows/release.yml` tests, builds, and creates the release.

Before the first release:

- Choose a license.
- Add the notices of the bundled libraries and icons.

The workflow has not run yet.

## Icon

`uv run --with pillow scripts/build-brand-assets.py` draws `assets/brand/hyve.ico`.
