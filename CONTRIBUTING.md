# Contributing

## Build and test

```
bash scripts/cargo.sh build -p hyve-desktop
bash scripts/cargo.sh test --workspace
bash scripts/cargo.sh clippy --workspace --all-targets -- -D warnings
bash scripts/cargo.sh fmt --all
```

`scripts/cargo.sh` picks the right toolchain and adds NASM to `PATH`.

The tests use temporary folders and a local stand-in for R2. They never read the real R2 keys.

## Names

- Crates are `hyve-<folder>`; folders are short.
- Identifiers are written out: `track_id`, not `tid`.
- Comments are one line where possible.

## Who may use what

| Crate | May use | GPUI |
| --- | --- | --- |
| `core` | no other Hyve crate | no |
| `db`, `storage`, `media`, `layout`, `player`, `platform` | `core` | no |
| `app` | `core`, `db`, `storage`, `media`, `platform` | no |
| `ui` | `core` | yes |
| `desktop` | all of them | yes |

A part becomes a crate when its dependencies differ or it needs testing on its own. Screen features are folders inside `desktop`.

## GPUI

GPUI Kit is pinned to 1.1.0. Check its documentation before using an API; it changes often.
