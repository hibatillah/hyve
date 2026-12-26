//! A Hyve window over a throwaway library, without a real screen.
#![allow(dead_code)]

use std::{
    path::PathBuf,
    sync::atomic::{AtomicU32, Ordering},
    time::Duration,
};

use gpui_kit::{
    AnyWindowHandle, AppContext, Context, Entity, TestAppContext, Window,
    base::Root,
    px, size,
    test::{TestAppContextExt, TestWindowExt},
};
use hyve_app::App;
use hyve_desktop::Hyve;
use hyve_platform::Paths;

/// A folder removed when the test ends.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("hyve-ui-test-{}-{number}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("test folder");
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub struct Screen {
    pub window: AnyWindowHandle,
    pub hyve: Entity<Hyve>,
    pub folder: Folder,
}

impl Screen {
    /// A window with `samples` generated pictures.
    pub fn new(cx: &mut TestAppContext, samples: usize) -> Self {
        Self::with_library(cx, samples, |_| {})
    }

    /// Same, after `prepare` changes the library.
    pub fn with_library(cx: &mut TestAppContext, samples: usize, prepare: impl FnOnce(&mut App)) -> Self {
        let folder = Folder::new();
        let mut app = App::open(Paths::new(folder.0.join("data"))).expect("library");
        if samples > 0 {
            hyve_app::sample::populate(&mut app, samples, 64).expect("samples");
        }
        prepare(&mut app);
        cx.update(gpui_kit::init);
        let mut hyve = None;
        let window = cx.open_window(size(px(1400.0), px(900.0)), |window, cx| {
            let view = cx.new(|cx| Hyve::new(app, window, cx));
            hyve = Some(view.clone());
            Root::new(view, window, cx)
        });
        let screen = Self { window: window.into(), hyve: hyve.expect("view"), folder };
        screen.settle(cx);
        screen
    }

    /// Runs background work and draws a frame.
    pub fn settle(&self, cx: &mut TestAppContext) {
        cx.run_until_parked();
        cx.update_window(self.window, |_, window, cx| window.render_frame(cx)).expect("window");
    }

    pub fn update<R>(
        &self,
        cx: &mut TestAppContext,
        update: impl FnOnce(&mut Hyve, &mut Window, &mut Context<Hyve>) -> R,
    ) -> R {
        let hyve = self.hyve.clone();
        let result = cx
            .update_window(self.window, |_, window, cx| hyve.update(cx, |hyve, cx| update(hyve, window, cx)))
            .expect("window");
        self.settle(cx);
        result
    }

    pub fn read<R>(&self, cx: &mut TestAppContext, read: impl FnOnce(&Hyve) -> R) -> R {
        self.hyve.read_with(cx, |hyve, _| read(hyve))
    }

    /// Simulated user input on the window.
    pub fn act<R>(&self, cx: &mut TestAppContext, act: impl FnOnce(&mut Window, &mut gpui_kit::App) -> R) -> R {
        let result = cx.update_window(self.window, |_, window, cx| act(window, cx)).expect("window");
        self.settle(cx);
        result
    }

    pub fn press(&self, cx: &mut TestAppContext, keys: &str) {
        for key in keys.split_whitespace() {
            self.act(cx, |window, cx| window.press(key, cx));
        }
    }

    pub async fn wait(&self, cx: &mut TestAppContext, mut done: impl FnMut(&Hyve) -> bool) {
        let hyve = self.hyve.clone();
        cx.wait_for(self.window, Duration::from_secs(20), move |_, cx| done(hyve.read(cx))).await;
    }
}
