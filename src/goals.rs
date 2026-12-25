//! The rough daily goals recipes and weeks are held against.

use anyhow::Result;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::recipe::{Refusal, refuse};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Goals {
    /// None until set.
    pub calories: Option<f64>,
    pub protein_g: Option<f64>,
    /// How many of a day's meals are prepped.
    pub meals_per_day: i64,
}

impl Goals {
    /// Whether one portion gives its share of the day's protein, which none
    /// does before there is a goal.
    pub fn is_high_protein(&self, portion_g: Option<f64>) -> bool {
        #[expect(clippy::cast_precision_loss, reason = "a few meals a day")]
        let meals = self.meals_per_day as f64;
        match (self.protein_g, portion_g) {
            (Some(goal), Some(portion)) => portion * meals >= goal,
            _ => false,
        }
    }
}

pub fn read(db: &Connection) -> Result<Goals> {
    Ok(db.query_row(
        "SELECT calories, protein_g, meals_per_day FROM goals",
        [],
        |r| {
            Ok(Goals {
                calories: r.get(0)?,
                protein_g: r.get(1)?,
                meals_per_day: r.get(2)?,
            })
        },
    )?)
}

/// Keeps `goals`, or says why they cannot be.
pub fn save(db: &Connection, goals: &Goals) -> Result<Result<(), Refusal>> {
    for (field, name, goal) in [
        ("calories", "Calories", goals.calories),
        ("protein_g", "Protein", goals.protein_g),
    ] {
        if goal.is_some_and(|g| g <= 0.0) {
            return Ok(Err(refuse(
                field,
                format!("{name} a day has to be more than 0."),
            )));
        }
    }
    if !(1..=6).contains(&goals.meals_per_day) {
        return Ok(Err(refuse(
            "meals_per_day",
            "Prep between 1 and 6 meals a day.",
        )));
    }
    db.execute(
        "UPDATE goals SET calories = ?1, protein_g = ?2, meals_per_day = ?3",
        params![goals.calories, goals.protein_g, goals.meals_per_day],
    )?;
    Ok(Ok(()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store;

    #[test]
    fn a_portion_is_high_protein_from_its_share_of_the_goal() {
        let goals = |protein_g, meals_per_day| Goals {
            calories: None,
            protein_g,
            meals_per_day,
        };
        for (goals, portion, expected) in [
            (goals(Some(150.0), 2), Some(75.0), true),
            (goals(Some(150.0), 2), Some(74.9), false),
            (goals(Some(150.0), 3), Some(50.0), true),
            (goals(Some(150.0), 2), None, false),
            (goals(None, 2), Some(200.0), false),
        ] {
            assert_eq!(
                goals.is_high_protein(portion),
                expected,
                "{goals:?} {portion:?}"
            );
        }
    }

    #[test]
    fn goals_are_kept_and_impossible_ones_refused() {
        let dir = tempfile::tempdir().unwrap();
        let db = store::open(&dir.path().join("meely.db")).unwrap();
        let unset = read(&db).unwrap();
        assert_eq!((unset.protein_g, unset.meals_per_day), (None, 2));
        let goals = Goals {
            calories: Some(2200.0),
            protein_g: Some(150.0),
            meals_per_day: 3,
        };
        save(&db, &goals).unwrap().unwrap();
        for wrong in [
            Goals {
                calories: Some(0.0),
                ..goals.clone()
            },
            Goals {
                protein_g: Some(-1.0),
                ..goals.clone()
            },
            Goals {
                meals_per_day: 0,
                ..goals.clone()
            },
        ] {
            save(&db, &wrong).unwrap().unwrap_err();
        }
        assert_eq!(read(&db).unwrap(), goals);
    }
}
