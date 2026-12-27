use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chacha20poly1305::{
    KeyInit, XChaCha20Poly1305, XNonce,
    aead::{Aead, Payload, common::getrandom},
};
use sha2::{Digest, Sha256};
use uuid::Uuid;
use web_time::Duration;
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use crate::{APP_ID, KEY_LEN, current_timestamp_secs};

/// Environment variable name for the per-shell session key.
pub const SESSION_ENV_VAR: &str = "KUHKEY_CLI_KEY";

/// Default lifetime of a CLI session (30 minutes).
pub const DEFAULT_SESSION_TTL: Duration = Duration::from_secs(30 * 60);

const NONCE_LEN: usize = 24;
const UUID_LEN: usize = 16;

/// Decrypted session contents identifying the unlocked vault and its key, zeroized on drop.
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct SessionData {
    #[zeroize(skip)]
    vault_id: Uuid,
    vault_key: [u8; KEY_LEN],
}

impl SessionData {
    /// Returns the unlocked vault's unique identifier.
    pub fn get_vault_id(&self) -> &Uuid {
        &self.vault_id
    }

    /// Returns the 32-byte derived vault encryption key.
    pub fn get_vault_key(&self) -> &[u8; KEY_LEN] {
        &self.vault_key
    }
}

/// Manages split CLI sessions (env key + encrypted on-disk session file).
pub struct Session;

impl Session {
    /// Encrypts `vault_id` and `vault_key` to disk and returns the key to store in [`SESSION_ENV_VAR`].
    pub fn create(
        vault_id: &Uuid,
        vault_key: &[u8; KEY_LEN],
        ttl: Duration,
    ) -> Result<Zeroizing<String>> {
        if ttl.as_secs() == 0 {
            bail!("session ttl must be at least 1 second");
        }

        // clean up old expired sessions
        let _ = Self::cleanup();

        let expires_at = current_timestamp_secs()
            .checked_add(ttl.as_secs())
            .context("session expiration overflow")?;
        let exp_bytes = expires_at.to_le_bytes();

        let mut env_key = Zeroizing::new([0u8; KEY_LEN]);
        let mut nonce = [0u8; NONCE_LEN];
        getrandom::fill(&mut *env_key)?;
        getrandom::fill(&mut nonce)?;

        let mut payload = Zeroizing::new([0u8; UUID_LEN + KEY_LEN]);
        payload[..UUID_LEN].copy_from_slice(vault_id.as_bytes());
        payload[UUID_LEN..].copy_from_slice(vault_key);

        let cipher = XChaCha20Poly1305::new_from_slice(&env_key[..])?;
        let ciphertext = cipher.encrypt(
            &XNonce::from(nonce),
            Payload {
                msg: payload.as_slice(),
                aad: &exp_bytes,
            },
        )?;

        // File: expires_at (8) + nonce (24) + ciphertext
        let mut file_bytes = Vec::with_capacity(8 + NONCE_LEN + ciphertext.len());
        file_bytes.extend_from_slice(&exp_bytes);
        file_bytes.extend_from_slice(&nonce);
        file_bytes.extend_from_slice(&ciphertext);

        let path = Self::session_path(env_key.as_slice())?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&path, &file_bytes)?;

