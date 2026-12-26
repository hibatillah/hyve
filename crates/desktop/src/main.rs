// No console window next to the app.
#![windows_subsystem = "windows"]

use std::process::ExitCode;

use hyve_desktop::startup::{Options, run};

fn main() -> ExitCode {
    match Options::parse(std::env::args().skip(1)).and_then(run) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error:#}");
            log::error!(target: "hyve", "{error:#}");
            ExitCode::FAILURE
        }
    }
}
