//! What a cookbook's PDF gives an import: each page's text, the links on it,
//! which pages hold one recipe, and the recipe's photo.

use std::collections::HashSet;
use std::ops::RangeInclusive;

use anyhow::{Context, Result};
use image::{ImageReader, codecs::jpeg::JpegEncoder, imageops::FilterType};
use lopdf::{Dictionary, Document, Object, ObjectId};

/// The longest side a kept photo has, the same as one sent from the app.
const LONGEST: u32 = 1600;
/// Anything smaller is an icon or a rule, not a recipe's photo.
const SMALLEST_PHOTO: u32 = 300;
/// A page with a title, macros and a blurb is shorter than this; one with a
/// recipe's ingredients and steps is longer.
const OPENING_LENGTH: usize = 700;

pub struct Book {
    document: Document,
    pages: Vec<Page>,
}

struct Page {
    id: ObjectId,
    text: String,
    links: Vec<String>,
}

impl Book {
    pub fn read(bytes: &[u8]) -> Result<Self> {
        let document = Document::load_mem(bytes).context("this is not a PDF meely can read")?;
        let pages = document
            .get_pages()
            .into_iter()
            .map(|(number, id)| Page {
                id,
                // A page whose text cannot be read, such as a scan, has none.
                text: document.extract_text(&[number]).unwrap_or_default(),
                links: links(&document, id),
            })
            .collect();
        Ok(Self { document, pages })
    }

    pub fn len(&self) -> usize {
        self.pages.len()
    }

    /// The pages to read together, numbered from 1, one run of them for each
    /// recipe: a page of its own, or a page with its photo, title and macros
    /// and the one after it with its ingredients. Pages with no sign of a
    /// recipe, such as the contents, are left out.
    pub fn recipes(&self) -> Vec<RangeInclusive<usize>> {
        let mut found = Vec::new();
        let mut n = 1;
        while n <= self.len() {
            let page = &self.pages[n - 1];
            let next = self.pages.get(n);
            if page.opens_a_recipe() && next.is_some_and(Page::has_ingredients) {
                found.push(n..=n + 1);
                n += 2;
                continue;
            }
            if page.has_ingredients() || page.has_macros() || !page.links.is_empty() {
                found.push(n..=n);
            }
            n += 1;
        }
        found
    }

    pub fn text(&self, pages: RangeInclusive<usize>) -> String {
        let texts: Vec<&str> = pages.map(|n| self.pages[n - 1].text.trim()).collect();
        texts.join("\n\n")
    }

    /// The web links on `pages`, each once.
    pub fn links(&self, pages: RangeInclusive<usize>) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        for url in pages.flat_map(|n| &self.pages[n - 1].links) {
            if !found.contains(url) {
                found.push(url.clone());
            }
        }
        found
    }

    /// The largest photo on `pages` as a JPEG no larger than the app sends,
    /// or None when no photo on them can be read.
    pub fn photo(&self, pages: RangeInclusive<usize>) -> Option<Vec<u8>> {
        let mut images = Vec::new();
        let mut seen = HashSet::new();
        for n in pages {
            let Ok((own, inherited)) = self.document.get_page_resources(self.pages[n - 1].id)
            else {
                continue;
            };
            let inherited = inherited
                .iter()
                .filter_map(|id| self.document.get_dictionary(*id).ok());
            for resources in own.into_iter().chain(inherited) {
                self.images(resources, &mut seen, &mut images);
            }
        }
        images.sort_by_key(|(pixels, _)| std::cmp::Reverse(*pixels));
        images.iter().find_map(|(_, jpeg)| shrunk(jpeg))
    }

    /// Gathers the JPEGs `resources` draws, and those drawn by the forms it
    /// draws, with how many pixels each has.
    fn images<'a>(
        &'a self,
        resources: &'a Dictionary,
        seen: &mut HashSet<ObjectId>,
        found: &mut Vec<(i64, &'a [u8])>,
    ) {
        let document = &self.document;
        let Ok(drawn) = resources
            .get_deref(b"XObject", document)
            .and_then(Object::as_dict)
        else {
            return;
        };
        for (_, object) in drawn.iter() {
            let Ok(id) = object.as_reference() else {
                continue;
            };
            if !seen.insert(id) {
                continue;
            }
            let Ok(stream) = document.get_object(id).and_then(Object::as_stream) else {
                continue;
            };
            match stream.dict.get(b"Subtype").and_then(Object::as_name) {
                Ok(b"Form") => {
                    if let Ok(inner) = stream
                        .dict
                        .get_deref(b"Resources", document)
                        .and_then(Object::as_dict)
                    {
                        self.images(inner, seen, found);
                    }
                }
                Ok(b"Image") if stream.filters().is_ok_and(|f| f == [b"DCTDecode"]) => {
                    let side = |name| stream.dict.get(name).and_then(Object::as_i64).unwrap_or(0);
                    found.push((side(b"Width") * side(b"Height"), &stream.content));
                }
                _ => {}
            }
        }
    }
}

