//! meely: a meal-prep planner for one, served as a web app from this
//! machine. `meely serve` starts it; what is saved lives in one SQLite file.

mod catalogue;
mod photos;
mod recipe;
mod serve;
mod store;

use std::path::PathBuf;

use anyhow::{Context, Result, bail};

const USAGE: &str = "\
usage: meely serve [--port PORT] [--db PATH]

  --port PORT  where to serve the app on 127.0.0.1 (default 7878)
  --db PATH    the database (default $XDG_DATA_HOME/meely/meely.db); its
               photos are kept in a photos folder beside it";

fn main() {
    if let Err(e) = run() {
        eprintln!("meely: {e:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("serve") => {}
        Some("-h" | "--help") => {
            println!("{USAGE}");
            return Ok(());
        }
        _ => bail!("{USAGE}"),
    }
    let mut port: u16 = 7878;
    let mut db: Option<PathBuf> = None;
    while let Some(flag) = args.next() {
        let value = args
            .next()
            .with_context(|| format!("{flag} needs a value\n\n{USAGE}"))?;
        match flag.as_str() {
            "--port" => {
                port = value
                    .parse()
                    .with_context(|| format!("{value} is not a port"))?
            }
            "--db" => db = Some(PathBuf::from(value)),
            _ => bail!("unknown option {flag}\n\n{USAGE}"),
        }
    }
    let db = match db {
        Some(path) => path,
        None => default_db()?,
    };
    // Opening creates and migrates the file before the app is served, so a
    // database meely cannot use stops it here rather than on the first call.
    let app = serve::App {
        db: store::open(&db)?,
        // Beside the database, so a database given with --db keeps its
        // photos to itself.
        photos: db.with_file_name("photos"),
    };
    println!("data in {}", db.display());
    serve::run(&app, &format!("127.0.0.1:{port}"))
}

fn default_db() -> Result<PathBuf> {
    let data = match std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        Some(dir) => PathBuf::from(dir),
        None => {
            let home = std::env::var_os("HOME").context("HOME is not set; pass --db")?;
            PathBuf::from(home).join(".local").join("share")
        }
    };
    Ok(data.join("meely").join("meely.db"))
}
