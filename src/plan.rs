//! What a week cooks: its batches, how many of its meals they cover, and how
//! an average day of it sits against the goals. A week is named by the date
//! of its Monday, such as "2026-12-21".

use std::collections::{BTreeMap, HashMap};

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};

use crate::catalogue::BaseUnit;
use crate::goals;
use crate::pantry;
use crate::store;

const DAYS: f64 = 7.0;

/// A recipe planned `multiplier` times over.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Batch {
    pub recipe_id: i64,
    pub multiplier: i64,
}

/// A batch with what its row shows of its recipe.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Planned {
    #[serde(flatten)]
    pub batch: Batch,
    pub title: String,
    pub photo: Option<String>,
    pub servings: i64,
    pub servings_max: Option<i64>,
    pub serving_label: Option<String>,
    /// How many meals the batch covers; a recipe that makes a range counts
    /// its lower number.
    pub makes: i64,
}

/// How close a day comes to its goal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Fit {
    /// Within 10%.
    Good,
    /// Within 25%.
    Near,
    Off,
}

/// One macro of an average day.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Day {
    pub amount: f64,
    /// None until the goal is set.
    pub goal: Option<f64>,
    pub fit: Option<Fit>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Plan {
    pub week: String,
    /// Unix seconds; None until the week is marked cooked.
    pub cooked_at: Option<i64>,
    pub batches: Vec<Planned>,
    pub meals_covered: i64,
    pub meals_needed: i64,
    pub calories: Day,
    pub protein_g: Day,
    /// Planned recipes with no calories or no protein to count.
    pub uncounted: Vec<String>,
}

/// Whether `week` is the date of a Monday.
pub fn is_week(db: &Connection, week: &str) -> Result<bool> {
    Ok(db.query_row(
        "SELECT coalesce(date(?1) = ?1 AND strftime('%w', ?1) = '1', 0)",
        [week],
        |r| r.get(0),
    )?)
}

/// Why a week's plan was left as it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// A batch's recipe is not in the library, or is cooked less than once.
    NoRecipe,
    Cooked,
    Empty,
}

impl Refused {
    pub fn message(self) -> &'static str {
        match self {
            Self::NoRecipe => "A recipe in that plan is gone; it may have been deleted.",
            Self::Cooked => "That week is already cooked.",
            Self::Empty => "Nothing is planned that week.",
        }
    }
}

fn cooked_at(db: &Connection, week: &str) -> Result<Option<i64>> {
    Ok(db
        .query_row(
            "SELECT cooked_at FROM plans WHERE week_start = ?1",
            [week],
            |r| r.get(0),
        )
        .optional()?
        .flatten())
}

pub fn read(db: &Connection, week: &str) -> Result<Plan> {
    let mut query = db.prepare(
        "SELECT r.id, b.multiplier, r.title, r.servings, r.servings_max, r.serving_label,
                (SELECT file FROM recipe_photos WHERE recipe_id = r.id AND is_cover),
                r.calories, r.protein_g
         FROM plans p JOIN plan_batches b ON b.plan_id = p.id JOIN recipes r ON r.id = b.recipe_id
         WHERE p.week_start = ?1 ORDER BY b.position",
    )?;
    let rows = query
        .query_map([week], |r| {
            let batch = Batch {
                recipe_id: r.get(0)?,
                multiplier: r.get(1)?,
            };
            let servings: i64 = r.get(3)?;
            let planned = Planned {
                makes: servings * batch.multiplier,
                batch,
                title: r.get(2)?,
                servings,
                servings_max: r.get(4)?,
                serving_label: r.get(5)?,
                photo: r.get(6)?,
            };
            Ok((planned, r.get(7)?, r.get(8)?))
        })?
        .collect::<rusqlite::Result<Vec<(Planned, Option<f64>, Option<f64>)>>>()?;

    let goals = goals::read(db)?;
    let mut plan = Plan {
        week: week.to_string(),
        cooked_at: cooked_at(db, week)?,
        batches: Vec::new(),
        meals_covered: 0,
        meals_needed: goals.meals_per_day * 7,
        calories: Day::of(0.0, None, None),
        protein_g: Day::of(0.0, None, None),
        uncounted: Vec::new(),
    };
    let (mut calories, mut protein_g) = (0.0, 0.0);
    for (planned, per_calories, per_protein_g) in rows {
        #[expect(clippy::cast_precision_loss, reason = "a week's meals")]
        let meals = planned.makes as f64;
        calories += meals * per_calories.unwrap_or(0.0);
        protein_g += meals * per_protein_g.unwrap_or(0.0);
        if per_calories.is_none() || per_protein_g.is_none() {
            plan.uncounted.push(planned.title.clone());
        }
        plan.meals_covered += planned.makes;
        plan.batches.push(planned);
    }
    plan.calories = Day::of(calories / DAYS, goals.calories, Some(calories_fit));
    plan.protein_g = Day::of(protein_g / DAYS, goals.protein_g, Some(protein_fit));
    Ok(plan)
}

