use sha2::Digest;
use zeroize::Zeroize;

use crate::generator::generate_random_seed;

#[derive(Zeroize)]
#[zeroize(drop)]
pub struct RawBearerToken(String);

impl RawBearerToken {
    pub fn generate() -> anyhow::Result<Self> {
        let mut random_bytes = generate_random_seed()?;
        let raw_token = hex::encode(random_bytes);
        random_bytes.zeroize();

        Ok(Self(raw_token))
    }

    pub fn expose(&self) -> &str {
        &self.0
    }

    pub fn hash(&self) -> String {
        let digest = sha2::Sha256::digest(self.0.as_bytes());
        hex::encode(digest)
    }
}
