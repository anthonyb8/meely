//! The web app, its JSON API and the recipes' photos on one port. Requests
//! are answered one at a time, which is plenty for one person and keeps the
//! database single-threaded.

use std::io::Read;
use std::path::PathBuf;

use rusqlite::Connection;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tiny_http::{Header, Method, Request, Response, Server};

use crate::catalogue;
use crate::goals;
use crate::groceries;
use crate::pantry;
use crate::photos;
use crate::plan;
use crate::queue;
use crate::recipe::{Draft, Refusal};
use crate::store;
use crate::suggest;

mod assets {
    include!(concat!(env!("OUT_DIR"), "/assets.rs"));
}

/// The largest recipe taken; one is a few kilobytes.
const MAX_JSON: u64 = 1 << 20;
/// The largest photo taken. The app shrinks a photo to well under this
/// before sending it.
const MAX_PHOTO: u64 = 8 << 20;

/// Which ingredient another is folded into.
#[derive(Deserialize)]
struct Merge {
    into: i64,
}

/// Everything a week cooks.
#[derive(Deserialize)]
struct Batches {
    batches: Vec<plan::Batch>,
}

/// A line of a shopping list, ticked or not.
#[derive(Deserialize)]
struct Tick {
    key: String,
    ticked: bool,
}

/// The week to copy into another.
#[derive(Deserialize)]
struct Copy {
    from: String,
}

/// What the server answers from: the database, and the folder its photos
/// are kept in.
pub struct App {
    pub db: Connection,
    pub photos: PathBuf,
}

pub fn run(app: &App, address: &str) -> anyhow::Result<()> {
    let server =
        Server::http(address).map_err(|e| anyhow::anyhow!("listening on {address}: {e}"))?;
    println!("meely on http://{address}");
    for request in server.incoming_requests() {
        handle(app, request);
    }
    Ok(())
}

fn handle(app: &App, mut request: Request) {
    let path = request.url().split('?').next().unwrap_or("").to_string();
    let method = request.method().clone();
    let is_photo = path.ends_with("/photos") && path.starts_with("/api/recipes/");
    let most = if is_photo { MAX_PHOTO } else { MAX_JSON };
    let mut body = Vec::new();
    let read = request.as_reader().take(most + 1).read_to_end(&mut body);
    let reply = match read {
        Err(e) => Reply::error(400, &format!("The request could not be read: {e}")),
        Ok(_) if body.len() as u64 > most && is_photo => {
            Reply::error(413, "That photo is too large; send one under 8 MB.")
        }
        Ok(_) if body.len() as u64 > most => Reply::error(413, "That request is too large."),
        Ok(_) => answer(app, &method, &path, &body),
    };
    let mut response = Response::from_data(reply.body).with_status_code(reply.status);
    for (name, value) in reply.headers {
        response.add_header(Header::from_bytes(name, value).unwrap());
    }
    if let Err(e) = request.respond(response) {
        eprintln!("meely: answering a request: {e}");
    }
}

struct Reply {
    status: u16,
    headers: Vec<(&'static str, String)>,
    body: Vec<u8>,
}

impl Reply {
    fn json<T: Serialize>(status: u16, value: &T) -> Self {
        Self {
            status,
            headers: vec![("Content-Type", "application/json".into())],
            body: serde_json::to_vec(value).expect("API values serialize"),
        }
    }

    fn error(status: u16, message: &str) -> Self {
        Self::json(status, &json!({ "error": message }))
    }

    /// A recipe turned down, naming the field the form marks.
    fn refused(why: &Refusal) -> Self {
        Self::json(400, &json!({ "error": why.message, "field": why.field }))
    }

