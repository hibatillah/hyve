//! Full flows on the running `hyve.exe`, driven through `gpui_kit::driver`.
//!
//! Run with `cargo test -p hyve-desktop --features driver --test running`. It opens real windows without
//! moving the system pointer. Screenshots and recordings (needs `ffmpeg`) go to `target/driver`, or `HYVE_SHOTS`.

mod common;
mod window_probe;

use std::{
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        Mutex, MutexGuard, PoisonError,
        mpsc::{Receiver, channel},
    },
    thread,
    time::{Duration, Instant},
};

use common::Folder;
use hyve_platform::credentials;
use serde_json::Value;

const PATIENCE: Duration = Duration::from_secs(30);

/// One app at a time, so recordings are not slowed by another window.
fn one_at_a_time() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    TURN.lock().unwrap_or_else(PoisonError::into_inner)
}

fn shots() -> PathBuf {
    let folder = std::env::var_os("HYVE_SHOTS")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/driver"));
    std::fs::create_dir_all(&folder).expect("screenshot folder");
    folder.canonicalize().expect("screenshot folder")
}

/// A path the driver and ffmpeg both accept: no `\\?\` prefix, quoted, forward slashes.
fn quoted(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    format!("\"{}\"", text.trim_start_matches("//?/"))
}

/// The data folder of a test library; its pairing token is removed with it.
struct Library {
    folder: Folder,
}

impl Library {
    fn new() -> Self {
        Self { folder: Folder::new() }
    }

    fn data(&self) -> PathBuf {
        self.folder.0.join("data")
    }
}

impl Drop for Library {
    fn drop(&mut self) {
        let _ = credentials::delete(&credentials::target(credentials::PAIRING_TOKEN, &self.data()));
    }
}

struct Running {
    child: Child,
    input: ChildStdin,
    replies: Receiver<String>,
}

impl Running {
    fn start(library: &Library, samples: Option<usize>) -> Self {
        Self::start_with(library, samples, false)
    }

    /// `glass` draws menus and popovers in their own blurred windows, which `find` cannot look into.
    fn start_with(library: &Library, samples: Option<usize>, glass: bool) -> Self {
        let mut command = Command::new(env!("CARGO_BIN_EXE_hyve"));
        if let Some(count) = samples {
            command.args(["--sample", &count.to_string()]);
        }
        if glass {
            command.env("HYVE_GLASS", "1");
        }
        let mut child = command
            .env("HYVE_DATA_DIR", library.data())
            .env("GPUI_KIT_DRIVER", "stdin")
            .env("GPUI_KIT_DRIVER_SIZE", "1440x900")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("hyve.exe starts");
        let input = child.stdin.take().expect("stdin");
        let output = BufReader::new(child.stdout.take().expect("stdout"));
        let (send, replies) = channel();
        thread::spawn(move || {
            for line in output.lines().map_while(Result::ok) {
                if send.send(line).is_err() {
                    break;
                }
            }
        });
        let mut running = Self { child, input, replies };
        running.appears("id:nav-all");
        running
    }

    fn reply(&mut self, command: &str) -> Value {
        writeln!(self.input, "{command}").expect("command sent");
        let line = self.replies.recv_timeout(PATIENCE).unwrap_or_else(|_| panic!("no reply to {command}"));
        serde_json::from_str(&line).expect("reply is JSON")
    }

    fn run(&mut self, command: &str) -> Value {
        let reply = self.reply(command);
        assert_eq!(reply["ok"], true, "{command}: {reply}");
        reply
    }

    fn count(&mut self, selector: &str) -> u64 {
        self.run(&format!("find {selector}"))["count"].as_u64().expect("count")
    }

    fn wait_for_count(&mut self, selector: &str, wanted: bool) {
        let deadline = Instant::now() + PATIENCE;
        while (self.count(selector) > 0) != wanted {
            assert!(Instant::now() < deadline, "{selector} should be {}", if wanted { "shown" } else { "gone" });
            self.run("wait 100");
        }
    }

    fn appears(&mut self, selector: &str) {
        self.wait_for_count(selector, true);
    }

    fn goes(&mut self, selector: &str) {
        self.wait_for_count(selector, false);
    }

    fn click(&mut self, selector: &str) {
        self.appears(selector);
        self.run(&format!("click {selector}"));
        self.settle();
    }

    fn key(&mut self, keys: &str) {
        self.run(&format!("key {keys}"));
        self.settle();
    }

    /// Long enough for a spring or a fade to finish.
    fn settle(&mut self) {
        self.run("wait 450");
    }

    fn shot(&mut self, name: &str) {
        self.settle();
        let path = shots().join(format!("{name}.png"));
        self.run(&format!("screenshot {}", quoted(&path)));
        assert!(path.metadata().is_ok_and(|file| file.len() > 10_000), "{name} is not a picture");
    }

