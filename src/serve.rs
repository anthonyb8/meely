//! The web app and its JSON API on one port. Requests are answered one at a
//! time, which is plenty for one person.

use serde_json::{Value, json};
use tiny_http::{Header, Method, Request, Response, Server};

mod assets {
    include!(concat!(env!("OUT_DIR"), "/assets.rs"));
}

pub fn run(address: &str) -> anyhow::Result<()> {
    let server =
        Server::http(address).map_err(|e| anyhow::anyhow!("listening on {address}: {e}"))?;
    println!("meely on http://{address}");
    for request in server.incoming_requests() {
        handle(request);
    }
    Ok(())
}

fn handle(request: Request) {
    let path = request.url().split('?').next().unwrap_or("").to_string();
    let reply = answer(request.method(), &path);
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
    fn json(status: u16, value: &Value) -> Self {
        Self {
            status,
            headers: vec![("Content-Type", "application/json".into())],
            body: serde_json::to_vec(value).expect("API values serialize"),
        }
    }

    fn error(status: u16, message: &str) -> Self {
        Self::json(status, &json!({ "error": message }))
    }
}

/// The reply to one request, without the socket.
fn answer(method: &Method, path: &str) -> Reply {
    match path.strip_prefix("/api/") {
        Some(rest) => api(method, rest),
        None => asset(path),
    }
}

fn api(method: &Method, rest: &str) -> Reply {
    let parts: Vec<&str> = rest.trim_end_matches('/').split('/').collect();
    match (method, parts.as_slice()) {
        // A stub, so the Library has its list to ask for: no recipes are kept
        // until ANB-192 adds their table and replaces this with a query.
        (Method::Get, ["recipes"]) => Reply::json(200, &json!([])),
        _ => Reply::error(404, "There is no such API."),
    }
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
    let kind = match name.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript",
        "css" => "text/css",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "json" | "webmanifest" => "application/json",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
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
            ("Content-Type", kind.into()),
            ("Cache-Control", cache.into()),
        ],
        body: bytes.to_vec(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let list = answer(&Method::Get, "/api/recipes");
        assert_eq!((list.status, list.body.as_slice()), (200, b"[]".as_slice()));

        let missing = answer(&Method::Get, "/api/nope");
        let body: Value = serde_json::from_slice(&missing.body).unwrap();
        assert_eq!(
            (missing.status, &body["error"]),
            (404, &json!("There is no such API."))
        );
    }
}
