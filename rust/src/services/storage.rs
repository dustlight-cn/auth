//! Object storage for user avatars and client logos.
//!
//! The legacy service used `cn.dustlight.storage` with a `local` backend or a cloud backend
//! (Alibaba OSS / Tencent COS). This rewrite keeps the same behaviour:
//!   * `local`  -- files under `<local_root>/<prefix>/<key>`, streamed by the server
//!   * `s3`     -- S3 compatible object storage (MinIO, OSS, COS via S3 gateway); the service
//!                 answers `302`/`307` with a presigned URL instead of proxying the payload,
//!                 mirroring the legacy `RestfulStorage` branch.

use hmac::{Hmac, Mac};
use percent_encoding::{AsciiSet, CONTROLS, utf8_percent_encode};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

use crate::config::{S3Config, StorageConfig};
use crate::error::{ApiError, Result};

const ENCODE_SET: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'#')
    .add(b'%')
    .add(b'&')
    .add(b'\'')
    .add(b'(')
    .add(b')')
    .add(b'*')
    .add(b'+')
    .add(b',')
    .add(b'-')
    .add(b'.')
    .add(b'/')
    .add(b':')
    .add(b';')
    .add(b'<')
    .add(b'=')
    .add(b'>')
    .add(b'?')
    .add(b'@')
    .add(b'[')
    .add(b'\\')
    .add(b']')
    .add(b'^')
    .add(b'`')
    .add(b'{')
    .add(b'|')
    .add(b'}');

fn uri_encode(value: &str) -> String {
    utf8_percent_encode(value, ENCODE_SET).to_string()
}

fn uri_encode_path(path: &str) -> String {
    path.split('/')
        .map(uri_encode)
        .collect::<Vec<_>>()
        .join("/")
}

pub enum Backend {
    Local,
    S3(S3Config),
}

pub struct Storage {
    backend: Backend,
    prefix: String,
    root: PathBuf,
    expiration_ms: u64,
}

impl Storage {
    pub fn new(cfg: &StorageConfig) -> Self {
        let backend = match cfg.r#type.to_ascii_lowercase().as_str() {
            "s3" | "oss" | "cos" | "storage" => Backend::S3(cfg.s3.clone()),
            _ => Backend::Local,
        };
        Self {
            backend,
            prefix: cfg.prefix.clone(),
            root: PathBuf::from(&cfg.local_root),
            expiration_ms: cfg.default_expiration,
        }
    }

    /// Cloud backends redirect instead of proxying object bytes (`RestfulStorage`).
    pub fn is_restful(&self) -> bool {
        matches!(self.backend, Backend::S3(_))
    }

    pub fn expiration_secs(&self) -> u64 {
        (self.expiration_ms / 1000).clamp(1, 604_800)
    }

    fn local_path(&self, key: &str) -> PathBuf {
        let mut path = self.root.clone();
        for segment in self.prefix.split('/').filter(|s| !s.is_empty()) {
            path.push(segment);
        }
        for segment in key.split('/').filter(|s| !s.is_empty()) {
            path.push(segment);
        }
        path
    }

    pub async fn exists(&self, key: &str) -> bool {
        match &self.backend {
            Backend::Local => tokio::fs::metadata(self.local_path(key)).await.is_ok(),
            Backend::S3(_) => true,
        }
    }

    pub async fn get(&self, key: &str) -> Result<Vec<u8>> {
        match &self.backend {
            Backend::Local => {
                let path = self.local_path(key);
                tokio::fs::read(&path).await.map_err(|e| {
                    if e.kind() == std::io::ErrorKind::NotFound {
                        ApiError::not_found()
                    } else {
                        ApiError::internal(format!("cannot read object: {e}"))
                    }
                })
            }
            Backend::S3(_) => Err(ApiError::internal("s3 backend is a restful backend")),
        }
    }

    pub async fn put(&self, key: &str, body: &[u8]) -> Result<()> {
        match &self.backend {
            Backend::Local => {
                let path = self.local_path(key);
                if let Some(parent) = path.parent() {
                    tokio::fs::create_dir_all(parent).await?;
                }
                tokio::fs::write(&path, body).await?;
                Ok(())
            }
            Backend::S3(_) => Err(ApiError::internal("s3 backend is a restful backend")),
        }
    }

    pub async fn remove(&self, key: &str) -> Result<()> {
        match &self.backend {
            Backend::Local => {
                let path = self.local_path(key);
                match tokio::fs::remove_file(&path).await {
                    Ok(()) => Ok(()),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                    Err(e) => Err(ApiError::internal(format!("cannot remove object: {e}"))),
                }
            }
            Backend::S3(_) => Ok(()),
        }
    }

    /// Presigned URL valid for `expiration_secs`, used for both upload and download.
    pub fn presigned_url(&self, key: &str, method: &str, _content_type: Option<&str>) -> Result<String> {
        match &self.backend {
            Backend::S3(cfg) => presign_s3(cfg, key, method, self.expiration_secs()),
            Backend::Local => Err(ApiError::internal("local backend has no presigned urls")),
        }
    }
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("hmac accepts any key length");
    mac.update(data);
    mac.finalize().into_bytes().to_vec()
}

