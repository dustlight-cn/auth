//! RS256 JWT support: signing, verification and the JWK set published at `/v1/jwk`.
//!
//! Mirrors `JwtAccessTokenConverter` from Spring Security OAuth2 (HMAC disabled, RSA only)
//! combined with the Nimbus `JWKSet` representation used by `TokenController#getJwk`.

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use rsa::pkcs1::DecodeRsaPrivateKey;
use rsa::pkcs8::DecodePrivateKey;
use rsa::pkcs8::DecodePublicKey;
use rsa::pkcs8::EncodePublicKey;
use rsa::traits::PublicKeyParts;
use rsa::RsaPublicKey;
use serde_json::{json, Map, Value};

use crate::error::{ApiError, Result};

pub struct Jwt {
    encoding: EncodingKey,
    decoding: DecodingKey,
    header: Header,
    jwk_set: Value,
}

impl Jwt {
    pub fn new(signing_pem: &str, verifier_pem: &str) -> std::result::Result<Self, String> {
        let signing_pem = signing_pem.trim();
        let verifier_pem = verifier_pem.trim();
        if signing_pem.is_empty() && verifier_pem.is_empty() {
            return Err("jwt keys are not configured".into());
        }

        let encoding = EncodingKey::from_rsa_pem(signing_pem.as_bytes())
            .map_err(|e| format!("invalid jwt signing key: {e}"))?;

        let public_pem = if verifier_pem.is_empty() {
            // Derive the public key from the private key when only the signing key is given.
            let private = rsa::RsaPrivateKey::from_pkcs1_pem(signing_pem)
                .or_else(|_| rsa::RsaPrivateKey::from_pkcs8_pem(signing_pem))
                .map_err(|e| format!("invalid jwt signing key: {e}"))?;
            private
                .to_public_key()
                .to_public_key_pem(rsa::pkcs8::LineEnding::LF)
                .map_err(|e| format!("cannot encode public key: {e}"))?
        } else {
            verifier_pem.to_string()
        };

        let decoding = DecodingKey::from_rsa_pem(public_pem.as_bytes())
            .map_err(|e| format!("invalid jwt verifier key: {e}"))?;

        let public = RsaPublicKey::from_public_key_pem(&public_pem)
            .map_err(|e| format!("invalid jwt verifier key: {e}"))?;
        let n = URL_SAFE_NO_PAD.encode(public.n().to_bytes_be());
        let e = URL_SAFE_NO_PAD.encode(public.e().to_bytes_be());
        // RFC 7638 thumbprint style key id so clients can match the id_token header
        let kid = {
            use sha2::{Digest, Sha256};
            let mut hasher = Sha256::new();
            hasher.update(public.n().to_bytes_be());
            hasher.update(public.e().to_bytes_be());
            URL_SAFE_NO_PAD.encode(&hasher.finalize()[..16])
        };
        let jwk_set = json!({
            "keys": [{
                "kty": "RSA",
                "use": "sig",
                "alg": "RS256",
                "kid": kid,
                "e": e,
                "n": n,
            }]
        });

        Ok(Self {
            encoding,
            decoding,
            header: {
                let mut header = Header::new(Algorithm::RS256);
                header.kid = Some(kid);
                header
            },
            jwk_set,
        })
    }

    /// Sign the given claims (the JWT payload is the access-token claim map).
    pub fn sign(&self, claims: &Map<String, Value>) -> Result<String> {
        encode(&self.header, claims, &self.encoding)
            .map_err(|e| ApiError::oauth(format!("cannot sign jwt: {e}")))
    }

    /// Verify a JWT and return its claims. Signature, algorithm and expiry are checked.
    pub fn verify(&self, token: &str) -> Option<Map<String, Value>> {
        let mut validation = Validation::new(Algorithm::RS256);
        validation.validate_aud = false;
        validation.required_spec_claims.clear();
        let data = decode::<Map<String, Value>>(token, &self.decoding, &validation).ok()?;
        if let Some(exp) = data.claims.get("exp").and_then(|v| v.as_i64()) {
            if exp < chrono::Utc::now().timestamp() {
                return None;
            }
        }
        Some(data.claims)
    }

    pub fn jwk_set(&self) -> &Value {
        &self.jwk_set
    }
}
