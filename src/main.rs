//! meely: a meal-prep planner for one, served as a web app from this
//! machine. `meely serve` starts it and `meely import` reads a cookbook into
//! it; what is saved lives in one SQLite file.

mod catalogue;
mod goals;
mod groceries;
mod import;
mod pantry;
mod pdf;
mod photos;
mod plan;
mod queue;
mod recipe;
mod serve;
mod store;
mod suggest;

use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use sha2::{Digest, Sha256};

const USAGE: &str = "\
usage: meely serve [--port PORT] [--db PATH]
       meely import FILE.pdf [--db PATH]

serve runs the app. import reads a cookbook's recipes with Claude, for you to
check in the app; it needs ANTHROPIC_API_KEY, and carries on where it stopped
when it is run again.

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
    let command = args.next().unwrap_or_default();
    let mut port: u16 = 7878;
    let mut db: Option<PathBuf> = None;
    let mut file: Option<PathBuf> = None;
    match command.as_str() {
        "serve" | "import" => {}
        "-h" | "--help" => {
            println!("{USAGE}");
            return Ok(());
        }
        _ => bail!("{USAGE}"),
    }
    let is_import = command == "import";
    while let Some(arg) = args.next() {
        if is_import && file.is_none() && !arg.starts_with('-') {
            file = Some(PathBuf::from(arg));
            continue;
        }
        if !(arg == "--db" || arg == "--port" && !is_import) {
            bail!("unknown option {arg}\n\n{USAGE}");
        }
        let value = args
            .next()
            .with_context(|| format!("{arg} needs a value\n\n{USAGE}"))?;
        if arg == "--db" {
            db = Some(PathBuf::from(value));
        } else {
            port = value
                .parse()
                .with_context(|| format!("{value} is not a port"))?;
        }
    }
    let path = match db {
        Some(path) => path,
        None => default_db()?,
    };
    // Beside the database, so a database given with --db keeps its photos to
    // itself.
    let photos = path.with_file_name("photos");
    // Opening creates and migrates the file first, so a database meely cannot
    // use stops it here rather than on the first call.
    let db = store::open(&path)?;
    println!("data in {}", path.display());
    if is_import {
        let file = file.with_context(|| format!("name a PDF to import\n\n{USAGE}"))?;
        return import::run(&db, &photos, &file);
    }
    serve::run(&serve::App { db, photos }, &format!("127.0.0.1:{port}"))
}

/// The SHA-256 of `bytes` in hex, which names what holds them.
fn hash(bytes: &[u8]) -> String {
    use std::fmt::Write as _;

    let mut hex = String::with_capacity(64);
    for byte in Sha256::digest(bytes) {
        write!(hex, "{byte:02x}").expect("writing to a String");
    }
    hex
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
