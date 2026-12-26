//! The browser extension's side: the local API, what it saves, and its pairing code.

use std::sync::mpsc::Receiver;

use gpui_kit::{ClipboardItem, Context};
use hyve_api::{Job, Server};

use crate::Hyve;

/// Whether the browser extension can reach this window.
#[derive(Default)]
pub(crate) enum Api {
    #[default]
    Off,
    Listening(Server),
    Failed(String),
}

impl Hyve {
    /// Starts listening on `port`. The caller passes each received job to `handle_job`.
    pub fn start_api(&mut self, port: u16, cx: &mut Context<Self>) -> Option<Receiver<Job>> {
        let incoming = self.app.paths().root.join("cache").join("incoming");
        let started = hyve_api::pairing_token(&self.app.paths().root)
            .and_then(|token| Server::start(port, token, self.app.importer(), incoming));
        let (api, jobs) = match started {
            Ok((server, jobs)) => (Api::Listening(server), Some(jobs)),
            Err(error) => {
                log::warn!(target: "hyve", "api: {error:#}");
                (Api::Failed(format!("{error:#}")), None)
            }
        };
        self.api = api;
        cx.notify();
        jobs
    }

    pub fn handle_job(&mut self, job: Job, cx: &mut Context<Self>) {
        let Some(added) = hyve_api::apply(&mut self.app, job) else { return };
        self.changed(cx);
        let message = if added.is_new { "Saved from the browser" } else { "Already in Hyve" };
        self.say(message, added.is_new, cx);
    }

    /// The port the extension reaches, for tests.
    pub fn api_port(&self) -> Option<u16> {
        match &self.api {
            Api::Listening(server) => Some(server.port()),
            _ => None,
        }
    }

    /// What Settings says about the connection.
    pub(crate) fn api_status(&self) -> String {
        match &self.api {
            Api::Off => "Not listening.".into(),
            Api::Listening(server) => format!("Listening on this computer only, port {}.", server.port()),
            Api::Failed(problem) => problem.clone(),
        }
    }

    pub(crate) fn copy_pairing_code(&mut self, renew: bool, cx: &mut Context<Self>) {
        let root = &self.app.paths().root;
        let token = if renew { hyve_api::new_pairing_token(root) } else { hyve_api::pairing_token(root) };
        match token {
            Ok(token) => {
                if let Api::Listening(server) = &self.api {
                    server.set_token(token.clone());
                }
                cx.write_to_clipboard(ClipboardItem::new_string(token));
                let message = if renew { "New pairing code copied" } else { "Pairing code copied" };
                self.say(message, false, cx);
            }
            Err(error) => self.failed(&error, cx),
        }
    }
}
