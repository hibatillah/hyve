# hyve-player

Video playback on the Media Foundation media engine.

`Player::open` takes a local path or an http(s) URL. It plays sound itself and hands the screen one BGRA frame at a time, sized with `fit`.

Frames arrive only while `frame` is called, which includes finishing a seek. Windows only.

Test: `bash scripts/cargo.sh test -p hyve-player`.

Not here: controls; the preview draws them.
