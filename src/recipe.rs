//! A recipe as the app sends and shows it, and the cleaning a recipe gets
//! before it is kept: text trimmed, blank rows dropped, tags lowercased once
//! each, and a recipe the library cannot use refused in words the form shows.

use serde::{Deserialize, Serialize};

/// A recipe as the form sends it. Anything else the client sends back, such
/// as the id, photo and times of a recipe it read, is ignored.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Draft {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: String,
    /// How many servings one batch makes; None until the form says.
    #[serde(default)]
    pub servings: Option<i64>,
    /// The top of a range, such as the 3 of "2-3 burritos".
    #[serde(default)]
    pub servings_max: Option<i64>,
    /// What a serving is counted as, such as "burritos"; servings when None.
    #[serde(default)]
    pub serving_label: Option<String>,
    #[serde(flatten)]
    pub macros: Macros,
    #[serde(default)]
    pub favourite: bool,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub groups: Vec<Group>,
    #[serde(default)]
    pub steps: Vec<String>,
    #[serde(default)]
    pub tips: Vec<Tip>,
    #[serde(default)]
    pub videos: Vec<VideoLink>,
}

/// One serving's macros; each is unknown until the book or the user gives it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Macros {
    #[serde(default)]
    pub calories: Option<f64>,
    #[serde(default)]
    pub protein_g: Option<f64>,
    #[serde(default)]
    pub carbs_g: Option<f64>,
    #[serde(default)]
    pub fat_g: Option<f64>,
}

/// Ingredients under one heading, such as "Chicken marinade". A group with
/// no name holds the lines a recipe lists under no heading.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Group {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub ingredients: Vec<Ingredient>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ingredient {
    /// None for "to taste" and the like.
    #[serde(default)]
    pub quantity: Option<f64>,
    /// The top of a range, such as the 2 of "1-2 tbsp".
    #[serde(default)]
    pub quantity_max: Option<f64>,
    /// Empty for a count, such as "3 garlic cloves".
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub name: String,
    /// Such as "diced".
    #[serde(default)]
    pub preparation: String,
    /// Such as "or maple syrup".
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub optional: bool,
    /// The line as the book or the user wrote it. A typed line arrives
    /// empty, and cleaning writes it from the fields.
    #[serde(default)]
    pub source_text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TipKind {
    Tip,
    CookingNote,
}

impl TipKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tip => "tip",
            Self::CookingNote => "cooking_note",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tip {
    pub kind: TipKind,
    #[serde(default)]
    pub text: String,
}

/// A video link as the form sends it; its platform comes from its host.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct VideoLink {
    #[serde(default)]
    pub url: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Youtube,
    Tiktok,
    Instagram,
}

impl Platform {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Youtube => "youtube",
            Self::Tiktok => "tiktok",
            Self::Instagram => "instagram",
        }
    }

    /// The platform stored as `name`.
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "youtube" => Some(Self::Youtube),
            "tiktok" => Some(Self::Tiktok),
            "instagram" => Some(Self::Instagram),
            _ => None,
        }
    }

    /// The platform `url` plays on, or None for a host the app has no
    /// button for.
    pub fn of(url: &str) -> Option<Self> {
        let rest = url
            .strip_prefix("https://")
            .or_else(|| url.strip_prefix("http://"))?;
        let host = rest
            .split(['/', '?', '#'])
            .next()?
            .rsplit('@')
            .next()?
            .split(':')
            .next()?
            .to_ascii_lowercase();
        match host.as_str() {
            "youtube.com" | "www.youtube.com" | "m.youtube.com" | "youtu.be" => Some(Self::Youtube),
            "instagram.com" | "www.instagram.com" => Some(Self::Instagram),
            "tiktok.com" => Some(Self::Tiktok),
            _ if host.ends_with(".tiktok.com") => Some(Self::Tiktok),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Video {
    pub platform: Platform,
    pub url: String,
}

/// A recipe's photo, served at `/photos/{file}`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Photo {
    pub file: String,
    pub width: i64,
    pub height: i64,
}

/// A recipe the store keeps, as the recipe page shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Recipe {
    pub id: i64,
    pub title: String,
    pub description: String,
    pub servings: i64,
    pub servings_max: Option<i64>,
    pub serving_label: Option<String>,
    #[serde(flatten)]
    pub macros: Macros,
    pub favourite: bool,
    pub tags: Vec<String>,
    pub groups: Vec<Group>,
    pub steps: Vec<String>,
    pub tips: Vec<Tip>,
    pub videos: Vec<Video>,
    /// Whether a portion gives its share of the day's protein goal.
    pub is_high_protein: bool,
    /// How many weeks it is planned in, which deleting it takes it out of.
    pub weeks_planned: i64,
    /// The cover photo, if it has one.
    pub photo: Option<Photo>,
    /// Unix seconds.
    pub created_at: i64,
    pub updated_at: i64,
}

