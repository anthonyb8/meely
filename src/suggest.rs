//! Fills the rest of a week with batches that share ingredients, use up
//! packages and the pantry, and land near the goals. It starts from the best
//! single batches, adds the best next one until the meals are covered, then
//! swaps one batch at a time while that helps. Nothing is saved.

use std::collections::{HashMap, HashSet};

use anyhow::Result;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::catalogue::{self, BaseUnit};
use crate::goals::{self, Goals};
use crate::groceries;
use crate::pantry;
use crate::plan::{self, Batch, Plan, Refused};

/// How many meals a batch is scaled up towards.
const MEALS_A_BATCH: i64 = 4;
/// How many first batches the search starts over from, and how many rounds
/// of swaps follow each, which bounds it on a library of any size.
const STARTS: usize = 6;
const ROUNDS: usize = 8;

// What a week is judged by, all in grams of food left over: each number says
// how much waste is worth putting up with to avoid that fault.
const MEAL_SHORT: f64 = 1500.0;
const MEAL_SPARE: f64 = 250.0;
/// For missing a goal by all of it, past the 10% that counts as on target,
/// and again past the 25% that counts as near.
const GOAL_MISSED: f64 = 6000.0;
const GOAL_FAR: f64 = 30_000.0;
/// A line that points at no ingredient, whose waste nobody knows.
const UNLINKED: f64 = 60.0;
const NOT_FAVOURITE: f64 = 500.0;
const TURNED_DOWN: f64 = 100_000.0;
/// What one of something counted weighs, roughly.
const EACH_G: f64 = 100.0;

#[derive(Debug, Clone, Deserialize)]
pub struct Wish {
    /// Batches that stay as they are.
    #[serde(default)]
    pub locked: Vec<Batch>,
    #[serde(default)]
    pub prefer_favourites: bool,
    /// Recipes suggested before and not wanted, taken only when the library
    /// has no others.
    #[serde(default)]
    pub turned_down: HashSet<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Reason {
    pub recipe_id: i64,
    pub text: String,
}

/// A week as it would be, the locked batches first.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Suggestion {
    pub plan: Plan,
    /// One for each batch that was not locked.
    pub reasons: Vec<Reason>,
    /// About how many grams would be left of what the week uses.
    pub left_g: f64,
}

struct Recipe {
    id: i64,
    title: String,
    servings: i64,
    calories: f64,
    protein_g: f64,
    is_favourite: bool,
    unlinked: f64,
    /// Ingredients by their place in `Kitchen::foods`, and how much one
    /// batch takes.
    needs: Vec<(usize, f64)>,
}

struct Food {
    name: String,
    unit: BaseUnit,
    /// Package sizes, largest first.
    sizes: Vec<f64>,
    in_pantry: f64,
}

impl Food {
    /// Grams left over when `need` of it is cooked.
    fn left(&self, need: f64) -> f64 {
        if need <= 0.0 {
            return 0.0;
        }
        let bought = groceries::bought(need - self.in_pantry, &self.sizes, self.unit);
        let left = (self.in_pantry + bought - need).max(0.0);
        if self.unit == BaseUnit::Each {
            left * EACH_G
        } else {
            left
        }
    }
}

/// Everything the search looks at, read once.
struct Kitchen {
    recipes: Vec<Recipe>,
    foods: Vec<Food>,
    goals: Goals,
}

/// A recipe by its place in `Kitchen::recipes`, and its multiplier.
type Choice = (usize, i64);

