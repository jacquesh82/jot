//! OAuth access-token JWT issuer / validator using Ed25519 (EdDSA).
//!
//! # Claim shape
//!
//! ```json
//! {
//!   "sub":       "<uuid>",   // identity_id (resource owner; NOT device_id)
//!   "device_id": "<uuid>",   // device that obtained the token
//!   "client_id": "<string>", // registered OAuth client
//!   "scope":     "<string>", // space-separated scope list
//!   "iat":       <i64>,
//!   "exp":       <i64>,
//!   "iss":       "<url>",    // jot-server base URL
//!   "aud":       "<url>"     // same as iss (resource = AS)
//! }
//! ```
//!
//! Note: `sub` = identity (resource owner), matching RFC 9068.
//! The legacy `DeviceClaims` used `sub` = device_id and a separate
//! `identity_id` field. This struct is intentionally different.

use anyhow::Result;
use chrono::{DateTime, Duration, Utc};
use ed25519_dalek::pkcs8::spki::EncodePublicKey;
use ed25519_dalek::pkcs8::{DecodePrivateKey, EncodePrivateKey};
use ed25519_dalek::SigningKey;
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessClaims {
    /// Resource-owner identity id.
    pub sub: Uuid,
    /// Device that obtained this token.
    pub device_id: Uuid,
    /// Registered OAuth client id.
    pub client_id: String,
    /// Space-separated OAuth scopes.
    pub scope: String,
    pub iat: i64,
    pub exp: i64,
    pub iss: String,
    pub aud: String,
}

/// Issues and validates OAuth access-token JWTs.
pub struct JwtIssuer {
    encoding: EncodingKey,
    decoding: DecodingKey,
    issuer: String,
    audience: String,
    pub access_ttl: Duration,
}

impl JwtIssuer {
    /// Build from a PKCS#8 PEM Ed25519 **private** key.
    /// The public key is derived from it for signature verification.
    pub fn new(ed25519_private_pem: &[u8], issuer: String, audience: String) -> Result<Self> {
        let pem_str = std::str::from_utf8(ed25519_private_pem)?;
        let signing_key = SigningKey::from_pkcs8_pem(pem_str)
            .map_err(|e| anyhow::anyhow!("invalid Ed25519 private key PEM: {e}"))?;
        let verifying_pem = signing_key
            .verifying_key()
            .to_public_key_pem(Default::default())
            .map_err(|e| anyhow::anyhow!("failed to encode verifying key: {e}"))?;

        Ok(Self {
            encoding: EncodingKey::from_ed_pem(ed25519_private_pem)
                .map_err(|e| anyhow::anyhow!("EncodingKey: {e}"))?,
            decoding: DecodingKey::from_ed_pem(verifying_pem.as_bytes())
                .map_err(|e| anyhow::anyhow!("DecodingKey: {e}"))?,
            issuer,
            audience,
            access_ttl: Duration::minutes(15),
        })
    }

    /// Sign a new access token. Returns `(jwt_string, expiry_time)`.
    pub fn issue(
        &self,
        identity_id: Uuid,
        device_id: Uuid,
        client_id: String,
        scope: String,
    ) -> Result<(String, DateTime<Utc>)> {
        let now = Utc::now();
        let exp = now + self.access_ttl;
        let claims = AccessClaims {
            sub: identity_id,
            device_id,
            client_id,
            scope,
            iat: now.timestamp(),
            exp: exp.timestamp(),
            iss: self.issuer.clone(),
            aud: self.audience.clone(),
        };
        let token = encode(&Header::new(Algorithm::EdDSA), &claims, &self.encoding)
            .map_err(|e| anyhow::anyhow!("JWT encode: {e}"))?;
        Ok((token, exp))
    }

    /// Validate a token and return its claims, or an error.
    pub fn validate(&self, token: &str) -> Result<AccessClaims> {
        let mut v = Validation::new(Algorithm::EdDSA);
        v.set_audience(&[&self.audience]);
        v.set_issuer(&[&self.issuer]);
        let data = decode::<AccessClaims>(token, &self.decoding, &v)
            .map_err(|e| anyhow::anyhow!("JWT validate: {e}"))?;
        Ok(data.claims)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::SigningKey;
    use rand::rngs::OsRng;

    fn issuer_for_test() -> JwtIssuer {
        let key = SigningKey::generate(&mut OsRng);
        let pem = key
            .to_pkcs8_pem(Default::default())
            .unwrap()
            .to_string();
        JwtIssuer::new(pem.as_bytes(), "https://jot".into(), "https://jot".into()).unwrap()
    }

    #[test]
    fn round_trip() {
        let iss = issuer_for_test();
        let iid = Uuid::new_v4();
        let did = Uuid::new_v4();
        let (token, _) = iss
            .issue(iid, did, "c1".into(), "notes:read".into())
            .unwrap();
        let claims = iss.validate(&token).unwrap();
        assert_eq!(claims.sub, iid);
        assert_eq!(claims.device_id, did);
        assert_eq!(claims.scope, "notes:read");
        assert_eq!(claims.client_id, "c1");
    }

    #[test]
    fn wrong_key_rejected() {
        let iss1 = issuer_for_test();
        let iss2 = issuer_for_test();
        let (token, _) = iss1
            .issue(Uuid::new_v4(), Uuid::new_v4(), "c".into(), "s".into())
            .unwrap();
        assert!(iss2.validate(&token).is_err());
    }
}
