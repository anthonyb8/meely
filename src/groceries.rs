//! What to buy for a week: what its batches need, less the pantry, rounded
//! up to the packages it is sold in.

use std::collections::{BTreeMap, HashMap, HashSet};

use anyhow::Result;
use rusqlite::{Connection, params};
use serde::Serialize;

use crate::catalogue::{self, BaseUnit, Package};
use crate::pantry;
use crate::plan::{self, Use};

/// Amounts closer than this are the same, whatever the arithmetic did.
const HAIR: f64 = 1e-6;

/// So many of one package, or, with no package known, an amount as it is.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Pick {
    /// None when the ingredient has no package.
    pub label: Option<String>,
    pub count: i64,
    pub base_amount: f64,
}

/// An ingredient to buy.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Item {
    /// Names the line when it is ticked.
    pub key: String,
    pub ingredient_id: i64,
    pub name: String,
    pub section_id: i64,
    pub base_unit: BaseUnit,
    pub uses: Vec<Use>,
    pub in_pantry: f64,
    pub buy: Vec<Pick>,
    /// What is left of it once the week is cooked.
    pub left: f64,
    pub ticked: bool,
}

/// A line with no amount to work out, as its recipes write it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Written {
    pub key: String,
    pub text: String,
    pub uses: Vec<Use>,
    pub ticked: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Groceries {
    pub week: String,
    /// A cooked week has nothing left to buy.
    pub is_cooked: bool,
    pub is_planned: bool,
    /// In store order, then by name.
    pub items: Vec<Item>,
    pub written: Vec<Written>,
}

/// The packages that cover `need`: as few as can be, then with the least
/// left over. With none to choose from it is the amount itself, whole for
/// what is counted.
pub fn buy(need: f64, packages: &[Package], unit: BaseUnit) -> Vec<Pick> {
    if need <= HAIR {
        return Vec::new();
    }
    let mut packages: Vec<&Package> = packages.iter().collect();
    packages.sort_by(|a, b| b.base_amount.total_cmp(&a.base_amount));
    let sizes: Vec<f64> = packages.iter().map(|p| p.base_amount).collect();
    if sizes.is_empty() {
        return vec![Pick {
            label: None,
            count: 1,
            base_amount: bought(need, &sizes, unit),
        }];
    }
    counts(need, &sizes)
        .into_iter()
        .zip(packages)
        .filter(|(count, _)| *count > 0)
        .map(|(count, package)| Pick {
            label: Some(package.label.clone()),
            count,
            base_amount: package.base_amount,
        })
        .collect()
}

/// How much `buy` comes to for packages of `sizes`, largest first.
pub fn bought(need: f64, sizes: &[f64], unit: BaseUnit) -> f64 {
    if need <= HAIR {
        0.0
    } else if !sizes.is_empty() {
        #[expect(clippy::cast_precision_loss, reason = "a week's packages")]
        let sum = |(count, size): (i64, &f64)| count as f64 * size;
        counts(need, sizes).into_iter().zip(sizes).map(sum).sum()
    } else if unit == BaseUnit::Each {
        (need - HAIR).ceil()
    } else {
        need
    }
}

/// How many of each of `sizes`, largest first and at least one, to buy.
fn counts(need: f64, sizes: &[f64]) -> Vec<i64> {
    #[expect(clippy::cast_possible_truncation, reason = "a week's packages")]
    let fewest = ((need - HAIR) / sizes[0]).ceil() as i64;
    if sizes.len() == 1 {
        return vec![fewest];
    }
    let mut best = (f64::INFINITY, Vec::new());
    fill(need, fewest, sizes, &mut Vec::new(), &mut best);
    best.1
}

/// Tries every way to make up `need` with exactly `left` packages of
/// `sizes`, largest first, and keeps the one that buys least.
fn fill(need: f64, left: i64, sizes: &[f64], counts: &mut Vec<i64>, best: &mut (f64, Vec<i64>)) {
    let Some((size, smaller)) = sizes.split_first() else {
        let over = -need;
        if left == 0 && over >= -HAIR && over < best.0 - HAIR {
            *best = (over, counts.clone());
        }
        return;
    };
    for count in (0..=left).rev() {
        #[expect(clippy::cast_precision_loss, reason = "a week's packages")]
        let (still, room) = (
            need - count as f64 * size,
            (left - count) as f64 * smaller.first().unwrap_or(&0.0),
        );
        // Fewer of this size can no longer cover the need.
        if room < still - HAIR {
            break;
        }
        counts.push(count);
        fill(still, left - count, smaller, counts, best);
        counts.pop();
    }
}

/// How much `picks` come to.
pub fn amount(picks: &[Pick]) -> f64 {
    #[expect(clippy::cast_precision_loss, reason = "a week's packages")]
    picks.iter().map(|p| p.count as f64 * p.base_amount).sum()
}

