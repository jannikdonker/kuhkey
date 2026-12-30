//! Gives the browser extension access to the vaults.
//!
//! Chrome calls this "native messaging": it starts KuhKey without a window, sends one message
//! through stdin and waits for one answer on stdout.
//! The vaults stay encrypted here, only the extension itself unlocks them.
//!
//! | Message                                  | Answer                                      |
//! |------------------------------------------|---------------------------------------------|
//! | `{ "type": "list" }`                     | `{ "vaults": [{ "id", "name", "entries" }] }` |
//! | `{ "type": "read", "id": "..." }`        | `{ "vault": "<base64>" }`                   |
//! | `{ "type": "write", "vault": "<base64>" }` | `{ "saved": true }`                         |
//!
//! If something goes wrong the answer is `{ "error": "..." }`.

use std::ffi::OsStr;
use std::io::{Read, Write};
use std::path::Path;

use anyhow::{Context, Result, bail};
use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use kuhkey_core::{APP_ID, VaultHeader, VaultLocked};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

/// Chrome only accepts answers up to 1 MB, and base64 makes the vault a third bigger
const MAX_VAULT_SIZE: usize = 750_000;

/// The messages the extension can send
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Message {
    List,
    Read { id: Uuid },
    Write { vault: String },
}

/// Answers one message from the extension
pub fn run() -> Result<()> {
    let data_dir = dirs::data_dir().context("Could not find data directory")?;
    let vaults_dir = data_dir.join(APP_ID);

    let message = read_message(std::io::stdin())?;
    let answer = answer(&message, &vaults_dir);
    write_message(std::io::stdout(), &answer)
}

/// Every message starts with its length (4 bytes), then comes the JSON
fn read_message<R>(mut input: R) -> Result<Vec<u8>>
where
    R: Read,
{
    let mut length = [0; 4];
    input.read_exact(&mut length)?;

    let mut message = vec![0; u32::from_ne_bytes(length) as usize];
    input.read_exact(&mut message)?;
    Ok(message)
}

fn write_message<W>(mut output: W, message: &Value) -> Result<()>
where
    W: Write,
{
    let json = message.to_string();
    let length = json.len() as u32;

    output.write_all(&length.to_ne_bytes())?;
    output.write_all(json.as_bytes())?;
    output.flush()?;
    Ok(())
}

fn answer(message: &[u8], vaults_dir: &Path) -> Value {
    let result = match serde_json::from_slice(message) {
        Ok(Message::List) => list_vaults(vaults_dir),
        Ok(Message::Read { id }) => read_vault(vaults_dir, id),
        Ok(Message::Write { vault }) => write_vault(vaults_dir, &vault),
        Err(error) => Err(error.into()),
    };

    match result {
        Ok(answer) => answer,
        Err(error) => json!({ "error": error.to_string() }),
    }
}

fn list_vaults(vaults_dir: &Path) -> Result<Value> {
    let mut vaults = Vec::new();

    if !vaults_dir.exists() {
        return Ok(json!({ "vaults": vaults })); // no vault was created yet
    }

    for file in std::fs::read_dir(vaults_dir)? {
        let path = file?.path();
        if path.extension() != Some(OsStr::new("barn")) {
            continue;
        }

        // Skip broken files, the other vaults should still show up
        if let Ok(header) = VaultHeader::read_from_disk(&path) {
            vaults.push(json!({
                "id": header.get_id().to_string(),
                "name": header.get_name(),
                "entries": header.get_entries_count(),
            }));
        }
    }

    Ok(json!({ "vaults": vaults }))
}

fn read_vault(vaults_dir: &Path, id: Uuid) -> Result<Value> {
    let path = vaults_dir.join(format!("{id}.barn"));
    let vault = VaultLocked::read_from_disk(&path).context("Could not read the vault")?;

    let bytes = vault.to_bytes();
    if bytes.len() > MAX_VAULT_SIZE {
        bail!("This vault is too big for the browser extension");
    }

    Ok(json!({ "vault": BASE64.encode(bytes) }))
}