fn hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

/// AWS Signature Version 4 presigned URL for S3 compatible storage.
fn presign_s3(cfg: &S3Config, key: &str, method: &str, expires: u64) -> Result<String> {
    if cfg.endpoint.trim().is_empty() || cfg.bucket.trim().is_empty() {
        return Err(ApiError::internal("s3 endpoint/bucket is not configured"));
    }
    let endpoint = cfg.endpoint.trim_end_matches('/');
    let url = url::Url::parse(endpoint)
        .map_err(|e| ApiError::internal(format!("invalid s3 endpoint: {e}")))?;
    let host = url
        .host_str()
        .ok_or_else(|| ApiError::internal("invalid s3 endpoint"))?
        .to_string();
    let host_header = match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host,
    };
    let scheme = url.scheme();
    let object_path = if cfg.path_style {
        format!(
            "/{}/{}",
            uri_encode(&cfg.bucket),
            uri_encode_path(key.trim_start_matches('/'))
        )
    } else {
        format!("/{}", uri_encode_path(key.trim_start_matches('/')))
    };
    let host_for_url = if cfg.path_style {
        host_header.clone()
    } else {
        format!("{}.{}", cfg.bucket, host_header)
    };
    let canonical_uri = object_path.clone();

    let now = chrono::Utc::now();
    let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
    let date_stamp = now.format("%Y%m%d").to_string();
    let credential_scope = format!("{date_stamp}/{}/s3/aws4_request", cfg.region);
    let credential = format!("{}/{}", cfg.access_key_id, credential_scope);

    let mut params: Vec<(String, String)> = vec![
        ("X-Amz-Algorithm".into(), "AWS4-HMAC-SHA256".into()),
        ("X-Amz-Credential".into(), credential),
        ("X-Amz-Date".into(), amz_date.clone()),
        ("X-Amz-Expires".into(), expires.to_string()),
        ("X-Amz-SignedHeaders".into(), "host".into()),
    ];
    params.sort();
    let canonical_query = params
        .iter()
        .map(|(k, v)| format!("{}={}", uri_encode(k), uri_encode(v)))
        .collect::<Vec<_>>()
        .join("&");

    let canonical_request = format!(
        "{method}\n{canonical_uri}\n{canonical_query}\nhost:{host_header}\n\nhost\nUNSIGNED-PAYLOAD"
    );
    let string_to_sign = format!(
        "AWS4-HMAC-SHA256\n{amz_date}\n{credential_scope}\n{}",
        hex_lower(&Sha256::digest(canonical_request.as_bytes()))
    );

    let mut signing_key = hmac_sha256(
        format!("AWS4{}", cfg.secret_access_key).as_bytes(),
        date_stamp.as_bytes(),
    );
    signing_key = hmac_sha256(&signing_key, cfg.region.as_bytes());
    signing_key = hmac_sha256(&signing_key, b"s3");
    signing_key = hmac_sha256(&signing_key, b"aws4_request");
    let signature = hex_lower(&hmac_sha256(&signing_key, string_to_sign.as_bytes()));

    Ok(format!(
        "{scheme}://{host_for_url}{canonical_uri}?{canonical_query}&X-Amz-Signature={signature}"
    ))
}