impl Page {
    /// Whether the page says `word`. The books' text comes out with breaks
    /// inside words, as in "C A LORIES", so none are looked at.
    fn says(&self, word: &str) -> bool {
        let text: String = self
            .text
            .chars()
            .filter(|c| !c.is_whitespace())
            .flat_map(char::to_lowercase)
            .collect();
        text.contains(word)
    }

    fn has_ingredients(&self) -> bool {
        self.says("ingredient")
    }

    fn has_macros(&self) -> bool {
        self.says("protein") && self.says("carb")
    }

    fn opens_a_recipe(&self) -> bool {
        self.text.len() < OPENING_LENGTH
            && (self.has_macros() || (!self.links.is_empty() && !self.has_ingredients()))
    }
}

/// The addresses the page's links open.
fn links(document: &Document, page: ObjectId) -> Vec<String> {
    let Ok(notes) = document.get_page_annotations(page) else {
        return Vec::new();
    };
    notes
        .iter()
        .filter_map(|note| {
            let action = note.get_deref(b"A", document).ok()?.as_dict().ok()?;
            let url = action.get_deref(b"URI", document).ok()?.as_str().ok()?;
            Some(String::from_utf8_lossy(url).into_owned())
        })
        .collect()
}

/// `jpeg` with its longest side brought down to `LONGEST`, or None when it
/// is too small to be a photo or cannot be read.
fn shrunk(jpeg: &[u8]) -> Option<Vec<u8>> {
    let image = ImageReader::with_format(std::io::Cursor::new(jpeg), image::ImageFormat::Jpeg)
        .decode()
        .ok()?;
    if image.width().min(image.height()) < SMALLEST_PHOTO {
        return None;
    }
    let image = if image.width().max(image.height()) > LONGEST {
        image.resize(LONGEST, LONGEST, FilterType::Triangle)
    } else {
        image
    };
    let mut bytes = Vec::new();
    JpegEncoder::new_with_quality(&mut bytes, 82)
        .encode_image(&image.to_rgb8())
        .ok()?;
    Some(bytes)
}

