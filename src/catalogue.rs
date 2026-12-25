//! The global ingredients every recipe line points at: their other names,
//! how their units turn into one base unit, and the packages they are sold
//! in. A line's link follows from its name alone, so whatever changes a name
//! or a conversion works the links of every recipe out again.

use std::collections::HashMap;

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};

use crate::recipe::{Ingredient, Refusal, refuse};

/// What an ingredient's amounts are counted in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BaseUnit {
    G,
    Ml,
    Each,
}

impl BaseUnit {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::G => "g",
            Self::Ml => "ml",
            Self::Each => "each",
        }
    }

    /// The unit stored as `name`; the column's CHECK allows no other.
    pub fn named(name: &str) -> Self {
        match name {
            "ml" => Self::Ml,
            "each" => Self::Each,
            _ => Self::G,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Section {
    pub id: i64,
    pub name: String,
}

/// One `unit` of an ingredient in its base unit, such as 1 clove = 5 g.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Conversion {
    pub unit: String,
    pub base_amount: f64,
}

/// A size an ingredient is sold in, such as "2 lb bag" = 907 g.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Package {
    pub label: String,
    pub base_amount: f64,
}

/// An ingredient as its form sends it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Draft {
    pub name: String,
    pub section_id: i64,
    pub base_unit: BaseUnit,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub conversions: Vec<Conversion>,
    #[serde(default)]
    pub packages: Vec<Package>,
}

/// An ingredient the catalogue keeps, and how many recipes use it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entry {
    pub id: i64,
    #[serde(flatten)]
    pub is: Draft,
    pub recipes: i64,
}

/// What a recipe line is matched by.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Line {
    pub name: String,
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub quantity: Option<f64>,
    #[serde(default)]
    pub quantity_max: Option<f64>,
}

impl Line {
    pub fn of(line: &Ingredient) -> Self {
        Self {
            name: line.name.clone(),
            unit: line.unit.clone(),
            quantity: line.quantity,
            quantity_max: line.quantity_max,
        }
    }
}

/// The ingredient a line points at, and the line's amount in its base unit
/// when its unit can be turned into it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Link {
    pub ingredient_id: i64,
    pub name: String,
    pub base_unit: BaseUnit,
    pub base_amount: Option<f64>,
}

/// A name as it is compared: no case, no punctuation, every word singular,
/// so "Chicken Breasts" and "chicken breast" are one name.
pub fn key(name: &str) -> String {
    name.to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && c != '%')
        .filter(|word| !word.is_empty())
        .map(singular)
        .collect::<Vec<_>>()
        .join(" ")
}

fn singular(word: &str) -> String {
    if word.len() <= 3 {
        return word.to_string();
    }
    if word == "leaves" {
        return "leaf".to_string();
    }
    for (end, instead) in [
        ("ies", "y"),
        ("oes", "o"),
        ("sses", "ss"),
        ("shes", "sh"),
        ("ches", "ch"),
        ("xes", "x"),
        ("ss", "ss"),
        ("us", "us"),
        ("s", ""),
    ] {
        if let Some(stem) = word.strip_suffix(end) {
            return format!("{stem}{instead}");
        }
    }
    word.to_string()
}

/// What a unit measures, for the units that turn into each other whatever
/// they measure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Mass,
    Volume,
}

/// A unit as it is compared: "Tablespoons" is "tbsp", a count with no unit
/// is "each", and any other unit is its own singular, such as "clove".
fn unit_key(unit: &str) -> String {
    let plain = key(unit);
    let mut words = plain.split(' ');
    let first = match words.next().unwrap_or("") {
        "" | "each" | "piece" | "whole" => "each",
        "g" | "gm" | "gram" | "gramme" => "g",
        "kg" | "kilo" | "kilogram" => "kg",
        "oz" | "ounce" => "oz",
        "lb" | "lbs" | "pound" => "lb",
        "ml" | "millilitre" | "milliliter" => "ml",
        "l" | "litre" | "liter" => "l",
        "tsp" | "tsps" | "teaspoon" => "tsp",
        "tbsp" | "tbsps" | "tablespoon" => "tbsp",
        "cup" => "cup",
        other => other,
    };
    std::iter::once(first)
        .chain(words)
        .collect::<Vec<_>>()
        .join(" ")
}

