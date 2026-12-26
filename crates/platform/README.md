# hyve-platform

The Windows specifics, so other crates stay free of them.

| Module | Does |
| --- | --- |
| `paths` | Data folder: `%LOCALAPPDATA%\Hyve`, or `HYVE_DATA_DIR` |
| `credentials` | Windows Credential Manager |
| `clipboard`, `shell` | Copy files, open files and links |
| `control` | One instance per data folder, and the tray icon |
| `system` | Open at login, transparency and animation settings, window visibility |
| `log` | Log file |

Test: `bash scripts/cargo.sh test -p hyve-platform`.

Not here: any Hyve rule.