/// A made-up cookbook: a contents page; a recipe on one page with its photo
/// inside a form; one across two pages, its photo on the first beside an
/// icon and a smaller photo; and a page of tips.
#[cfg(test)]
pub fn sample() -> Vec<u8> {
    use lopdf::content::{Content, Operation};
    use lopdf::{Stream, StringFormat, dictionary};

    let photo = |document: &mut Document, width: u32, height: u32| {
        let mut jpeg = Vec::new();
        JpegEncoder::new(&mut jpeg)
            .encode_image(&image::RgbImage::from_pixel(
                width,
                height,
                image::Rgb([200, 120, 40]),
            ))
            .unwrap();
        let about = dictionary! {
            "Type" => "XObject", "Subtype" => "Image", "Filter" => "DCTDecode",
            "Width" => i64::from(width), "Height" => i64::from(height),
            "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8,
        };
        document.add_object(Stream::new(about, jpeg))
    };
    let mut document = Document::with_version("1.5");
    let icon = photo(&mut document, 40, 40);
    let inset = photo(&mut document, 400, 400);
    let tray = photo(&mut document, 2000, 1000);
    let bowl = photo(&mut document, 900, 1200);
    let form = document.add_object(Stream::new(
        dictionary! {
            "Type" => "XObject", "Subtype" => "Form",
            "Resources" => dictionary! { "XObject" => dictionary! { "Tray" => tray } },
        },
        Vec::new(),
    ));
    let font = document.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica",
    });
    let method = "Stir it all together and bake until golden. ".repeat(20);
    let method = method.as_str();
    let tiktok = "https://www.tiktok.com/@madeup/video/1";
    let shop = "https://example.com/shop";
    let pages: [(&[&str], Vec<ObjectId>, &[&str]); 5] = [
        (&["Contents", "Tray bake 2", "Bean bowls 3"], vec![], &[]),
        (
            &[
                "Tray bake",
                "480 C",
                "A",
                "LORIES 40g PRO",
                "TEIN 30g CARBS",
                "Ingre",
                "dients",
                "500g chicken",
                method,
            ],
            vec![form],
            &[tiktok, shop, tiktok],
        ),
        (
            &[
                "Bean bowls",
                "390 CALORIES 24g PROTEIN 50g CARBS",
                "Minimal ingredients!",
            ],
            vec![icon, inset, bowl],
            &["https://youtu.be/madeup"],
        ),
        (
            &["INGREDIENTS (4 SERVINGS)", "2 cans black beans", method],
            vec![],
            &[],
        ),
        (&["Storage tips", method], vec![], &[]),
    ];
    let parent = document.new_object_id();
    let mut kids: Vec<Object> = Vec::new();
    for (lines, images, urls) in pages {
        let mut drawn = vec![Operation::new("BT", vec![])];
        drawn.push(Operation::new("Tf", vec!["F1".into(), 12.into()]));
        for line in lines {
            drawn.push(Operation::new("Td", vec![0.into(), 14.into()]));
            let text = Object::String(line.as_bytes().to_vec(), StringFormat::Literal);
            drawn.push(Operation::new("Tj", vec![text]));
        }
        drawn.push(Operation::new("ET", vec![]));
        let content = Content { operations: drawn }.encode().unwrap();
        let content = document.add_object(Stream::new(Dictionary::new(), content));
        let mut names = Dictionary::new();
        for (n, id) in images.into_iter().enumerate() {
            names.set(format!("X{n}"), id);
        }
        let notes: Vec<Object> = urls
            .iter()
            .map(|url| {
                dictionary! {
                    "Type" => "Annot", "Subtype" => "Link",
                    "Rect" => vec![0.into(), 0.into(), 9.into(), 9.into()],
                    "A" => dictionary! { "S" => "URI", "URI" => Object::string_literal(*url) },
                }
                .into()
            })
            .collect();
        let page = document.add_object(dictionary! {
            "Type" => "Page", "Parent" => parent, "Contents" => content, "Annots" => notes,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            "Resources" => dictionary! {
                "Font" => dictionary! { "F1" => font }, "XObject" => names,
            },
        });
        kids.push(page.into());
    }
    let count = i64::try_from(kids.len()).unwrap();
    document.objects.insert(
        parent,
        dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => count }.into(),
    );
    let catalog = document.add_object(dictionary! { "Type" => "Catalog", "Pages" => parent });
    document.trailer.set("Root", catalog);
    let mut bytes = Vec::new();
    document.save_to(&mut bytes).unwrap();
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recipe_is_one_page_or_the_two_it_spreads_over() {
        let book = Book::read(&sample()).unwrap();
        assert_eq!(book.len(), 5);
        assert_eq!(book.recipes(), [2..=2, 3..=4]);
        let text = book.text(3..=4);
        assert!(
            text.contains("Bean bowls") && text.contains("2 cans black beans"),
            "{text}"
        );
        assert_eq!(
            book.links(2..=2),
            [
                "https://www.tiktok.com/@madeup/video/1",
                "https://example.com/shop"
            ]
        );
    }

    #[test]
    fn the_largest_photo_is_taken_and_brought_down_to_size() {
        let book = Book::read(&sample()).unwrap();
        let size = |pages| {
            let jpeg = book.photo(pages)?;
            let size = imagesize::blob_size(&jpeg).unwrap();
            Some((size.width, size.height))
        };
        assert_eq!(size(2..=2), Some((1600, 800)));
        assert_eq!(size(3..=4), Some((900, 1200)));
        assert_eq!(size(1..=1), None);
    }

    #[test]
    fn a_file_that_is_not_a_pdf_is_refused() {
        assert!(Book::read(b"not a pdf").is_err());
    }
}
