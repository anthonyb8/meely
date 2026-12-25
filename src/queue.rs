//! Imports and the recipes they found that wait to be checked. A waiting
//! recipe is a recipe like any other with `queued` set, which keeps it out
//! of the library and everything planned from it until it is accepted.

use std::collections::HashSet;

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::catalogue::{self, Line, Names};
use crate::recipe::{Clean, Photo, Recipe, Refusal, refuse};
use crate::store::{self, now};

/// How long a running import can go without a word before it counts as
/// stopped, as when its computer was switched off: longer than the slowest
/// answer, retries included.
const SILENCE: i64 = 15 * 60;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Import {
    pub id: i64,
    pub file_name: String,
    /// "reading", "stopped" or "done".
    pub status: String,
    /// Why it stopped.
    pub failure: Option<String>,
    pub pages_done: i64,
    pub pages_total: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    /// Pages that hold a recipe Claude could not read.
    pub pages_missed: Vec<i64>,
}

/// A waiting recipe as the queue lists it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Waiting {
    pub id: i64,
    pub title: String,
    pub photo: Option<String>,
    pub book: String,
    pub page: i64,
    /// How many of its lines link to nothing in the catalogue.
    pub unlinked: i64,
    /// The title of a recipe it looks the same as.
    pub duplicate_of: Option<String>,
}

/// A waiting recipe beside the page it was read from.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Review {
    pub recipe: Recipe,
    pub book: String,
    pub page: i64,
    pub page_text: String,
    pub duplicate_of: Option<String>,
}

/// A recipe read from a page, ready to wait.
pub struct Found {
    pub recipe: Clean,
    pub photo: Option<Photo>,
}

/// What came of one run of pages.
pub struct Pages {
    pub first: usize,
    pub last: usize,
    pub text: String,
    pub recipes: Vec<Found>,
    pub is_missed: bool,
    pub input_tokens: i64,
    pub output_tokens: i64,
}

/// Starts the import of the file with these contents, or carries on the one
/// that was started before, answering it. A book is known by its contents,
/// so a renamed file is not read twice.
pub fn start(db: &Connection, file_name: &str, hash: &str, pages_total: usize) -> Result<Import> {
    let tx = db.unchecked_transaction()?;
    let known: Option<i64> = tx
        .query_row("SELECT id FROM imports WHERE file_hash = ?1", [hash], |r| {
            r.get(0)
        })
        .optional()?;
    let id = match known {
        Some(id) => {
            tx.execute(
                "UPDATE imports SET status = 'reading', failure = NULL, heard_at = ?2
                 WHERE id = ?1 AND status <> 'done'",
                params![id, now()],
            )?;
            id
        }
        None => {
            let title = file_name.strip_suffix(".pdf").unwrap_or(file_name);
            tx.execute(
                "INSERT INTO books (title, file_name, imported_at) VALUES (?1, ?2, ?3)",
                params![title, file_name, now()],
            )?;
            tx.execute(
                "INSERT INTO imports (book_id, file_name, file_hash, status, pages_done,
                                      pages_total, started_at, heard_at)
                 VALUES (?1, ?2, ?3, 'reading', 0, ?4, ?5, ?5)",
                params![
                    tx.last_insert_rowid(),
                    file_name,
                    hash,
                    i64::try_from(pages_total)?,
                    now()
                ],
            )?;
            tx.last_insert_rowid()
        }
    };
    tx.commit()?;
    let import = imports(db)?.into_iter().find(|i| i.id == id);
    Ok(import.expect("just kept"))
}

/// Keeps what one run of pages gave, all of it or none, so an import that is
/// cut off carries on after the last pages it kept.
pub fn keep(db: &Connection, import: i64, pages: &Pages) -> Result<()> {
    let tx = db.unchecked_transaction()?;
    let first = i64::try_from(pages.first)?;
    for found in &pages.recipes {
        let id = store::insert(&tx, &found.recipe)?;
        if let Some(photo) = &found.photo {
            store::insert_photo(&tx, id, photo)?;
        }
        tx.execute(
            "UPDATE recipes SET queued = 1, page = ?2,
                    book_id = (SELECT book_id FROM imports WHERE id = ?3) WHERE id = ?1",
            params![id, first, import],
        )?;
        tx.execute(
            "INSERT INTO import_pages (recipe_id, import_id, page_text) VALUES (?1, ?2, ?3)",
            params![id, import, pages.text],
        )?;
    }
    if pages.is_missed {
        tx.execute(
            "INSERT INTO import_missed (import_id, page) VALUES (?1, ?2)",
            params![import, first],
        )?;
    }
    tx.execute(
        "UPDATE imports SET pages_done = ?2, input_tokens = input_tokens + ?3,
                output_tokens = output_tokens + ?4, heard_at = ?5 WHERE id = ?1",
        params![
            import,
            i64::try_from(pages.last)?,
            pages.input_tokens,
            pages.output_tokens,
            now()
        ],
    )?;
    tx.commit()?;
    Ok(())
}

