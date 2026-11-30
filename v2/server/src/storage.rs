//! File storage for avatars, logos and the site icon.
//!
//! Two backends share one interface:
//!   * `local` - files under `storage.root` (default, no external dependency);
//!   * `s3`    - any S3 compatible object storage (Tencent COS, Aliyun OSS, AWS S3, MinIO),
//!     signed with AWS Signature Version 4.
//!
//! The database only stores the object key; serving goes through this server so switching
//! backends never changes a public URL.

use std::path::{Path, PathBuf};

use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

use crate::config::{S3Config, StorageConfig};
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

fn safe_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 256
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '/'))
        && !key.contains("..")
}

fn object_key(prefix: &str, kind: &str, id: i64, ext: &str) -> String {
    let prefix = prefix.trim_matches('/');
    if prefix.is_empty() {
        format!("{kind}/{id}.{ext}")
    } else {
        format!("{prefix}/{kind}/{id}.{ext}")
    }
}

/// Store `bytes` and return the object key.
pub async fn save(
    config: &StorageConfig,
    kind: &str,
    id: i64,
    ext: &str,
    bytes: &[u8],
) -> Result<String> {
    if config.mode == "s3" {
        let key = object_key(&config.s3.prefix, kind, id, ext);
        s3_put(&config.s3, &key, bytes, mime_for_key(&key)).await?;
        // drop older objects with a different extension
        for other in ["png", "jpg", "webp"] {
            if other != ext {
                let stale = object_key(&config.s3.prefix, kind, id, other);
                let _ = s3_delete(&config.s3, &stale).await;
            }
        }
        Ok(key)
    } else {
        let key = format!("{kind}/{id}.{ext}");
        if !safe_key(&key) {
            return Err(ApiError::internal("invalid storage key"));
        }
        let mut directory = PathBuf::from(&config.root);
        directory.push(kind);
        std::fs::create_dir_all(&directory)
            .map_err(|e| ApiError::internal(format!("cannot create storage directory: {e}")))?;
        directory.push(format!("{id}.{ext}"));
        std::fs::write(&directory, bytes)
            .map_err(|e| ApiError::internal(format!("cannot write file: {e}")))?;
        for other in ["png", "jpg", "webp"] {
            if other != ext {
                let mut stale = PathBuf::from(&config.root);
                stale.push(kind);
                stale.push(format!("{id}.{other}"));
                let _ = std::fs::remove_file(stale);
            }
        }
        Ok(key)
    }
}

/// Where a browser should fetch the object from, or `None` when this server has to stream it.
///
/// A configured `public_url` (a CDN in front of the bucket) gives stable, cacheable URLs;
/// otherwise an S3 presigned URL is generated so the bucket can stay private.
pub fn redirect_url(config: &StorageConfig, key: &str, ttl_secs: u64) -> Result<Option<String>> {
    if !safe_key(key) {
        return Err(ApiError::internal("invalid storage key"));
    }
    let public = config.public_url.trim().trim_end_matches('/');
    if !public.is_empty() {
        return Ok(Some(format!("{public}/{key}")));
    }
    if config.mode == "s3" && !config.s3.endpoint.trim().is_empty() {
        return presign_get(&config.s3, key, ttl_secs).map(Some);
    }
    Ok(None)
}

fn presign_get(s3: &S3Config, key: &str, ttl_secs: u64) -> Result<String> {
    let target = target(s3, key)?;
    let now = chrono::Utc::now();
    let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
    let date = now.format("%Y%m%d").to_string();
    let scope = format!("{date}/{}/s3/aws4_request", s3.region);
    let credential = format!("{}/{scope}", s3.access_key);
    let mut params: Vec<(String, String)> = vec![
        ("X-Amz-Algorithm".into(), "AWS4-HMAC-SHA256".into()),
        ("X-Amz-Credential".into(), credential),
        ("X-Amz-Date".into(), amz_date.clone()),
        ("X-Amz-Expires".into(), ttl_secs.to_string()),
        ("X-Amz-SignedHeaders".into(), "host".into()),
        (
            "response-content-type".into(),
            mime_for_key(key).to_string(),
        ),
        (
            "response-cache-control".into(),
            "public, max-age=300".into(),
        ),
    ];
    params.sort();
    let canonical_query = params
        .iter()
        .map(|(k, v)| format!("{}={}", uri_encode(k), uri_encode(v)))
        .collect::<Vec<_>>()
        .join("&");
    let canonical_request = format!(
        "GET
{}
{canonical_query}
host:{}

host
UNSIGNED-PAYLOAD",
        target.canonical_uri, target.host
    );
    let string_to_sign = format!(
        "AWS4-HMAC-SHA256
{amz_date}
{scope}
{}",
        sha256_hex(canonical_request.as_bytes())
    );
    let mut key = hmac(format!("AWS4{}", s3.secret_key).as_bytes(), &date);
    key = hmac(&key, &s3.region);
    key = hmac(&key, "s3");
    key = hmac(&key, "aws4_request");
    let signature = hex(&hmac(&key, &string_to_sign));
    Ok(format!(
        "{}?{canonical_query}&X-Amz-Signature={signature}",
        target.url
    ))
}

