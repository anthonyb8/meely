//! What meely keeps, in one SQLite file, and the migrations that bring an
//! older file up to the version this meely reads. The file's version is its
//! `PRAGMA user_version`: the number of migrations applied to it.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};

use crate::catalogue::{self, Line, Names};
use crate::goals;
use crate::recipe::{
    Clean, Group, Ingredient, Macros, Photo, Platform, Recipe, Summary, Tip, TipKind, Video,
};

/// Each entry takes the database from the version before it to its own.
const MIGRATIONS: &[&str] = &[
    // 1: the recipe library. Every row a recipe owns goes with it. `books`,
    // `book_id` and `page` stay empty until a book is imported (ANB-194).
    "
    CREATE TABLE books (
        id INTEGER PRIMARY KEY,
        title TEXT NOT NULL,
        author TEXT,
        file_name TEXT NOT NULL,
        imported_at INTEGER NOT NULL
    );
    CREATE TABLE recipes (
        id INTEGER PRIMARY KEY,
        book_id INTEGER REFERENCES books(id) ON DELETE SET NULL,
        page INTEGER,
        title TEXT NOT NULL,
        description TEXT NOT NULL,
        servings INTEGER NOT NULL CHECK (servings >= 1),
        servings_max INTEGER,
        serving_label TEXT,
        calories REAL,
        protein_g REAL,
        carbs_g REAL,
        fat_g REAL,
        favourite INTEGER NOT NULL DEFAULT 0,
        created_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL
    );
    CREATE TABLE ingredient_groups (
        id INTEGER PRIMARY KEY,
        recipe_id INTEGER NOT NULL REFERENCES recipes(id) ON DELETE CASCADE,
        position INTEGER NOT NULL,
        name TEXT NOT NULL
    );
    CREATE INDEX ingredient_groups_recipe ON ingredient_groups(recipe_id);
    CREATE TABLE recipe_ingredients (
        id INTEGER PRIMARY KEY,
        recipe_id INTEGER NOT NULL REFERENCES recipes(id) ON DELETE CASCADE,
        group_id INTEGER REFERENCES ingredient_groups(id) ON DELETE CASCADE,
        position INTEGER NOT NULL,
        ingredient_id INTEGER,
        quantity REAL,
        quantity_max REAL,
        unit TEXT NOT NULL,
        grams REAL,
        name TEXT NOT NULL,
        preparation TEXT NOT NULL,
        note TEXT NOT NULL,
        optional INTEGER NOT NULL DEFAULT 0,
        source_text TEXT NOT NULL
    );
    CREATE INDEX recipe_ingredients_recipe ON recipe_ingredients(recipe_id);
    CREATE TABLE recipe_steps (
        id INTEGER PRIMARY KEY,
        recipe_id INTEGER NOT NULL REFERENCES recipes(id) ON DELETE CASCADE,
        position INTEGER NOT NULL,
        text TEXT NOT NULL
    );
    CREATE INDEX recipe_steps_recipe ON recipe_steps(recipe_id);
    CREATE TABLE recipe_tips (
        id INTEGER PRIMARY KEY,
        recipe_id INTEGER NOT NULL REFERENCES recipes(id) ON DELETE CASCADE,
        position INTEGER NOT NULL,
        kind TEXT NOT NULL CHECK (kind IN ('tip', 'cooking_note')),
        text TEXT NOT NULL
    );
    CREATE INDEX recipe_tips_recipe ON recipe_tips(recipe_id);
    CREATE TABLE recipe_videos (
        id INTEGER PRIMARY KEY,
        recipe_id INTEGER NOT NULL REFERENCES recipes(id) ON DELETE CASCADE,
        platform TEXT NOT NULL CHECK (platform IN ('youtube', 'tiktok', 'instagram')),
        url TEXT NOT NULL
    );
    CREATE INDEX recipe_videos_recipe ON recipe_videos(recipe_id);
    CREATE TABLE recipe_photos (
        id INTEGER PRIMARY KEY,
        recipe_id INTEGER NOT NULL REFERENCES recipes(id) ON DELETE CASCADE,
        position INTEGER NOT NULL,
        file TEXT NOT NULL,
        width INTEGER NOT NULL,
        height INTEGER NOT NULL,
        is_cover INTEGER NOT NULL DEFAULT 0
    );
    CREATE INDEX recipe_photos_recipe ON recipe_photos(recipe_id);
    CREATE INDEX recipe_photos_file ON recipe_photos(file);
    CREATE TABLE tags (
        id INTEGER PRIMARY KEY,
        name TEXT NOT NULL UNIQUE
    );
    CREATE TABLE recipe_tags (
        recipe_id INTEGER NOT NULL REFERENCES recipes(id) ON DELETE CASCADE,
        tag_id INTEGER NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
        PRIMARY KEY (recipe_id, tag_id)
    );
    CREATE INDEX recipe_tags_tag ON recipe_tags(tag_id);
    ",
    // 2: the ingredient catalogue, seeded with common groceries. Weights of a
    // spoon, a can or a whole vegetable are round figures to start from. A
    // line's `grams` becomes `base_amount`, since an ingredient may be counted
    // in ml or each, and its table is rebuilt because SQLite adds no foreign
    // key to a column that exists.
    "
    CREATE TABLE store_sections (
        id INTEGER PRIMARY KEY,
        name TEXT NOT NULL UNIQUE,
        position INTEGER NOT NULL
    );
    INSERT INTO store_sections (id, name, position) VALUES
        (1, 'Meats', 1),
        (2, 'Dairy', 2),
        (3, 'Produce', 3),
        (4, 'Spices & Seasonings', 4),
        (5, 'Pantry', 5),
        (6, 'Noodles & Pasta', 6),
        (7, 'Other', 7);
    CREATE TABLE ingredients (
        id INTEGER PRIMARY KEY,
        name TEXT NOT NULL UNIQUE COLLATE NOCASE,
        store_section_id INTEGER NOT NULL REFERENCES store_sections(id),
        base_unit TEXT NOT NULL CHECK (base_unit IN ('g', 'ml', 'each'))
    );
    CREATE TABLE ingredient_aliases (
        id INTEGER PRIMARY KEY,
        ingredient_id INTEGER NOT NULL REFERENCES ingredients(id) ON DELETE CASCADE,
        alias TEXT NOT NULL UNIQUE COLLATE NOCASE
    );
    CREATE INDEX ingredient_aliases_ingredient ON ingredient_aliases(ingredient_id);
    CREATE TABLE ingredient_conversions (
        ingredient_id INTEGER NOT NULL REFERENCES ingredients(id) ON DELETE CASCADE,
        unit TEXT NOT NULL,
        base_amount REAL NOT NULL CHECK (base_amount > 0),
        PRIMARY KEY (ingredient_id, unit)
    );
    CREATE TABLE ingredient_packages (
        id INTEGER PRIMARY KEY,
        ingredient_id INTEGER NOT NULL REFERENCES ingredients(id) ON DELETE CASCADE,
        label TEXT NOT NULL,
        base_amount REAL NOT NULL CHECK (base_amount > 0)
    );
    CREATE INDEX ingredient_packages_ingredient ON ingredient_packages(ingredient_id);

    CREATE TABLE linked_ingredients (
        id INTEGER PRIMARY KEY,
        recipe_id INTEGER NOT NULL REFERENCES recipes(id) ON DELETE CASCADE,
        group_id INTEGER REFERENCES ingredient_groups(id) ON DELETE CASCADE,
        position INTEGER NOT NULL,
        ingredient_id INTEGER REFERENCES ingredients(id) ON DELETE SET NULL,
        quantity REAL,
        quantity_max REAL,
        unit TEXT NOT NULL,
        base_amount REAL,
        name TEXT NOT NULL,
        preparation TEXT NOT NULL,
        note TEXT NOT NULL,
        optional INTEGER NOT NULL DEFAULT 0,
        source_text TEXT NOT NULL
    );
    INSERT INTO linked_ingredients (id, recipe_id, group_id, position, quantity, quantity_max,
                                    unit, name, preparation, note, optional, source_text)
        SELECT id, recipe_id, group_id, position, quantity, quantity_max,
               unit, name, preparation, note, optional, source_text FROM recipe_ingredients;
    DROP TABLE recipe_ingredients;
    ALTER TABLE linked_ingredients RENAME TO recipe_ingredients;
    CREATE INDEX recipe_ingredients_recipe ON recipe_ingredients(recipe_id);
    CREATE INDEX recipe_ingredients_ingredient ON recipe_ingredients(ingredient_id);

    INSERT INTO ingredients (id, name, store_section_id, base_unit) VALUES
        (1, 'Chicken Breast', 1, 'g'), (2, 'Top Sirloin Beef', 1, 'g'),
        (3, 'Chicken Thighs', 1, 'g'), (4, 'Lean Ground Beef', 1, 'g'), (5, 'Shrimp', 1, 'g'),
        (6, 'Salmon', 1, 'g'), (7, 'Reduced Fat Butter', 2, 'g'), (8, 'Butter', 2, 'g'),
        (9, 'Cream Cheese', 2, 'g'), (10, 'Light Cream Cheese', 2, 'g'),
        (11, '1% Milk', 2, 'ml'), (12, 'Skimmed Milk', 2, 'ml'), (13, 'Cottage Cheese', 2, 'g'),
        (14, 'Parmesan Cheese', 2, 'g'), (15, 'Low Fat Cheddar Cheese', 2, 'g'),
        (16, 'Feta Cheese', 2, 'g'), (17, 'Mozzarella Cheese', 2, 'g'),
        (18, 'Greek Yogurt', 2, 'g'), (19, 'Eggs', 2, 'each'), (20, 'White Onion', 3, 'g'),
        (21, 'Garlic', 3, 'g'), (22, 'White Potatoes', 3, 'g'), (23, 'Tomato', 3, 'g'),
        (24, 'Parsley', 3, 'g'), (25, 'Green Onion', 3, 'g'), (26, 'Lemon', 3, 'each'),
        (27, 'Bell Pepper', 3, 'g'), (28, 'Red Onion', 3, 'g'), (29, 'Cucumber', 3, 'g'),
        (30, 'Cilantro', 3, 'g'), (31, 'Carrot', 3, 'g'), (32, 'Lime', 3, 'each'),
        (33, 'Ginger', 3, 'g'), (34, 'Cherry Tomatoes', 3, 'g'), (35, 'Broccoli', 3, 'g'),
        (36, 'Spinach', 3, 'g'), (37, 'Salt', 4, 'g'), (38, 'Paprika', 4, 'g'),
        (39, 'Garlic Powder', 4, 'g'), (40, 'Black Pepper', 4, 'g'),
        (41, 'Smoked Paprika', 4, 'g'), (42, 'Chilli Flakes', 4, 'g'), (43, 'Cumin', 4, 'g'),
        (44, 'Onion Powder', 4, 'g'), (45, 'Dried Parsley', 4, 'g'),
        (46, 'Dried Basil', 4, 'g'), (47, 'Chilli Powder', 4, 'g'),
        (48, 'Garam Masala', 4, 'g'), (49, 'Thyme', 4, 'g'), (50, 'Oregano', 4, 'g'),
        (51, 'Sumac', 4, 'g'), (52, 'Chipotle Chilli Flakes', 4, 'g'),
        (53, 'Korean Red Pepper Flakes', 4, 'g'), (54, 'Honey', 5, 'g'),
        (55, 'Dark Soy Sauce', 5, 'ml'), (56, 'Light Soy Sauce', 5, 'ml'),
        (57, 'Reduced Sugar Ketchup', 5, 'g'), (58, 'Basmati Rice', 5, 'g'),
        (59, 'Rice Vinegar', 5, 'ml'), (60, 'Chipotle Paste', 5, 'g'),
        (61, 'Oyster Sauce', 5, 'g'), (62, 'Gochujang', 5, 'g'), (63, 'Black Beans', 5, 'g'),
        (64, 'Mustard', 5, 'g'), (65, 'Chilli Garlic Paste', 5, 'g'),
        (66, 'Tamarind Paste', 5, 'g'), (67, 'Jasmine Rice', 5, 'g'),
        (68, 'Sugar Free BBQ Sauce', 5, 'g'), (69, 'Chopped Tomatoes', 5, 'g'),
        (70, 'Tomato Paste', 5, 'g'), (71, 'Macaroni', 6, 'g'), (72, 'Penne', 6, 'g'),
        (73, 'Linguine', 6, 'g'), (74, 'Rice Noodles', 6, 'g'), (75, 'Spaghetti', 6, 'g'),
        (76, 'Fettuccine', 6, 'g'), (77, 'Egg Noodles', 6, 'g'), (78, 'Sesame Seeds', 7, 'g'),
        (79, 'Cashew Nuts', 7, 'g'), (80, 'Baking Soda', 7, 'g'), (81, 'Baking Powder', 7, 'g'),
        (82, 'Olive Oil', 7, 'ml'), (83, 'Peanut Butter', 7, 'g'), (84, 'Plain Flour', 7, 'g');
    INSERT INTO ingredient_aliases (ingredient_id, alias) VALUES
        (1, 'Chicken Breast Fillet'), (1, 'Raw Chicken Breast'), (1, 'Skinless Chicken Breast'),
        (2, 'Topside Beef'), (2, 'Sirloin Steak'), (2, 'Beef Topside'),
        (3, 'Boneless Skinless Chicken Thighs'), (3, 'Raw Chicken Thighs'),
        (4, '95% Lean Ground Beef'), (4, 'Ground Beef'), (4, 'Beef Mince'),
        (4, 'Lean Beef Mince'), (5, 'Prawns'), (5, 'King Prawns'), (5, 'Raw Shrimp'),
        (6, 'Salmon Fillet'), (7, 'Light Butter'), (8, 'Unsalted Butter'),
        (10, '50% Fat Cream Cheese'), (10, 'Low Fat Cream Cheese'), (11, 'Low Fat Milk'),
        (12, 'Skim Milk'), (13, 'Low Fat Cottage Cheese'), (14, 'Parmesan'),
        (14, 'Grated Parmesan'), (15, 'Low Fat Cheddar'), (15, 'Reduced Fat Cheddar'),
        (16, 'Feta'), (17, 'Mozzarella'), (17, 'Low Fat Mozzarella'), (18, '0% Greek Yogurt'),
        (18, 'Fat Free Greek Yogurt'), (19, 'Whole Eggs'), (19, 'Large Eggs'), (20, 'Onion'),
        (20, 'Brown Onion'), (20, 'Yellow Onion'), (21, 'Garlic Cloves'), (21, 'Minced Garlic'),
        (21, 'Garlic Paste'), (22, 'Potatoes'), (23, 'Fresh Tomatoes'), (24, 'Fresh Parsley'),
        (25, 'Scallion'), (25, 'Spring Onion'), (27, 'Red Bell Pepper'),
        (27, 'Green Bell Pepper'), (27, 'Yellow Bell Pepper'), (30, 'Coriander'),
        (30, 'Fresh Coriander'), (30, 'Fresh Cilantro'), (33, 'Ginger Paste'),
        (33, 'Fresh Ginger'), (33, 'Minced Ginger'), (35, 'Broccoli Florets'),
        (36, 'Baby Spinach'), (36, 'Fresh Spinach'), (37, 'Sea Salt'), (37, 'Himalayan Salt'),
        (39, 'Garlic Granules'), (40, 'Pepper'), (40, 'Ground Black Pepper'),
        (42, 'Chili Flakes'), (42, 'Red Pepper Flakes'), (43, 'Ground Cumin'),
        (43, 'Cumin Powder'), (44, 'Onion Granules'), (45, 'Dried Parsley Flakes'),
        (47, 'Chili Powder'), (49, 'Dried Thyme'), (50, 'Dried Oregano'),
        (52, 'Chipotle Flakes'), (53, 'Gochugaru'), (56, 'Soy Sauce'),
        (56, 'Low Sodium Soy Sauce'), (57, 'Low Sugar Ketchup'), (57, 'Ketchup'),
        (58, 'Uncooked Basmati Rice'), (59, 'Rice Wine Vinegar'), (62, 'Gochujang Paste'),
        (63, 'Canned Black Beans'), (64, 'Dijon Mustard'), (65, 'Chili Garlic Paste'),
        (65, 'Chilli Garlic Sauce'), (67, 'Uncooked Jasmine Rice'), (68, 'BBQ Sauce'),
        (69, 'Canned Chopped Tomatoes'), (69, 'Tinned Tomatoes'), (70, 'Tomato Puree'),
        (71, 'Macaroni Pasta'), (72, 'Penne Pasta'), (79, 'Cashews'),
        (80, 'Bicarbonate of Soda'), (82, 'Extra Virgin Olive Oil'), (84, 'All Purpose Flour'),
        (84, 'Flour');
    INSERT INTO ingredient_conversions (ingredient_id, unit, base_amount) VALUES
        (7, 'tbsp', 14), (8, 'tbsp', 14), (9, 'tbsp', 15), (10, 'tbsp', 15), (11, 'g', 0.97),
        (12, 'g', 0.97), (13, 'cup', 225), (14, 'tbsp', 5), (15, 'cup', 113), (16, 'cup', 150),
        (17, 'cup', 113), (18, 'tbsp', 17), (19, 'g', 0.02), (20, 'each', 150), (21, 'each', 5),
        (21, 'clove', 5), (21, 'tsp', 5), (22, 'each', 200), (23, 'each', 120), (24, 'tbsp', 4),
        (24, 'bunch', 50), (24, 'handful', 10), (25, 'each', 15), (26, 'g', 0.01),
        (27, 'each', 150), (28, 'each', 150), (29, 'each', 300), (30, 'tbsp', 4),
        (30, 'bunch', 30), (30, 'handful', 10), (31, 'each', 60), (32, 'g', 0.015),
        (33, 'tsp', 5), (34, 'each', 15), (35, 'each', 350), (36, 'handful', 30),
        (36, 'cup', 30), (37, 'tsp', 6), (38, 'tsp', 2.3), (39, 'tsp', 3.1), (40, 'tsp', 2.3),
        (41, 'tsp', 2.3), (42, 'tsp', 1.8), (43, 'tsp', 2.1), (44, 'tsp', 2.4),
        (45, 'tsp', 0.5), (46, 'tsp', 0.7), (47, 'tsp', 2.7), (48, 'tsp', 2), (49, 'tsp', 1),
        (50, 'tsp', 1), (51, 'tsp', 2.5), (52, 'tsp', 1.8), (53, 'tsp', 2), (54, 'tbsp', 21),
        (55, 'g', 0.85), (56, 'g', 0.85), (57, 'tbsp', 17), (58, 'cup', 185),
        (58, 'g cooked', 0.37), (59, 'g', 1), (60, 'tbsp', 16), (61, 'tbsp', 18),
        (62, 'tbsp', 20), (63, 'cup', 170), (63, 'can', 240), (64, 'tbsp', 15),
        (65, 'tbsp', 16), (66, 'tbsp', 16), (67, 'cup', 185), (67, 'g cooked', 0.37),
        (68, 'tbsp', 17), (69, 'can', 400), (70, 'tbsp', 16), (77, 'nest', 60), (78, 'tsp', 3),
        (80, 'tsp', 5), (81, 'tsp', 4), (82, 'g', 1.09), (83, 'tbsp', 16), (84, 'tbsp', 8);
    ",
    // 3: imports. A recipe an import found is `queued` until it is accepted;
    // discarding it deletes it, and what it was read from goes with it.
    "
    ALTER TABLE recipes ADD COLUMN queued INTEGER NOT NULL DEFAULT 0;
    CREATE TABLE imports (
        id INTEGER PRIMARY KEY,
        book_id INTEGER NOT NULL REFERENCES books(id),
        file_name TEXT NOT NULL,
        file_hash TEXT NOT NULL UNIQUE,
        status TEXT NOT NULL CHECK (status IN ('reading', 'stopped', 'done')),
        failure TEXT,
        pages_done INTEGER NOT NULL,
        pages_total INTEGER NOT NULL,
        input_tokens INTEGER NOT NULL DEFAULT 0,
        output_tokens INTEGER NOT NULL DEFAULT 0,
        started_at INTEGER NOT NULL,
        heard_at INTEGER NOT NULL,
        finished_at INTEGER
    );
    CREATE TABLE import_pages (
        recipe_id INTEGER PRIMARY KEY REFERENCES recipes(id) ON DELETE CASCADE,
        import_id INTEGER NOT NULL REFERENCES imports(id),
        page_text TEXT NOT NULL
    );
    CREATE TABLE import_missed (
        import_id INTEGER NOT NULL REFERENCES imports(id),
        page INTEGER NOT NULL,
        PRIMARY KEY (import_id, page)
    );
    ",
    // 4: the daily goals, one row that is only ever changed.
    "
    CREATE TABLE goals (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        calories REAL,
        protein_g REAL,
        meals_per_day INTEGER NOT NULL
    );
    INSERT INTO goals (id, meals_per_day) VALUES (1, 2);
    ",
    // 5: weekly plans. A deleted recipe leaves the weeks it was planned in.
    "
    CREATE TABLE plans (
        id INTEGER PRIMARY KEY,
        week_start TEXT NOT NULL UNIQUE
    );
    CREATE TABLE plan_batches (
        id INTEGER PRIMARY KEY,
        plan_id INTEGER NOT NULL REFERENCES plans(id) ON DELETE CASCADE,
        recipe_id INTEGER NOT NULL REFERENCES recipes(id) ON DELETE CASCADE,
        multiplier INTEGER NOT NULL CHECK (multiplier >= 1),
        position INTEGER NOT NULL,
        UNIQUE (plan_id, recipe_id)
    );
    CREATE INDEX plan_batches_recipe ON plan_batches(recipe_id);
    ",
    // 6: the pantry, and when a week was cooked out of it.
    "
    CREATE TABLE pantry (
        ingredient_id INTEGER PRIMARY KEY REFERENCES ingredients(id) ON DELETE CASCADE,
        base_amount REAL NOT NULL CHECK (base_amount >= 0),
        staple INTEGER NOT NULL
    );
    ALTER TABLE plans ADD COLUMN cooked_at INTEGER;
    ",
    // 7: what is ticked off a week's shopping list. A line is an ingredient,
    // or the words of a recipe line that points at none.
    "
    CREATE TABLE grocery_ticks (
        plan_id INTEGER NOT NULL REFERENCES plans(id) ON DELETE CASCADE,
        line TEXT NOT NULL,
        PRIMARY KEY (plan_id, line)
    );
    ",
];