impl Day {
    fn of(amount: f64, goal: Option<f64>, fit: Option<fn(f64, f64) -> Fit>) -> Self {
        Self {
            amount,
            goal,
            fit: goal.zip(fit).map(|(goal, fit)| fit(amount, goal)),
        }
    }
}

/// Too many calories miss the goal as much as too few.
fn calories_fit(amount: f64, goal: f64) -> Fit {
    fit((amount - goal).abs() / goal)
}

/// Protein only ever falls short.
fn protein_fit(amount: f64, goal: f64) -> Fit {
    fit((goal - amount) / goal)
}

fn fit(missed_by: f64) -> Fit {
    // A hair's room, so exactly 10% off is within 10%.
    const HAIR: f64 = 1e-9;
    if missed_by <= 0.10 + HAIR {
        Fit::Good
    } else if missed_by <= 0.25 + HAIR {
        Fit::Near
    } else {
        Fit::Off
    }
}

/// Makes `batches` all that `week` cooks, a recipe named twice counting
/// once with both multipliers.
pub fn save(db: &Connection, week: &str, batches: &[Batch]) -> Result<Result<(), Refused>> {
    let tx = db.unchecked_transaction()?;
    let kept = replace(&tx, week, batches)?;
    if kept.is_ok() {
        tx.commit()?;
    }
    Ok(kept)
}

/// What `week` would be with `batches`, kept nowhere.
pub fn preview(db: &Connection, week: &str, batches: &[Batch]) -> Result<Result<Plan, Refused>> {
    // Dropped without a commit, the transaction takes its changes back.
    let tx = db.unchecked_transaction()?;
    Ok(match replace(&tx, week, batches)? {
        Ok(()) => Ok(read(&tx, week)?),
        Err(why) => Err(why),
    })
}

fn replace(tx: &Transaction, week: &str, batches: &[Batch]) -> Result<Result<(), Refused>> {
    if cooked_at(tx, week)?.is_some() {
        return Ok(Err(Refused::Cooked));
    }
    tx.execute(
        "INSERT INTO plans (week_start) VALUES (?1) ON CONFLICT (week_start) DO NOTHING",
        [week],
    )?;
    let plan: i64 = tx.query_row("SELECT id FROM plans WHERE week_start = ?1", [week], |r| {
        r.get(0)
    })?;
    tx.execute("DELETE FROM plan_batches WHERE plan_id = ?1", [plan])?;
    tx.execute("DELETE FROM grocery_ticks WHERE plan_id = ?1", [plan])?;
    for (position, batch) in (0_i64..).zip(batches) {
        let is_recipe = tx
            .query_row(
                "SELECT 1 FROM recipes WHERE id = ?1 AND NOT queued",
                [batch.recipe_id],
                |_| Ok(()),
            )
            .optional()?
            .is_some();
        if !is_recipe || !(1..=99).contains(&batch.multiplier) {
            return Ok(Err(Refused::NoRecipe));
        }
        tx.execute(
            "INSERT INTO plan_batches (plan_id, recipe_id, multiplier, position)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (plan_id, recipe_id) DO UPDATE SET multiplier = multiplier + excluded.multiplier",
            params![plan, batch.recipe_id, batch.multiplier, position],
        )?;
    }
    Ok(Ok(()))
}

