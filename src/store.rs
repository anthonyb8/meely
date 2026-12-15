//! What meely keeps, in one SQLite file, and the migrations that bring an
//! older file up to the version this meely reads. The file's version is its
//! `PRAGMA user_version`: the number of migrations applied to it.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use rusqlite::Connection;

/// Each entry takes the database from the version before it to its own.
/// No tables yet: ANB-192 adds the first, for recipes.
const MIGRATIONS: &[&str] = &[];

/// The database at `path`, created with its folder when missing, and
/// migrated to this meely's version.
pub fn open(path: &Path) -> Result<Connection> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    let db = Connection::open(path).with_context(|| format!("opening {}", path.display()))?;
    db.pragma_update(None, "foreign_keys", true)?;
    migrate(&db, path, MIGRATIONS)?;
    Ok(db)
}

/// Applies the `migrations` the database at `path` has not had yet, each in
/// a transaction of its own. A database that already holds data is first
/// copied aside to `<file>.before-v<N>`, N being the first version about to
/// be applied, so a migration that goes wrong never costs what was saved.
fn migrate(db: &Connection, path: &Path, migrations: &[&str]) -> Result<()> {
    let version: i64 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
    let at = usize::try_from(version).with_context(|| {
        format!(
            "{} has version {version}, which no meely wrote",
            path.display()
        )
    })?;
    if at > migrations.len() {
        bail!(
            "{} is from a newer meely (version {at}; this meely reads up to {}). Update meely.",
            path.display(),
            migrations.len()
        );
    }
    if at == migrations.len() {
        return Ok(());
    }
    if at > 0 {
        // No transaction is open and the journal is SQLite's default, which
        // keeps nothing outside the file, so the file alone is the database.
        let copy = before(path, at + 1);
        std::fs::copy(path, &copy)
            .with_context(|| format!("copying {} to {}", path.display(), copy.display()))?;
    }
    for (version, sql) in migrations.iter().enumerate().skip(at) {
        let tx = db.unchecked_transaction()?;
        tx.execute_batch(sql)
            .with_context(|| format!("migrating {} to version {}", path.display(), version + 1))?;
        tx.pragma_update(None, "user_version", i64::try_from(version + 1)?)?;
        tx.commit()?;
    }
    Ok(())
}

/// Where the copy of `path` taken before applying `version` goes.
fn before(path: &Path, version: usize) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(format!(".before-v{version}"));
    PathBuf::from(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    const V1: &str = "CREATE TABLE notes (text TEXT NOT NULL);";
    const V2: &str = "ALTER TABLE notes ADD COLUMN done INTEGER NOT NULL DEFAULT 0;";

    fn opened(path: &Path, migrations: &[&str]) -> Result<Connection> {
        let db = Connection::open(path)?;
        migrate(&db, path, migrations)?;
        Ok(db)
    }

    fn version(db: &Connection) -> i64 {
        db.pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap()
    }

    fn notes(db: &Connection) -> Vec<String> {
        let mut query = db.prepare("SELECT text FROM notes").unwrap();
        query
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }

    #[test]
    fn a_fresh_file_is_created_and_a_reopen_keeps_what_was_saved() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("meely.db");
        open(&path).unwrap();
        assert!(path.is_file());

        opened(&path, &[V1])
            .unwrap()
            .execute("INSERT INTO notes VALUES ('oats')", [])
            .unwrap();
        let again = opened(&path, &[V1]).unwrap();
        assert_eq!(notes(&again), ["oats"]);
        assert_eq!(version(&again), 1);
        assert!(!before(&path, 1).exists());
    }

    #[test]
    fn a_database_holding_data_is_copied_aside_before_a_newer_migration() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("meely.db");
        opened(&path, &[V1])
            .unwrap()
            .execute("INSERT INTO notes VALUES ('oats')", [])
            .unwrap();

        let db = opened(&path, &[V1, V2]).unwrap();
        assert_eq!(version(&db), 2);

        let copy = Connection::open(before(&path, 2)).unwrap();
        assert_eq!(version(&copy), 1);
        assert_eq!(notes(&copy), ["oats"]);
    }

    #[test]
    fn a_database_from_a_newer_meely_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("meely.db");
        opened(&path, &[V1, V2]).unwrap();

        let refused = opened(&path, &[V1]).unwrap_err().to_string();
        assert!(refused.contains("newer meely"), "{refused}");
        assert_eq!(version(&Connection::open(&path).unwrap()), 2);
    }

    #[test]
    fn a_migration_that_fails_partway_leaves_the_database_at_its_last_good_version() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("meely.db");
        let half_done = "CREATE TABLE half (x); ALTER TABLE gone ADD COLUMN x;";
        assert!(opened(&path, &[V1, half_done]).is_err());
        assert_eq!(version(&Connection::open(&path).unwrap()), 1);

        // The fixed migration applies cleanly, so nothing of the failed one
        // was left behind to trip it.
        let db = opened(&path, &[V1, "CREATE TABLE half (x);"]).unwrap();
        assert_eq!(version(&db), 2);
        assert_eq!(notes(&db), Vec::<String>::new());
    }
}
