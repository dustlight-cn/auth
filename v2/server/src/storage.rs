//! Local file storage for avatars and application logos.
//!
//! Files live under `storage.root` as `<kind>/<id>.<ext>`; the database only stores that key.
//! Serving goes through `GET /v2/users/{uid}/avatar` and `GET /v2/apps/{aid}/logo`, so a later
//! switch to object storage only changes this module.

use std::path::{Path, PathBuf};

use crate::error::{ApiError, Result};

/// Detect an image type from its magic bytes. Only PNG, JPEG and WebP are accepted.
pub fn detect_image(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Some(("image/png", "png"));
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some(("image/jpeg", "jpg"));
    }
    if bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some(("image/webp", "webp"));
    }
    None
}

pub fn mime_for_key(key: &str) -> &'static str {
    match key.rsplit('.').next().unwrap_or_default() {
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        _ => "image/png",
    }
}

fn safe_component(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '/'))
        && !value.contains("..")
}

pub fn save(root: &str, kind: &str, id: i64, ext: &str, bytes: &[u8]) -> Result<String> {
    let key = format!("{kind}/{id}.{ext}");
    if !safe_component(&key) {
        return Err(ApiError::internal("invalid storage key"));
    }
    let mut path = PathBuf::from(root);
    path.push(kind);
    std::fs::create_dir_all(&path)
        .map_err(|e| ApiError::internal(format!("cannot create storage directory: {e}")))?;
    path.push(format!("{id}.{ext}"));
    std::fs::write(&path, bytes)
        .map_err(|e| ApiError::internal(format!("cannot write file: {e}")))?;
    // remove a previous file with another extension so only one avatar/logo exists
    for other in ["png", "jpg", "webp"] {
        if other != ext {
            let mut stale = PathBuf::from(root);
            stale.push(kind);
            stale.push(format!("{id}.{other}"));
            let _ = std::fs::remove_file(stale);
        }
    }
    Ok(key)
}

pub fn load(root: &str, key: &str) -> Result<Vec<u8>> {
    if !safe_component(key) {
        return Err(ApiError::internal("invalid storage key"));
    }
    let path: PathBuf = Path::new(root).join(key);
    std::fs::read(&path).map_err(|_| ApiError::new(crate::error::code::RESOURCE_NOT_FOUND))
}

pub fn remove(root: &str, key: &str) {
    if safe_component(key) {
        let _ = std::fs::remove_file(Path::new(root).join(key));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_png_jpeg_and_webp() {
        let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0];
        assert_eq!(detect_image(&png), Some(("image/png", "png")));
        let jpeg = [0xFF, 0xD8, 0xFF, 0xE0, 0, 0];
        assert_eq!(detect_image(&jpeg), Some(("image/jpeg", "jpg")));
        let mut webp = b"RIFF____WEBPVP8 ".to_vec();
        webp[4] = 0;
        assert_eq!(detect_image(&webp), Some(("image/webp", "webp")));
        assert_eq!(detect_image(b"<svg></svg>"), None);
    }

    #[test]
    fn rejects_path_traversal_keys() {
        assert!(load("/tmp/nonexistent-root", "../../etc/passwd").is_err());
    }
}