    /// Records what `steps` does. Without `ffmpeg` the steps still run.
    fn record(&mut self, name: &str, steps: impl FnOnce(&mut Self)) {
        let path = shots().join(format!("{name}.mp4"));
        let started = self.reply(&format!("record start {} fps=60", quoted(&path)));
        let recording = started["ok"] == true;
        if !recording {
            eprintln!("not recording {name}: {}", started["error"]);
        }
        steps(self);
        if recording {
            self.run("record stop");
        }
    }

    /// What Windows is told is under the middle of an element: minimize button, caption, and so on.
    fn hit_code(&mut self, selector: &str) -> isize {
        self.appears(selector);
        let bounds = self.run(&format!("find {selector}"))["elements"][0]["bounds"].clone();
        let middle = |start: &str, length: &str| {
            (bounds[start].as_f64().expect("bounds") + bounds[length].as_f64().expect("bounds") / 2.0) as f32
        };
        window_probe::hit_code(self.child.id(), middle("x", "width"), middle("y", "height"))
    }

    /// An element's x, y, width, and height.
    fn bounds(&mut self, selector: &str) -> (f64, f64, f64, f64) {
        self.appears(selector);
        let bounds = self.run(&format!("find {selector}"))["elements"][0]["bounds"].clone();
        let value = |name: &str| bounds[name].as_f64().expect("bounds");
        (value("x"), value("y"), value("width"), value("height"))
    }

