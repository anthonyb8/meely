//! `meely import`: reads a cookbook's PDF into the review queue. Only the
//! text of its recipe pages goes to Claude; the PDF, its photos and its
//! links stay on this machine.

use std::path::Path;

use anthropic::Client;
use anthropic::types::beta::messages::{
    BetaCacheControl, BetaEffortLevel, BetaFallbacksParam, BetaMessageParam, BetaOutputConfig,
    BetaTextBlockParam, MessageCreateParams,
};
use anyhow::{Context, Result, bail};
use futures_util::{StreamExt, stream};
use rusqlite::Connection;
use schemars::JsonSchema;
use serde::Deserialize;

use crate::pdf::Book;
use crate::queue::{self, Found, Pages};
use crate::recipe::{Clean, Draft, Group, Ingredient, Macros, Platform, Tip, TipKind, VideoLink};
use crate::{hash, photos};

const MODEL: &str = "claude-opus-5-6";
/// Recipes read at once. Their answers are kept in page order, so stopping
/// costs at most this many answers.
const AT_ONCE: usize = 4;

const NO_KEY: &str = "\
importing reads recipes with Claude, which needs an Anthropic API key.
Make one at https://platform.claude.com/settings/keys, then run:

  export ANTHROPIC_API_KEY=<your key>

and import again. The rest of meely works without one.";

const RULES: &str = "\
You turn the text of a cookbook's page, or of two facing pages, into recipes for a meal planner \
that adds up ingredients for a shopping list. The text was pulled out of a PDF, so words may be \
split, columns run into each other and bullets show as stray characters such as \"z\" or \"»\". \
Mend split words. Copy only what the page says: never add an ingredient, amount or step of your \
own, and give null for a number the page does not give.

Return every recipe on the page. Return none for a page that has no recipe with ingredients, such \
as a contents list, an introduction or tips.

- title: in normal capitals, such as \"Honey Chipotle Chicken Rice\".
- servings: how many the recipe makes. For \"6-8 tacos\", servings 6, servings_max 8 and \
serving_label \"tacos\". Null when the page does not say. serving_label is null for plain servings.
- calories, protein_g, carbs_g, fat_g: for one serving.
- tags: one to three, lower case, from the main protein (chicken, beef, fish, shrimp, turkey, \
lamb, egg, vegetarian) and the kind of dish (rice, pasta, noodles, wrap, salad, soup, curry, \
burger, potato, pizza, snack).
- groups: ingredients under the page's own headings, name \"\" for lines under none.
- ingredients: one per thing to buy. Split \"salt, pepper and paprika\" into three, and \
\"1 tsp each: salt, cumin\" into two with that amount each.
  - quantity and unit: prefer grams or millilitres when the page gives them, and ignore the ounces \
beside them. Otherwise use the page's unit: g, kg, ml, l, tsp, tbsp, cup, clove, can, slice, \
handful, bunch. Unit \"\" for a plain count, such as 1 lime. quantity_max is only for the top of a \
range. Both are null for \"to taste\" and the like.
  - an amount given as cooked weight has unit \"g cooked\".
  - name: what a shopper would look for, singular and without brand, size, cut or state: \
\"chicken breast\", \"basmati rice\", \"garlic\", \"lime\", \"reduced fat butter\", \"cilantro\". \
Keep words that make it a different product, such as \"smoked paprika\", \"light soy sauce\" or \
\"dried parsley\".
  - preparation: what is done to it, such as \"cubed\" or \"juiced\". note: anything else, such as \
an alternative. Either may be \"\".
  - optional: only when the page says so.
  - source_text: the whole line as the page has it, with split words mended.
- steps: in order, without their numbers.
- tips: cooking notes, which say how to cook this recipe well, have kind \"cooking_note\"; \
storage, swaps and serving ideas have kind \"tip\".";

