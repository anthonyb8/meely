# meely

A meal-prep planner for one, served as a web app from your own machine.
`meely serve` runs the app and keeps what you save in one SQLite file; open it on your phone and add it to the home screen.

## Install

The web app is built first, then embedded in the binary:

```sh
cd web && npm ci && npm run build && cd ..
cargo install --path .
```

A `cargo build` without `web/dist` still works, and serves a page saying how to build the app.

## Run

```sh
meely serve [--port PORT] [--db PATH]
```

It listens on `http://127.0.0.1:7878` and prints the URL.
The database defaults to `$XDG_DATA_HOME/meely/meely.db`, else `~/.local/share/meely/meely.db`, and is created on first run.
Recipe photos are kept as files in a `photos` folder beside the database, each named by the SHA-256 of its bytes.
Each line of a recipe is matched by name to an ingredient of the catalogue, which knows its other names, what its units weigh and the packages it is sold in; the catalogue starts with about 80 common groceries.
To open it on a phone, share the port over the tailnet with `tether share 7878`.

### Import a cookbook

```sh
export ANTHROPIC_API_KEY=<your key>
meely import cookbook.pdf [--db PATH]
```

It reads every recipe in the PDF with Claude and puts each, with its photo and video links, in a queue on the app's Import screen; nothing joins the library until you accept it there.
Only the text of the recipe pages is sent to Anthropic: the PDF, its photos and its links stay on your machine.
Ctrl-C stops it, and the same command carries on from where it was.
Make a key at <https://platform.claude.com/settings/keys>.

### Plan a week

Set rough daily goals under More, then Settings, in the Library.
Plan holds the week's batches and shows the meals they cover and how an average day sits against the goals; Suggest fills the rest of the week with recipes that share ingredients and leave little over.
Groceries lists what the week needs beyond the pantry, in packages; tick lines off in the store, then put them away to add them to the pantry.
Marking the week cooked takes what it used back out of the pantry.

Before a newer meely changes the layout of a database that already holds data, it copies the file aside to `meely.db.before-v<N>` beside it, N being the first version it applies.
A database written by a newer meely is refused rather than read.

## Develop

Run the server and the app's dev server side by side:

```sh
cargo run -- serve
cd web && npm run dev
```

`npm run dev` serves the app with live reload on `http://127.0.0.1:5173` and passes `/api` to the `meely serve` named by `MEELY_API`, `http://127.0.0.1:7878` by default.
To try it on a phone, share it with `tether share 5173` and start it with `MEELY_SHARED=1 npm run dev`, so live reload reaches the phone over HTTPS.

Checks:

```sh
cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check
cd web && npm run check && npm run e2e
```

`npm run e2e` drives the built app at an iPhone's size with Playwright; `web/playwright.config.ts` says how to run it in Playwright's image where the host has no browser libraries.