pub fn list(db: &Connection, week: &str) -> Result<Groceries> {
    let planned = plan::read(db, week)?;
    let mut groceries = Groceries {
        week: week.to_string(),
        is_cooked: planned.cooked_at.is_some(),
        is_planned: !planned.batches.is_empty(),
        items: Vec::new(),
        written: Vec::new(),
    };
    if groceries.is_cooked {
        return Ok(groceries);
    }
    let ticked = ticks(db, week)?;
    let stock: HashMap<i64, pantry::Stock> = pantry::list(db)?
        .into_iter()
        .map(|item| (item.ingredient_id, item.is))
        .collect();
    let mut needed: BTreeMap<i64, Vec<Use>> = BTreeMap::new();
    for used in plan::uses(db, week)? {
        let have = used.ingredient_id.and_then(|id| stock.get(&id));
        match (used.ingredient_id, used.base_amount) {
            _ if have.is_some_and(|s| s.staple) => {}
            (Some(id), Some(_)) => needed.entry(id).or_default().push(used),
            _ => {
                let key = format!("line:{}", used.text);
                if let Some(line) = groceries.written.iter_mut().find(|w| w.key == key) {
                    line.uses.push(used);
                } else {
                    groceries.written.push(Written {
                        ticked: ticked.contains(&key),
                        key,
                        text: used.text.clone(),
                        uses: vec![used],
                    });
                }
            }
        }
    }
    for entry in catalogue::list(db)? {
        let Some(uses) = needed.remove(&entry.id) else {
            continue;
        };
        let need: f64 = uses.iter().filter_map(|u| u.base_amount).sum();
        let in_pantry = stock.get(&entry.id).map_or(0.0, |s| s.base_amount);
        let picks = buy(need - in_pantry, &entry.is.packages, entry.is.base_unit);
        if picks.is_empty() {
            continue;
        }
        let key = format!("ingredient:{}", entry.id);
        groceries.items.push(Item {
            ticked: ticked.contains(&key),
            key,
            ingredient_id: entry.id,
            name: entry.is.name,
            section_id: entry.is.section_id,
            base_unit: entry.is.base_unit,
            uses,
            in_pantry,
            left: (in_pantry + amount(&picks) - need).max(0.0),
            buy: picks,
        });
    }
    Ok(groceries)
}