/// How much of its kind's gram or millilitre one of `unit` is, `unit` being
/// a `unit_key`. What follows the unit, as in "g cooked", is kept beside it:
/// cooked rice only turns into cooked rice.
fn standard(unit: &str) -> Option<(Kind, f64, &str)> {
    let (first, rest) = unit.split_once(' ').unwrap_or((unit, ""));
    let (kind, size) = match first {
        "g" => (Kind::Mass, 1.0),
        "kg" => (Kind::Mass, 1000.0),
        "oz" => (Kind::Mass, 28.349_523),
        "lb" => (Kind::Mass, 453.592_37),
        "ml" => (Kind::Volume, 1.0),
        "l" => (Kind::Volume, 1000.0),
        "tsp" => (Kind::Volume, 5.0),
        "tbsp" => (Kind::Volume, 15.0),
        "cup" => (Kind::Volume, 240.0),
        _ => return None,
    };
    Some((kind, size, rest))
}

/// `quantity` of `unit` in an ingredient's base unit: by its own conversion
/// for that unit, else by the fixed sizes of standard units, else through
/// its conversion for another unit of the same kind, as 1 cup = 185 g also
/// says what a tablespoon weighs. None when nothing says.
pub fn to_base(
    quantity: f64,
    unit: &str,
    base: BaseUnit,
    conversions: &[Conversion],
) -> Option<f64> {
    let unit = unit_key(unit);
    if let Some(own) = conversions.iter().find(|c| unit_key(&c.unit) == unit) {
        return Some(quantity * own.base_amount);
    }
    if unit == base.as_str() {
        return Some(quantity);
    }
    let (kind, size, rest) = standard(&unit)?;
    if let Some((base_kind, base_size, "")) = standard(base.as_str())
        && base_kind == kind
        && rest.is_empty()
    {
        return Some(quantity * size / base_size);
    }
    conversions.iter().find_map(|c| {
        let other = unit_key(&c.unit);
        let (other_kind, other_size, other_rest) = standard(&other)?;
        (other_kind == kind && other_rest == rest)
            .then(|| quantity * size / other_size * c.base_amount)
    })
}

/// Every name in the catalogue, read once to match many lines.
pub struct Names {
    by_key: HashMap<String, i64>,
    entries: HashMap<i64, Entry>,
}

impl Names {
    pub fn read(db: &Connection) -> Result<Self> {
        let mut by_key = HashMap::new();
        let mut entries = HashMap::new();
        for entry in list(db)? {
            for name in std::iter::once(&entry.is.name).chain(&entry.is.aliases) {
                by_key.insert(key(name), entry.id);
            }
            entries.insert(entry.id, entry);
        }
        Ok(Self { by_key, entries })
    }

    /// What `line` points at, or None for a name the catalogue lacks. A
    /// range counts as its top, so a week never comes up short.
    pub fn link(&self, line: &Line) -> Option<Link> {
        let entry = &self.entries[self.by_key.get(&key(&line.name))?];
        Some(Link {
            ingredient_id: entry.id,
            name: entry.is.name.clone(),
            base_unit: entry.is.base_unit,
            base_amount: line.quantity_max.or(line.quantity).and_then(|quantity| {
                to_base(
                    quantity,
                    &line.unit,
                    entry.is.base_unit,
                    &entry.is.conversions,
                )
            }),
        })
    }
}

/// Works out the link and amount of every recipe's lines again, after the
/// catalogue changed under them.
fn relink(tx: &Transaction) -> Result<()> {
    let names = Names::read(tx)?;
    let mut query =
        tx.prepare("SELECT id, name, unit, quantity, quantity_max FROM recipe_ingredients")?;
    let lines = query
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                Line {
                    name: r.get(1)?,
                    unit: r.get(2)?,
                    quantity: r.get(3)?,
                    quantity_max: r.get(4)?,
                },
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut change = tx.prepare(
        "UPDATE recipe_ingredients SET ingredient_id = ?2, base_amount = ?3 WHERE id = ?1",
    )?;
    for (id, line) in lines {
        let link = names.link(&line);
        change.execute(params![
            id,
            link.as_ref().map(|l| l.ingredient_id),
            link.and_then(|l| l.base_amount),
        ])?;
    }
    Ok(())
}