/// A recipe as the Library lists it: enough for its card, and its
/// ingredients' names, which the Library searches.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Summary {
    pub id: i64,
    pub title: String,
    pub servings: i64,
    pub servings_max: Option<i64>,
    pub serving_label: Option<String>,
    pub protein_g: Option<f64>,
    pub is_high_protein: bool,
    pub favourite: bool,
    pub tags: Vec<String>,
    /// The cover photo's file, if it has one.
    pub photo: Option<String>,
    pub ingredients: Vec<String>,
}

/// A recipe ready to keep: `Draft` after cleaning, with every video's
/// platform known.
#[derive(Debug, Clone, PartialEq)]
pub struct Clean {
    pub title: String,
    pub description: String,
    pub servings: i64,
    pub servings_max: Option<i64>,
    pub serving_label: Option<String>,
    pub macros: Macros,
    pub favourite: bool,
    pub tags: Vec<String>,
    pub groups: Vec<Group>,
    pub steps: Vec<String>,
    pub tips: Vec<Tip>,
    pub videos: Vec<Video>,
}

/// Why what a form sent was not kept, in words for the form, and the field the form
/// marks: for a recipe `title`, `servings`, `servings_max`, `ingredients`, a
/// macro's name, or `videos`.
#[derive(Debug, Clone, PartialEq)]
pub struct Refusal {
    pub message: String,
    pub field: &'static str,
}

pub fn refuse(field: &'static str, message: impl Into<String>) -> Refusal {
    Refusal {
        message: message.into(),
        field,
    }
}

impl Draft {
    /// The draft ready to keep, or why it cannot be.
    pub fn cleaned(self) -> Result<Clean, Refusal> {
        let title = self.title.trim().to_string();
        if title.is_empty() {
            return Err(refuse("title", "A recipe needs a title."));
        }
        let servings = match self.servings {
            Some(n) if n >= 1 => n,
            _ => return Err(refuse("servings", "A recipe makes at least one serving.")),
        };
        if self.servings_max.is_some_and(|max| max < servings) {
            return Err(refuse(
                "servings_max",
                "The top of the servings range can't be below the servings.",
            ));
        }
        for (field, label, value) in [
            ("calories", "Calories", self.macros.calories),
            ("protein_g", "Protein", self.macros.protein_g),
            ("carbs_g", "Carbs", self.macros.carbs_g),
            ("fat_g", "Fat", self.macros.fat_g),
        ] {
            if value.is_some_and(|v| v < 0.0) {
                return Err(refuse(field, format!("{label} can't be negative.")));
            }
        }

        let mut tags: Vec<String> = Vec::new();
        for tag in self.tags.iter().map(|t| t.trim().to_lowercase()) {
            if !tag.is_empty() && !tags.contains(&tag) {
                tags.push(tag);
            }
        }

        let mut groups = Vec::new();
        for group in self.groups {
            let mut ingredients = Vec::new();
            for line in group.ingredients {
                let Some(line) = line.cleaned()? else {
                    continue;
                };
                ingredients.push(line);
            }
            if ingredients.is_empty() {
                continue;
            }
            let name = group.name.trim().to_string();
            // Lines under no heading that follow others under no heading are
            // one run of lines: kept apart, they would read back as one.
            match groups.last_mut() {
                Some(Group {
                    name: last,
                    ingredients: lines,
                }) if name.is_empty() && last.is_empty() => {
                    lines.extend(ingredients);
                }
                _ => groups.push(Group { name, ingredients }),
            }
        }
        if groups.is_empty() {
            return Err(refuse(
                "ingredients",
                "A recipe needs at least one ingredient.",
            ));
        }

        let mut videos = Vec::new();
        for link in self.videos {
            let url = link.url.trim().to_string();
            if url.is_empty() {
                continue;
            }
            let Some(platform) = Platform::of(&url) else {
                return Err(refuse(
                    "videos",
                    format!("{url} isn't a YouTube, TikTok or Instagram link."),
                ));
            };
            videos.push(Video { platform, url });
        }

        Ok(Clean {
            title,
            description: self.description.trim().to_string(),
            servings,
            servings_max: self.servings_max,
            serving_label: self
                .serving_label
                .map(|label| label.trim().to_string())
                .filter(|label| !label.is_empty()),
            macros: self.macros,
            favourite: self.favourite,
            tags,
            groups,
            steps: self
                .steps
                .into_iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect(),
            tips: self
                .tips
                .into_iter()
                .map(|tip| Tip {
                    kind: tip.kind,
                    text: tip.text.trim().to_string(),
                })
                .filter(|tip| !tip.text.is_empty())
                .collect(),
            videos,
        })
    }
}

