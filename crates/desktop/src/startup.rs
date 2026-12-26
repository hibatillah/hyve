//! From command line to window: one instance, logging, the library, then GPUI.

use std::{path::PathBuf, sync::mpsc::Receiver, time::Duration};

use anyhow::{Context as _, Result};
use gpui_kit::{
    App as Gpui, AppContext, Bounds, TitlebarOptions, WindowBackgroundAppearance, WindowBounds, WindowOptions, px, size,
};
use hyve_app::App;
use hyve_platform::{Paths, control, control::Signal};

use crate::Hyve;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// Start in the tray, used when opening with Windows.
    pub minimized: bool,
    /// Fill an empty library with this many generated pictures.
    pub sample: Option<usize>,
    /// Read R2 keys from an env file into Windows Credential Manager, then exit.
    pub import_r2_env: Option<PathBuf>,
    /// Measure frame times, write them to this file, then quit.
    pub benchmark: Option<PathBuf>,
}

impl Options {
    pub fn parse(arguments: impl IntoIterator<Item = String>) -> Result<Self> {
        let mut options = Self::default();
        let mut arguments = arguments.into_iter();
        while let Some(argument) = arguments.next() {
            match argument.as_str() {
                "--minimized" => options.minimized = true,
                "--sample" => {
                    let count = arguments.next().context("--sample needs a number")?;
                    options.sample = Some(count.parse().context("--sample needs a number")?);
                }
                "--import-r2-env" => {
                    options.import_r2_env = Some(arguments.next().context("--import-r2-env needs a file")?.into());
                }
                "--benchmark" => {
                    options.benchmark = Some(arguments.next().context("--benchmark needs a file")?.into());
                }
                other => anyhow::bail!("unknown option {other}"),
            }
        }
        Ok(options)
    }
}

/// Stores the keys from an env file. Nothing about their values is printed or logged.
fn import_r2(paths: Paths, file: &std::path::Path) -> Result<()> {
    let config = hyve_app::read_r2_env_file(file)?;
    hyve_app::check_r2(&config)?;
    let mut app = App::open(paths)?;
    app.connect_r2(&config)?;
    Ok(())
}

/// A short name for the data folder, so test and real instances do not wake each other.
fn instance_name(paths: &Paths) -> String {
    if !Paths::is_overridden() {
        return "main".into();
    }
    let mut hash = 0xcbf29ce484222325u64;
    for byte in paths.root.to_string_lossy().to_lowercase().bytes() {
        hash = (hash ^ byte as u64).wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

pub fn run(options: Options) -> Result<()> {
    let paths = Paths::from_environment()?;
    paths.create_all()?;
    hyve_platform::log::start(&paths.logs())?;
    if let Some(file) = &options.import_r2_env {
        return import_r2(paths, file).inspect_err(|error| log::error!(target: "hyve", "R2 import: {error:#}"));
    }
    let Some(control) = control::claim(&instance_name(&paths))? else { return Ok(()) };
    let mut app = App::open(paths)?;
    if let Some(count) = options.sample {
        hyve_app::sample::populate(&mut app, count, 640)?;
    }
    gpui_kit::application().with_assets(hyve_ui::Assets).run(move |cx: &mut Gpui| {
        gpui_kit::init(cx);
        hyve_ui::assets::load_fonts(cx);
        open(app, options, control.signals, cx);
    });
    Ok(())
}

fn open(app: App, options: Options, signals: Receiver<Signal>, cx: &mut Gpui) {
    let window_options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1440.0), px(900.0)), cx))),
        window_min_size: Some(size(px(720.0), px(480.0))),
        titlebar: Some(TitlebarOptions { title: Some("Hyve".into()), appears_transparent: true, ..Default::default() }),
        window_background: WindowBackgroundAppearance::Opaque,
        app_id: Some("com.hibatillah.hyve".into()),
        ..Default::default()
    };
    let opened = gpui_kit::open_window(window_options, cx, move |window, cx| cx.new(|cx| Hyve::new(app, window, cx)));
    cx.spawn(async move |cx| {
        let (window, hyve) = match opened.await {
            Ok(opened) => opened,
            Err(error) => {
                log::error!(target: "hyve", "the window did not open: {error:#}");
                cx.update(|cx| cx.quit());
                return;
            }
        };
        let mut jobs = None;
        let _ = window.update(cx, |_, window, cx| {
            hyve.update(cx, |hyve, _| hyve.allow_glass());
            let weak = hyve.downgrade();
            window.on_window_should_close(cx, move |window, cx| {
                weak.update(cx, |hyve, cx| hyve.should_close(window, cx)).unwrap_or(true)
            });
            jobs = hyve.update(cx, |hyve, cx| hyve.start_api(hyve_api::PORT, cx));
            if let Some(output) = options.benchmark {
                hyve.update(cx, |hyve, cx| hyve.start_benchmark(output, cx));
            }
            if options.minimized {
                hyve.update(cx, |hyve, _| hyve.start_hidden(window));
            }
        });
        // Closing the window ends Hyve.
        loop {
            cx.background_executor().timer(Duration::from_millis(150)).await;
            let signal = signals.try_recv().ok();
            while let Some(job) = jobs.as_ref().and_then(|jobs| jobs.try_recv().ok()) {
                hyve.update(cx, |hyve, cx| hyve.handle_job(job, cx));
            }
            let alive = window.update(cx, |_, window, cx| match signal {
                Some(Signal::Show) => hyve.update(cx, |hyve, cx| hyve.bring_back(window, cx)),
                Some(Signal::Quit) => {
                    hyve.update(cx, |hyve, cx| hyve.commit_fields(cx));
                    control::set_tray(false);
                    cx.quit();
                }
                None => {}
            });
            if alive.is_err() {
                cx.update(|cx| cx.quit());
                return;
            }
        }
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_are_read_from_the_command_line() {
        let parse = |line: &str| Options::parse(line.split_whitespace().map(String::from));
        assert!(parse("--minimized").unwrap().minimized);
        assert_eq!(parse("--sample 20").unwrap().sample, Some(20));
        assert!(parse("--sample many").is_err());
        assert!(parse("--what").is_err());
    }
}