impl Kitchen {
    fn read(db: &Connection) -> Result<Self> {
        let mut stock: HashMap<i64, pantry::Stock> = pantry::list(db)?
            .into_iter()
            .map(|item| (item.ingredient_id, item.is))
            .collect();
        let mut foods = Vec::new();
        let mut at = HashMap::new();
        for entry in catalogue::list(db)? {
            let stock = stock.remove(&entry.id);
            if stock.is_some_and(|s| s.staple) {
                continue;
            }
            let mut sizes: Vec<f64> = entry.is.packages.iter().map(|p| p.base_amount).collect();
            sizes.sort_by(|a, b| b.total_cmp(a));
            at.insert(entry.id, foods.len());
            foods.push(Food {
                name: entry.is.name,
                unit: entry.is.base_unit,
                sizes,
                in_pantry: stock.map_or(0.0, |s| s.base_amount),
            });
        }

        let mut query = db.prepare(
            "SELECT id, title, servings, calories, protein_g, favourite FROM recipes
             WHERE NOT queued ORDER BY id",
        )?;
        let mut recipes = query
            .query_map([], |r| {
                Ok(Recipe {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    servings: r.get(2)?,
                    calories: r.get::<_, Option<f64>>(3)?.unwrap_or(0.0),
                    protein_g: r.get::<_, Option<f64>>(4)?.unwrap_or(0.0),
                    is_favourite: r.get(5)?,
                    unlinked: 0.0,
                    needs: Vec::new(),
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let place: HashMap<i64, usize> =
            recipes.iter().enumerate().map(|(n, r)| (r.id, n)).collect();
        let mut query =
            db.prepare("SELECT recipe_id, ingredient_id, base_amount FROM recipe_ingredients")?;
        let mut rows = query.query([])?;
        while let Some(row) = rows.next()? {
            let Some(recipe) = place.get(&row.get(0)?).map(|n| &mut recipes[*n]) else {
                continue;
            };
            let Some(ingredient) = row.get::<_, Option<i64>>(1)? else {
                recipe.unlinked += 1.0;
                continue;
            };
            // A staple is in no food, and is always there.
            if let (Some(food), Some(amount)) = (at.get(&ingredient), row.get::<_, Option<f64>>(2)?)
            {
                match recipe.needs.iter_mut().find(|(f, _)| f == food) {
                    Some((_, needed)) => *needed += amount,
                    None => recipe.needs.push((*food, amount)),
                }
            }
        }
        Ok(Self {
            recipes,
            foods,
            goals: goals::read(db)?,
        })
    }

    fn needs(&self, week: &[Choice]) -> Vec<f64> {
        let mut needs = vec![0.0; self.foods.len()];
        for (recipe, multiplier) in week {
            for (food, amount) in &self.recipes[*recipe].needs {
                needs[*food] += amount * times(*multiplier);
            }
        }
        needs
    }

    /// Grams left over from a week that needs `needs`.
    fn left(&self, needs: &[f64]) -> f64 {
        self.foods
            .iter()
            .zip(needs)
            .map(|(food, need)| food.left(*need))
            .sum()
    }

    /// What there is against a week besides its leftovers.
    fn faults(&self, week: &[Choice], wish: &Wish) -> f64 {
        let (mut meals, mut calories, mut protein_g, mut faults) = (0, 0.0, 0.0, 0.0);
        for (at, multiplier) in week {
            let recipe = &self.recipes[*at];
            let makes = recipe.servings * multiplier;
            meals += makes;
            calories += times(makes) * recipe.calories;
            protein_g += times(makes) * recipe.protein_g;
            faults += UNLINKED * recipe.unlinked;
            if wish.prefer_favourites && !recipe.is_favourite {
                faults += NOT_FAVOURITE;
            }
            if wish.turned_down.contains(&recipe.id) {
                faults += TURNED_DOWN;
            }
        }
        let to_go = times(self.goals.meals_per_day * 7 - meals);
        faults += if to_go > 0.0 {
            to_go * MEAL_SHORT
        } else {
            -to_go * MEAL_SPARE
        };
        let missed = |by: f64| GOAL_MISSED * (by - 0.10).max(0.0) + GOAL_FAR * (by - 0.25).max(0.0);
        if let Some(goal) = self.goals.calories {
            faults += missed((calories / 7.0 - goal).abs() / goal);
        }
        if let Some(goal) = self.goals.protein_g {
            faults += missed((goal - protein_g / 7.0) / goal);
        }
        faults
    }

    /// The batches that best join `week`, best first, each with the whole
    /// week's cost.
    fn next(&self, week: &[Choice], wish: &Wish) -> Vec<(f64, Choice)> {
        let needs = self.needs(week);
        let before = self.left(&needs);
        let taken: HashSet<usize> = week.iter().map(|(at, _)| *at).collect();
        let mut with = week.to_vec();
        let mut found = Vec::new();
        for (at, recipe) in self.recipes.iter().enumerate() {
            if taken.contains(&at) {
                continue;
            }
            for multiplier in 1..=(MEALS_A_BATCH + recipe.servings - 1) / recipe.servings {
                // Only what the batch itself uses changes what is left.
                let change: f64 = recipe
                    .needs
                    .iter()
                    .map(|(food, amount)| {
                        let (food, was) = (&self.foods[*food], needs[*food]);
                        food.left(was + amount * times(multiplier)) - food.left(was)
                    })
                    .sum();
                with.push((at, multiplier));
                found.push((before + change + self.faults(&with, wish), (at, multiplier)));
                with.pop();
            }
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        found
    }

    fn cost(&self, week: &[Choice], wish: &Wish) -> f64 {
        self.left(&self.needs(week)) + self.faults(week, wish)
    }

    /// The batches to cook beside `locked`.
    fn fill(&self, locked: &[Choice], wish: &Wish) -> Vec<Choice> {
        let mut best = (self.cost(locked, wish), locked.to_vec());
        for (cost, first) in self.next(locked, wish).into_iter().take(STARTS) {
            let mut week = locked.to_vec();
            week.push(first);
            let mut cost = cost;
            while let Some((better, choice)) = self.next(&week, wish).first()
                && *better < cost
            {
                cost = *better;
                week.push(*choice);
            }
            for _ in 0..ROUNDS {
                let was = cost;
                for at in locked.len()..week.len() {
                    let mut others = week.clone();
                    others.remove(at);
                    if let Some((better, choice)) = self.next(&others, wish).first()
                        && *better < cost
                    {
                        cost = *better;
                        week[at] = *choice;
                    }
                }
                if cost >= was {
                    break;
                }
            }
            if cost < best.0 {
                best = (cost, week);
            }
        }
        best.1.split_off(locked.len())
    }

    /// Why the batch at `at` is in `week`, in one line.
    fn reason(&self, week: &[Choice], at: usize) -> String {
        let (recipe, multiplier) = (&self.recipes[week[at].0], week[at].1);
        // How much less is left over of a food for sharing it with `others`.
        let saved = |food: usize, amount: f64, others: &[Choice]| {
            let theirs = self.needs(others)[food];
            let food = &self.foods[food];
            if theirs <= 0.0 {
                return 0.0;
            }
            food.left(theirs) + food.left(amount) - food.left(theirs + amount)
        };
        let shared = |others: &[Choice]| -> Vec<usize> {
            let mut foods: Vec<(f64, usize)> = recipe
                .needs
                .iter()
                .filter(|(food, _)| !self.foods[*food].sizes.is_empty())
                .map(|(food, amount)| (saved(*food, amount * times(multiplier), others), *food))
                .filter(|(saved, _)| *saved > 1.0)
                .collect();
            foods.sort_by(|a, b| b.0.total_cmp(&a.0));
            foods.into_iter().map(|(_, food)| food).take(2).collect()
        };
        let names = |foods: &[usize]| {
            let names: Vec<String> = foods
                .iter()
                .map(|f| self.foods[*f].name.to_lowercase())
                .collect();
            names.join(" and ")
        };

        let earlier = shared(&week[..at]);
        let mut home: Vec<usize> = recipe.needs.iter().map(|(food, _)| *food).collect();
        home.retain(|food| self.foods[*food].in_pantry > 0.0 && !earlier.contains(food));
        home.truncate(2);
        match (earlier.is_empty(), home.is_empty()) {
            (false, true) => return format!("Uses the rest of the {}", names(&earlier)),
            (false, false) => {
                return format!(
                    "Uses the rest of the {}, and the {} you have",
                    names(&earlier),
                    names(&home)
                );
            }
            (true, false) => return format!("Uses the {} you already have", names(&home)),
            (true, true) => {}
        }
        for later in at + 1..week.len() {
            let foods = shared(&week[later..=later]);
            if !foods.is_empty() {
                let other = &self.recipes[week[later].0].title;
                return format!("Shares its {} with {other}", names(&foods));
            }
        }
        if self.goals.is_high_protein(Some(recipe.protein_g)) {
            return format!("{:.0} g protein a portion, for your goal", recipe.protein_g);
        }
        let left = self.left(&self.needs(&week[at..=at]));
        if left < 1.0 {
            "Leaves nothing over".to_string()
        } else {
            format!("Leaves only about {left:.0} g over")
        }
    }
}

#[expect(clippy::cast_precision_loss, reason = "a week's meals")]
fn times(count: i64) -> f64 {
    count as f64
}

pub fn suggest(db: &Connection, week: &str, wish: &Wish) -> Result<Result<Suggestion, Refused>> {
    let kitchen = Kitchen::read(db)?;
    let mut choices: Vec<Choice> = Vec::new();
    for batch in &wish.locked {
        let Some(at) = kitchen.recipes.iter().position(|r| r.id == batch.recipe_id) else {
            return Ok(Err(Refused::NoRecipe));
        };
        choices.push((at, batch.multiplier));
    }
    let locked = choices.len();
    choices.extend(kitchen.fill(&choices, wish));
    let batches: Vec<Batch> = choices
        .iter()
        .map(|(at, multiplier)| Batch {
            recipe_id: kitchen.recipes[*at].id,
            multiplier: *multiplier,
        })
        .collect();
    Ok(plan::preview(db, week, &batches)?.map(|plan| Suggestion {
        plan,
        reasons: (locked..choices.len())
            .map(|at| Reason {
                recipe_id: batches[at].recipe_id,
                text: kitchen.reason(&choices, at),
            })
            .collect(),
        left_g: kitchen.left(&kitchen.needs(&choices)),
    }))
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use serde_json::json;

    use super::*;
    use crate::catalogue::{Draft as NewFood, Package};
    use crate::plan::Fit;
    use crate::recipe::{Draft, sample_json};
    use crate::store;

    const WEEK: &str = "2026-12-21";

    /// Numbers that look random and are the same every run.
    struct Dice(u64);

    impl Dice {
        fn roll(&mut self, sides: usize) -> usize {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            usize::try_from(self.0 >> 33).unwrap() % sides
        }
    }

    fn food(db: &Connection, name: &str, size: f64) -> i64 {
        let draft = NewFood {
            name: name.into(),
            section_id: 5,
            base_unit: BaseUnit::G,
            aliases: Vec::new(),
            conversions: Vec::new(),
            packages: vec![Package {
                label: "pack".into(),
                base_amount: size,
            }],
        };
        catalogue::create(db, draft).unwrap().unwrap().id
    }

    fn recipe(
        db: &Connection,
        title: &str,
        servings: i64,
        protein_g: f64,
        needs: &[(f64, &str)],
    ) -> i64 {
        let mut recipe = sample_json();
        recipe["title"] = json!(title);
        recipe["servings"] = json!(servings);
        recipe["servings_max"] = json!(null);
        recipe["calories"] = json!(900);
        recipe["protein_g"] = json!(protein_g);
        let lines: Vec<_> = needs
            .iter()
            .map(|(amount, name)| json!({"quantity": amount, "unit": "g", "name": name}))
            .collect();
        recipe["groups"] = json!([{ "name": "", "ingredients": lines }]);
        let draft: Draft = serde_json::from_value(recipe).unwrap();
        store::create(db, &draft.cleaned().unwrap()).unwrap()
    }

    /// `count` made-up recipes over 40 made-up foods, and goals they can meet.
    fn library(count: usize) -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let db = store::open(&dir.path().join("meely.db")).unwrap();
        let mut dice = Dice(7);
        let names: Vec<String> = (0..40).map(|n| format!("zed{n}q")).collect();
        for name in &names {
            food(&db, name, [100.0, 250.0, 500.0, 1000.0][dice.roll(4)]);
        }
        for n in 0..count {
            let needs: Vec<(f64, &str)> = (0..6)
                .map(|at| {
                    let name = &names[(dice.roll(6) + at * 6) % 40];
                    (
                        times(i64::try_from(dice.roll(9) + 1).unwrap()) * 40.0,
                        name.as_str(),
                    )
                })
                .collect();
            let protein_g = times(i64::try_from(dice.roll(70) + 20).unwrap());
            recipe(
                &db,
                &format!("Dish {n}"),
                [1, 2, 4, 4][dice.roll(4)],
                protein_g,
                &needs,
            );
        }
        let goals = Goals {
            calories: Some(1800.0),
            protein_g: Some(140.0),
            meals_per_day: 2,
        };
        goals::save(&db, &goals).unwrap().unwrap();
        (dir, db)
    }

    fn wish(locked: &[Batch]) -> Wish {
        Wish {
            locked: locked.to_vec(),
            prefer_favourites: false,
            turned_down: HashSet::new(),
        }
    }

    #[test]
    fn a_week_wastes_less_than_chance_and_lands_near_the_goals() {
        let (_dir, db) = library(60);
        let found = suggest(&db, WEEK, &wish(&[])).unwrap().unwrap();
        assert!(found.plan.meals_covered >= found.plan.meals_needed);
        assert!(matches!(
            found.plan.calories.fit,
            Some(Fit::Good | Fit::Near)
        ));
        assert!(matches!(
            found.plan.protein_g.fit,
            Some(Fit::Good | Fit::Near)
        ));
        assert_eq!(found.reasons.len(), found.plan.batches.len());
        assert!(found.reasons.iter().all(|r| !r.text.is_empty()));
        // Nothing is kept until it is accepted.
        assert_eq!(plan::read(&db, WEEK).unwrap().batches, []);

        let kitchen = Kitchen::read(&db).unwrap();
        let mut dice = Dice(99);
        let size = found.plan.batches.len();
        let trials = 200;
        let less_waste = (0..trials)
            .filter(|_| {
                let mut week: Vec<Choice> = Vec::new();
                while week.len() < size {
                    let at = dice.roll(kitchen.recipes.len());
                    if week.iter().all(|(other, _)| *other != at) {
                        week.push((at, found.plan.batches[week.len()].batch.multiplier));
                    }
                }
                kitchen.left(&kitchen.needs(&week)) < found.left_g
            })
            .count();
        assert!(
            less_waste <= trials / 20,
            "{less_waste} of {trials} random weeks waste less"
        );
    }

    #[test]
    fn locked_batches_stay_and_what_was_turned_down_does_not_return() {
        let (_dir, db) = library(60);
        let locked = [
            Batch {
                recipe_id: 5,
                multiplier: 2,
            },
            Batch {
                recipe_id: 9,
                multiplier: 1,
            },
        ];
        let batches = |s: &Suggestion| -> Vec<Batch> {
            s.plan.batches.iter().map(|b| b.batch.clone()).collect()
        };
        let mut asked = wish(&locked);
        let first = suggest(&db, WEEK, &asked).unwrap().unwrap();
        assert_eq!(batches(&first)[..2], locked);
        assert!(!first.reasons.is_empty());
        asked.turned_down = first.reasons.iter().map(|r| r.recipe_id).collect();
        let second = suggest(&db, WEEK, &asked).unwrap().unwrap();
        assert_eq!(batches(&second)[..2], locked);
        assert!(
            second
                .reasons
                .iter()
                .all(|r| !asked.turned_down.contains(&r.recipe_id))
        );

        let gone = [Batch {
            recipe_id: 9999,
            multiplier: 1,
        }];
        assert_eq!(
            suggest(&db, WEEK, &wish(&gone)).unwrap(),
            Err(Refused::NoRecipe)
        );
    }

    #[test]
    fn a_batch_says_what_it_uses_up() {
        let (_dir, db) = library(0);
        food(&db, "Zorrel", 30.0);
        food(&db, "Zinger", 200.0);
        let garlic = food(&db, "Zarlic", 50.0);
        let stock = pantry::Stock {
            base_amount: 50.0,
            staple: false,
        };
        pantry::set(&db, garlic, stock).unwrap();
        let first = recipe(
            &db,
            "Green soup",
            4,
            70.0,
            &[(15.0, "zorrel"), (200.0, "zinger")],
        );
        recipe(
            &db,
            "Green stew",
            4,
            70.0,
            &[(15.0, "zorrel"), (20.0, "zarlic")],
        );
        food(&db, "Zread", 500.0);
        recipe(&db, "Bread", 4, 60.0, &[(500.0, "zread")]);
        let locked = [Batch {
            recipe_id: first,
            multiplier: 1,
        }];
        let found = suggest(&db, WEEK, &wish(&locked)).unwrap().unwrap();
        let why: HashMap<&str, &str> = found
            .plan
            .batches
            .iter()
            .filter_map(|b| {
                let reason = found
                    .reasons
                    .iter()
                    .find(|r| r.recipe_id == b.batch.recipe_id)?;
                Some((b.title.as_str(), reason.text.as_str()))
            })
            .collect();
        assert_eq!(
            why["Green stew"],
            "Uses the rest of the zorrel, and the zarlic you have"
        );
        assert_eq!(why["Bread"], "Leaves nothing over");
    }

    #[test]
    fn favourites_come_first_when_preferred() {
        let (_dir, db) = library(60);
        let favourites = [3, 14, 15, 26, 35, 48];
        for id in favourites {
            db.execute("UPDATE recipes SET favourite = 1 WHERE id = ?1", [id])
                .unwrap();
        }
        let count = |prefer_favourites| {
            let asked = Wish {
                prefer_favourites,
                ..wish(&[])
            };
            let found = suggest(&db, WEEK, &asked).unwrap().unwrap();
            found
                .reasons
                .iter()
                .filter(|r| favourites.contains(&r.recipe_id))
                .count()
        };
        assert!(count(true) > count(false));
    }

    #[test]
    fn three_hundred_recipes_take_under_a_second() {
        let (_dir, db) = library(300);
        let start = Instant::now();
        suggest(&db, WEEK, &wish(&[])).unwrap().unwrap();
        let took = start.elapsed().as_secs_f64();
        assert!(took < 1.0, "{took} s");
    }
}
