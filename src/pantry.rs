//! What is at home, in each ingredient's base unit. A staple is always
//! there, so nothing is ever counted against it.

use anyhow::Result;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Stock {
    pub base_amount: f64,
    pub staple: bool,
}

/// An ingredient the pantry keeps.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Item {
    pub ingredient_id: i64,
    #[serde(flatten)]
    pub is: Stock,
}

pub fn list(db: &Connection) -> Result<Vec<Item>> {
    let mut query = db.prepare("SELECT ingredient_id, base_amount, staple FROM pantry")?;
    let items = query
        .query_map([], |r| {
            Ok(Item {
                ingredient_id: r.get(0)?,
                is: Stock {
                    base_amount: r.get(1)?,
                    staple: r.get(2)?,
                },
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(items)
}

/// Makes `stock` all there is of an ingredient. False when the catalogue has
/// no such ingredient, or the amount is less than nothing.
pub fn set(db: &Connection, ingredient_id: i64, stock: Stock) -> Result<bool> {
    if stock.base_amount < 0.0 {
        return Ok(false);
    }
    Ok(db.execute(
        "INSERT INTO pantry (ingredient_id, base_amount, staple)
         SELECT id, ?2, ?3 FROM ingredients WHERE id = ?1
         ON CONFLICT (ingredient_id) DO UPDATE
         SET base_amount = excluded.base_amount, staple = excluded.staple",
        params![ingredient_id, stock.base_amount, stock.staple],
    )? > 0)
}

pub fn remove(db: &Connection, ingredient_id: i64) -> Result<()> {
    db.execute(
        "DELETE FROM pantry WHERE ingredient_id = ?1",
        [ingredient_id],
    )?;
    Ok(())
}