impl Ingredient {
    /// The line trimmed, with its source text written from the fields when
    /// it came without one; None for a line with no name, which is blank.
    fn cleaned(self) -> Result<Option<Self>, Refusal> {
        let name = self.name.trim().to_string();
        if name.is_empty() {
            return Ok(None);
        }
        if self.quantity.is_some_and(|q| q < 0.0) || self.quantity_max.is_some_and(|q| q < 0.0) {
            return Err(refuse(
                "ingredients",
                format!("The quantity of {name} can't be negative."),
            ));
        }
        let mut line = Self {
            quantity: self.quantity,
            quantity_max: self.quantity_max,
            unit: self.unit.trim().to_string(),
            name,
            preparation: self.preparation.trim().to_string(),
            note: self.note.trim().to_string(),
            optional: self.optional,
            source_text: self.source_text.trim().to_string(),
        };
        if line.source_text.is_empty() {
            line.source_text = line.written();
        }
        Ok(Some(line))
    }

    /// The line in words, as a cook writes it:
    /// `[quantity[-quantity_max] ][unit ]name[, preparation][ (note)][ (optional)]`,
    /// such as "1-2 tbsp honey, warmed (or maple syrup)".
    fn written(&self) -> String {
        let mut words = Vec::new();
        match (self.quantity, self.quantity_max) {
            (Some(q), Some(max)) => words.push(format!("{q}-{max}")),
            (Some(q), None) => words.push(q.to_string()),
            (None, Some(max)) => words.push(format!("up to {max}")),
            (None, None) => {}
        }
        if !self.unit.is_empty() {
            words.push(self.unit.clone());
        }
        words.push(self.name.clone());
        let mut text = words.join(" ");
        if !self.preparation.is_empty() {
            text.push_str(", ");
            text.push_str(&self.preparation);
        }
        if !self.note.is_empty() {
            text.push_str(&format!(" ({})", self.note));
        }
        if self.optional {
            text.push_str(" (optional)");
        }
        text
    }
}