/// Adds what `from` cooked to `week`.
pub fn copy(db: &Connection, week: &str, from: &str) -> Result<Result<(), Refused>> {
    let batches: Vec<Batch> = [read(db, week)?, read(db, from)?]
        .into_iter()
        .flat_map(|plan| plan.batches)
        .map(|planned| planned.batch)
        .collect();
    save(db, week, &batches)
}

/// A recipe line a week cooks.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Use {
    pub recipe_id: i64,
    pub recipe: String,
    pub multiplier: i64,
    /// The line as the recipe writes it, once.
    pub text: String,
    #[serde(skip)]
    pub ingredient_id: Option<i64>,
    /// What the whole week's batches take, in the ingredient's base unit;
    /// None when the line is not linked or its amount cannot be converted.
    pub base_amount: Option<f64>,
}

pub fn uses(db: &Connection, week: &str) -> Result<Vec<Use>> {
    let mut query = db.prepare(
        "SELECT r.id, r.title, b.multiplier, l.source_text, l.ingredient_id,
                l.base_amount * b.multiplier
         FROM plans p JOIN plan_batches b ON b.plan_id = p.id
         JOIN recipes r ON r.id = b.recipe_id JOIN recipe_ingredients l ON l.recipe_id = r.id
         WHERE p.week_start = ?1 ORDER BY b.position, l.id",
    )?;
    let uses = query
        .query_map([week], |r| {
            Ok(Use {
                recipe_id: r.get(0)?,
                recipe: r.get(1)?,
                multiplier: r.get(2)?,
                text: r.get(3)?,
                ingredient_id: r.get(4)?,
                base_amount: r.get(5)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(uses)
}

/// An ingredient a week needed more of than the pantry had.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Short {
    pub name: String,
    pub base_unit: BaseUnit,
    pub by: f64,
}

/// What to look over after cooking a week.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Cooked {
    pub short: Vec<Short>,
    /// Lines that could not be taken off the pantry.
    pub uncounted: Vec<Use>,
}

/// Marks `week` cooked and takes what it used out of the pantry, staples
/// aside, no amount going below zero.
pub fn cook(db: &Connection, week: &str) -> Result<Result<Cooked, Refused>> {
    let tx = db.unchecked_transaction()?;
    if cooked_at(&tx, week)?.is_some() {
        return Ok(Err(Refused::Cooked));
    }
    if read(&tx, week)?.batches.is_empty() {
        return Ok(Err(Refused::Empty));
    }
    let stock: HashMap<i64, pantry::Stock> = pantry::list(&tx)?
        .into_iter()
        .map(|item| (item.ingredient_id, item.is))
        .collect();
    let mut cooked = Cooked {
        short: Vec::new(),
        uncounted: Vec::new(),
    };
    let mut needed: BTreeMap<i64, f64> = BTreeMap::new();
    for used in uses(&tx, week)? {
        let is_staple = used
            .ingredient_id
            .and_then(|id| stock.get(&id))
            .is_some_and(|s| s.staple);
        match (used.ingredient_id, used.base_amount) {
            _ if is_staple => {}
            (Some(id), Some(amount)) => *needed.entry(id).or_default() += amount,
            _ => cooked.uncounted.push(used),
        }
    }
    for (id, amount) in needed {
        let had = stock.get(&id).map_or(0.0, |s| s.base_amount);
        let left = had - amount;
        // Less than a hair short is only rounding.
        if left < -1e-6 {
            cooked.short.push(tx.query_row(
                "SELECT name, base_unit FROM ingredients WHERE id = ?1",
                [id],
                |r| {
                    Ok(Short {
                        name: r.get(0)?,
                        base_unit: BaseUnit::named(&r.get::<_, String>(1)?),
                        by: -left,
                    })
                },
            )?);
        }
        tx.execute(
            "UPDATE pantry SET base_amount = ?2 WHERE ingredient_id = ?1",
            params![id, left.max(0.0)],
        )?;
    }
    cooked.short.sort_by(|a, b| a.name.cmp(&b.name));
    tx.execute(
        "UPDATE plans SET cooked_at = ?2 WHERE week_start = ?1",
        params![week, store::now()],
    )?;
    tx.commit()?;
    Ok(Ok(cooked))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::goals::Goals;
    use crate::recipe::{Draft, sample_json};
    use crate::store;

    const WEEK: &str = "2026-12-21";

    fn kitchen() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let db = store::open(&dir.path().join("meely.db")).unwrap();
        let goals = Goals {
            calories: Some(2000.0),
            protein_g: Some(150.0),
            meals_per_day: 2,
        };
        goals::save(&db, &goals).unwrap().unwrap();
        (dir, db)
    }

    fn recipe(db: &Connection, servings: i64, max: Option<i64>, protein_g: Option<f64>) -> i64 {
        let mut recipe = sample_json();
        recipe["servings"] = json!(servings);
        recipe["servings_max"] = json!(max);
        recipe["calories"] = json!(700);
        recipe["protein_g"] = json!(protein_g);
        let draft: Draft = serde_json::from_value(recipe).unwrap();
        store::create(db, &draft.cleaned().unwrap()).unwrap()
    }

    fn batch(recipe_id: i64, multiplier: i64) -> Batch {
        Batch {
            recipe_id,
            multiplier,
        }
    }

    #[test]
    fn batches_scale_into_meals_and_an_average_day() {
        let (_dir, db) = kitchen();
        let (a, b) = (recipe(&db, 4, None, Some(70.0)), recipe(&db, 4, None, None));
        let c = recipe(&db, 2, Some(3), Some(35.0));
        save(&db, WEEK, &[batch(a, 1), batch(b, 1), batch(c, 2)])
            .unwrap()
            .unwrap();

        let plan = read(&db, WEEK).unwrap();
        assert_eq!((plan.meals_covered, plan.meals_needed), (12, 14));
        let makes: Vec<i64> = plan.batches.iter().map(|b| b.makes).collect();
        assert_eq!(makes, [4, 4, 4]);
        assert!((plan.calories.amount - 1200.0).abs() < 1e-9);
        assert!((plan.protein_g.amount - 60.0).abs() < 1e-9);
        assert_eq!(plan.uncounted.len(), 1);
        assert_eq!(read(&db, "2026-12-28").unwrap().batches, []);
    }

    #[test]
    fn calories_miss_both_ways_and_protein_only_short() {
        for (amount, calories, protein) in [
            (135.0, Fit::Good, Fit::Good),
            (134.0, Fit::Near, Fit::Near),
            (112.5, Fit::Near, Fit::Near),
            (112.0, Fit::Off, Fit::Off),
            (166.0, Fit::Near, Fit::Good),
            (300.0, Fit::Off, Fit::Good),
        ] {
            assert_eq!(calories_fit(amount, 150.0), calories, "{amount} calories");
            assert_eq!(protein_fit(amount, 150.0), protein, "{amount} protein");
        }
    }

    #[test]
    fn a_copied_week_adds_to_what_is_planned() {
        let (_dir, db) = kitchen();
        let (a, b) = (recipe(&db, 4, None, None), recipe(&db, 2, None, None));
        save(&db, "2026-12-14", &[batch(a, 1), batch(b, 2)])
            .unwrap()
            .unwrap();
        save(&db, WEEK, &[batch(a, 1)]).unwrap().unwrap();
        copy(&db, WEEK, "2026-12-14").unwrap().unwrap();
        let batches = |week| -> Vec<Batch> {
            let plan = read(&db, week).unwrap();
            plan.batches.into_iter().map(|p| p.batch).collect()
        };
        assert_eq!(batches(WEEK), [batch(a, 2), batch(b, 2)]);
        assert_eq!(batches("2026-12-14"), [batch(a, 1), batch(b, 2)]);

        store::delete(&db, b).unwrap();
        assert_eq!(batches("2026-12-14"), [batch(a, 1)]);
    }

    #[test]
    fn a_week_takes_only_recipes_of_the_library() {
        let (_dir, db) = kitchen();
        let (a, waiting) = (recipe(&db, 4, None, None), recipe(&db, 4, None, None));
        db.execute("UPDATE recipes SET queued = 1 WHERE id = ?1", [waiting])
            .unwrap();
        save(&db, WEEK, &[batch(a, 1)]).unwrap().unwrap();
        for wrong in [batch(waiting, 1), batch(999, 1), batch(a, 0)] {
            assert_eq!(
                save(&db, WEEK, &[batch(a, 3), wrong]).unwrap(),
                Err(Refused::NoRecipe)
            );
        }
        assert_eq!(read(&db, WEEK).unwrap().batches[0].batch, batch(a, 1));
        for (week, expected) in [
            (WEEK, true),
            ("2026-12-22", false),
            ("2026-12-41", false),
            ("now", false),
        ] {
            assert_eq!(is_week(&db, week).unwrap(), expected, "{week}");
        }
    }

    /// A recipe with the one line `quantity` `unit` `name`.
    fn cooks(db: &Connection, lines: &[(f64, &str, &str)]) -> i64 {
        let mut recipe = sample_json();
        let lines: Vec<_> = lines
            .iter()
            .map(|(quantity, unit, name)| json!({"quantity": quantity, "unit": unit, "name": name}))
            .collect();
        recipe["groups"] = json!([{ "name": "", "ingredients": lines }]);
        let draft: Draft = serde_json::from_value(recipe).unwrap();
        store::create(db, &draft.cleaned().unwrap()).unwrap()
    }

    fn id_of(db: &Connection, name: &str) -> i64 {
        db.query_row("SELECT id FROM ingredients WHERE name = ?1", [name], |r| {
            r.get(0)
        })
        .unwrap()
    }

    fn stock(db: &Connection, name: &str, base_amount: f64, staple: bool) {
        let stock = pantry::Stock {
            base_amount,
            staple,
        };
        assert!(pantry::set(db, id_of(db, name), stock).unwrap());
    }

    fn left(db: &Connection, name: &str) -> f64 {
        let id = id_of(db, name);
        let items = pantry::list(db).unwrap();
        items
            .iter()
            .find(|i| i.ingredient_id == id)
            .unwrap()
            .is
            .base_amount
    }

    #[test]
    fn cooking_a_week_takes_what_it_used_off_the_pantry_once() {
        let (_dir, db) = kitchen();
        let bowls = cooks(
            &db,
            &[(1.0, "cup", "basmati rice"), (2.0, "cloves", "garlic")],
        );
        let curry = cooks(
            &db,
            &[
                (300.0, "g", "basmati rice"),
                (1.0, "tsp", "salt"),
                (1.0, "handful", "zzz leaves"),
            ],
        );
        stock(&db, "Basmati Rice", 1000.0, false);
        stock(&db, "Garlic", 5.0, false);
        stock(&db, "Salt", 0.0, true);
        assert_eq!(cook(&db, WEEK).unwrap(), Err(Refused::Empty));
        save(&db, WEEK, &[batch(bowls, 2), batch(curry, 1)])
            .unwrap()
            .unwrap();

        let cooked = cook(&db, WEEK).unwrap().unwrap();
        // Two batches of a 185 g cup, and 300 g.
        assert!((left(&db, "Basmati Rice") - 330.0).abs() < 1e-6);
        assert!(left(&db, "Garlic").abs() < 1e-6);
        let short: Vec<(&str, f64)> = cooked
            .short
            .iter()
            .map(|s| (s.name.as_str(), s.by))
            .collect();
        assert_eq!(short, [("Garlic", 15.0)]);
        let uncounted: Vec<&str> = cooked.uncounted.iter().map(|u| u.text.as_str()).collect();
        assert_eq!(uncounted, ["1 handful zzz leaves"]);

        assert!(read(&db, WEEK).unwrap().cooked_at.is_some());
        assert_eq!(cook(&db, WEEK).unwrap(), Err(Refused::Cooked));
        assert_eq!(save(&db, WEEK, &[]).unwrap(), Err(Refused::Cooked));
        assert!((left(&db, "Basmati Rice") - 330.0).abs() < 1e-6);
    }
}
