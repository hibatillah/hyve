//! A local MP4 through the real window: preview, play, pause, seek, and mute.

mod common;

use std::{
    path::Path,
    time::{Duration, Instant},
};

use common::Screen;
use gpui_kit::{TestAppContext, point, px, test::TestWindowExt};

/// Video runs on the real clock, so wait on it rather than on the test clock.
fn until(screen: &Screen, cx: &mut TestAppContext, what: &str, done: impl Fn((f64, f64, bool)) -> bool) {
    let start = Instant::now();
    loop {
        std::thread::sleep(Duration::from_millis(30));
        screen.settle(cx);
        let time = screen.read(cx, |hyve| hyve.video_time());
        if time.is_some_and(&done) {
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "{what}: {time:?} {:?}",
            screen.read(cx, |h| h.message().map(String::from))
        );
    }
}

#[gpui_kit::test]
fn a_video_plays_pauses_and_seeks(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 0);
    let clip = Path::new(env!("CARGO_MANIFEST_DIR")).join("../media/tests/fixtures/clip.mp4");
    screen.update(cx, |hyve, window, cx| hyve.import_paths(vec![clip], Default::default(), window, cx));
    assert_eq!(screen.read(cx, |hyve| hyve.order().len()), 1);
    screen.press(cx, "home space");
    until(&screen, cx, "no picture or length", |(_, length, picture)| picture && length > 0.5);
    until(&screen, cx, "playback did not advance", |(position, ..)| position > 0.2);

    screen.press(cx, "k");
    std::thread::sleep(Duration::from_millis(200));
    screen.settle(cx);
    let paused = screen.read(cx, |hyve| hyve.video_time()).expect("video").0;
    std::thread::sleep(Duration::from_millis(300));
    screen.settle(cx);
    let later = screen.read(cx, |hyve| hyve.video_time()).expect("video").0;
    assert!((later - paused).abs() < 0.05, "still moving while paused: {paused} then {later}");

    screen.press(cx, "j");
    until(&screen, cx, "seek back did not reach the start", |(position, ..)| position < 0.1);
    let muted = screen.read(cx, |hyve| hyve.app().settings().video_muted);
    screen.press(cx, "m");
    assert_ne!(screen.read(cx, |hyve| hyve.app().settings().video_muted), muted);
    screen.act(cx, |window, _| {
        assert!(window.find("video-controls").visible());
        assert!(window.find("video-track").visible());
    });
    let (start, end) = screen.act(cx, |window, _| {
        let track = window.find("video-track").bounds();
        (
            point(track.left() + px(2.0), track.center().y),
            point(track.right() - track.size.width / 4.0, track.center().y),
        )
    });
    screen.act(cx, |window, cx| window.drag(start, end, cx));
    until(&screen, cx, "dragging the track did not seek", |(position, length, _)| position > length * 0.6);
    screen.press(cx, "escape");
    assert_eq!(screen.read(cx, |hyve| hyve.previewing()), None);
}