/// A made-up recipe with a row in every table, as the form would send it.
#[cfg(test)]
pub fn sample_json() -> serde_json::Value {
    serde_json::json!({
        "title": "Beef and broccoli rice bowls",
        "description": "A sticky soy stir fry.",
        "servings": 4,
        "serving_label": "bowls",
        "calories": 520.0,
        "protein_g": 41.0,
        "favourite": false,
        "tags": ["beef", "rice"],
        "groups": [
            { "name": "Beef marinade", "ingredients": [
                { "quantity": 500.0, "unit": "g", "name": "lean beef strips" },
                { "quantity": 2.0, "unit": "tbsp", "name": "light soy sauce", "source_text": "2 tbsp soy sauce (light)" }
            ]},
            { "name": "Stir fry", "ingredients": [
                { "quantity": 1.0, "quantity_max": 2.0, "unit": "tbsp", "name": "honey",
                  "preparation": "warmed", "note": "or maple syrup", "optional": true }
            ]}
        ],
        "steps": ["Marinate the beef.", "Stir fry everything."],
        "tips": [
            { "kind": "tip", "text": "Freeze two portions on day one." },
            { "kind": "cooking_note", "text": "Keep the pan very hot." }
        ],
        "videos": [{ "url": "https://youtu.be/abc123" }]
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// The sample with the fields of `change` in place of its own.
    fn with(change: serde_json::Value) -> Draft {
        let mut value = sample_json();
        for (key, v) in change.as_object().unwrap() {
            value[key] = v.clone();
        }
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn cleaning_trims_text_drops_blank_rows_and_lowercases_tags_once() {
        let clean = with(json!({
            "title": "  Beef bowls ",
            "serving_label": "  ",
            "tags": ["Beef", " beef ", "", "RICE"],
            "groups": [
                { "name": " Marinade ", "ingredients": [
                    { "quantity": 500.0, "unit": " g ", "name": " beef " },
                    { "quantity": 1.0, "unit": "g", "name": "  " }
                ]},
                { "name": "Empty", "ingredients": [{ "name": "" }] },
                { "name": "Stir fry", "ingredients": [
                    { "quantity": 1.0, "quantity_max": 2.0, "unit": "tbsp", "name": "honey",
                      "preparation": "warmed", "note": "or maple syrup", "optional": true },
                    { "unit": "", "name": "salt", "source_text": " salt, to taste " }
                ]}
            ],
            "steps": [" Marinate. ", "", "  "],
            "tips": [{ "kind": "tip", "text": " " }, { "kind": "cooking_note", "text": " Hot pan. " }],
            "videos": [{ "url": " " }, { "url": " https://www.youtube.com/watch?v=x " }]
        }))
        .cleaned()
        .unwrap();

        assert_eq!(clean.title, "Beef bowls");
        assert_eq!(clean.serving_label, None);
        assert_eq!(clean.tags, ["beef", "rice"]);
        let lines: Vec<(&str, &str)> = clean
            .groups
            .iter()
            .flat_map(|g| {
                g.ingredients
                    .iter()
                    .map(move |i| (g.name.as_str(), i.source_text.as_str()))
            })
            .collect();
        assert_eq!(
            lines,
            [
                ("Marinade", "500 g beef"),
                (
                    "Stir fry",
                    "1-2 tbsp honey, warmed (or maple syrup) (optional)"
                ),
                ("Stir fry", "salt, to taste"),
            ]
        );
        assert_eq!(clean.steps, ["Marinate."]);
        assert_eq!(
            clean.tips,
            [Tip {
                kind: TipKind::CookingNote,
                text: "Hot pan.".into()
            }]
        );
        assert_eq!(
            clean.videos,
            [Video {
                platform: Platform::Youtube,
                url: "https://www.youtube.com/watch?v=x".into()
            }]
        );
    }

    #[test]
    fn a_recipe_the_library_cannot_use_is_refused_naming_the_field() {
        let blank_lines = json!([{ "name": "Sauce", "ingredients": [{ "name": " " }] }]);
        let negative_line =
            json!([{ "name": "", "ingredients": [{ "quantity": -1.0, "name": "rice" }] }]);
        for (change, field) in [
            (json!({ "title": "  " }), "title"),
            (json!({ "servings": null }), "servings"),
            (json!({ "servings": 0 }), "servings"),
            (json!({ "servings": 3, "servings_max": 2 }), "servings_max"),
            (json!({ "fat_g": -1.0 }), "fat_g"),
            (json!({ "groups": [] }), "ingredients"),
            (json!({ "groups": blank_lines }), "ingredients"),
            (json!({ "groups": negative_line }), "ingredients"),
            (
                json!({ "videos": [{ "url": "https://vimeo.com/1" }] }),
                "videos",
            ),
            (
                json!({ "videos": [{ "url": "https://evil.com/?youtube.com" }] }),
                "videos",
            ),
            (
                json!({ "videos": [{ "url": "https://youtube.com.evil.com/x" }] }),
                "videos",
            ),
            (
                json!({ "videos": [{ "url": "youtube.com/watch" }] }),
                "videos",
            ),
        ] {
            let refused = with(change.clone()).cleaned().unwrap_err();
            assert_eq!(refused.field, field, "{change}");
            assert!(!refused.message.is_empty());
        }
    }

    #[test]
    fn each_video_site_is_known_by_its_host() {
        for (url, platform) in [
            ("https://youtu.be/a", Platform::Youtube),
            ("https://m.youtube.com/watch?v=a", Platform::Youtube),
            ("http://YouTube.com/shorts/a", Platform::Youtube),
            ("https://vm.tiktok.com/a", Platform::Tiktok),
            ("https://www.tiktok.com/@cook/video/1", Platform::Tiktok),
            ("https://www.instagram.com/reel/a", Platform::Instagram),
        ] {
            assert_eq!(Platform::of(url), Some(platform), "{url}");
        }
    }
}