/// The database at `path`, created with its folder when missing, and
/// migrated to this meely's version.
pub fn open(path: &Path) -> Result<Connection> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    let db = Connection::open(path).with_context(|| format!("opening {}", path.display()))?;
    db.pragma_update(None, "foreign_keys", true)?;
    let was: i64 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
    migrate(&db, path, MIGRATIONS)?;
    if was == 1 {
        // Recipes kept before there was a catalogue to link them to.
        catalogue::relink_all(&db)?;
    }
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

/// Every recipe as the Library lists it, those waiting to be checked left
/// out: favourites first, then by title.
pub fn list(db: &Connection) -> Result<Vec<Summary>> {
    let mut tags = by_recipe(
        db,
        "SELECT rt.recipe_id, t.name FROM recipe_tags rt JOIN tags t ON t.id = rt.tag_id
         ORDER BY t.name",
    )?;
    let mut ingredients = by_recipe(
        db,
        "SELECT recipe_id, name FROM recipe_ingredients ORDER BY recipe_id, position",
    )?;
    let mut photos = by_recipe(
        db,
        "SELECT recipe_id, file FROM recipe_photos WHERE is_cover ORDER BY position",
    )?;
    let goals = goals::read(db)?;
    let mut query = db.prepare(
        "SELECT id, title, servings, servings_max, serving_label, protein_g, favourite
         FROM recipes WHERE NOT queued ORDER BY favourite DESC, title COLLATE NOCASE, id",
    )?;
    let rows = query.query_map([], |r| {
        Ok(Summary {
            id: r.get(0)?,
            title: r.get(1)?,
            servings: r.get(2)?,
            servings_max: r.get(3)?,
            serving_label: r.get(4)?,
            protein_g: r.get(5)?,
            favourite: r.get(6)?,
            is_high_protein: false,
            tags: Vec::new(),
            photo: None,
            ingredients: Vec::new(),
        })
    })?;
    let mut list = Vec::new();
    for row in rows {
        let mut summary = row?;
        summary.is_high_protein = goals.is_high_protein(summary.protein_g);
        summary.tags = tags.remove(&summary.id).unwrap_or_default();
        summary.ingredients = ingredients.remove(&summary.id).unwrap_or_default();
        summary.photo = photos
            .remove(&summary.id)
            .and_then(|files| files.into_iter().next());
        list.push(summary);
    }
    Ok(list)
}

