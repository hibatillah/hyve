//! The API over a throwaway library, for the extension's tests:
//! `serve <data folder> <pairing code>` prints its port, then one line of JSON per saved item.

use std::path::PathBuf;

use anyhow::{Context, Result};
use hyve_api::Server;
use hyve_app::App;
use hyve_platform::Paths;

fn main() -> Result<()> {
    let mut arguments = std::env::args().skip(1);
    let data = PathBuf::from(arguments.next().context("data folder")?);
    let token = arguments.next().context("pairing code")?;
    let mut app = App::open(Paths::new(data.clone()))?;
    let (server, jobs) = Server::start(0, token, app.importer(), data.join("incoming"))?;
    println!("{}", server.port());
    for job in jobs {
        let Some(added) = hyve_api::apply(&mut app, job) else { continue };
        let library = app.library();
        let item = app.item(added.id).context("saved item")?;
        let post = item.source_post.as_ref();
        println!(
            "{}",
            serde_json::json!({
                "new": added.is_new,
                "name": item.name,
                "kind": item.kind.extension(),
                "link": item.link,
                "account": post.map(|post| &post.account),
                "text": post.map(|post| &post.caption),
                "posted_at": post.and_then(|post| post.posted_at),
                "folders": item.folder_ids.iter().map(|id| library.folder_path(*id)).collect::<Vec<_>>(),
                "tags": item.tag_ids.iter().filter_map(|id| library.tag(*id)).map(|tag| &tag.name).collect::<Vec<_>>(),
            })
        );
    }
    Ok(())
}
