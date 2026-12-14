use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::Digest;
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::generator::generate_random_seed;

#[derive(Zeroize, ZeroizeOnDrop)]
pub struct RawBearerToken(String);

impl RawBearerToken {
    /// Creates a new RawBearerToken from a string, &str, etc...
    pub fn from(from: impl Into<String>) -> Self {
        RawBearerToken(from.into())
    }

    /// Generates a 32 byte bsae64 encoded bearer token
    pub fn generate() -> anyhow::Result<Self> {
        let mut random_bytes = generate_random_seed()?;
        let raw_token = URL_SAFE_NO_PAD.encode(random_bytes);
        random_bytes.zeroize();

        Ok(Self(raw_token))
    }

    /// Returns the raw base64 encoded bearer token
    pub fn get_token(&self) -> &str {
        &self.0
    }

    /// Hashes the raw bearer token, hex encodes and returns it
    pub fn hash(&self) -> String {
        let digest = sha2::Sha256::digest(self.0.as_bytes());
        hex::encode(digest)
    }
}