/// The text column of `sql`'s rows, gathered by the recipe in its first.
fn by_recipe(db: &Connection, sql: &str) -> Result<HashMap<i64, Vec<String>>> {
    let mut query = db.prepare(sql)?;
    let mut rows = query.query([])?;
    let mut found: HashMap<i64, Vec<String>> = HashMap::new();
    while let Some(row) = rows.next()? {
        found.entry(row.get(0)?).or_default().push(row.get(1)?);
    }
    Ok(found)
}

/// The recipe `id` with everything it holds, or None when there is none.
pub fn get(db: &Connection, id: i64) -> Result<Option<Recipe>> {
    let Some(mut recipe) = db
        .query_row(
            "SELECT id, title, description, servings, servings_max, serving_label,
                    calories, protein_g, carbs_g, fat_g, favourite, created_at, updated_at
             FROM recipes WHERE id = ?1",
            [id],
            head,
        )
        .optional()?
    else {
        return Ok(None);
    };
    recipe.is_high_protein = goals::read(db)?.is_high_protein(recipe.macros.protein_g);
    recipe.weeks_planned = db.query_row(
        "SELECT COUNT(*) FROM plan_batches WHERE recipe_id = ?1",
        [id],
        |r| r.get(0),
    )?;

    recipe.tags = texts(
        db,
        "SELECT t.name FROM recipe_tags rt JOIN tags t ON t.id = rt.tag_id
         WHERE rt.recipe_id = ?1 ORDER BY t.name",
        id,
    )?;
    recipe.steps = texts(
        db,
        "SELECT text FROM recipe_steps WHERE recipe_id = ?1 ORDER BY position",
        id,
    )?;

    // Lines run in one order across the recipe; a line starts a new group
    // where its group differs from the line before's.
    let mut query = db.prepare(
        "SELECT i.group_id, g.name, i.quantity, i.quantity_max, i.unit, i.name, i.preparation,
                i.note, i.optional, i.source_text
         FROM recipe_ingredients i LEFT JOIN ingredient_groups g ON g.id = i.group_id
         WHERE i.recipe_id = ?1 ORDER BY i.position",
    )?;
    let mut rows = query.query([id])?;
    let mut last: Option<Option<i64>> = None;
    while let Some(row) = rows.next()? {
        let group_id: Option<i64> = row.get(0)?;
        if last != Some(group_id) {
            recipe.groups.push(Group {
                name: row.get::<_, Option<String>>(1)?.unwrap_or_default(),
                ingredients: Vec::new(),
            });
            last = Some(group_id);
        }
        let line = Ingredient {
            quantity: row.get(2)?,
            quantity_max: row.get(3)?,
            unit: row.get(4)?,
            name: row.get(5)?,
            preparation: row.get(6)?,
            note: row.get(7)?,
            optional: row.get(8)?,
            source_text: row.get(9)?,
        };
        if let Some(group) = recipe.groups.last_mut() {
            group.ingredients.push(line);
        }
    }

    let mut query =
        db.prepare("SELECT kind, text FROM recipe_tips WHERE recipe_id = ?1 ORDER BY position")?;
    recipe.tips = query
        .query_map([id], |r| {
            let kind = match r.get::<_, String>(0)?.as_str() {
                "cooking_note" => TipKind::CookingNote,
                _ => TipKind::Tip,
            };
            Ok(Tip {
                kind,
                text: r.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;

    let mut query =
        db.prepare("SELECT platform, url FROM recipe_videos WHERE recipe_id = ?1 ORDER BY id")?;
    let mut rows = query.query([id])?;
    while let Some(row) = rows.next()? {
        let name: String = row.get(0)?;
        let platform = Platform::named(&name)
            .with_context(|| format!("recipe {id} has a video on an unknown platform {name}"))?;
        recipe.videos.push(Video {
            platform,
            url: row.get(1)?,
        });
    }

    recipe.photo = db
        .query_row(
            "SELECT file, width, height FROM recipe_photos
             WHERE recipe_id = ?1 AND is_cover ORDER BY position LIMIT 1",
            [id],
            |r| {
                Ok(Photo {
                    file: r.get(0)?,
                    width: r.get(1)?,
                    height: r.get(2)?,
                })
            },
        )
        .optional()?;
    Ok(Some(recipe))
}

/// A recipes row, before the rows it owns are read.
fn head(r: &Row) -> rusqlite::Result<Recipe> {
    Ok(Recipe {
        id: r.get(0)?,
        title: r.get(1)?,
        description: r.get(2)?,
        servings: r.get(3)?,
        servings_max: r.get(4)?,
        serving_label: r.get(5)?,
        macros: Macros {
            calories: r.get(6)?,
            protein_g: r.get(7)?,
            carbs_g: r.get(8)?,
            fat_g: r.get(9)?,
        },
        favourite: r.get(10)?,
        created_at: r.get(11)?,
        updated_at: r.get(12)?,
        weeks_planned: 0,
        is_high_protein: false,
        tags: Vec::new(),
        groups: Vec::new(),
        steps: Vec::new(),
        tips: Vec::new(),
        videos: Vec::new(),
        photo: None,
    })
}

fn texts(db: &Connection, sql: &str, id: i64) -> Result<Vec<String>> {
    let mut query = db.prepare(sql)?;
    let found = query
        .query_map([id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(found)
}

/// Keeps a new recipe and answers its id.
pub fn create(db: &Connection, recipe: &Clean) -> Result<i64> {
    let tx = db.unchecked_transaction()?;
    let id = insert(&tx, recipe)?;
    tx.commit()?;
    Ok(id)
}

/// `create` as part of a larger change.
pub fn insert(tx: &Transaction, recipe: &Clean) -> Result<i64> {
    let now = now();
    tx.execute(
        "INSERT INTO recipes (title, description, servings, servings_max, serving_label,
                              calories, protein_g, carbs_g, fat_g, favourite,
                              created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?11)",
        params![
            recipe.title,
            recipe.description,
            recipe.servings,
            recipe.servings_max,
            recipe.serving_label,
            recipe.macros.calories,
            recipe.macros.protein_g,
            recipe.macros.carbs_g,
            recipe.macros.fat_g,
            recipe.favourite,
            now,
        ],
    )?;
    let id = tx.last_insert_rowid();
    insert_owned(tx, id, recipe)?;
    Ok(id)
}

/// Replaces what recipe `id` holds with `recipe`, all of it or none, keeping
/// its photos and when it was made. False when there is no recipe `id`.
pub fn update(db: &Connection, id: i64, recipe: &Clean) -> Result<bool> {
    let tx = db.unchecked_transaction()?;
    let is_kept = replace(&tx, id, recipe)?;
    tx.commit()?;
    Ok(is_kept)
}

/// `update` as part of a larger change.
pub fn replace(tx: &Transaction, id: i64, recipe: &Clean) -> Result<bool> {
    let changed = tx.execute(
        "UPDATE recipes SET title = ?2, description = ?3, servings = ?4, servings_max = ?5,
                serving_label = ?6, calories = ?7, protein_g = ?8, carbs_g = ?9, fat_g = ?10,
                favourite = ?11, updated_at = ?12
         WHERE id = ?1",
        params![
            id,
            recipe.title,
            recipe.description,
            recipe.servings,
            recipe.servings_max,
            recipe.serving_label,
            recipe.macros.calories,
            recipe.macros.protein_g,
            recipe.macros.carbs_g,
            recipe.macros.fat_g,
            recipe.favourite,
            now(),
        ],
    )?;
    if changed == 0 {
        return Ok(false);
    }
    for table in [
        "recipe_ingredients",
        "ingredient_groups",
        "recipe_steps",
        "recipe_tips",
        "recipe_videos",
        "recipe_tags",
    ] {
        tx.execute(&format!("DELETE FROM {table} WHERE recipe_id = ?1"), [id])?;
    }
    insert_owned(tx, id, recipe)?;
    Ok(true)
}

/// The rows recipe `id` owns besides its photos, each list numbered from 0.
fn insert_owned(tx: &Transaction, id: i64, recipe: &Clean) -> Result<()> {
    let names = Names::read(tx)?;
    let mut position: i64 = 0;
    for (at, group) in (0_i64..).zip(&recipe.groups) {
        let group_id = if group.name.is_empty() {
            None
        } else {
            tx.execute(
                "INSERT INTO ingredient_groups (recipe_id, position, name) VALUES (?1, ?2, ?3)",
                params![id, at, group.name],
            )?;
            Some(tx.last_insert_rowid())
        };
        for line in &group.ingredients {
            let link = names.link(&Line::of(line));
            tx.execute(
                "INSERT INTO recipe_ingredients (recipe_id, group_id, position, quantity,
                     quantity_max, unit, name, preparation, note, optional, source_text,
                     ingredient_id, base_amount)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![
                    id,
                    group_id,
                    position,
                    line.quantity,
                    line.quantity_max,
                    line.unit,
                    line.name,
                    line.preparation,
                    line.note,
                    line.optional,
                    line.source_text,
                    link.as_ref().map(|l| l.ingredient_id),
                    link.and_then(|l| l.base_amount),
                ],
            )?;
            position += 1;
        }
    }
    for (at, text) in (0_i64..).zip(&recipe.steps) {
        tx.execute(
            "INSERT INTO recipe_steps (recipe_id, position, text) VALUES (?1, ?2, ?3)",
            params![id, at, text],
        )?;
    }
    for (at, tip) in (0_i64..).zip(&recipe.tips) {
        tx.execute(
            "INSERT INTO recipe_tips (recipe_id, position, kind, text) VALUES (?1, ?2, ?3, ?4)",
            params![id, at, tip.kind.as_str(), tip.text],
        )?;
    }
    for video in &recipe.videos {
        tx.execute(
            "INSERT INTO recipe_videos (recipe_id, platform, url) VALUES (?1, ?2, ?3)",
            params![id, video.platform.as_str(), video.url],
        )?;
    }
    for tag in &recipe.tags {
        tx.execute(
            "INSERT INTO tags (name) VALUES (?1) ON CONFLICT (name) DO NOTHING",
            [tag],
        )?;
        tx.execute(
            "INSERT INTO recipe_tags (recipe_id, tag_id) SELECT ?1, id FROM tags WHERE name = ?2",
            params![id, tag],
        )?;
    }
    Ok(())
}

/// Deletes recipe `id` and every row it owns, answering the photo files it
/// used, or None when there was no recipe `id`.
pub fn delete(db: &Connection, id: i64) -> Result<Option<Vec<String>>> {
    let tx = db.unchecked_transaction()?;
    let files = texts(
        &tx,
        "SELECT file FROM recipe_photos WHERE recipe_id = ?1",
        id,
    )?;
    if tx.execute("DELETE FROM recipes WHERE id = ?1", [id])? == 0 {
        return Ok(None);
    }
    tx.commit()?;
    Ok(Some(files))
}

/// Makes `photo` recipe `id`'s one photo, its cover, answering the files of
/// the photos it replaces, or None when there is no recipe `id`.
pub fn set_photo(db: &Connection, id: i64, photo: &Photo) -> Result<Option<Vec<String>>> {
    let tx = db.unchecked_transaction()?;
    let exists = tx
        .query_row("SELECT 1 FROM recipes WHERE id = ?1", [id], |_| Ok(()))
        .optional()?
        .is_some();
    if !exists {
        return Ok(None);
    }
    let replaced = texts(
        &tx,
        "SELECT file FROM recipe_photos WHERE recipe_id = ?1",
        id,
    )?;
    tx.execute("DELETE FROM recipe_photos WHERE recipe_id = ?1", [id])?;
    insert_photo(&tx, id, photo)?;
    tx.execute(
        "UPDATE recipes SET updated_at = ?2 WHERE id = ?1",
        params![id, now()],
    )?;
    tx.commit()?;
    Ok(Some(replaced))
}

/// Gives recipe `id`, which has none, its cover.
pub fn insert_photo(tx: &Transaction, id: i64, photo: &Photo) -> Result<()> {
    tx.execute(
        "INSERT INTO recipe_photos (recipe_id, position, file, width, height, is_cover)
         VALUES (?1, 0, ?2, ?3, ?4, 1)",
        params![id, photo.file, photo.width, photo.height],
    )?;
    Ok(())
}

/// Whether any recipe still shows the photo `file`; the same image added to
/// two recipes is one file.
pub fn photo_in_use(db: &Connection, file: &str) -> Result<bool> {
    Ok(db
        .query_row(
            "SELECT 1 FROM recipe_photos WHERE file = ?1 LIMIT 1",
            [file],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

/// Unix seconds.
pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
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
        let real = dir.path().join("nested").join("meely.db");
        open(&real).unwrap();
        assert!(real.is_file());

        let path = dir.path().join("notes.db");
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

    fn library() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let db = open(&dir.path().join("meely.db")).unwrap();
        (dir, db)
    }

    fn clean(change: serde_json::Value) -> Clean {
        let mut value = crate::recipe::sample_json();
        for (key, v) in change.as_object().unwrap() {
            value[key] = v.clone();
        }
        serde_json::from_value::<crate::recipe::Draft>(value)
            .unwrap()
            .cleaned()
            .unwrap()
    }

    /// What the store keeps of a recipe, as the form sent it.
    fn kept(recipe: &Recipe) -> Clean {
        Clean {
            title: recipe.title.clone(),
            description: recipe.description.clone(),
            servings: recipe.servings,
            servings_max: recipe.servings_max,
            serving_label: recipe.serving_label.clone(),
            macros: recipe.macros.clone(),
            favourite: recipe.favourite,
            tags: recipe.tags.clone(),
            groups: recipe.groups.clone(),
            steps: recipe.steps.clone(),
            tips: recipe.tips.clone(),
            videos: recipe.videos.clone(),
        }
    }

    fn photo(file: &str) -> Photo {
        Photo {
            file: format!("{}.jpg", file.repeat(64)),
            width: 1600,
            height: 1200,
        }
    }

    #[test]
    fn recipes_from_before_the_catalogue_are_kept_and_linked() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("meely.db");
        let db = opened(&path, &MIGRATIONS[..1]).unwrap();
        db.execute_batch(
            "INSERT INTO recipes (id, title, description, servings, created_at, updated_at)
                 VALUES (7, 'Old', '', 1, 1, 1);
             INSERT INTO recipe_ingredients (recipe_id, position, quantity, unit, name,
                 preparation, note, source_text) VALUES (7, 0, 2, 'cloves', 'garlic', '', '', 'x');",
        )
        .unwrap();
        drop(db);

        let db = open(&path).unwrap();
        let line = &get(&db, 7).unwrap().unwrap().groups[0].ingredients[0];
        assert_eq!(
            (line.name.as_str(), line.source_text.as_str()),
            ("garlic", "x")
        );
        let amount: f64 = db
            .query_row("SELECT base_amount FROM recipe_ingredients", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(amount, 10.0);
    }

    #[test]
    fn a_recipe_comes_back_with_every_row_it_was_kept_with() {
        let (_dir, db) = library();
        let recipe = clean(serde_json::json!({ "servings_max": 5, "carbs_g": null }));
        let id = create(&db, &recipe).unwrap();
        set_photo(&db, id, &photo("a")).unwrap();

        let got = get(&db, id).unwrap().unwrap();
        assert_eq!(kept(&got), recipe);
        assert_eq!(got.photo, Some(photo("a")));
        assert_eq!(get(&db, id + 1).unwrap(), None);
    }

    #[test]
    fn lines_under_no_heading_keep_their_place_between_groups() {
        let (_dir, db) = library();
        let line = |name: &str| serde_json::json!({ "quantity": 1.0, "name": name });
        let recipe = clean(serde_json::json!({ "groups": [
            { "name": "", "ingredients": [line("rice")] },
            { "name": "", "ingredients": [line("salt")] },
            { "name": "Sauce", "ingredients": [line("soy sauce")] },
            { "name": "", "ingredients": [line("sesame seeds")] }
        ]}));
        let names: Vec<&str> = recipe.groups.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["", "Sauce", ""]);
        let id = create(&db, &recipe).unwrap();
        assert_eq!(get(&db, id).unwrap().unwrap().groups, recipe.groups);
    }

    #[test]
    fn an_edit_replaces_every_row_and_keeps_when_it_was_added() {
        let (_dir, db) = library();
        let id = create(&db, &clean(serde_json::json!({}))).unwrap();
        set_photo(&db, id, &photo("a")).unwrap();
        // Added long ago, so an edit that wrote the time again would show.
        db.execute(
            "UPDATE recipes SET created_at = 1, updated_at = 1 WHERE id = ?1",
            [id],
        )
        .unwrap();
        let before = get(&db, id).unwrap().unwrap();

        let edited = clean(serde_json::json!({
            "favourite": true,
            "tags": ["quick"],
            "groups": [{ "name": "", "ingredients": [{ "name": "eggs", "quantity": 6.0 }] }],
            "steps": ["Boil."],
            "tips": [],
            "videos": []
        }));
        assert!(update(&db, id, &edited).unwrap());
        let after = get(&db, id).unwrap().unwrap();
        assert_eq!(kept(&after), edited);
        assert_eq!(after.photo, before.photo);
        assert_eq!(after.created_at, 1);
        assert!(after.updated_at > 1);
        assert!(!update(&db, id + 1, &edited).unwrap());
    }

    #[test]
    fn deleting_a_recipe_takes_every_row_it_owns_and_names_its_photos() {
        let (_dir, db) = library();
        let id = create(&db, &clean(serde_json::json!({}))).unwrap();
        let other = create(&db, &clean(serde_json::json!({ "title": "Other" }))).unwrap();
        set_photo(&db, id, &photo("a")).unwrap();

        assert_eq!(delete(&db, id).unwrap(), Some(vec![photo("a").file]));
        assert_eq!(delete(&db, id).unwrap(), None);
        for table in [
            "ingredient_groups",
            "recipe_ingredients",
            "recipe_steps",
            "recipe_tips",
            "recipe_videos",
            "recipe_photos",
            "recipe_tags",
        ] {
            let left: i64 = db
                .query_row(
                    &format!("SELECT COUNT(*) FROM {table} WHERE recipe_id = ?1"),
                    [id],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(left, 0, "{table}");
        }
        assert_eq!(get(&db, other).unwrap().unwrap().title, "Other");
    }

    #[test]
    fn the_library_lists_favourites_first_then_titles_with_what_to_search() {
        let (_dir, db) = library();
        for (title, favourite) in [("Beef", false), ("chili", true), ("apple oats", false)] {
            create(
                &db,
                &clean(serde_json::json!({ "title": title, "favourite": favourite })),
            )
            .unwrap();
        }
        let chili = db
            .query_row("SELECT id FROM recipes WHERE title = 'chili'", [], |r| {
                r.get(0)
            })
            .unwrap();
        set_photo(&db, chili, &photo("c")).unwrap();
        let list = list(&db).unwrap();
        let titles: Vec<&str> = list.iter().map(|r| r.title.as_str()).collect();
        assert_eq!(titles, ["chili", "apple oats", "Beef"]);
        assert_eq!(
            list[0].ingredients,
            ["lean beef strips", "light soy sauce", "honey"]
        );
        assert_eq!(list[0].tags, ["beef", "rice"]);
        assert_eq!(list[0].photo, Some(photo("c").file));
        assert_eq!(list[1].photo, None);
    }
}
