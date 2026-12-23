//! Recipe photos, kept as files in the photos folder beside the database and
//! named by the SHA-256 of their bytes, so the same image is stored once.

use std::fmt::Write as _;
use std::path::Path;

use anyhow::{Context, Result};
use imagesize::ImageType;
use rusqlite::Connection;
use sha2::{Digest, Sha256};

use crate::recipe::Photo;
use crate::store;

/// Keeps `bytes` as a photo file, unless it is one already, and answers it,
/// or why it is not a photo meely takes, in words for the app. Only JPEG,
/// PNG and WebP are taken, judged by the bytes rather than what the request
/// says they are; the app sends a JPEG it has shrunk.
pub fn keep(dir: &Path, bytes: &[u8]) -> Result<Result<Photo, &'static str>> {
    let ext = match imagesize::image_type(bytes) {
        Ok(ImageType::Jpeg) => "jpg",
        Ok(ImageType::Png) => "png",
        Ok(ImageType::Webp) => "webp",
        _ => return Ok(Err("A photo has to be a JPEG, PNG or WebP image.")),
    };
    let Ok(size) = imagesize::blob_size(bytes) else {
        return Ok(Err("That photo could not be read. Try another one."));
    };
    let mut file = String::with_capacity(64 + 5);
    for byte in Sha256::digest(bytes) {
        write!(file, "{byte:02x}").expect("writing to a String");
    }
    file.push('.');
    file.push_str(ext);

    let path = dir.join(&file);
    if !path.is_file() {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        // Written aside and renamed, so a photo file is never half there.
        let partial = dir.join(format!("{file}.partial"));
        std::fs::write(&partial, bytes)
            .with_context(|| format!("writing {}", partial.display()))?;
        if let Err(e) = std::fs::rename(&partial, &path) {
            let _ = std::fs::remove_file(&partial);
            return Err(e).with_context(|| format!("moving {} into place", path.display()));
        }
    }
    Ok(Ok(Photo {
        file,
        width: i64::try_from(size.width)?,
        height: i64::try_from(size.height)?,
    }))
}

/// Whether `file` is a name `keep` gives, so a request can never name a file
/// outside the photos folder.
pub fn is_name(file: &str) -> bool {
    let Some((hash, ext)) = file.split_once('.') else {
        return false;
    };
    hash.len() == 64
        && hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        && matches!(ext, "jpg" | "png" | "webp")
}

/// Removes those of `files` no recipe shows any more. Anything that goes
/// wrong is only logged: the recipe change it follows is already kept, and
/// a photo left behind costs only space.
pub fn remove_unused(db: &Connection, dir: &Path, files: &[String]) {
    for file in files {
        let in_use = match store::photo_in_use(db, file) {
            Ok(in_use) => in_use,
            Err(e) => {
                eprintln!("meely: checking whether {file} is still shown: {e:#}");
                continue;
            }
        };
        if is_name(file) && !in_use {
            let path = dir.join(file);
            if let Err(e) = std::fs::remove_file(&path)
                && e.kind() != std::io::ErrorKind::NotFound
            {
                eprintln!("meely: removing {}: {e}", path.display());
            }
        }
    }
}

/// The start of a PNG `width` pixels wide: as much of one as a photo's
/// type and size are read from.
#[cfg(test)]
pub fn png(width: u32) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    bytes.extend(width.to_be_bytes());
    bytes.extend(300u32.to_be_bytes());
    bytes.extend([8, 6, 0, 0, 0, 0, 0, 0, 0]);
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_photo_is_kept_under_its_hash_and_anything_else_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let photo = keep(dir.path(), &png(400)).unwrap().unwrap();
        assert!(is_name(&photo.file) && photo.file.ends_with(".png"));
        assert_eq!((photo.width, photo.height), (400, 300));
        assert_eq!(
            std::fs::read(dir.path().join(&photo.file)).unwrap(),
            png(400)
        );
        assert_eq!(keep(dir.path(), &png(400)).unwrap().unwrap(), photo);

        assert!(keep(dir.path(), b"not a picture").unwrap().is_err());
        for name in [
            "../meely.db",
            "abc.png",
            &photo.file.replace(".png", ".gif"),
        ] {
            assert!(!is_name(name), "{name}");
        }
    }

    #[test]
    fn a_photo_that_cannot_be_put_in_place_leaves_nothing_behind() {
        let dir = tempfile::tempdir().unwrap();
        let photo = keep(dir.path(), &png(400)).unwrap().unwrap();
        std::fs::remove_file(dir.path().join(&photo.file)).unwrap();
        // A folder where the photo goes makes moving it into place fail.
        std::fs::create_dir(dir.path().join(&photo.file)).unwrap();

        assert!(keep(dir.path(), &png(400)).is_err());
        let left: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        assert_eq!(left, [photo.file]);
    }
}