        Ok(Zeroizing::new(URL_SAFE_NO_PAD.encode(env_key.as_slice())))
    }

    /// Combines `env_key` with its on-disk file and returns the unlocked vault ID and 32-byte key.
    ///
    /// Expired session files are automatically removed.
    pub fn load(env_key: &str) -> Result<SessionData> {
        let key = Zeroizing::new(
            URL_SAFE_NO_PAD
                .decode(env_key.trim())
                .context("invalid session key")?,
        );
        let cipher =
            XChaCha20Poly1305::new_from_slice(&key).context("invalid session key length")?;
        let path = Self::session_path(&key)?;

        let file_bytes = std::fs::read(&path).context("no active session found")?;
        let Some((exp_bytes, rest)) = file_bytes.split_first_chunk::<8>() else {
            bail!("corrupted session file");
        };
        let Some((nonce, ciphertext)) = rest.split_first_chunk::<NONCE_LEN>() else {
            bail!("corrupted session file");
        };

        let plaintext = Zeroizing::new(
            cipher
                .decrypt(
                    &XNonce::from(*nonce),
                    Payload {
                        msg: ciphertext,
                        aad: exp_bytes,
                    },
                )
                .context("invalid or corrupted session")?,
        );

        if plaintext.len() != UUID_LEN + KEY_LEN {
            bail!("corrupted session payload");
        }
        if current_timestamp_secs() >= u64::from_le_bytes(*exp_bytes) {
            let _ = std::fs::remove_file(&path);
            bail!("session expired");
        }

        // safe because we check the plaintext length above
        let (id_bytes, key_bytes) = plaintext.split_first_chunk::<UUID_LEN>().unwrap();
        let mut data = SessionData {
            vault_id: Uuid::from_bytes(*id_bytes),
            vault_key: [0u8; KEY_LEN],
        };
        data.vault_key.copy_from_slice(key_bytes);

        Ok(data)
    }

    /// Deletes the on-disk session file for `env_key`
    pub fn destroy(env_key: &str) -> Result<()> {
        let key = Zeroizing::new(
            URL_SAFE_NO_PAD
                .decode(env_key.trim())
                .context("invalid session key")?,
        );
        let path = Self::session_path(&key)?;
        match std::fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(err.into()),
        }
    }

    /// Removes all expired session files from disk.
    pub fn cleanup() -> Result<()> {
        let entries = match std::fs::read_dir(Self::sessions_dir()?) {
            Ok(entries) => entries,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(err) => return Err(err.into()),
        };

        let now = current_timestamp_secs();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("session") {
                continue;
            }
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            let Some((exp_bytes, _)) = bytes.split_first_chunk::<8>() else {
                continue;
            };
            if now >= u64::from_le_bytes(*exp_bytes) {
                let _ = std::fs::remove_file(&path);
            }
        }
        Ok(())
    }

    fn sessions_dir() -> Result<PathBuf> {
        let base = dirs::runtime_dir()
            .or_else(dirs::cache_dir)
            .or_else(dirs::data_local_dir)
            .context("could not find a directory for session storage")?;
        Ok(base.join(APP_ID).join("sessions"))
    }

    /// Path of the session file on disk. File name is a hash of the key (first 16 chars) to avoid conflicts of multiple shells.
    fn session_path(key: &[u8]) -> Result<PathBuf> {
        let id = hex::encode(&Sha256::digest(key)[..16]);
        Ok(Self::sessions_dir()?.join(format!("{id}.session")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Entry, VaultUnlocked};

    #[test]
    fn create_and_load_roundtrip() {
        let vault_id = Uuid::new_v4();
        let vault_key = [0xAB; KEY_LEN];

        let env_key = Session::create(&vault_id, &vault_key, DEFAULT_SESSION_TTL).unwrap();
        let loaded = Session::load(&env_key).unwrap();
        assert_eq!(loaded.get_vault_id(), &vault_id);
        assert_eq!(loaded.get_vault_key(), &vault_key);
        Session::destroy(&env_key).unwrap();
    }

    #[test]
    fn neither_half_contains_raw_vault_key() {
        let vault_id = Uuid::new_v4();
        let vault_key = [0xCD; KEY_LEN];

        let env_key = Session::create(&vault_id, &vault_key, DEFAULT_SESSION_TTL).unwrap();
        let key = URL_SAFE_NO_PAD.decode(env_key.as_str()).unwrap();
        assert_ne!(key.as_slice(), vault_key);

        let file_bytes = std::fs::read(Session::session_path(&key).unwrap()).unwrap();
        assert!(!file_bytes.windows(KEY_LEN).any(|w| w == vault_key));
        assert!(
            !file_bytes
                .windows(UUID_LEN)
                .any(|w| w == vault_id.as_bytes())
        );
        Session::destroy(&env_key).unwrap();
    }

    #[test]
    fn instant_unlock_and_relock_vault_on_the_fly() {
        let mut vault = VaultUnlocked::new_for_test("Personal");
        vault
            .add_entry(Entry::new("GitHub", "gh-pw", "octocat", "github.com", ""))
            .unwrap();
        let locked = vault.lock("master-password").unwrap();

        // Derive once (Argon2) and store the derived key in the split session
        let vault_key = locked.derive_key("master-password").unwrap();
        let env_key = Session::create(locked.get_id(), &vault_key, DEFAULT_SESSION_TTL).unwrap();

        // Subsequent unlocks and saves skip Argon2 completely
        let session = Session::load(&env_key).unwrap();
        assert_eq!(session.get_vault_id(), locked.get_id());
        let mut unlocked = locked.unlock_with_key(session.get_vault_key()).unwrap();
        assert_eq!(unlocked.get_entries()[0].get_password(), "gh-pw");

        unlocked
            .add_entry(Entry::new("GitLab", "gl-pw", "tanuki", "gitlab.com", ""))
            .unwrap();
        let relocked = unlocked.lock_with_key(session.get_vault_key()).unwrap();

        // Still unlockable both with the session key AND with the original master password
        assert_eq!(
            relocked
                .unlock_with_key(session.get_vault_key())
                .unwrap()
                .get_entries()
                .len(),
            2
        );
        assert_eq!(
            relocked
                .unlock("master-password")
                .unwrap()
                .get_entries()
                .len(),
            2
        );
        Session::destroy(&env_key).unwrap();
    }

    #[test]
    fn wrong_or_invalid_env_key_fails() {
        let vault_id = Uuid::new_v4();
        let env_key = Session::create(&vault_id, &[1u8; KEY_LEN], DEFAULT_SESSION_TTL).unwrap();

        assert!(Session::load(&URL_SAFE_NO_PAD.encode([42u8; KEY_LEN])).is_err());
        assert!(Session::load("not valid base64!!!").is_err());
        assert!(Session::load(&URL_SAFE_NO_PAD.encode([1u8; 16])).is_err());
        Session::destroy(&env_key).unwrap();
    }

    #[test]
    fn tampered_or_truncated_file_fails() {
        let vault_id = Uuid::new_v4();
        let env_key = Session::create(&vault_id, &[7u8; KEY_LEN], DEFAULT_SESSION_TTL).unwrap();
        let path =
            Session::session_path(&URL_SAFE_NO_PAD.decode(env_key.as_str()).unwrap()).unwrap();
        let orig = std::fs::read(&path).unwrap();

        let mut flipped_nonce = orig.clone();
        flipped_nonce[0] ^= 1;
        std::fs::write(&path, flipped_nonce).unwrap();
        assert!(Session::load(&env_key).is_err());

        let mut flipped_body = orig.clone();
        *flipped_body.last_mut().unwrap() ^= 1;
        std::fs::write(&path, flipped_body).unwrap();
        assert!(Session::load(&env_key).is_err());

        std::fs::write(&path, &orig[..NONCE_LEN - 1]).unwrap();
        assert!(Session::load(&env_key).is_err());
        Session::destroy(&env_key).unwrap();
    }

    #[test]
    fn expired_session_fails_and_is_deleted() {
        let vault_id = Uuid::new_v4();
        let env_key = Session::create(&vault_id, &[9u8; KEY_LEN], Duration::from_secs(1)).unwrap();
        let path =
            Session::session_path(&URL_SAFE_NO_PAD.decode(env_key.as_str()).unwrap()).unwrap();
        assert!(path.exists());

        std::thread::sleep(std::time::Duration::from_millis(1100));

        let Err(err) = Session::load(&env_key) else {
            panic!("expected expired session error");
        };
        assert!(err.to_string().contains("expired"));
        assert!(!path.exists());
    }

    #[test]
    fn create_rejects_zero_ttl() {
        let vault_id = Uuid::new_v4();
        assert!(Session::create(&vault_id, &[1u8; KEY_LEN], Duration::ZERO).is_err());
        assert!(Session::create(&vault_id, &[1u8; KEY_LEN], Duration::from_millis(500)).is_err());
    }

    #[test]
    fn destroy_removes_session_and_is_idempotent() {
        let vault_id = Uuid::new_v4();
        let env_key = Session::create(&vault_id, &[1u8; KEY_LEN], DEFAULT_SESSION_TTL).unwrap();
        Session::destroy(&env_key).unwrap();
        assert!(Session::load(&env_key).is_err());

        Session::destroy(&env_key).unwrap();
    }

    #[test]
    fn multiple_sessions_do_not_clobber_each_other() {
        let id_a = Uuid::new_v4();
        let id_b = Uuid::new_v4();
        let key_a = Session::create(&id_a, &[0xAA; KEY_LEN], DEFAULT_SESSION_TTL).unwrap();
        let key_b = Session::create(&id_b, &[0xBB; KEY_LEN], DEFAULT_SESSION_TTL).unwrap();

        Session::destroy(&key_a).unwrap();
        assert!(Session::load(&key_a).is_err());
        let loaded_b = Session::load(&key_b).unwrap();
        assert_eq!(loaded_b.get_vault_id(), &id_b);
        assert_eq!(loaded_b.get_vault_key(), &[0xBB; KEY_LEN]);
        Session::destroy(&key_b).unwrap();
    }

    #[test]
    fn cleanup_removes_expired_and_keeps_active_sessions() {
        let vault_id = Uuid::new_v4();
        let active = Session::create(&vault_id, &[0xCC; KEY_LEN], DEFAULT_SESSION_TTL).unwrap();
        let expired_path = Session::sessions_dir()
            .unwrap()
            .join("expired_test.session");
        std::fs::write(&expired_path, 1u64.to_le_bytes()).unwrap();

        Session::cleanup().unwrap();

        assert!(!expired_path.exists());
        let loaded = Session::load(&active).unwrap();
        assert_eq!(loaded.get_vault_id(), &vault_id);
        assert_eq!(loaded.get_vault_key(), &[0xCC; KEY_LEN]);
        Session::destroy(&active).unwrap();
    }
}