    fn empty() -> Self {
        Self {
            status: 204,
            headers: Vec::new(),
            body: Vec::new(),
        }
    }
}

/// The reply to one request, without the socket.
fn answer(app: &App, method: &Method, path: &str, body: &[u8]) -> Reply {
    let replied = if let Some(rest) = path.strip_prefix("/api/") {
        api(app, method, rest, body)
    } else if let Some(file) = path.strip_prefix("/photos/") {
        photo(app, method, file)
    } else {
        return asset(path);
    };
    replied.unwrap_or_else(|e| {
        eprintln!("meely: {method} {path}: {e:#}");
        Reply::error(500, "Something went wrong saving or reading your data.")
    })
}

fn api(app: &App, method: &Method, rest: &str, body: &[u8]) -> anyhow::Result<Reply> {
    let parts: Vec<&str> = rest.trim_end_matches('/').split('/').collect();
    match parts.as_slice() {
        ["recipes", rest @ ..] => recipes(app, method, rest, body),
        ["ingredients", rest @ ..] => ingredients(app, method, rest, body),
        ["goals"] => goals(app, method, body),
        ["pantry", rest @ ..] => pantry(app, method, rest, body),
        ["plans", week, rest @ ..] => plans(app, method, week, rest, body),
        ["imports", rest @ ..] => imports(app, method, rest, body),
        _ => Ok(no_api()),
    }
}

fn goals(app: &App, method: &Method, body: &[u8]) -> anyhow::Result<Reply> {
    Ok(match method {
        Method::Get => Reply::json(200, &goals::read(&app.db)?),
        Method::Put => match sent(body, "a set of goals") {
            Err(reply) => reply,
            Ok(goals) => match goals::save(&app.db, &goals)? {
                Ok(()) => Reply::json(200, &goals),
                Err(why) => Reply::refused(&why),
            },
        },
        _ => Reply::error(405, "That can't be done to your goals."),
    })
}

fn plans(
    app: &App,
    method: &Method,
    week: &str,
    path: &[&str],
    body: &[u8],
) -> anyhow::Result<Reply> {
    let not_a_week = || Reply::error(400, "A week is named by the date of its Monday.");
    if !plan::is_week(&app.db, week)? {
        return Ok(not_a_week());
    }
    if let ["groceries", rest @ ..] = path {
        return groceries(app, method, week, rest, body);
    }
    let kept = match (method, path) {
        (Method::Get, []) => Ok(()),
        (Method::Post, ["cooked"]) => match plan::cook(&app.db, week)? {
            Ok(cooked) => return Ok(Reply::json(200, &cooked)),
            Err(why) => Err(why),
        },
        (Method::Put, []) => match sent::<Batches>(body, "a plan") {
            Err(reply) => return Ok(reply),
            Ok(sent) => plan::save(&app.db, week, &sent.batches)?,
        },
        (Method::Post, ["suggest"]) => match sent(body, "what to suggest") {
            Err(reply) => return Ok(reply),
            Ok(wish) => match suggest::suggest(&app.db, week, &wish)? {
                Ok(suggestion) => return Ok(Reply::json(200, &suggestion)),
                Err(why) => Err(why),
            },
        },
        (Method::Post, ["copy"]) => match sent::<Copy>(body, "a week to copy") {
            Err(reply) => return Ok(reply),
            Ok(copy) if !plan::is_week(&app.db, &copy.from)? => return Ok(not_a_week()),
            Ok(copy) => plan::copy(&app.db, week, &copy.from)?,
        },
        _ => return Ok(no_api()),
    };
    Ok(match kept {
        Ok(()) => Reply::json(200, &plan::read(&app.db, week)?),
        Err(why) => Reply::error(409, why.message()),
    })
}

fn groceries(
    app: &App,
    method: &Method,
    week: &str,
    path: &[&str],
    body: &[u8],
) -> anyhow::Result<Reply> {
    match (method, path) {
        (Method::Get, []) => {}
        (Method::Put, []) => match sent::<Tick>(body, "a line of the list") {
            Err(reply) => return Ok(reply),
            Ok(line) => groceries::tick(&app.db, week, &line.key, line.ticked)?,
        },
        (Method::Post, ["put-away"]) => groceries::put_away(&app.db, week)?,
        _ => return Ok(no_api()),
    }
    Ok(Reply::json(200, &groceries::list(&app.db, week)?))
}

fn pantry(app: &App, method: &Method, path: &[&str], body: &[u8]) -> anyhow::Result<Reply> {
    if let (Method::Get, []) = (method, path) {
        return Ok(Reply::json(200, &pantry::list(&app.db)?));
    }
    let [id] = path else { return Ok(no_api()) };
    let Ok(id) = id.parse() else {
        return Ok(no_api());
    };
    Ok(match method {
        Method::Put => match sent(body, "an amount") {
            Err(reply) => reply,
            Ok(stock) if pantry::set(&app.db, id, stock)? => {
                Reply::json(200, &pantry::list(&app.db)?)
            }
            Ok(_) => Reply::error(
                400,
                "Say how much there is of an ingredient in the catalogue.",
            ),
        },
        Method::Delete => {
            pantry::remove(&app.db, id)?;
            Reply::json(200, &pantry::list(&app.db)?)
        }
        _ => Reply::error(405, "That can't be done to the pantry."),
    })
}

/// Imports and the recipes that wait to be checked. One is edited and
/// discarded like any recipe, by its id.
fn imports(app: &App, method: &Method, path: &[&str], body: &[u8]) -> anyhow::Result<Reply> {
    let missing = || Reply::error(404, "That recipe is no longer waiting to be checked.");
    let id = path.get(1).and_then(|id| id.parse::<i64>().ok());
    Ok(match (method, path, id) {
        (Method::Get, [], _) => Reply::json(
            200,
            &json!({
                "imports": queue::imports(&app.db)?,
                "waiting": queue::waiting(&app.db)?,
            }),
        ),
        (Method::Get, ["waiting", _], Some(id)) => {
            queue::review(&app.db, id)?.map_or_else(missing, |r| Reply::json(200, &r))
        }
        (Method::Post, ["waiting", _, "accept"], Some(id)) => match cleaned(body) {
            Err(reply) => reply,
            Ok(recipe) => match queue::accept(&app.db, id, &recipe)? {
                Ok(true) => Reply::json(200, &store::get(&app.db, id)?),
                Ok(false) => missing(),
                Err(why) => Reply::refused(&why),
            },
        },
        _ => no_api(),
    })
}

fn no_api() -> Reply {
    Reply::error(404, "There is no such API.")
}

/// What a request sent as JSON, or the 400 for a body that is not `what`.
fn sent<T: DeserializeOwned>(body: &[u8], what: &str) -> Result<T, Reply> {
    serde_json::from_slice(body).map_err(|e| Reply::error(400, &format!("That isn't {what}: {e}")))
}

fn recipes(app: &App, method: &Method, path: &[&str], body: &[u8]) -> anyhow::Result<Reply> {
    let (id, tail) = match path {
        [] => {
            return Ok(match method {
                Method::Get => Reply::json(200, &store::list(&app.db)?),
                Method::Post => match cleaned(body) {
                    Ok(recipe) => {
                        let id = store::create(&app.db, &recipe)?;
                        Reply::json(201, &store::get(&app.db, id)?)
                    }
                    Err(reply) => reply,
                },
                _ => Reply::error(405, "That can't be done to the library."),
            });
        }
        [id] => (*id, None),
        [id, "photos"] => (*id, Some("photos")),
        _ => return Ok(no_api()),
    };
    let missing = || Reply::error(404, "That recipe is gone; it may have been deleted.");
    let Ok(id) = id.parse::<i64>() else {
        return Ok(missing());
    };
    Ok(match (method, tail) {
        (Method::Get, None) => {
            store::get(&app.db, id)?.map_or_else(missing, |r| Reply::json(200, &r))
        }
        (Method::Put, None) => match cleaned(body) {
            Ok(recipe) if store::update(&app.db, id, &recipe)? => {
                Reply::json(200, &store::get(&app.db, id)?)
            }
            Ok(_) => missing(),
            Err(reply) => reply,
        },
        (Method::Delete, None) => match store::delete(&app.db, id)? {
            Some(files) => {
                photos::remove_unused(&app.db, &app.photos, &files);
                Reply::empty()
            }
            None => missing(),
        },
        (Method::Post, Some("photos")) => match photos::keep(&app.photos, body)? {
            Err(why) => Reply::error(415, why),
            Ok(photo) => match store::set_photo(&app.db, id, &photo)? {
                Some(replaced) => {
                    photos::remove_unused(&app.db, &app.photos, &replaced);
                    Reply::json(200, &store::get(&app.db, id)?)
                }
                None => {
                    photos::remove_unused(&app.db, &app.photos, &[photo.file]);
                    missing()
                }
            },
        },
        _ => Reply::error(405, "That can't be done to a recipe."),
    })
}

fn ingredients(app: &App, method: &Method, path: &[&str], body: &[u8]) -> anyhow::Result<Reply> {
    let missing = || Reply::error(404, "That ingredient is gone; it may have been merged.");
    let id = path.first().and_then(|id| id.parse::<i64>().ok());
    Ok(match (method, path, id) {
        (Method::Get, [], _) => Reply::json(
            200,
            &json!({
                "sections": catalogue::sections(&app.db)?,
                "ingredients": catalogue::list(&app.db)?,
            }),
        ),
        (Method::Post, [], _) => match sent(body, "an ingredient") {
            Err(reply) => reply,
            Ok(draft) => match catalogue::create(&app.db, draft)? {
                Ok(entry) => Reply::json(201, &entry),
                Err(why) => Reply::refused(&why),
            },
        },
        // What each line of a form would link to if it were saved as it is.
        (Method::Post, ["match"], _) => match sent::<Vec<catalogue::Line>>(body, "a list of lines")
        {
            Err(reply) => reply,
            Ok(lines) => {
                let names = catalogue::Names::read(&app.db)?;
                let links: Vec<_> = lines.iter().map(|line| names.link(line)).collect();
                Reply::json(200, &links)
            }
        },
        (Method::Put, [_], Some(id)) => match sent(body, "an ingredient") {
            Err(reply) => reply,
            Ok(draft) => match catalogue::update(&app.db, id, draft)? {
                None => missing(),
                Some(Ok(entry)) => Reply::json(200, &entry),
                Some(Err(why)) => Reply::refused(&why),
            },
        },
        (Method::Delete, [_], Some(id)) if catalogue::delete(&app.db, id)? => Reply::empty(),
        (Method::Post, [_, "merge"], Some(id)) => match sent::<Merge>(body, "a merge") {
            Err(reply) => reply,
            Ok(merge) => catalogue::merge(&app.db, id, merge.into)?
                .map_or_else(missing, |entry| Reply::json(200, &entry)),
        },
        (Method::Put | Method::Delete, [_], _) => missing(),
        _ => no_api(),
    })
}

/// The request's recipe, cleaned, or the 400 that says what is wrong with it.
fn cleaned(body: &[u8]) -> Result<crate::recipe::Clean, Reply> {
    let draft: Draft = sent(body, "a recipe")?;
    draft.cleaned().map_err(|why| Reply::refused(&why))
}

/// A photo file. Its name is its content's hash, so it never changes.
fn photo(app: &App, method: &Method, file: &str) -> anyhow::Result<Reply> {
    let gone = || Reply::error(404, "There is no such photo.");
    if *method != Method::Get || !photos::is_name(file) {
        return Ok(gone());
    }
    let bytes = match std::fs::read(app.photos.join(file)) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(gone()),
        Err(e) => return Err(e.into()),
    };
    Ok(Reply {
        status: 200,
        headers: vec![
            ("Content-Type", content_type(file).into()),
            (
                "Cache-Control",
                "public, max-age=31536000, immutable".into(),
            ),
        ],
        body: bytes,
    })
}

