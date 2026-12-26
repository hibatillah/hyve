//! Real playback of the two-second test clip, from disk and over HTTP with range requests.

#![cfg(windows)]

use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use hyve_player::{Frame, Player};

fn clip() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../media/tests/fixtures/clip.mp4")
}

fn wait_for_frame(player: &mut Player) -> Frame {
    let started = Instant::now();
    loop {
        if let Some(frame) = player.frame((160, 160)).unwrap() {
            return frame;
        }
        assert_eq!(player.error(), None);
        assert!(started.elapsed() < Duration::from_secs(20), "no frame arrived");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn wait_until(what: &str, condition: impl Fn() -> bool) {
    let started = Instant::now();
    while !condition() {
        assert!(started.elapsed() < Duration::from_secs(20), "timed out: {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn exercise(source: &str) {
    let mut player = Player::open(source).unwrap();
    player.set_muted(true);
    wait_until("duration", || player.duration() > 0.0);
    assert!((1.9..2.1).contains(&player.duration()), "{}", player.duration());
    assert_eq!(player.video_size(), Some((320, 180)));
    player.play();
    let frame = wait_for_frame(&mut player);
    assert_eq!((frame.width, frame.height), (160, 90));
    assert_eq!(frame.bgra.len(), 160 * 90 * 4);
    assert!(frame.bgra.as_chunks::<4>().0.iter().any(|pixel| pixel[..3] != [0, 0, 0]), "the frame is not black");
    wait_until("time moves", || player.position() > 0.2);
    player.pause();
    assert!(player.is_paused());
    player.seek(1.5);
    let started = Instant::now();
    while player.is_seeking() || (player.position() - 1.5).abs() >= 0.2 {
        let _ = player.frame((160, 160)).unwrap();
        if started.elapsed() > Duration::from_secs(5) {
            panic!(
                "seek: seeking {} position {} paused {} error {:?} buffered {:?}",
                player.is_seeking(),
                player.position(),
                player.is_paused(),
                player.error(),
                player.buffered()
            );
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    wait_until("buffered", || player.buffered().iter().any(|(start, end)| end > start));
}

#[test]
fn plays_seeks_and_reports_buffering_from_a_local_file() {
    exercise(clip().to_str().unwrap());
}

#[test]
fn streams_from_a_url_and_seeks_with_range_requests() {
    let bytes = std::fs::read(clip()).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/clip.mp4?signature=x", listener.local_addr().unwrap());
    let ranges = Arc::new(Mutex::new(0));
    let counted = ranges.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (bytes, counted) = (bytes.clone(), counted.clone());
            std::thread::spawn(move || {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut writer = stream;
                loop {
                    let (mut request, mut range) = (String::new(), None);
                    if reader.read_line(&mut request).unwrap_or(0) == 0 {
                        return;
                    }
                    loop {
                        let mut line = String::new();
                        if reader.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
                            break;
                        }
                        if let Some(value) = line.to_ascii_lowercase().strip_prefix("range: bytes=") {
                            range = value
                                .trim()
                                .split_once('-')
                                .map(|(a, b)| (a.parse().unwrap_or(0usize), b.parse().unwrap_or(bytes.len() - 1)));
                        }
                    }
                    let (start, end) = range.unwrap_or((0, bytes.len() - 1));
                    let end = end.min(bytes.len() - 1);
                    let mut head = format!(
                        "HTTP/1.1 {}\r\nContent-Type: video/mp4\r\nAccept-Ranges: bytes\r\nContent-Length: {}\r\n",
                        if range.is_some() { "206 Partial Content" } else { "200 OK" },
                        end + 1 - start
                    );
                    if range.is_some() {
                        head += &format!("Content-Range: bytes {start}-{end}/{}\r\n", bytes.len());
                        *counted.lock().unwrap() += 1;
                    }
                    head += "\r\n";
                    let body = if request.starts_with("HEAD") { &[][..] } else { &bytes[start..=end] };
                    if writer.write_all(head.as_bytes()).and_then(|()| writer.write_all(body)).is_err() {
                        return;
                    }
                }
            });
        }
    });
    exercise(&url);
    println!("range requests: {}", ranges.lock().unwrap());
}

#[test]
fn a_broken_file_reports_an_error_instead_of_hanging() {
    let path = std::env::temp_dir().join(format!("hyve-player-broken-{}.mp4", std::process::id()));
    std::fs::write(&path, b"not a video at all").unwrap();
    let player = Player::open(path.to_str().unwrap()).unwrap();
    wait_until("error", || player.error().is_some());
    let _ = std::fs::remove_file(path);
}