fn write_vault(vaults_dir: &Path, vault: &str) -> Result<Value> {
    // from_bytes fails if this isn't a vault, so we never save anything else
    let vault = VaultLocked::from_bytes(&BASE64.decode(vault)?)?;

    let path = vaults_dir.join(format!("{}.barn", vault.get_id()));
    vault.write_to_disk(Some(&path))?;

    Ok(json!({ "saved": true }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use kuhkey_core::{Entry, VaultUnlocked};
    use std::path::PathBuf;

    const KEY: [u8; 32] = [7; 32];

    /// An empty folder that gets deleted at the end of the test
    struct TestDir(PathBuf);

    impl TestDir {
        fn new() -> Self {
            let name = format!("kuhkey-test-{}", Uuid::new_v4());
            let path = std::env::temp_dir().join(name);
            std::fs::create_dir(&path).unwrap();
            Self(path)
        }

        /// Saves a vault with one entry in the folder
        fn add_vault(&self, name: &str) -> VaultLocked {
            let mut vault = VaultUnlocked::new(name).unwrap();
            vault
                .add_entry(Entry::new("GitHub", "", "", "", ""))
                .unwrap();
            let locked = vault.lock_with_key(&KEY).unwrap();
            let path = self.0.join(format!("{}.barn", locked.get_id()));
            locked.write_to_disk(Some(&path)).unwrap();
            locked
        }

        fn send(&self, message: Value) -> Value {
            answer(message.to_string().as_bytes(), &self.0)
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn list_returns_the_vaults() {
        let dir = TestDir::new();
        let vault = dir.add_vault("Personal");

        let answer = dir.send(json!({ "type": "list" }));

        let id = vault.get_id().to_string();
        let expected = json!({ "vaults": [{ "id": id, "name": "Personal", "entries": 1 }] });
        assert_eq!(answer, expected);
    }

    #[test]
    fn list_is_empty_without_a_vault_folder() {
        let dir = TestDir::new();
        let missing = dir.0.join("missing");

        let answer = answer(br#"{ "type": "list" }"#, &missing);

        assert_eq!(answer, json!({ "vaults": [] }));
    }

    #[test]
    fn list_skips_files_that_are_not_vaults() {
        let dir = TestDir::new();
        std::fs::write(dir.0.join("broken.barn"), "not a vault").unwrap();
        std::fs::write(dir.0.join("notes.txt"), "moo").unwrap();

        let answer = dir.send(json!({ "type": "list" }));

        assert_eq!(answer, json!({ "vaults": [] }));
    }

    #[test]
    fn read_returns_the_encrypted_vault() {
        let dir = TestDir::new();
        let vault = dir.add_vault("Personal");

        let answer = dir.send(json!({ "type": "read", "id": vault.get_id().to_string() }));

        let expected = BASE64.encode(vault.to_bytes());
        assert_eq!(answer, json!({ "vault": expected }));
    }

    #[test]
    fn read_only_accepts_vault_ids() {
        let dir = TestDir::new();
        let vault = dir.add_vault("Personal");

        // would be a file that exists, but only ids are allowed and no paths
        let folder = dir.0.file_name().unwrap().to_str().unwrap();
        let path = format!("../{folder}/{}", vault.get_id());
        let answer = dir.send(json!({ "type": "read", "id": path }));

        assert!(answer["error"].is_string(), "{answer}");
    }

    #[test]
    fn read_rejects_vaults_that_are_too_big_for_chrome() {
        let dir = TestDir::new();
        let mut vault = VaultUnlocked::new("Big").unwrap();
        let notes = "a".repeat(MAX_VAULT_SIZE);
        vault
            .add_entry(Entry::new("Big", "", "", "", &notes))
            .unwrap();
        let locked = vault.lock_with_key(&KEY).unwrap();
        let path = dir.0.join(format!("{}.barn", locked.get_id()));
        locked.write_to_disk(Some(&path)).unwrap();

        let answer = dir.send(json!({ "type": "read", "id": locked.get_id().to_string() }));

        assert!(answer["error"].is_string(), "{answer}");
    }

    #[test]
    fn write_saves_the_vault() {
        let dir = TestDir::new();
        let vault = VaultUnlocked::new("Work").unwrap();
        let locked = vault.lock_with_key(&KEY).unwrap();

        let answer =
            dir.send(json!({ "type": "write", "vault": BASE64.encode(locked.to_bytes()) }));

        assert_eq!(answer, json!({ "saved": true }));
        let path = dir.0.join(format!("{}.barn", locked.get_id()));
        assert_eq!(std::fs::read(path).unwrap(), locked.to_bytes());
    }

    #[test]
    fn write_rejects_data_that_is_not_a_vault() {
        let dir = TestDir::new();

        let answer = dir.send(json!({ "type": "write", "vault": BASE64.encode("not a vault") }));

        assert!(answer["error"].is_string(), "{answer}");
        assert_eq!(std::fs::read_dir(&dir.0).unwrap().count(), 0);
    }

    #[test]
    fn unknown_messages_get_an_error() {
        let dir = TestDir::new();
        let answer = dir.send(json!({ "type": "moo" }));
        assert!(answer["error"].is_string(), "{answer}");
    }

    #[test]
    fn messages_start_with_their_length() {
        let mut bytes = Vec::new();
        write_message(&mut bytes, &json!({ "a": 1 })).unwrap();

        let mut expected = 7u32.to_ne_bytes().to_vec();
        expected.extend_from_slice(br#"{"a":1}"#);
        assert_eq!(bytes, expected);
        assert_eq!(read_message(bytes.as_slice()).unwrap(), br#"{"a":1}"#);
    }

    #[test]
    fn a_message_that_is_cut_off_fails() {
        let mut bytes = 10u32.to_ne_bytes().to_vec();
        bytes.extend_from_slice(b"moo");
        assert!(read_message(bytes.as_slice()).is_err());
    }
}