/// A file of the built app. Any other path is a screen of the app, so it gets
/// the app's page, unless it names a file, which is then missing.
fn asset(path: &str) -> Reply {
    let wanted = path.trim_start_matches('/');
    let found = assets::ASSETS.iter().find(|(name, _)| *name == wanted);
    let (name, bytes) = match found {
        Some(file) => *file,
        None if wanted
            .rsplit('/')
            .next()
            .is_some_and(|last| last.contains('.')) =>
        {
            return Reply::error(404, "There is no such file.");
        }
        None => *assets::ASSETS
            .iter()
            .find(|(name, _)| *name == "index.html")
            .expect("the build always embeds an index.html"),
    };
    // Vite names built assets by their content, so they never change in place.
    let cache = if name.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    Reply {
        status: 200,
        headers: vec![
            ("Content-Type", content_type(name).into()),
            ("Cache-Control", cache.into()),
        ],
        body: bytes.to_vec(),
    }
}

/// The type a file of the app, or a photo, is served as, by its extension.
fn content_type(name: &str) -> &'static str {
    match name.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript",
        "css" => "text/css",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" => "image/jpeg",
        "webp" => "image/webp",
        "json" | "webmanifest" => "application/json",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;
    use crate::photos::png;

    #[test]
    fn screens_get_the_app_page_but_a_missing_file_is_a_404() {
        let page = asset("/recipes/3");
        assert_eq!(page.status, 200);
        assert!(
            String::from_utf8(page.body)
                .unwrap()
                .contains("<title>meely</title>")
        );
        assert_eq!(asset("/assets/gone.js").status, 404);
    }

    #[test]
    fn every_embedded_file_is_served_as_what_it_is() {
        let kind = |reply: &Reply| {
            reply
                .headers
                .iter()
                .find(|(name, _)| *name == "Content-Type")
                .map(|(_, value)| value.clone())
        };
        assert_eq!(
            kind(&asset("/recipes/3")).as_deref(),
            Some("text/html; charset=utf-8")
        );
        // A phone downloads a page, and refuses a module script, sent as bytes.
        for (name, bytes) in assets::ASSETS {
            let reply = asset(&format!("/{name}"));
            assert_eq!(
                (reply.status, reply.body.as_slice()),
                (200, *bytes),
                "{name}"
            );
            assert_ne!(
                kind(&reply).as_deref(),
                Some("application/octet-stream"),
                "{name}"
            );
        }
    }

    #[test]
    fn the_library_gets_an_empty_list_and_an_unknown_api_is_a_404() {
        let dir = tempfile::tempdir().unwrap();
        let app = App {
            db: store::open(&dir.path().join("meely.db")).unwrap(),
            photos: dir.path().join("photos"),
        };
        let list = answer(&app, &Method::Get, "/api/recipes", b"");
        assert_eq!((list.status, list.body.as_slice()), (200, b"[]".as_slice()));

        let missing = answer(&app, &Method::Get, "/api/nope", b"");
        let body: Value = serde_json::from_slice(&missing.body).unwrap();
        assert_eq!(
            (missing.status, &body["error"]),
            (404, &json!("There is no such API."))
        );
    }

    fn ask(app: &App, method: Method, path: &str, body: &[u8]) -> (u16, Value) {
        let reply = answer(app, &method, path, body);
        let value = serde_json::from_slice(&reply.body).unwrap_or(Value::Null);
        (reply.status, value)
    }

    fn photo_files(app: &App) -> Vec<String> {
        let mut files: Vec<String> = std::fs::read_dir(&app.photos)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        files.sort();
        files
    }

    #[test]
    fn a_photo_file_lasts_as_long_as_a_recipe_shows_it() {
        let dir = tempfile::tempdir().unwrap();
        let app = App {
            db: store::open(&dir.path().join("meely.db")).unwrap(),
            photos: dir.path().join("photos"),
        };
        let recipe = serde_json::to_vec(&crate::recipe::sample_json()).unwrap();
        let (_, first) = ask(&app, Method::Post, "/api/recipes", &recipe);
        let (_, second) = ask(&app, Method::Post, "/api/recipes", &recipe);
        let first = format!("/api/recipes/{}", first["id"]);
        let second = format!("/api/recipes/{}", second["id"]);

        // The same image on two recipes is one file.
        let (status, shown) = ask(&app, Method::Post, &format!("{first}/photos"), &png(400));
        assert_eq!(status, 200);
        ask(&app, Method::Post, &format!("{second}/photos"), &png(400));
        let file = shown["photo"]["file"].as_str().unwrap().to_string();
        assert_eq!(photo_files(&app), std::slice::from_ref(&file));
        let served = answer(&app, &Method::Get, &format!("/photos/{file}"), b"");
        assert_eq!((served.status, served.body), (200, png(400)));

        // Replacing one recipe's photo keeps the file the other still shows.
        let (_, replaced) = ask(&app, Method::Post, &format!("{first}/photos"), &png(800));
        let newer = replaced["photo"]["file"].as_str().unwrap().to_string();
        let mut both = vec![file.clone(), newer.clone()];
        both.sort();
        assert_eq!(photo_files(&app), both);

        assert_eq!(ask(&app, Method::Delete, &second, b"").0, 204);
        assert_eq!(photo_files(&app), [newer]);
        assert_eq!(ask(&app, Method::Delete, &first, b"").0, 204);
        assert_eq!(photo_files(&app), Vec::<String>::new());
        assert_eq!(
            answer(&app, &Method::Get, &format!("/photos/{file}"), b"").status,
            404
        );

        // A photo for a recipe that is gone is not kept either.
        assert_eq!(
            ask(&app, Method::Post, &format!("{first}/photos"), &png(900)).0,
            404
        );
        assert_eq!(photo_files(&app), Vec::<String>::new());
    }

    #[test]
    fn a_refused_recipe_or_photo_says_why_and_keeps_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let app = App {
            db: store::open(&dir.path().join("meely.db")).unwrap(),
            photos: dir.path().join("photos"),
        };
        let mut recipe = crate::recipe::sample_json();
        recipe["title"] = json!(" ");
        let (status, body) = ask(
            &app,
            Method::Post,
            "/api/recipes",
            &serde_json::to_vec(&recipe).unwrap(),
        );
        assert_eq!(
            (status, &body["field"], &body["error"]),
            (400, &json!("title"), &json!("A recipe needs a title."))
        );
        assert_eq!(
            ask(&app, Method::Get, "/api/recipes", b""),
            (200, json!([]))
        );

        recipe["title"] = json!("Kept");
        let (_, kept) = ask(
            &app,
            Method::Post,
            "/api/recipes",
            &serde_json::to_vec(&recipe).unwrap(),
        );
        let photos = format!("/api/recipes/{}/photos", kept["id"]);
        assert_eq!(ask(&app, Method::Post, &photos, b"GIF89a").0, 415);
        assert!(!app.photos.exists() || photo_files(&app).is_empty());
        // The database sits beside the photos folder, so once the folder
        // exists only the name check stands between this path and its bytes.
        std::fs::create_dir_all(&app.photos).unwrap();
        assert_eq!(
            answer(&app, &Method::Get, "/photos/../meely.db", b"").status,
            404
        );
    }
}