    fn quit(mut self) {
        let _ = writeln!(self.input, "quit");
        let deadline = Instant::now() + PATIENCE;
        while self.child.try_wait().expect("process").is_none() {
            assert!(Instant::now() < deadline, "hyve.exe did not quit");
            thread::sleep(Duration::from_millis(50));
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn layout_changes_keep_the_library_on_screen() {
    let _turn = one_at_a_time();
    let library = Library::new();
    let mut hyve = Running::start(&library, Some(40));
    hyve.appears("label:\"Sample 40\"");

    hyve.record("sidebars", |hyve| {
        hyve.key("ctrl-b");
        hyve.goes("id:sidebar");
        hyve.key("ctrl-b");
        hyve.appears("id:sidebar");
        hyve.key("ctrl-alt-b");
        hyve.goes("id:inspector");
        hyve.key("ctrl-alt-b");
        hyve.appears("id:inspector");
    });
    hyve.record("views-and-sizes", |hyve| {
        for keys in ["alt-1", "alt-3", "alt-2", "ctrl-=", "ctrl-=", "ctrl--", "ctrl-0"] {
            hyve.key(keys);
            hyve.appears("label:\"Sample 40\"");
        }
    });
    hyve.record("scroll", |hyve| {
        hyve.run("scroll id:gallery 0 -900");
        hyve.settle();
        hyve.goes("label:\"Sample 40\"");
        hyve.run("scroll id:gallery 0 900");
        hyve.settle();
        hyve.appears("label:\"Sample 40\"");
    });

    hyve.click("id:nav-trash");
    hyve.goes("label:\"Sample 40\"");
    hyve.click("id:nav-all");
    hyve.appears("label:\"Sample 40\"");
    hyve.quit();
}

#[test]
fn organizing_an_item_is_kept_after_a_restart() {
    let _turn = one_at_a_time();
    let library = Library::new();
    let mut hyve = Running::start(&library, Some(8));

    hyve.click("label:\"Sample 8\"");
    hyve.appears("id:inspector-preview");
    hyve.key("f2");
    hyve.key("ctrl-a");
    hyve.run("type Harbor poster");
    hyve.key("enter");
    hyve.appears("label:\"Harbor poster\"");

    hyve.key("delete");
    hyve.goes("label:\"Harbor poster\"");
    hyve.click("id:nav-trash");
    hyve.click("label:\"Harbor poster\"");
    hyve.key("ctrl-backspace");
    hyve.goes("label:\"Harbor poster\"");
    hyve.click("id:nav-all");
    hyve.appears("label:\"Harbor poster\"");
    hyve.key("ctrl-z");
    hyve.goes("label:\"Harbor poster\"");
    hyve.key("ctrl-shift-z");
    hyve.appears("label:\"Harbor poster\"");

    hyve.key("ctrl-shift-n");
    hyve.run("type Driver folder");
    hyve.key("enter");
    hyve.click("id:nav-all");
    hyve.appears("label:\"Driver folder\"");
    hyve.record("drag-to-folder", |hyve| {
        hyve.run("drag label:\"Harbor poster\" to label:\"Driver folder\" within=sidebar-list duration=900");
        hyve.settle();
    });
    hyve.click("label:\"Driver folder\" within=sidebar-list");
    hyve.appears("label:\"Harbor poster\"");
    hyve.goes("label:\"Sample 7\"");

    hyve.click("id:nav-all");
    hyve.key("ctrl-f");
    hyve.run("type Harbor");
    hyve.settle();
    hyve.appears("label:\"Harbor poster\"");
    hyve.goes("label:\"Sample 7\"");
    hyve.quit();

    let mut hyve = Running::start(&library, None);
    hyve.appears("label:\"Harbor poster\"");
    hyve.click("label:\"Driver folder\" within=sidebar-list");
    hyve.appears("label:\"Harbor poster\"");
    hyve.quit();
}

#[test]
fn both_themes_show_every_surface() {
    let _turn = one_at_a_time();
    let library = Library::new();
    let mut hyve = Running::start(&library, Some(16));

    for (theme, choice) in [("light", "id:theme-0"), ("dark", "id:theme-1")] {
        hyve.key("ctrl-,");
        hyve.click("id:settings-page-1");
        hyve.click(choice);
        hyve.shot(&format!("{theme}-settings"));
        hyve.key("escape");
        hyve.goes("id:settings-panel");

        hyve.click("id:nav-all");
        hyve.shot(&format!("{theme}-masonry"));
        hyve.key("alt-1");
        hyve.shot(&format!("{theme}-grid"));
        hyve.key("alt-3");
        hyve.shot(&format!("{theme}-list"));
        hyve.key("alt-2");

        hyve.click("label:\"Sample 16\"");
        hyve.shot(&format!("{theme}-selected"));
        hyve.run("click label:\"Sample 16\" right");
        hyve.appears("id:menu");
        hyve.shot(&format!("{theme}-context-menu"));
        hyve.key("escape");
        hyve.goes("id:menu");

        hyve.record(&format!("{theme}-preview"), |hyve| {
            hyve.key("space");
            hyve.appears("id:preview");
            hyve.settle();
            hyve.shot(&format!("{theme}-preview"));
            hyve.key("escape");
            hyve.goes("id:preview");
        });

        hyve.key("ctrl-shift-f");
        hyve.appears("id:filter-0");
        hyve.shot(&format!("{theme}-filters"));
        hyve.key("ctrl-shift-f");
        hyve.goes("id:filter-0");
    }
    hyve.quit();
}

#[test]
fn windows_sees_each_window_button() {
    let _turn = one_at_a_time();
    let library = Library::new();
    let mut hyve = Running::start(&library, Some(4));
    assert_eq!(hyve.hit_code("id:minimize"), window_probe::MINIMIZE);
    assert_eq!(hyve.hit_code("id:maximize"), window_probe::MAXIMIZE);
    assert_eq!(hyve.hit_code("id:close"), window_probe::CLOSE);
    hyve.quit();
}

#[test]
fn a_context_menu_is_its_own_blurred_window() {
    let _turn = one_at_a_time();
    let library = Library::new();
    let mut hyve = Running::start_with(&library, Some(12), true);
    hyve.appears("id:tile-12");
    assert_eq!(window_probe::popups(hyve.child.id()).len(), 0);
    hyve.run("click id:tile-12 right");
    hyve.settle();
    let popups = window_probe::popups(hyve.child.id());
    assert_eq!(popups.len(), 1);
    assert!(!popups[0].takes_focus && !popups[0].always_on_top);
    hyve.key("escape");
    assert_eq!(window_probe::popups(hyve.child.id()).len(), 0);

    // A row clicked in the popup window acts on the main window.
    hyve.run("click id:tile-12 right");
    hyve.settle();
    window_probe::popups(hyve.child.id())[0].click(60.0, 20.0);
    hyve.appears("id:preview");
    hyve.settle();
    assert_eq!(window_probe::popups(hyve.child.id()).len(), 0);
    hyve.key("escape");
    hyve.goes("id:preview");

    hyve.click("id:view-button");
    assert_eq!(window_probe::popups(hyve.child.id()).len(), 1);
    hyve.run("click id:tile-12");
    hyve.settle();
    assert_eq!(window_probe::popups(hyve.child.id()).len(), 0);
    hyve.quit();
}

#[test]
fn window_buttons_join_the_toolbar_when_the_right_sidebar_is_closed() {
    let _turn = one_at_a_time();
    let library = Library::new();
    let mut hyve = Running::start(&library, Some(4));
    hyve.key("ctrl-alt-b");
    hyve.goes("id:inspector");
    let bar = hyve.bounds("id:toolbar-actions");
    let close = hyve.bounds("id:close");
    let toggle = hyve.bounds("id:toggle-right");
    assert!(toggle.0 >= bar.0 && toggle.1 >= bar.1 && close.0 < bar.0 + bar.2, "bar {bar:?}, close {close:?}");
    assert!(bar.0 + bar.2 >= toggle.0 + toggle.2 * 3.0, "bar {bar:?} stops before the window buttons, {toggle:?}");
    assert_eq!(hyve.hit_code("id:close"), window_probe::CLOSE);
    hyve.shot("toolbar-window-buttons");
    hyve.quit();
}