fn ticks(db: &Connection, week: &str) -> Result<HashSet<String>> {
    let mut query = db.prepare(
        "SELECT t.line FROM grocery_ticks t JOIN plans p ON p.id = t.plan_id WHERE p.week_start = ?1",
    )?;
    let found = query
        .query_map([week], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(found)
}

/// Ticks the line named `key` off, or takes its tick away.
pub fn tick(db: &Connection, week: &str, key: &str, ticked: bool) -> Result<()> {
    db.execute(
        if ticked {
            "INSERT INTO grocery_ticks (plan_id, line) SELECT id, ?2 FROM plans WHERE week_start = ?1
             ON CONFLICT DO NOTHING"
        } else {
            "DELETE FROM grocery_ticks WHERE line = ?2
             AND plan_id = (SELECT id FROM plans WHERE week_start = ?1)"
        },
        params![week, key],
    )?;
    Ok(())
}

/// Adds what the ticked ingredients come to in packages to the pantry, which
/// then covers them, so they leave the list.
pub fn put_away(db: &Connection, week: &str) -> Result<()> {
    let tx = db.unchecked_transaction()?;
    for item in list(&tx, week)?.items.iter().filter(|item| item.ticked) {
        let stock = pantry::Stock {
            base_amount: item.in_pantry + amount(&item.buy),
            staple: false,
        };
        pantry::set(&tx, item.ingredient_id, stock)?;
        tick(&tx, week, &item.key, false)?;
    }
    Ok(tx.commit()?)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::plan::Batch;
    use crate::recipe::{Draft, sample_json};
    use crate::store;

    const WEEK: &str = "2026-12-21";

    #[test]
    fn as_few_packages_as_can_be_then_the_least_left_over() {
        let sizes = |sizes: &[f64]| -> Vec<Package> {
            let of = |size: &f64| Package {
                label: format!("{size}"),
                base_amount: *size,
            };
            sizes.iter().map(of).collect()
        };
        let bought = |need, of: &[f64]| -> Vec<(i64, f64)> {
            let picks = buy(need, &sizes(of), BaseUnit::G);
            picks.iter().map(|p| (p.count, p.base_amount)).collect()
        };
        assert_eq!(bought(285.0, &[907.0]), [(1, 907.0)]);
        assert_eq!(bought(400.0, &[500.0, 1000.0]), [(1, 500.0)]);
        assert_eq!(bought(1000.0, &[500.0]), [(2, 500.0)]);
        // One bag beats three packs that would waste less.
        assert_eq!(bought(700.0, &[250.0, 1000.0]), [(1, 1000.0)]);
        // Two either way: the pair with less left over.
        assert_eq!(
            bought(1400.0, &[250.0, 500.0, 1000.0]),
            [(1, 1000.0), (1, 500.0)]
        );
        assert_eq!(bought(0.0, &[500.0]), []);
        assert_eq!(bought(800.0, &[]), [(1, 800.0)]);
        assert!((amount(&buy(2.5, &[], BaseUnit::Each)) - 3.0).abs() < HAIR);
    }

    struct Kitchen {
        _dir: tempfile::TempDir,
        db: Connection,
    }

    impl Kitchen {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let db = store::open(&dir.path().join("meely.db")).unwrap();
            Self { _dir: dir, db }
        }

        fn cooks(&self, lines: &[(f64, &str, &str)]) -> Batch {
            let mut recipe = sample_json();
            let lines: Vec<_> = lines
                .iter()
                .map(|(quantity, unit, name)| json!({"quantity": quantity, "unit": unit, "name": name}))
                .collect();
            recipe["groups"] = json!([{ "name": "", "ingredients": lines }]);
            let draft: Draft = serde_json::from_value(recipe).unwrap();
            Batch {
                recipe_id: store::create(&self.db, &draft.cleaned().unwrap()).unwrap(),
                multiplier: 1,
            }
        }

        fn has(&self, name: &str, base_amount: f64, staple: bool) {
            let all = catalogue::list(&self.db).unwrap();
            let id = all.iter().find(|e| e.is.name == name).unwrap().id;
            let stock = pantry::Stock {
                base_amount,
                staple,
            };
            assert!(pantry::set(&self.db, id, stock).unwrap());
        }

        fn sold(&self, name: &str, label: &str, base_amount: f64) {
            let all = catalogue::list(&self.db).unwrap();
            let entry = all.into_iter().find(|e| e.is.name == name).unwrap();
            let mut draft = entry.is;
            draft.packages = vec![Package {
                label: label.into(),
                base_amount,
            }];
            catalogue::update(&self.db, entry.id, draft)
                .unwrap()
                .unwrap()
                .unwrap();
        }

        fn list(&self) -> Groceries {
            list(&self.db, WEEK).unwrap()
        }
    }

    #[test]
    fn two_recipes_and_the_pantry_make_one_line() {
        let k = Kitchen::new();
        k.sold("Basmati Rice", "2 lb bag", 907.0);
        let bowls = k.cooks(&[(1.0, "cup", "basmati rice"), (1.0, "tsp", "salt")]);
        let curry = k.cooks(&[(300.0, "g", "basmati rice"), (1.0, "handful", "zzz leaves")]);
        k.has("Basmati Rice", 200.0, false);
        k.has("Salt", 0.0, true);
        plan::save(&k.db, WEEK, &[bowls, curry]).unwrap().unwrap();

        let groceries = k.list();
        let names: Vec<&str> = groceries.items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["Basmati Rice"], "salt is a staple");
        let rice = &groceries.items[0];
        assert_eq!(
            rice.buy,
            [Pick {
                label: Some("2 lb bag".into()),
                count: 1,
                base_amount: 907.0
            }]
        );
        assert_eq!(rice.uses.len(), 2);
        assert!((rice.left - 622.0).abs() < HAIR);
        let written: Vec<&str> = groceries.written.iter().map(|w| w.text.as_str()).collect();
        assert_eq!(written, ["1 handful zzz leaves"]);
    }

    #[test]
    fn ticks_last_until_the_plan_changes_or_the_shopping_is_put_away() {
        let k = Kitchen::new();
        k.sold("Basmati Rice", "2 lb bag", 907.0);
        let batch = k.cooks(&[(300.0, "g", "basmati rice"), (1.0, "handful", "zzz leaves")]);
        let batches = [batch];
        plan::save(&k.db, WEEK, &batches).unwrap().unwrap();
        let tick_all = || {
            let g = k.list();
            for key in g
                .items
                .iter()
                .map(|i| &i.key)
                .chain(g.written.iter().map(|w| &w.key))
            {
                tick(&k.db, WEEK, key, true).unwrap();
            }
        };
        tick_all();
        assert!(k.list().items[0].ticked && k.list().written[0].ticked);
        plan::save(&k.db, WEEK, &batches).unwrap().unwrap();
        assert!(!k.list().items[0].ticked && !k.list().written[0].ticked);

        put_away(&k.db, WEEK).unwrap();
        assert_eq!(k.list().items.len(), 1, "nothing was ticked");
        tick_all();
        put_away(&k.db, WEEK).unwrap();
        put_away(&k.db, WEEK).unwrap();
        assert_eq!(k.list().items, []);
        let held = pantry::list(&k.db).unwrap();
        assert!((held[0].is.base_amount - 907.0).abs() < HAIR);

        plan::cook(&k.db, WEEK).unwrap().unwrap();
        assert!(k.list().is_cooked && k.list().written.is_empty());
    }
}