pub async fn load(config: &StorageConfig, key: &str) -> Result<Vec<u8>> {
    if !safe_key(key) {
        return Err(ApiError::internal("invalid storage key"));
    }
    if config.mode == "s3" {
        s3_get(&config.s3, key).await
    } else {
        let path: PathBuf = Path::new(&config.root).join(key);
        std::fs::read(&path).map_err(|_| ApiError::new(crate::error::code::RESOURCE_NOT_FOUND))
    }
}

pub async fn remove(config: &StorageConfig, key: &str) {
    if !safe_key(key) {
        return;
    }
    if config.mode == "s3" {
        let _ = s3_delete(&config.s3, key).await;
    } else {
        let _ = std::fs::remove_file(Path::new(&config.root).join(key));
    }
}

// ------------------------------------------------------------------ S3 (SigV4)

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn sha256_hex(data: &[u8]) -> String {
    hex(&Sha256::digest(data))
}

fn hmac(key: &[u8], data: &str) -> Vec<u8> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("hmac accepts any key length");
    mac.update(data.as_bytes());
    mac.finalize().into_bytes().to_vec()
}

fn uri_encode(value: &str) -> String {
    let mut out = String::new();
    for byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(*byte as char)
            }
            other => out.push_str(&format!("%{:02X}", other)),
        }
    }
    out
}

struct Target {
    url: String,
    host: String,
    canonical_uri: String,
}

fn target(s3: &S3Config, key: &str) -> Result<Target> {
    let endpoint = s3.endpoint.trim_end_matches('/');
    let parsed = url::Url::parse(endpoint)
        .map_err(|e| ApiError::internal(format!("invalid storage endpoint: {e}")))?;
    let host = parsed
        .host_str()
        .ok_or_else(|| ApiError::internal("storage endpoint has no host"))?
        .to_string();
    let port = parsed.port().map(|p| format!(":{p}")).unwrap_or_default();
    let encoded_key = key.split('/').map(uri_encode).collect::<Vec<_>>().join("/");
    if s3.force_path_style {
        Ok(Target {
            url: format!("{endpoint}/{}/{encoded_key}", s3.bucket),
            host: format!("{host}{port}"),
            canonical_uri: format!("/{}/{}", s3.bucket, encoded_key),
        })
    } else {
        Ok(Target {
            url: format!(
                "{}://{}.{}{}/{}",
                parsed.scheme(),
                s3.bucket,
                host,
                port,
                encoded_key
            ),
            host: format!("{}.{}{}", s3.bucket, host, port),
            canonical_uri: format!("/{encoded_key}"),
        })
    }
}

fn signed_headers(
    s3: &S3Config,
    method: &str,
    target: &Target,
    payload_hash: &str,
) -> Vec<(String, String)> {
    signed_headers_with_type(s3, method, target, payload_hash, None)
}

fn signed_headers_with_type(
    s3: &S3Config,
    method: &str,
    target: &Target,
    payload_hash: &str,
    content_type: Option<&str>,
) -> Vec<(String, String)> {
    let now = chrono::Utc::now();
    let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
    let date = now.format("%Y%m%d").to_string();
    let canonical_headers = match content_type {
        Some(value) => format!(
            "content-type:{value}\nhost:{}\nx-amz-content-sha256:{payload_hash}\nx-amz-date:{amz_date}\n",
            target.host
        ),
        None => format!(
            "host:{}\nx-amz-content-sha256:{payload_hash}\nx-amz-date:{amz_date}\n",
            target.host
        ),
    };
    let signed = match content_type {
        Some(_) => "content-type;host;x-amz-content-sha256;x-amz-date",
        None => "host;x-amz-content-sha256;x-amz-date",
    };
    let canonical_request = format!(
        "{method}\n{}\n\n{canonical_headers}\n{signed}\n{payload_hash}",
        target.canonical_uri
    );
    let scope = format!("{date}/{}/s3/aws4_request", s3.region);
    let string_to_sign = format!(
        "AWS4-HMAC-SHA256\n{amz_date}\n{scope}\n{}",
        sha256_hex(canonical_request.as_bytes())
    );
    let mut key = hmac(format!("AWS4{}", s3.secret_key).as_bytes(), &date);
    key = hmac(&key, &s3.region);
    key = hmac(&key, "s3");
    key = hmac(&key, "aws4_request");
    let signature = hex(&hmac(&key, &string_to_sign));
    vec![
        ("host".into(), target.host.clone()),
        ("x-amz-date".into(), amz_date.clone()),
        ("x-amz-content-sha256".into(), payload_hash.to_string()),
        (
            "authorization".into(),
            format!(
                "AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={signed}, Signature={signature}",
                s3.access_key
            ),
        ),
    ]
}