/// `relink` in a transaction of its own.
pub fn relink_all(db: &Connection) -> Result<()> {
    let tx = db.unchecked_transaction()?;
    relink(&tx)?;
    Ok(tx.commit()?)
}

pub fn sections(db: &Connection) -> Result<Vec<Section>> {
    let mut query = db.prepare("SELECT id, name FROM store_sections ORDER BY position")?;
    let found = query
        .query_map([], |r| {
            Ok(Section {
                id: r.get(0)?,
                name: r.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(found)
}

/// The whole catalogue in store order, then by name.
pub fn list(db: &Connection) -> Result<Vec<Entry>> {
    let mut query = db.prepare(
        "SELECT i.id, i.name, i.store_section_id, i.base_unit,
                (SELECT COUNT(DISTINCT l.recipe_id) FROM recipe_ingredients l
                 JOIN recipes r ON r.id = l.recipe_id
                 WHERE l.ingredient_id = i.id AND NOT r.queued)
         FROM ingredients i JOIN store_sections s ON s.id = i.store_section_id
         ORDER BY s.position, i.name COLLATE NOCASE",
    )?;
    let mut entries = query
        .query_map([], |r| {
            Ok(Entry {
                id: r.get(0)?,
                is: Draft {
                    name: r.get(1)?,
                    section_id: r.get(2)?,
                    base_unit: BaseUnit::named(&r.get::<_, String>(3)?),
                    aliases: Vec::new(),
                    conversions: Vec::new(),
                    packages: Vec::new(),
                },
                recipes: r.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let at: HashMap<i64, usize> = entries.iter().enumerate().map(|(n, e)| (e.id, n)).collect();
    let mut query = db.prepare(
        "SELECT ingredient_id, alias FROM ingredient_aliases ORDER BY alias COLLATE NOCASE",
    )?;
    let mut rows = query.query([])?;
    while let Some(r) = rows.next()? {
        entries[at[&r.get(0)?]].is.aliases.push(r.get(1)?);
    }
    let mut query = db.prepare(
        "SELECT ingredient_id, unit, base_amount FROM ingredient_conversions ORDER BY rowid",
    )?;
    let mut rows = query.query([])?;
    while let Some(r) = rows.next()? {
        entries[at[&r.get(0)?]].is.conversions.push(Conversion {
            unit: r.get(1)?,
            base_amount: r.get(2)?,
        });
    }
    let mut query = db.prepare(
        "SELECT ingredient_id, label, base_amount FROM ingredient_packages ORDER BY base_amount, id",
    )?;
    let mut rows = query.query([])?;
    while let Some(r) = rows.next()? {
        entries[at[&r.get(0)?]].is.packages.push(Package {
            label: r.get(1)?,
            base_amount: r.get(2)?,
        });
    }
    Ok(entries)
}

pub fn get(db: &Connection, id: i64) -> Result<Option<Entry>> {
    Ok(list(db)?.into_iter().find(|entry| entry.id == id))
}

impl Draft {
    /// The draft trimmed with blank rows dropped, or why it cannot be kept.
    /// `id` is the ingredient it replaces, whose own names it may keep.
    fn cleaned(self, db: &Connection, id: Option<i64>) -> Result<Result<Self, Refusal>> {
        let name = self.name.trim().to_string();
        if key(&name).is_empty() {
            return Ok(Err(refuse("name", "An ingredient needs a name.")));
        }
        if !sections(db)?.iter().any(|s| s.id == self.section_id) {
            return Ok(Err(refuse("section_id", "Choose a store section.")));
        }

        let names = Names::read(db)?;
        let mut keys = vec![key(&name)];
        let mut aliases = Vec::new();
        for alias in self.aliases {
            let alias = alias.trim().to_string();
            let as_key = key(&alias);
            if !as_key.is_empty() && !keys.contains(&as_key) {
                keys.push(as_key);
                aliases.push(alias);
            }
        }
        for (n, taken) in keys.iter().enumerate() {
            if let Some(other) = names.by_key.get(taken)
                && Some(*other) != id
            {
                let (field, name) = if n == 0 {
                    ("name", &name)
                } else {
                    ("aliases", &aliases[n - 1])
                };
                let owner = &names.entries[other].is.name;
                return Ok(Err(refuse(
                    field,
                    format!("{name} is already a name of {owner}. Merge them instead."),
                )));
            }
        }

        let mut conversions: Vec<Conversion> = Vec::new();
        for c in self.conversions {
            let unit = c.unit.trim().to_string();
            if unit.is_empty() {
                continue;
            }
            if !(c.base_amount > 0.0 && c.base_amount.is_finite()) {
                return Ok(Err(refuse(
                    "conversions",
                    format!("Say how much 1 {unit} is."),
                )));
            }
            if conversions
                .iter()
                .any(|other| unit_key(&other.unit) == unit_key(&unit))
            {
                return Ok(Err(refuse(
                    "conversions",
                    format!("There are two conversions for {unit}."),
                )));
            }
            conversions.push(Conversion { unit, ..c });
        }
        let mut packages = Vec::new();
        for p in self.packages {
            let label = p.label.trim().to_string();
            if label.is_empty() {
                continue;
            }
            if !(p.base_amount > 0.0 && p.base_amount.is_finite()) {
                return Ok(Err(refuse(
                    "packages",
                    format!("Say how much a {label} holds."),
                )));
            }
            packages.push(Package { label, ..p });
        }
        Ok(Ok(Self {
            name,
            aliases,
            conversions,
            packages,
            ..self
        }))
    }
}

/// Keeps a new ingredient and links the lines that name it.
pub fn create(db: &Connection, draft: Draft) -> Result<Result<Entry, Refusal>> {
    let draft = match draft.cleaned(db, None)? {
        Ok(draft) => draft,
        Err(why) => return Ok(Err(why)),
    };
    let tx = db.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO ingredients (name, store_section_id, base_unit) VALUES (?1, ?2, ?3)",
        params![draft.name, draft.section_id, draft.base_unit.as_str()],
    )?;
    let id = tx.last_insert_rowid();
    insert_owned(&tx, id, &draft)?;
    relink(&tx)?;
    tx.commit()?;
    Ok(Ok(get(db, id)?.expect("just kept")))
}

/// Replaces ingredient `id` with `draft`. A name it gives up stays as
/// another name while a recipe still writes it, so renaming unlinks nothing.
/// None when there is no ingredient `id`.
pub fn update(db: &Connection, id: i64, draft: Draft) -> Result<Option<Result<Entry, Refusal>>> {
    let Some(was) = get(db, id)? else {
        return Ok(None);
    };
    let mut draft = match draft.cleaned(db, Some(id))? {
        Ok(draft) => draft,
        Err(why) => return Ok(Some(Err(why))),
    };
    let stock = match restocked(db, id, was.is.base_unit, &draft)? {
        Ok(stock) => stock,
        Err(why) => return Ok(Some(Err(why))),
    };
    let old = key(&was.is.name);
    let is_kept = std::iter::once(&draft.name)
        .chain(&draft.aliases)
        .any(|name| key(name) == old);
    let tx = db.unchecked_transaction()?;
    if !is_kept && writes(&tx, id, &old)? {
        draft.aliases.push(was.is.name);
    }
    tx.execute(
        "UPDATE ingredients SET name = ?2, store_section_id = ?3, base_unit = ?4 WHERE id = ?1",
        params![id, draft.name, draft.section_id, draft.base_unit.as_str()],
    )?;
    if let Some(amount) = stock {
        tx.execute(
            "UPDATE pantry SET base_amount = ?2 WHERE ingredient_id = ?1",
            params![id, amount],
        )?;
    }
    for table in [
        "ingredient_aliases",
        "ingredient_conversions",
        "ingredient_packages",
    ] {
        tx.execute(
            &format!("DELETE FROM {table} WHERE ingredient_id = ?1"),
            [id],
        )?;
    }
    insert_owned(&tx, id, &draft)?;
    relink(&tx)?;
    tx.commit()?;
    Ok(Some(Ok(get(db, id)?.expect("just kept"))))
}

/// What the pantry holds of ingredient `id`, counted in `was` so far, in the
/// base unit `draft` gives it; None when nothing there needs to change.
/// Refused when nothing turns the one unit into the other.
fn restocked(
    db: &Connection,
    id: i64,
    was: BaseUnit,
    draft: &Draft,
) -> Result<Result<Option<f64>, Refusal>> {
    if was == draft.base_unit {
        return Ok(Ok(None));
    }
    let held: Option<f64> = db
        .query_row(
            "SELECT base_amount FROM pantry WHERE ingredient_id = ?1 AND base_amount > 0",
            [id],
            |r| r.get(0),
        )
        .optional()?;
    let Some(held) = held else {
        return Ok(Ok(None));
    };
    let unit = was.as_str();
    Ok(
        match to_base(held, unit, draft.base_unit, &draft.conversions) {
            Some(amount) => Ok(Some(amount)),
            None => Err(refuse(
                "conversions",
                format!("The pantry holds some counted in {unit}. Add a conversion for 1 {unit}."),
            )),
        },
    )
}

/// Whether a line linked to ingredient `id` names it by `wanted`, a `key`.
fn writes(tx: &Transaction, id: i64, wanted: &str) -> Result<bool> {
    let mut query =
        tx.prepare("SELECT DISTINCT name FROM recipe_ingredients WHERE ingredient_id = ?1")?;
    let names = query
        .query_map([id], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(names.iter().any(|name| key(name) == wanted))
}

fn insert_owned(tx: &Transaction, id: i64, draft: &Draft) -> Result<()> {
    for alias in &draft.aliases {
        tx.execute(
            "INSERT INTO ingredient_aliases (ingredient_id, alias) VALUES (?1, ?2)",
            params![id, alias],
        )?;
    }
    for c in &draft.conversions {
        tx.execute(
            "INSERT INTO ingredient_conversions (ingredient_id, unit, base_amount) VALUES (?1, ?2, ?3)",
            params![id, c.unit, c.base_amount],
        )?;
    }
    for p in &draft.packages {
        tx.execute(
            "INSERT INTO ingredient_packages (ingredient_id, label, base_amount) VALUES (?1, ?2, ?3)",
            params![id, p.label, p.base_amount],
        )?;
    }
    Ok(())
}

/// Deletes ingredient `id`, leaving the lines that used it unlinked. False
/// when there is none.
pub fn delete(db: &Connection, id: i64) -> Result<bool> {
    let tx = db.unchecked_transaction()?;
    let gone = tx.execute("DELETE FROM ingredients WHERE id = ?1", [id])? > 0;
    relink(&tx)?;
    tx.commit()?;
    Ok(gone)
}

/// Folds ingredient `id` into `into`, which takes its names, so every recipe
/// that used either now uses `into`. Its conversions and packages come along
/// where both count in the same base unit and `into` has none of its own for
/// that unit. None when either is missing, or both are the same one.
pub fn merge(db: &Connection, id: i64, into: i64) -> Result<Option<Entry>> {
    let (Some(from), Some(kept)) = (get(db, id)?, get(db, into)?) else {
        return Ok(None);
    };
    if id == into {
        return Ok(None);
    }
    let mut draft = kept.is;
    draft.aliases.push(from.is.name);
    draft.aliases.extend(from.is.aliases);
    if from.is.base_unit == draft.base_unit {
        for c in from.is.conversions {
            if !draft
                .conversions
                .iter()
                .any(|own| unit_key(&own.unit) == unit_key(&c.unit))
            {
                draft.conversions.push(c);
            }
        }
        for p in from.is.packages {
            if !draft.packages.contains(&p) {
                draft.packages.push(p);
            }
        }
    }
    let tx = db.unchecked_transaction()?;
    let held: Option<(f64, bool)> = tx
        .query_row(
            "SELECT base_amount, staple FROM pantry WHERE ingredient_id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    if let Some((amount, is_staple)) = held {
        // An amount that nothing converts is left out rather than guessed.
        let unit = from.is.base_unit.as_str();
        let amount = to_base(amount, unit, draft.base_unit, &draft.conversions).unwrap_or(0.0);
        tx.execute(
            "INSERT INTO pantry (ingredient_id, base_amount, staple) VALUES (?1, ?2, ?3)
             ON CONFLICT (ingredient_id) DO UPDATE
             SET base_amount = base_amount + excluded.base_amount, staple = max(staple, excluded.staple)",
            params![into, amount, is_staple],
        )?;
    }
    tx.execute("DELETE FROM ingredients WHERE id = ?1", [id])?;
    for table in [
        "ingredient_aliases",
        "ingredient_conversions",
        "ingredient_packages",
    ] {
        tx.execute(
            &format!("DELETE FROM {table} WHERE ingredient_id = ?1"),
            [into],
        )?;
    }
    insert_owned(&tx, into, &draft)?;
    relink(&tx)?;
    tx.commit()?;
    get(db, into)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::pantry;
    use crate::recipe::sample_json;
    use crate::store;

    fn library() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let db = store::open(&dir.path().join("meely.db")).unwrap();
        (dir, db)
    }

    /// Keeps a recipe with one line, such as ("2", "clove", "garlic").
    fn cook(db: &Connection, quantity: f64, unit: &str, name: &str) -> i64 {
        let mut recipe = sample_json();
        recipe["groups"] = json!([{ "name": "", "ingredients": [
            { "quantity": quantity, "unit": unit, "name": name }
        ]}]);
        let draft: crate::recipe::Draft = serde_json::from_value(recipe).unwrap();
        store::create(db, &draft.cleaned().unwrap()).unwrap()
    }

    /// The ingredient recipe `id`'s one line points at, and its amount.
    fn linked(db: &Connection, id: i64) -> (Option<String>, Option<f64>) {
        db.query_row(
            "SELECT i.name, l.base_amount FROM recipe_ingredients l
             LEFT JOIN ingredients i ON i.id = l.ingredient_id WHERE l.recipe_id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap()
    }

    fn named(db: &Connection, name: &str) -> Entry {
        let found = list(db).unwrap().into_iter().find(|e| e.is.name == name);
        found.unwrap_or_else(|| panic!("no {name}"))
    }

    fn some(name: &str, amount: f64) -> (Option<String>, Option<f64>) {
        (Some(name.into()), Some(amount))
    }

    #[test]
    fn a_line_links_by_any_name_whatever_its_case_or_plural() {
        let (_dir, db) = library();
        assert_eq!(
            linked(&db, cook(&db, 500.0, "g", "chicken breasts")),
            some("Chicken Breast", 500.0)
        );
        assert_eq!(
            linked(&db, cook(&db, 2.0, "", "Garlic Cloves")),
            some("Garlic", 10.0)
        );
        assert_eq!(
            linked(&db, cook(&db, 3.0, "", "cherry tomato")),
            some("Cherry Tomatoes", 45.0)
        );
        assert_eq!(
            linked(&db, cook(&db, 1.0, "fistful", "coriander")),
            (Some("Cilantro".into()), None)
        );
        assert_eq!(
            linked(&db, cook(&db, 1.0, "tbsp", "harissa paste")),
            (None, None)
        );
    }

    #[test]
    fn an_amount_turns_into_the_base_unit_by_whatever_says_how() {
        let rice = [
            Conversion {
                unit: "cup".into(),
                base_amount: 185.0,
            },
            Conversion {
                unit: "g cooked".into(),
                base_amount: 0.37,
            },
        ];
        for (quantity, unit, base, expected) in [
            (300.0, "g", BaseUnit::G, Some(300.0)),
            (2.0, "lbs", BaseUnit::G, Some(907.184_74)),
            (1.0, "Cups", BaseUnit::G, Some(185.0)),
            // A cup's weight also says a tablespoon's, 16 to the cup.
            (2.0, "tablespoons", BaseUnit::G, Some(23.125)),
            (100.0, "g cooked", BaseUnit::G, Some(37.0)),
            (1.0, "kg cooked", BaseUnit::G, Some(370.0)),
            (1.0, "cup cooked", BaseUnit::G, None),
            (1.0, "clove", BaseUnit::G, None),
            (1.0, "", BaseUnit::G, None),
            (3.0, "", BaseUnit::Each, Some(3.0)),
        ] {
            let got = to_base(quantity, unit, base, &rice);
            let is_close = match (got, expected) {
                (Some(a), Some(b)) => (a - b).abs() < 1e-3,
                (a, b) => a == b,
            };
            assert!(is_close, "{quantity} {unit}: {got:?}, not {expected:?}");
        }
        assert_eq!(to_base(2.0, "tbsp", BaseUnit::Ml, &[]), Some(30.0));
    }

    #[test]
    fn every_seeded_name_belongs_to_one_ingredient() {
        let (_dir, db) = library();
        let entries = list(&db).unwrap();
        let names: usize = entries.iter().map(|e| 1 + e.is.aliases.len()).sum();
        assert_eq!(Names::read(&db).unwrap().by_key.len(), names);
    }

    #[test]
    fn a_merge_moves_every_recipe_and_keeps_the_name() {
        let (_dir, db) = library();
        let mut cilantro = named(&db, "Cilantro");
        cilantro.is.aliases.clear();
        update(&db, cilantro.id, cilantro.is.clone())
            .unwrap()
            .unwrap()
            .unwrap();
        let coriander = create(
            &db,
            Draft {
                name: "Coriander".into(),
                aliases: vec!["Dhania".into()],
                conversions: vec![
                    Conversion {
                        unit: "sprig".into(),
                        base_amount: 2.0,
                    },
                    Conversion {
                        unit: "bunch".into(),
                        base_amount: 99.0,
                    },
                ],
                packages: vec![Package {
                    label: "bag".into(),
                    base_amount: 80.0,
                }],
                ..cilantro.is.clone()
            },
        )
        .unwrap()
        .unwrap();
        let old = cook(&db, 1.0, "bunch", "coriander");
        let own = cook(&db, 1.0, "bunch", "cilantro");
        assert_eq!(linked(&db, old), some("Coriander", 99.0));

        let kept = merge(&db, coriander.id, cilantro.id).unwrap().unwrap();
        assert_eq!(linked(&db, old), some("Cilantro", 30.0));
        assert_eq!(linked(&db, own), some("Cilantro", 30.0));
        assert_eq!(kept.recipes, 2);
        assert_eq!(kept.is.aliases, ["Coriander", "Dhania"]);
        assert!(kept.is.conversions.iter().any(|c| c.unit == "sprig"));
        assert_eq!(
            kept.is.packages,
            [Package {
                label: "bag".into(),
                base_amount: 80.0
            }]
        );
        assert_eq!(get(&db, coriander.id).unwrap(), None);
        assert_eq!(merge(&db, cilantro.id, cilantro.id).unwrap(), None);
    }

    #[test]
    fn changing_an_ingredient_works_its_recipes_out_again() {
        let (_dir, db) = library();
        let id = cook(&db, 2.0, "tbsp", "harissa paste");
        let mut draft = named(&db, "Honey").is;
        draft.name = "Harissa".into();
        draft.aliases = vec!["Harissa Paste".into()];
        let made = create(&db, draft).unwrap().unwrap();
        assert_eq!(linked(&db, id), some("Harissa", 42.0));

        // A new name keeps the old one while a recipe still writes it.
        let mut draft = made.is;
        draft.name = "Rose Harissa".into();
        draft.aliases = vec!["harissa paste".into()];
        draft.conversions[0].base_amount = 10.0;
        let made = update(&db, made.id, draft).unwrap().unwrap().unwrap();
        assert_eq!(linked(&db, id), some("Rose Harissa", 20.0));
        let mut draft = made.is;
        draft.aliases.clear();
        update(&db, made.id, draft).unwrap().unwrap().unwrap();
        assert_eq!(linked(&db, id), (None, None));

        assert!(delete(&db, made.id).unwrap());
        assert!(!delete(&db, made.id).unwrap());
        let garlic = cook(&db, 1.0, "clove", "garlic");
        let mut draft = named(&db, "Garlic").is;
        draft.name = "Knoblauch".into();
        let renamed = update(&db, named(&db, "Garlic").id, draft)
            .unwrap()
            .unwrap()
            .unwrap();
        assert!(renamed.is.aliases.contains(&"Garlic".to_string()));
        assert_eq!(linked(&db, garlic), some("Knoblauch", 5.0));
    }

    #[test]
    fn an_ingredient_that_would_confuse_the_catalogue_is_refused() {
        let (_dir, db) = library();
        let good = named(&db, "Honey").is;
        let conversion = |unit: &str, base_amount| Conversion {
            unit: unit.into(),
            base_amount,
        };
        for (draft, field) in [
            (
                Draft {
                    name: " ".into(),
                    ..good.clone()
                },
                "name",
            ),
            (
                Draft {
                    name: "garlics".into(),
                    ..good.clone()
                },
                "name",
            ),
            (
                Draft {
                    name: "X".into(),
                    aliases: vec!["prawn".into()],
                    ..good.clone()
                },
                "aliases",
            ),
            (
                Draft {
                    name: "X".into(),
                    section_id: 99,
                    ..good.clone()
                },
                "section_id",
            ),
            (
                Draft {
                    name: "X".into(),
                    conversions: vec![conversion("cup", 0.0)],
                    ..good.clone()
                },
                "conversions",
            ),
            (
                Draft {
                    name: "X".into(),
                    conversions: vec![conversion("cup", 1.0), conversion("Cups", 2.0)],
                    ..good.clone()
                },
                "conversions",
            ),
            (
                Draft {
                    name: "X".into(),
                    packages: vec![Package {
                        label: "bag".into(),
                        base_amount: -1.0,
                    }],
                    ..good.clone()
                },
                "packages",
            ),
        ] {
            let why = create(&db, draft.clone()).unwrap().unwrap_err();
            assert_eq!(why.field, field, "{draft:?}");
        }
    }

    #[test]
    fn the_pantry_follows_an_ingredient_that_merges_or_changes_unit() {
        let (_dir, db) = library();
        let made = |name: &str, base_unit, conversions| {
            let draft = Draft {
                name: name.into(),
                section_id: 5,
                base_unit,
                aliases: Vec::new(),
                conversions,
                packages: Vec::new(),
            };
            create(&db, draft).unwrap().unwrap()
        };
        let (a, b) = (
            made("Zed flour", BaseUnit::G, Vec::new()),
            made("Zed meal", BaseUnit::G, Vec::new()),
        );
        let put = |id, base_amount, staple| {
            let stock = pantry::Stock {
                base_amount,
                staple,
            };
            assert!(pantry::set(&db, id, stock).unwrap());
        };
        put(a.id, 200.0, true);
        put(b.id, 300.0, false);
        merge(&db, a.id, b.id).unwrap().unwrap();
        let held = pantry::list(&db).unwrap();
        assert_eq!(held.len(), 1);
        assert_eq!(
            (
                held[0].ingredient_id,
                held[0].is.base_amount,
                held[0].is.staple
            ),
            (b.id, 500.0, true)
        );

        let mut in_ml = get(&db, b.id).unwrap().unwrap().is;
        in_ml.base_unit = BaseUnit::Ml;
        let why = update(&db, b.id, in_ml.clone()).unwrap().unwrap();
        assert_eq!(why.unwrap_err().field, "conversions");
        in_ml.conversions.push(Conversion {
            unit: "g".into(),
            base_amount: 2.0,
        });
        update(&db, b.id, in_ml).unwrap().unwrap().unwrap();
        assert!((pantry::list(&db).unwrap()[0].is.base_amount - 1000.0).abs() < 1e-9);
    }
}