#[derive(Debug, Deserialize, JsonSchema)]
struct Read {
    recipes: Vec<ReadRecipe>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ReadRecipe {
    title: String,
    description: String,
    servings: Option<i64>,
    servings_max: Option<i64>,
    serving_label: Option<String>,
    calories: Option<f64>,
    protein_g: Option<f64>,
    carbs_g: Option<f64>,
    fat_g: Option<f64>,
    tags: Vec<String>,
    groups: Vec<ReadGroup>,
    steps: Vec<String>,
    tips: Vec<ReadTip>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ReadGroup {
    name: String,
    ingredients: Vec<ReadIngredient>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ReadIngredient {
    quantity: Option<f64>,
    quantity_max: Option<f64>,
    unit: String,
    name: String,
    preparation: String,
    note: String,
    optional: bool,
    source_text: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ReadTip {
    kind: ReadKind,
    text: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum ReadKind {
    Tip,
    CookingNote,
}

impl ReadRecipe {
    /// The recipe ready to wait for its check, with the page's `videos`, or
    /// None when it lacks a title or ingredients.
    fn cleaned(self, videos: &[String]) -> Option<Clean> {
        let draft = Draft {
            title: self.title,
            description: self.description,
            // One until the person checking it says otherwise.
            servings: Some(self.servings.filter(|n| *n >= 1).unwrap_or(1)),
            servings_max: self.servings_max.filter(|max| Some(*max) > self.servings),
            serving_label: self.serving_label,
            macros: Macros {
                calories: known(self.calories),
                protein_g: known(self.protein_g),
                carbs_g: known(self.carbs_g),
                fat_g: known(self.fat_g),
            },
            favourite: false,
            tags: self.tags,
            groups: self
                .groups
                .into_iter()
                .map(|g| Group {
                    name: g.name,
                    ingredients: g.ingredients.into_iter().map(Ingredient::from).collect(),
                })
                .collect(),
            steps: self.steps,
            tips: self
                .tips
                .into_iter()
                .map(|t| Tip {
                    kind: match t.kind {
                        ReadKind::Tip => TipKind::Tip,
                        ReadKind::CookingNote => TipKind::CookingNote,
                    },
                    text: t.text,
                })
                .collect(),
            videos: videos
                .iter()
                .map(|url| VideoLink { url: url.clone() })
                .collect(),
        };
        draft.cleaned().ok()
    }
}

/// A number that can be kept, since a book's text can be misread.
fn known(n: Option<f64>) -> Option<f64> {
    n.filter(|n| n.is_finite() && *n >= 0.0)
}

impl From<ReadIngredient> for Ingredient {
    fn from(read: ReadIngredient) -> Self {
        let quantity = known(read.quantity);
        Self {
            quantity,
            quantity_max: known(read.quantity_max).filter(|max| quantity.is_none_or(|q| *max > q)),
            unit: read.unit,
            name: read.name,
            preparation: read.preparation,
            note: read.note,
            optional: read.optional,
            source_text: read.source_text,
        }
    }
}

/// Imports the PDF at `path`, saying how it goes on the way.
pub fn run(db: &Connection, photos: &Path, path: &Path) -> Result<()> {
    let client = Client::from_env().ok().filter(|_| {
        ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"]
            .iter()
            .any(|name| std::env::var(name).is_ok_and(|value| !value.trim().is_empty()))
    });
    let Some(client) = client else {
        bail!("{NO_KEY}");
    };
    let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    let name = path
        .file_name()
        .context("name a PDF file to import")?
        .to_string_lossy();
    let book = Book::read(&bytes).with_context(|| format!("reading {}", path.display()))?;
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            let import = queue::start(db, &name, &hash(&bytes), book.len())?;
            if import.status == "done" {
                println!("{name} is already imported.");
                return Ok(());
            }
            let ended = tokio::select! {
                ended = read(db, photos, &client, &book, &import) => ended,
                _ = tokio::signal::ctrl_c() => Err(anyhow::anyhow!("It was interrupted.")),
            };
            match &ended {
                Ok(()) => queue::finish(db, import.id)?,
                Err(why) => queue::stop(db, import.id, &format!("{why:#}"))?,
            }
            ended.context("stopped; run the same command again to carry on")
        })
}

/// Reads the pages `import` has not read yet, keeping each run of them as
/// its answer comes.
async fn read(
    db: &Connection,
    photos: &Path,
    client: &Client,
    book: &Book,
    import: &queue::Import,
) -> Result<()> {
    let done = usize::try_from(import.pages_done)?;
    let mut answers = stream::iter(book.recipes())
        .filter(|pages| std::future::ready(*pages.end() > done))
        .map(async |pages| {
            let answer = ask(client, &book.text(pages.clone())).await;
            (pages, answer)
        })
        .buffered(AT_ONCE);
    while let Some((pages, answer)) = answers.next().await {
        let answer = answer?;
        let videos: Vec<String> = book
            .links(pages.clone())
            .into_iter()
            .filter(|url| Platform::of(url).is_some())
            .collect();
        let read = answer.recipes.unwrap_or_default();
        let count = read.len();
        let recipes: Vec<Clean> = read
            .into_iter()
            .filter_map(|r| r.cleaned(&videos))
            .collect();
        let is_missed = answer.is_missed || recipes.len() < count;
        let photo = if recipes.is_empty() {
            None
        } else {
            match book.photo(pages.clone()) {
                Some(jpeg) => photos::keep(photos, &jpeg)?.ok(),
                None => None,
            }
        };
        let found = Pages {
            first: *pages.start(),
            last: *pages.end(),
            text: book.text(pages.clone()),
            recipes: recipes
                .into_iter()
                .map(|recipe| Found {
                    recipe,
                    photo: photo.clone(),
                })
                .collect(),
            is_missed,
            input_tokens: answer.input_tokens,
            output_tokens: answer.output_tokens,
        };
        let titles: Vec<&str> = found
            .recipes
            .iter()
            .map(|f| f.recipe.title.as_str())
            .collect();
        println!(
            "page {} of {}: {}",
            found.first,
            book.len(),
            match (titles.as_slice(), is_missed) {
                (_, true) => "could not be read; add it by hand".to_string(),
                ([], false) => "no recipe".to_string(),
                (titles, false) => titles.join(", "),
            }
        );
        queue::keep(db, import.id, &found)?;
    }
    Ok(())
}

struct Answer {
    recipes: Option<Vec<ReadRecipe>>,
    /// Whether Claude gave no usable answer for the page.
    is_missed: bool,
    input_tokens: i64,
    output_tokens: i64,
}

/// Asks Claude for the recipes in `text`, twice when the first answer cannot
/// be used. An error means Claude could not be asked at all, after the SDK's
/// own retries.
async fn ask(client: &Client, text: &str) -> Result<Answer> {
    let system = BetaTextBlockParam::new(RULES).cache_control(BetaCacheControl::ephemeral());
    let params = MessageCreateParams::new(MODEL, [BetaMessageParam::user(text)], 16_000)
        .system([system])
        .output_config(BetaOutputConfig::new().effort(BetaEffortLevel::Medium))
        // A page a safety check turns down by mistake is read by another model.
        .add_beta("server-side-fallback-2026-07-01")
        .fallbacks(BetaFallbacksParam::Default);
    let mut answer = Answer {
        recipes: None,
        is_missed: false,
        input_tokens: 0,
        output_tokens: 0,
    };
    for _ in 0..2 {
        let reply = client
            .beta()
            .messages()
            .parse::<Read>(params.clone())
            .await
            .context("Claude could not be reached")?;
        let usage = &reply.message.usage;
        answer.input_tokens += usage.input_tokens
            + usage.cache_creation_input_tokens.unwrap_or(0)
            + usage.cache_read_input_tokens.unwrap_or(0);
        answer.output_tokens += usage.output_tokens;
        if let Ok(read) = reply.parsed_output {
            answer.recipes = Some(read.recipes);
            return Ok(answer);
        }
    }
    answer.is_missed = true;
    Ok(answer)
}

#[cfg(test)]
mod tests {
    use anthropic::transport::mock::MockHttpClient;
    use anthropic::types::beta::messages::BetaMessage;
    use serde_json::{Value, json};

    use super::*;
    use crate::{pdf, store};

    struct Kitchen {
        dir: tempfile::TempDir,
        db: Connection,
        book: Book,
        api: MockHttpClient,
    }

    impl Kitchen {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            Self {
                db: store::open(&dir.path().join("meely.db")).unwrap(),
                book: Book::read(&pdf::sample()).unwrap(),
                api: MockHttpClient::new(),
                dir,
            }
        }

        /// Runs the import to its end or to its first failure.
        fn import(&self) -> Result<()> {
            let import = queue::start(&self.db, "Made Up.pdf", "hash", self.book.len()).unwrap();
            let photos = self.dir.path().join("photos");
            let ended = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(read(
                    &self.db,
                    &photos,
                    &self.api.client(),
                    &self.book,
                    &import,
                ));
            match &ended {
                Ok(()) => queue::finish(&self.db, import.id).unwrap(),
                Err(why) => queue::stop(&self.db, import.id, &format!("{why:#}")).unwrap(),
            }
            ended
        }

        fn answers(&self, recipes: Value) {
            let text = json!({ "recipes": recipes }).to_string();
            let mut reply = json!(BetaMessage::mock(text));
            reply["usage"] = json!({ "input_tokens": 1200, "output_tokens": 300 });
            self.api.push_json(200, reply.to_string());
        }
    }

    fn recipe(title: &str, ingredients: &[&str]) -> Value {
        let lines: Vec<Value> = ingredients
            .iter()
            .map(|name| {
                json!({ "quantity": 500, "quantity_max": null, "unit": "g", "name": name,
                        "preparation": "cubed", "note": "", "optional": false,
                        "source_text": format!("500g {name}, cubed") })
            })
            .collect();
        json!({ "title": title, "description": "", "servings": 4, "servings_max": null,
                "serving_label": null, "calories": 480, "protein_g": 40, "carbs_g": 30,
                "fat_g": null, "tags": ["chicken"],
                "groups": [{ "name": "", "ingredients": lines }],
                "steps": ["Bake it."], "tips": [{ "kind": "cooking_note", "text": "Rest it." }] })
    }

    #[test]
    fn a_book_fills_the_queue_and_only_its_text_leaves() {
        let kitchen = Kitchen::new();
        kitchen.answers(json!([recipe(
            "Tray Bake",
            &["chicken breast", "harissa paste"]
        )]));
        kitchen.answers(json!([recipe("Tray bakes with chicken", &["black beans"])]));
        kitchen.import().unwrap_or_else(|e| panic!("{e:#}"));

        let waiting = queue::waiting(&kitchen.db).unwrap();
        let seen: Vec<_> = waiting
            .iter()
            .map(|w| (w.title.as_str(), w.page, w.unlinked, w.photo.is_some()))
            .collect();
        assert_eq!(
            seen,
            [
                ("Tray Bake", 2, 1, true),
                ("Tray bakes with chicken", 3, 0, true)
            ]
        );
        assert_eq!(store::list(&kitchen.db).unwrap(), []);
        let review = queue::review(&kitchen.db, waiting[0].id).unwrap().unwrap();
        assert!(review.page_text.contains("500g chicken"));
        assert_eq!(
            review.recipe.groups[0].ingredients[0].source_text,
            "500g chicken breast, cubed"
        );
        let videos: Vec<_> = review
            .recipe
            .videos
            .iter()
            .map(|v| v.url.as_str())
            .collect();
        assert_eq!(videos, ["https://www.tiktok.com/@madeup/video/1"]);

        let import = &queue::imports(&kitchen.db).unwrap()[0];
        assert_eq!((import.status.as_str(), import.pages_done), ("done", 5));
        assert_eq!((import.input_tokens, import.output_tokens), (2400, 600));

        let sent = kitchen.api.requests();
        assert_eq!(sent.len(), 2);
        let sent = sent[0].json();
        assert_eq!(sent["model"], MODEL);
        assert_eq!(sent["output_config"]["format"]["type"], "json_schema");
        let message = sent["messages"].to_string();
        assert!(
            message.contains("500g chicken") && !message.contains("tiktok"),
            "{message}"
        );
    }

    #[test]
    fn an_import_that_stops_carries_on_where_it_was() {
        let kitchen = Kitchen::new();
        kitchen.answers(json!([recipe("Tray Bake", &["chicken breast"])]));
        kitchen.api.push_json(
            401,
            r#"{"type":"error","error":{"type":"authentication_error","message":"bad key"}}"#,
        );
        assert!(kitchen.import().is_err());
        let import = &queue::imports(&kitchen.db).unwrap()[0];
        assert_eq!((import.status.as_str(), import.pages_done), ("stopped", 2));
        assert!(
            import
                .failure
                .as_ref()
                .unwrap()
                .contains("Claude could not be reached")
        );

        kitchen.answers(json!([recipe("Bean Bowls", &["black beans"])]));
        kitchen.import().unwrap_or_else(|e| panic!("{e:#}"));
        assert_eq!(kitchen.api.requests().len(), 3);
        let titles: Vec<_> = queue::waiting(&kitchen.db)
            .unwrap()
            .into_iter()
            .map(|w| w.title)
            .collect();
        assert_eq!(titles, ["Tray Bake", "Bean Bowls"]);
        assert_eq!(queue::imports(&kitchen.db).unwrap().len(), 1);
    }

    #[test]
    fn a_page_claude_cannot_read_is_named_and_the_rest_goes_on() {
        let kitchen = Kitchen::new();
        // Four answers for two runs of pages: which run gets which depends on
        // the order they are asked, so the bad ones are all of the first two
        // rounds' and the good one goes to whichever asks last.
        for _ in 0..3 {
            kitchen
                .api
                .push_message(BetaMessage::mock("{\"recipes\": [{"));
        }
        kitchen.answers(json!([]));
        kitchen.import().unwrap_or_else(|e| panic!("{e:#}"));
        let import = &queue::imports(&kitchen.db).unwrap()[0];
        assert_eq!(import.status, "done");
        assert_eq!(import.pages_missed.len(), 1);
    }

    #[test]
    fn numbers_a_recipe_cannot_have_are_dropped() {
        let mut odd = recipe("Odd", &["lime"]);
        odd["servings"] = json!(0);
        odd["servings_max"] = json!(null);
        odd["calories"] = json!(-5);
        odd["groups"][0]["ingredients"][0]["quantity_max"] = json!(100);
        let odd: ReadRecipe = serde_json::from_value(odd).unwrap();
        let clean = odd.cleaned(&[]).unwrap();
        assert_eq!((clean.servings, clean.macros.calories), (1, None));
        assert_eq!(clean.groups[0].ingredients[0].quantity_max, None);
        let empty: ReadRecipe = serde_json::from_value(recipe("Contents", &[])).unwrap();
        assert_eq!(empty.cleaned(&[]), None);
    }
}