async fn s3_put(s3: &S3Config, key: &str, bytes: &[u8], content_type: &str) -> Result<()> {
    let target = target(s3, key)?;
    let payload_hash = sha256_hex(bytes);
    let headers = signed_headers_with_type(s3, "PUT", &target, &payload_hash, Some(content_type));
    let client = reqwest::Client::new();
    let mut request = client
        .put(&target.url)
        .header("content-type", content_type)
        .body(bytes.to_vec());
    for (name, value) in &headers {
        request = request.header(name.as_str(), value.as_str());
    }
    let response = request
        .send()
        .await
        .map_err(|e| ApiError::internal(format!("s3 request failed: {e}")))?;
    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        return Err(ApiError::internal(format!(
            "s3 put failed: {status} {body}"
        )));
    }
    Ok(())
}

async fn s3_get(s3: &S3Config, key: &str) -> Result<Vec<u8>> {
    let target = target(s3, key)?;
    let payload_hash = sha256_hex(b"");
    let headers = signed_headers(s3, "GET", &target, &payload_hash);
    let client = reqwest::Client::new();
    let mut request = client.get(&target.url);
    for (name, value) in &headers {
        request = request.header(name.as_str(), value.as_str());
    }
    let response = request
        .send()
        .await
        .map_err(|e| ApiError::internal(format!("s3 request failed: {e}")))?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Err(ApiError::new(crate::error::code::RESOURCE_NOT_FOUND));
    }
    if !response.status().is_success() {
        let status = response.status();
        return Err(ApiError::internal(format!("s3 get failed: {status}")));
    }
    response
        .bytes()
        .await
        .map(|value| value.to_vec())
        .map_err(|e| ApiError::internal(format!("s3 body failed: {e}")))
}

async fn s3_delete(s3: &S3Config, key: &str) -> Result<()> {
    let target = target(s3, key)?;
    let payload_hash = sha256_hex(b"");
    let headers = signed_headers(s3, "DELETE", &target, &payload_hash);
    let client = reqwest::Client::new();
    let mut request = client.delete(&target.url);
    for (name, value) in &headers {
        request = request.header(name.as_str(), value.as_str());
    }
    let response = request
        .send()
        .await
        .map_err(|e| ApiError::internal(format!("s3 request failed: {e}")))?;
    if response.status().is_success() || response.status() == reqwest::StatusCode::NOT_FOUND {
        Ok(())
    } else {
        Err(ApiError::internal(format!(
            "s3 delete failed: {}",
            response.status()
        )))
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
        assert!(!safe_key("../../etc/passwd"));
        assert!(safe_key("avatars/1.png"));
    }

    #[test]
    fn keys_respect_the_prefix() {
        assert_eq!(object_key("", "avatars", 7, "png"), "avatars/7.png");
        assert_eq!(
            object_key("upload/auth/", "avatars", 7, "png"),
            "upload/auth/avatars/7.png"
        );
    }

    #[test]
    fn virtual_host_and_path_style_urls() {
        let mut s3 = S3Config {
            endpoint: "https://cos.ap-guangzhou.myqcloud.com".into(),
            bucket: "auth-1251585190".into(),
            region: "ap-guangzhou".into(),
            ..S3Config::default()
        };
        let url = target(&s3, "upload/auth/avatars/1.png").unwrap();
        assert_eq!(
            url.url,
            "https://auth-1251585190.cos.ap-guangzhou.myqcloud.com/upload/auth/avatars/1.png"
        );
        assert_eq!(url.canonical_uri, "/upload/auth/avatars/1.png");
        s3.force_path_style = true;
        let url = target(&s3, "a/b.png").unwrap();
        assert_eq!(
            url.url,
            "https://cos.ap-guangzhou.myqcloud.com/auth-1251585190/a/b.png"
        );
        assert_eq!(url.canonical_uri, "/auth-1251585190/a/b.png");
    }
}