pub fn finish(db: &Connection, import: i64) -> Result<()> {
    db.execute(
        "UPDATE imports SET status = 'done', pages_done = pages_total, finished_at = ?2 WHERE id = ?1",
        params![import, now()],
    )?;
    Ok(())
}

pub fn stop(db: &Connection, import: i64, why: &str) -> Result<()> {
    db.execute(
        "UPDATE imports SET status = 'stopped', failure = ?2 WHERE id = ?1",
        params![import, why],
    )?;
    Ok(())
}

/// Every import, the latest first.
pub fn imports(db: &Connection) -> Result<Vec<Import>> {
    let mut query = db.prepare(
        "SELECT id, file_name,
                CASE WHEN status = 'reading' AND heard_at < ?1 THEN 'stopped' ELSE status END,
                failure, pages_done, pages_total, input_tokens, output_tokens
         FROM imports ORDER BY started_at DESC, id DESC",
    )?;
    let mut found = query
        .query_map([now() - SILENCE], |r| {
            Ok(Import {
                id: r.get(0)?,
                file_name: r.get(1)?,
                status: r.get(2)?,
                failure: r.get(3)?,
                pages_done: r.get(4)?,
                pages_total: r.get(5)?,
                input_tokens: r.get(6)?,
                output_tokens: r.get(7)?,
                pages_missed: Vec::new(),
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut query =
        db.prepare("SELECT page FROM import_missed WHERE import_id = ?1 ORDER BY page")?;
    for import in &mut found {
        import.pages_missed = query
            .query_map([import.id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
    }
    Ok(found)
}

/// The recipes waiting to be checked, in the order their books have them.
pub fn waiting(db: &Connection) -> Result<Vec<Waiting>> {
    let titles = Titles::read(db)?;
    let mut query = db.prepare(
        "SELECT r.id, r.title, b.title, r.page,
                (SELECT file FROM recipe_photos WHERE recipe_id = r.id AND is_cover),
                (SELECT COUNT(*) FROM recipe_ingredients
                 WHERE recipe_id = r.id AND ingredient_id IS NULL)
         FROM recipes r JOIN books b ON b.id = r.book_id
         WHERE r.queued ORDER BY b.id, r.page, r.id",
    )?;
    let found = query
        .query_map([], |r| {
            Ok(Waiting {
                id: r.get(0)?,
                title: r.get(1)?,
                book: r.get(2)?,
                page: r.get(3)?,
                photo: r.get(4)?,
                unlinked: r.get(5)?,
                duplicate_of: None,
            })
        })?
        .map(|row| {
            row.map(|w| Waiting {
                duplicate_of: titles.like(w.id, &w.title),
                ..w
            })
        })
        .collect::<rusqlite::Result<_>>()?;
    Ok(found)
}

/// Waiting recipe `id` beside its page, or None when none waits.
pub fn review(db: &Connection, id: i64) -> Result<Option<Review>> {
    let found = db
        .query_row(
            "SELECT b.title, r.page, p.page_text FROM recipes r
             JOIN books b ON b.id = r.book_id JOIN import_pages p ON p.recipe_id = r.id
             WHERE r.id = ?1 AND r.queued",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let (Some((book, page, page_text)), Some(recipe)) = (found, store::get(db, id)?) else {
        return Ok(None);
    };
    Ok(Some(Review {
        duplicate_of: Titles::read(db)?.like(id, &recipe.title),
        recipe,
        book,
        page,
        page_text,
    }))
}

/// Puts waiting recipe `id` in the library as `recipe` has it now, or
/// refuses while a line links to nothing. False when none waits.
pub fn accept(db: &Connection, id: i64, recipe: &Clean) -> Result<Result<bool, Refusal>> {
    let names = Names::read(db)?;
    let unlinked = recipe
        .groups
        .iter()
        .flat_map(|g| &g.ingredients)
        .filter(|i| names.link(&Line::of(i)).is_none())
        .count();
    if unlinked > 0 {
        let count = match unlinked {
            1 => "1 ingredient".to_string(),
            n => format!("{n} ingredients"),
        };
        return Ok(Err(refuse(
            "ingredients",
            format!("Link or create {count} before accepting."),
        )));
    }
    let tx = db.unchecked_transaction()?;
    let is_waiting = tx.execute(
        "UPDATE recipes SET queued = 0 WHERE id = ?1 AND queued",
        [id],
    )? > 0;
    if is_waiting {
        store::replace(&tx, id, recipe)?;
    }
    tx.commit()?;
    Ok(Ok(is_waiting))
}

/// The words of every recipe's title, to find ones that look the same.
struct Titles(Vec<(i64, String, HashSet<String>)>);

impl Titles {
    /// The library's recipes first, so a match there is the one named.
    fn read(db: &Connection) -> Result<Self> {
        let mut query = db.prepare("SELECT id, title FROM recipes ORDER BY queued, id")?;
        let titles = query
            .query_map([], |r| {
                let title: String = r.get(1)?;
                let words = words(&title);
                Ok((r.get(0)?, title, words))
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Self(titles))
    }

    /// The title of another recipe that shares at least three quarters of
    /// its words with `title`, those that say nothing about the dish aside.
    fn like(&self, id: i64, title: &str) -> Option<String> {
        let wanted = words(title);
        self.0
            .iter()
            .find(|(other, _, theirs)| {
                *other != id
                    && !wanted.is_empty()
                    && 4 * wanted.intersection(theirs).count() >= 3 * wanted.union(theirs).count()
            })
            .map(|(_, title, _)| title.clone())
    }
}

fn words(title: &str) -> HashSet<String> {
    const EMPTY: [&str; 12] = [
        "and", "with", "n", "the", "a", "high", "protein", "meal", "prep", "easy", "healthy", "low",
    ];
    catalogue::key(title)
        .split(' ')
        .filter(|word| !word.is_empty() && !EMPTY.contains(word))
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::recipe::{Draft, sample_json};

    fn clean(title: &str, ingredient: &str) -> Clean {
        let mut recipe = sample_json();
        recipe["title"] = json!(title);
        recipe["groups"] = json!([{ "name": "", "ingredients": [{ "name": ingredient }] }]);
        serde_json::from_value::<Draft>(recipe)
            .unwrap()
            .cleaned()
            .unwrap()
    }

    fn library(titles: &[(&str, &str)]) -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let db = store::open(&dir.path().join("meely.db")).unwrap();
        let import = start(&db, "Made Up.pdf", "hash", 9).unwrap();
        for (n, (title, ingredient)) in titles.iter().enumerate() {
            let recipes = vec![Found {
                recipe: clean(title, ingredient),
                photo: None,
            }];
            let pages = Pages {
                first: n + 1,
                last: n + 1,
                text: "the page".into(),
                recipes,
                is_missed: false,
                input_tokens: 1,
                output_tokens: 1,
            };
            keep(&db, import.id, &pages).unwrap();
        }
        (dir, db)
    }

    #[test]
    fn a_recipe_joins_the_library_only_once_every_line_is_linked() {
        let (_dir, db) = library(&[("Tray Bake", "harissa paste")]);
        let id = waiting(&db).unwrap()[0].id;
        let why = accept(&db, id, &clean("Tray Bake", "harissa paste"))
            .unwrap()
            .unwrap_err();
        assert_eq!(why.message, "Link or create 1 ingredient before accepting.");
        assert_eq!(store::list(&db).unwrap(), []);

        assert_eq!(
            accept(&db, id, &clean("Better Bake", "garlic")).unwrap(),
            Ok(true)
        );
        assert_eq!(store::list(&db).unwrap()[0].title, "Better Bake");
        assert_eq!(waiting(&db).unwrap(), []);
        assert_eq!(review(&db, id).unwrap(), None);
        assert_eq!(
            accept(&db, id, &clean("Again", "garlic")).unwrap(),
            Ok(false)
        );
        assert_eq!(store::list(&db).unwrap()[0].title, "Better Bake");
    }

    #[test]
    fn a_recipe_that_looks_like_another_is_marked() {
        let (_dir, db) = library(&[
            ("Peri Peri Chicken & Spicy Rice", "garlic"),
            ("High Protein Spicy Peri-Peri Chicken with Rice", "garlic"),
            ("Peri Peri Burgers", "garlic"),
            ("Chicken Shawarma Rice Bowls", "garlic"),
        ]);
        store::create(&db, &clean("Chicken shawarma rice bowl", "garlic")).unwrap();
        let marks: Vec<_> = waiting(&db)
            .unwrap()
            .into_iter()
            .map(|w| w.duplicate_of)
            .collect();
        assert_eq!(
            marks,
            [
                Some("High Protein Spicy Peri-Peri Chicken with Rice".to_string()),
                Some("Peri Peri Chicken & Spicy Rice".to_string()),
                None,
                Some("Chicken shawarma rice bowl".to_string()),
            ]
        );
    }

    #[test]
    fn a_silent_import_counts_as_stopped() {
        let (_dir, db) = library(&[]);
        assert_eq!(imports(&db).unwrap()[0].status, "reading");
        db.execute("UPDATE imports SET heard_at = heard_at - ?1", [SILENCE + 1])
            .unwrap();
        assert_eq!(imports(&db).unwrap()[0].status, "stopped");
        assert_eq!(
            start(&db, "Renamed.pdf", "hash", 9).unwrap().status,
            "reading"
        );
    }
}
