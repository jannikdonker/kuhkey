use anyhow::{Context, Ok, Result, bail};
use argon2::{
    Algorithm::{self},
    Argon2, Params, Version,
};
use std::path::{Path, PathBuf};
use web_time::{Duration, SystemTime, UNIX_EPOCH};

use chacha20poly1305::{
    KeyInit, XChaCha20Poly1305, XNonce,
    aead::{Aead, Payload, common::getrandom},
};
use uuid::Uuid;
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use ::dirs::data_dir;

use std::io::Read;

pub mod auth;
pub mod clipboard;
pub mod generator;
pub mod session;
pub mod strength;

pub const APP_ID: &str = "de.kuhkey";

const MAGIC_BYTES: [u8; 4] = *b"KUHV";
const VAULT_VERSION: u32 = 1;
const NONCE_LEN: usize = 24; // 24 for XChaCha20 (12 for AES-GCM)
const SALT_LEN: usize = 16; // 16 for Argon2
pub const KEY_LEN: usize = 32;

/// MAGIC_BYTES + VERSION + UUID + NONCE + SALT + KdFParams + Timestamps + entries count + name length (u8).
/// The variable-length vault name follows directly after.
const HEADER_FIXED_LEN: usize = 4 + 4 + 16 + NONCE_LEN + SALT_LEN + 12 + 3 * 8 + 4 + 1;

// fixed part + longest possible name = 360 bytes
const HEADER_MAX_LEN: usize = HEADER_FIXED_LEN + MAX_VAULT_NAME_LEN;
/// The name length is stored as a u8
const MAX_VAULT_NAME_LEN: usize = u8::MAX as usize;

/// Refuse to run Argon2 with more than 1 GiB
const MAX_M_COST: u32 = 1024 * 1024;
/// Refuse to run Argon2 with more than 64 iterations
const MAX_T_COST: u32 = 64;
/// Refuse to run Argon2 with more than 16 lanes
const MAX_P_COST: u32 = 16;

/// Gets all vaults in a given dir (or the default data dir) as VaultHeaders
pub fn get_vaults_sync(path: Option<&Path>) -> Result<Vec<VaultHeader>> {
    let path = match path {
        Some(p) => p.to_path_buf(),
        None => data_dir()
            .context("could not find data directory")?
            .join(APP_ID),
    };

    let mut vaults = Vec::new();
    // no dir yet (e.g. fresh install) just means no vaults
    if !path.exists() {
        return Ok(vaults);
    }

    for entry in std::fs::read_dir(&path)? {
        let entry_path = entry?.path();
        if entry_path.extension().is_some_and(|e| e == "barn") && entry_path.is_file() {
            vaults.push(VaultHeader::read_from_disk(&entry_path)?);
        }
    }

    Ok(vaults)
}

/// Gets all vaults in a given dir (or the default data dir) as VaultHeaders async
#[cfg(not(target_arch = "wasm32"))]
pub async fn get_vaults_async(path: Option<&Path>) -> Result<Vec<VaultHeader>> {
    let path = path.map(Path::to_path_buf);
    tokio::task::spawn_blocking(move || get_vaults_sync(path.as_deref())).await?
}

/// A single credential entry stored in a vault, zeroized on drop.
#[derive(Clone, PartialEq, Zeroize, ZeroizeOnDrop)]
pub struct Entry {
    #[zeroize(skip)] // id doesnt need to be zeroized
    id: Uuid,
    name: String,
    password: String,
    username: String,
    url: String,
    notes: String,
    created: u64,
    modified: u64,
    last_used: u64,
}

impl Entry {
    /// Creates a new entry with a generated UUID, current timestamps for `created` and `modified`, and `last_used` set to the Unix epoch.
    pub fn new(name: &str, password: &str, username: &str, url: &str, notes: &str) -> Self {
        let timestamp = current_timestamp_secs();
        Entry {
            id: Uuid::new_v4(),
            name: name.to_owned(),
            password: password.to_owned(),
            username: username.to_owned(),
            url: url.to_owned(),
            notes: notes.to_owned(),
            created: timestamp,
            modified: timestamp,
            last_used: 0,
        }
    }

    /// Returns the entry's unique identifier.
    pub fn get_id(&self) -> &Uuid {
        &self.id
    }

    /// Returns the creation timestamp as a `SystemTime`.
    pub fn get_created(&self) -> SystemTime {
        systemtime_from_timestamp(self.created)
    }

    /// Returns the last modification timestamp as a `SystemTime`.
    pub fn get_modified(&self) -> SystemTime {
        systemtime_from_timestamp(self.modified)
    }

    /// Returns the last-used timestamp as a `SystemTime`.
    pub fn get_last_used(&self) -> SystemTime {
        systemtime_from_timestamp(self.last_used)
    }

    /// Returns the entry's name.
    pub fn get_name(&self) -> &str {
        &self.name
    }

    /// Returns the entry's password.
    pub fn get_password(&self) -> &str {
        &self.password
    }

    /// Returns the entry's username.
    pub fn get_username(&self) -> &str {
        &self.username
    }

    /// Returns the entry's URL.
    pub fn get_url(&self) -> &str {
        &self.url
    }

    /// Returns the entry's notes.
    pub fn get_notes(&self) -> &str {
        &self.notes
    }

    /// Replaces the entry's name, zeroizing the old value and updating `modified`.
    pub fn set_name(&mut self, new_name: &str) -> Result<()> {
        if new_name.trim().is_empty() {
            bail!("entry name is missing");
        }
        self.name.zeroize();
        self.name.push_str(new_name);
        self.modified = current_timestamp_secs();
        Ok(())
    }

    /// Replaces the entry's password, zeroizing the old value and updating `modified`.
    pub fn set_password(&mut self, new_password: &str) {
        self.password.zeroize();
        self.password.push_str(new_password);
        self.modified = current_timestamp_secs();
    }

    /// Replaces the entry's username, zeroizing the old value and updating `modified`.
    pub fn set_username(&mut self, new_username: &str) {
        self.username.zeroize();
        self.username.push_str(new_username);
        self.modified = current_timestamp_secs();
    }

    /// Replaces the entry's URL, zeroizing the old value and updating `modified`.
    pub fn set_url(&mut self, new_url: &str) {
        self.url.zeroize();
        self.url.push_str(new_url);
        self.modified = current_timestamp_secs();
    }

    /// Replaces the entry's notes, zeroizing the old value and updating `modified`.
    pub fn set_notes(&mut self, new_notes: &str) {
        self.notes.zeroize();
        self.notes.push_str(new_notes);
        self.modified = current_timestamp_secs();
    }

    /// Updates the `last_used` timestamp to the current time.
    pub fn set_last_used(&mut self) {
        self.last_used = current_timestamp_secs();
    }

    fn get_byte_size(&self) -> usize {
        16 // uuid
        + 5 * 4 // len prefix for the strings so we know how many bytes to grab
        + self.name.len()
        + self.password.len()
        + self.username.len()
        + self.url.len()
        + self.notes.len()
        + 3 * 8 // timestamps
    }

    fn to_bytes(&self) -> Vec<u8> {
        let capacity = self.get_byte_size();
        let mut bytes = Vec::with_capacity(capacity);
        bytes.extend_from_slice(self.id.as_bytes());
        for s in [
            &self.name,
            &self.password,
            &self.username,
            &self.url,
            &self.notes,
        ] {
            let len: u32 = s.len().try_into().expect("entry field too long");
            bytes.extend_from_slice(&len.to_le_bytes());
            bytes.extend_from_slice(s.as_bytes());
        }
        bytes.extend_from_slice(&self.created.to_le_bytes());
        bytes.extend_from_slice(&self.modified.to_le_bytes());
        bytes.extend_from_slice(&self.last_used.to_le_bytes());
        bytes
    }

    fn from_bytes(b: &[u8]) -> Result<Self> {
        let Some((id, mut rest)) = b.split_first_chunk::<16>() else {
            bail!("entry too short for id");
        };

        // Fill an Entry in place so an early return drops (and zeroizes) the
        // fields parsed so far instead of leaving plain Strings behind.
        let mut entry = Entry {
            id: Uuid::from_bytes(*id),
            name: String::new(),
            password: String::new(),
            username: String::new(),
            url: String::new(),
            notes: String::new(),
            created: 0,
            modified: 0,
            last_used: 0,
        };
        for field in [
            &mut entry.name,
            &mut entry.password,
            &mut entry.username,
            &mut entry.url,
            &mut entry.notes,
        ] {
            let Some((len_bytes, after_len)) = rest.split_first_chunk::<4>() else {
                bail!("entry too short for string length");
            };
            let len = u32::from_le_bytes(*len_bytes) as usize;
            if after_len.len() < len {
                bail!("expected length of entry doesnt match actual length");
            }
            let (str_bytes, after_str) = after_len.split_at(len);
            rest = after_str;
            field.push_str(std::str::from_utf8(str_bytes)?);
        }

        if rest.len() < 8 * 3 {
            bail!("no enough remaining bytes for create, modified, last_used timestamps")
        }

        // safe because we check the length in the if above
        let (created, rest) = rest.split_first_chunk::<8>().unwrap();
        let (modified, rest) = rest.split_first_chunk::<8>().unwrap();
        let (last_used, _) = rest.split_first_chunk::<8>().unwrap();

        entry.created = u64::from_le_bytes(*created);
        entry.modified = u64::from_le_bytes(*modified);
        entry.last_used = u64::from_le_bytes(*last_used);
        Ok(entry)
    }
}

pub(crate) fn current_timestamp_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn systemtime_from_timestamp(secs: u64) -> SystemTime {
    UNIX_EPOCH
        .checked_add(Duration::from_secs(secs))
        .unwrap_or(UNIX_EPOCH)
}

#[derive(Copy, Clone)]
struct KdfParams {
    m_cost: u32, // memory in KiB
    t_cost: u32, // time (iterations)
    p_cost: u32, // parallelism / lanes
}

impl Default for KdfParams {
    /// 64 MiB, 3 iterations, 4 lanes
    fn default() -> Self {
        Self {
            m_cost: 64 * 1024,
            t_cost: 3,
            p_cost: 4,
        }
    }
}

impl KdfParams {
    fn to_bytes(self) -> [u8; 12] {
        [
            self.m_cost.to_le_bytes(),
            self.t_cost.to_le_bytes(),
            self.p_cost.to_le_bytes(),
        ]
        .as_flattened()
        .try_into()
        .expect("Couldn't convert KdfParams to bytes")
    }

    fn from_bytes(b: &[u8; 12]) -> Self {
        // unwrap is save here because we know the length
        let (m, rest) = b.split_first_chunk::<4>().unwrap();
        let (t, rest) = rest.split_first_chunk::<4>().unwrap();
        let (p, _) = rest.split_first_chunk::<4>().unwrap();

        Self {
            m_cost: u32::from_le_bytes(*m),
            t_cost: u32::from_le_bytes(*t),
            p_cost: u32::from_le_bytes(*p),
        }
    }
}

// Bytes: 4 + 4 + 16 + 24 + 16 + 12 + 1 + 4 + 3 * 8 = 105, followed by 0..=255 bytes of name
// The header is stored in plaintext (but authenticated), so the name is readable without the password.
#[derive(Clone)]
pub struct VaultHeader {
    magic: [u8; 4],
    version: u32,
    id: Uuid,
    nonce: [u8; NONCE_LEN],
    salt: [u8; SALT_LEN],
    kdf_params: KdfParams, // 12 bytes (3 * u32)
    created: u64,
    modified: u64,
    last_used: u64,
    entries_count: u32,
    name: String, // u8 length prefix + utf-8 bytes
}

impl VaultHeader {
    fn new(name: &str, kdf_params: KdfParams) -> Result<Self> {
        if name.len() > MAX_VAULT_NAME_LEN {
            bail!("vault name too long")
        }

        let mut salt = [0u8; SALT_LEN];
        let mut nonce = [0u8; NONCE_LEN];
        getrandom::fill(&mut salt)?;
        getrandom::fill(&mut nonce)?;

        Ok(Self {
            magic: MAGIC_BYTES,
            version: VAULT_VERSION,
            id: Uuid::new_v4(),
            nonce,
            salt,
            kdf_params,
            created: current_timestamp_secs(),
            modified: current_timestamp_secs(),
            last_used: 0,
            entries_count: 0,
            name: name.to_owned(),
        })
    }

    /// Return the vaults Uuid.
    pub fn get_id(&self) -> &Uuid {
        &self.id
    }

    /// Return the vaults version.
    pub fn get_version(&self) -> u32 {
        self.version
    }

    /// Return the vaults name.
    pub fn get_name(&self) -> &str {
        &self.name
    }

    /// Return the vault created timestamp.
    pub fn get_created(&self) -> SystemTime {
        systemtime_from_timestamp(self.created)
    }

    /// Return the vault modified timestamp.
    pub fn get_modified(&self) -> SystemTime {
        systemtime_from_timestamp(self.modified)
    }

    /// Return the vault last_used timestamp.
    pub fn get_last_used(&self) -> SystemTime {
        systemtime_from_timestamp(self.last_used)
    }

    /// return the entrie count
    pub fn get_entries_count(&self) -> u32 {
        self.entries_count
    }

    /// Set the vault name. (Max length is 255 chars)
    pub fn set_name(&mut self, name: &str) -> Result<()> {
        if name.len() > MAX_VAULT_NAME_LEN {
            bail!("vault name too long")
        }

        self.modified = current_timestamp_secs();
        self.name = name.to_string();

        Ok(())
    }

    /// Set the vaults version.
    pub fn set_version(&mut self, version: u32) {
        self.modified = current_timestamp_secs();
        self.version = version;
    }

    /// Marks the vault as changed, sync can then compare this timestamp
    fn touch(&mut self) {
        self.modified = current_timestamp_secs();
    }

    fn to_bytes(&self) -> Vec<u8> {
        // should never fail, the name length is checked in new() and set_name()
        let name_len: u8 = self.name.len().try_into().unwrap();

        let mut bytes = Vec::with_capacity(HEADER_FIXED_LEN + self.name.len());
        bytes.extend_from_slice(&self.magic);
        bytes.extend_from_slice(&self.version.to_le_bytes());
        bytes.extend_from_slice(self.id.as_bytes());
        bytes.extend_from_slice(&self.nonce);
        bytes.extend_from_slice(&self.salt);
        bytes.extend_from_slice(&self.kdf_params.to_bytes());
        bytes.extend_from_slice(&self.created.to_le_bytes());
        bytes.extend_from_slice(&self.modified.to_le_bytes());
        bytes.extend_from_slice(&self.last_used.to_le_bytes());
        bytes.extend_from_slice(&self.entries_count.to_le_bytes());
        bytes.push(name_len);
        bytes.extend_from_slice(self.name.as_bytes());
        bytes
    }

    /// Parses the header at the start of `b` and returns it together with the remaining bytes (the payload).
    fn from_bytes(b: &[u8]) -> Result<(Self, &[u8])> {
        let Some((fixed, rest)) = b.split_first_chunk::<HEADER_FIXED_LEN>() else {
            bail!("vault file too short");
        };

        // unwrap is save here because we know the HEADER_FIXED_LEN
        let (magic, fixed) = fixed.split_first_chunk::<4>().unwrap();
        let (version, fixed) = fixed.split_first_chunk::<4>().unwrap();
        let (id, fixed) = fixed.split_first_chunk::<16>().unwrap();
        let (nonce, fixed) = fixed.split_first_chunk::<NONCE_LEN>().unwrap();
        let (salt, fixed) = fixed.split_first_chunk::<SALT_LEN>().unwrap();
        let (kdf, fixed) = fixed.split_first_chunk::<12>().unwrap();
        let (created, fixed) = fixed.split_first_chunk::<8>().unwrap();
        let (modified, fixed) = fixed.split_first_chunk::<8>().unwrap();
        let (last_used, fixed) = fixed.split_first_chunk::<8>().unwrap();
        let (entries_count, fixed) = fixed.split_first_chunk::<4>().unwrap();
        let (name_len, _) = fixed.split_first_chunk::<1>().unwrap();

        if *magic != MAGIC_BYTES {
            bail!("bad magic bytes");
        }
        let version = u32::from_le_bytes(*version);
        if version != VAULT_VERSION {
            bail!("unsupported vault version");
        }
        let kdf_params = KdfParams::from_bytes(kdf);
        if kdf_params.m_cost > MAX_M_COST {
            bail!("m_cost too large");
        }
        if kdf_params.t_cost > MAX_T_COST {
            bail!("t_cost too large");
        }
        if kdf_params.p_cost > MAX_P_COST {
            bail!("p_cost too large");
        }

        let name_len = u8::from_le_bytes(*name_len) as usize;
        let Some((name, payload)) = rest.split_at_checked(name_len) else {
            bail!("vault file too short for vault name");
        };
        let name = std::str::from_utf8(name)
            .context("vault name is not valid utf-8")?
            .to_owned();

        let header = Self {
            magic: *magic,
            version,
            id: Uuid::from_bytes(*id),
            nonce: *nonce,
            salt: *salt,
            kdf_params,
            created: u64::from_le_bytes(*created),
            modified: u64::from_le_bytes(*modified),
            last_used: u64::from_le_bytes(*last_used),
            entries_count: u32::from_le_bytes(*entries_count),
            name,
        };
        Ok((header, payload))
    }
    /// reads only the header part of the file, not the whole vault
    pub fn read_from_disk(path: &Path) -> Result<Self> {
        let file = std::fs::File::open(path)?;
        let mut bytes = Vec::new();
        // should be very performant because of file take, since we only get max 360 bytes back
        file.take(HEADER_MAX_LEN as u64).read_to_end(&mut bytes)?;

        let (header, _) = Self::from_bytes(&bytes)?;
        Ok(header)
    }

    /// Async version of `VaultHeader::read_from_disk`
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn async_read_from_disk(path: &Path) -> Result<Self> {
        use tokio::io::AsyncReadExt;

        let file = tokio::fs::File::open(path).await?;
        let mut bytes = Vec::new();
        file.take(HEADER_MAX_LEN as u64)
            .read_to_end(&mut bytes)
            .await?;

        let (header, _) = Self::from_bytes(&bytes)?;

        Ok(header)
    }
}

/// An encrypted vault containing a plaintext header and an authenticated ciphertext payload.
pub struct VaultLocked {
    header: VaultHeader,
    payload: Vec<u8>,
}

impl VaultLocked {
    /// Returns the vault's name.
    pub fn get_name(&self) -> &str {
        &self.header.name
    }

    /// Returns the vault's unique identifier.
    pub fn get_id(&self) -> &Uuid {
        &self.header.id
    }

    /// Return a reference to the vault header.
    pub fn get_header(&self) -> &VaultHeader {
        &self.header
    }

    /// Return a mutable reference to the vault header.
    pub fn get_header_mut(&mut self) -> &mut VaultHeader {
        &mut self.header
    }

    /// Serializes the locked vault (header followed by encrypted payload) into bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = self.header.to_bytes();
        bytes.extend_from_slice(&self.payload);
        bytes
    }

    /// Parses a locked vault from its serialized byte representation.
    pub fn from_bytes(b: &[u8]) -> Result<Self> {
        let (header, payload) = VaultHeader::from_bytes(b)?;

        Ok(Self {
            header,
            payload: payload.to_vec(),
        })
    }

    /// Writes the locked vault to `path`, or to `<data_dir>/<APP_ID>/<id>.barn` if `path` is `None`, via a temporary file, returning the written path.
    pub fn write_to_disk(&self, path: Option<&Path>) -> Result<PathBuf> {
        let path = match path {
            Some(p) => p.to_path_buf(),
            None => data_dir()
                .context("could not find data directory")?
                .join(APP_ID)
                .join(format!("{}.barn", self.header.id)),
        };
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)?;
        }

        // Write to a temporary file first and on success atomically switch the temp file with the real one
        // We do this so in case of a writing failure, we only lose the temporary file and not the actual vault
        let tmp_path = path.with_added_extension("tmp");

        std::fs::write(&tmp_path, self.to_bytes())?;
        std::fs::rename(&tmp_path, &path)?;
        Ok(path)
    }

    /// Async version of `VaultLocked::write_to_disk`
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn async_write_to_disk(&self, path: Option<&Path>) -> Result<PathBuf> {
        let path = match path {
            Some(p) => p.to_path_buf(),
            None => data_dir()
                .context("could not find data directory")?
                .join(APP_ID)
                .join(format!("{}.barn", self.header.id)),
        };

        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            tokio::fs::create_dir_all(parent).await?;
        }

        let tmp_path = path.with_added_extension("tmp");

        tokio::fs::write(&tmp_path, self.to_bytes()).await?;
        tokio::fs::rename(&tmp_path, &path).await?;
        Ok(path)
    }

    /// Reads a locked vault from `path`.
    pub fn read_from_disk(path: &Path) -> Result<Self> {
        let bytes = std::fs::read(path)?;
        Self::from_bytes(&bytes)
    }

    /// Async version of `VaultLocked::read_from_disk`
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn async_read_from_disk(path: &Path) -> Result<Self> {
        let bytes = tokio::fs::read(path).await?;
        Self::from_bytes(&bytes)
    }

    /// Derives the 32-byte encryption key for this vault from `password` using its stored salt and KDF parameters.
    pub fn derive_key(&self, password: &str) -> Result<Zeroizing<[u8; KEY_LEN]>> {
        derive_key(
            password.as_bytes(),
            &self.header.salt,
            self.header.kdf_params,
        )
    }

    /// Decrypts a locked vault. Fails on a wrong password or a modified vault.
    pub fn unlock(&self, password: &str) -> Result<VaultUnlocked> {
        let key = self.derive_key(password)?;
        self.unlock_with_key(&key)
    }

    /// Decrypts a locked vault directly with a pre-derived 32-byte key (skips Argon2).
    pub fn unlock_with_key(&self, key: &[u8; KEY_LEN]) -> Result<VaultUnlocked> {
        let header = &self.header;
        let cipher = XChaCha20Poly1305::new_from_slice(&key[..])?;

        let header_bytes = header.to_bytes();
        let plaintext = Zeroizing::new(
            cipher
                .decrypt(
                    &XNonce::from(header.nonce),
                    Payload {
                        msg: &self.payload,
                        aad: &header_bytes,
                    },
                )
                .context("wrong password or corrupted vault")?,
        );

        // Read back the u32 length-prefixed entries written by lock_vault
        let mut entries = Vec::new();
        let mut rest = &plaintext[..];
        while !rest.is_empty() {
            let Some((len, after_len)) = rest.split_first_chunk::<4>() else {
                bail!("vault too short for entry length");
            };
            let len = u32::from_le_bytes(*len) as usize;
            let Some((entry, after_entry)) = after_len.split_at_checked(len) else {
                bail!("entry length exceeds vault size");
            };
            entries.push(Entry::from_bytes(entry)?);
            rest = after_entry;
        }

        Ok(VaultUnlocked {
            header: header.clone(),
            entries,
        })
    }
}

/// A decrypted vault holding its header and plaintext entries in memory.
pub struct VaultUnlocked {
    header: VaultHeader,
    entries: Vec<Entry>,
}

impl VaultUnlocked {
    /// Creates a new empty unlocked vault with the given name and default KDF parameters.
    /// Fails if `name` exceeds `MAX_VAULT_NAME_LEN` bytes.
    pub fn new(name: &str) -> Result<Self> {
        Ok(Self {
            header: VaultHeader::new(name, KdfParams::default())?,
            entries: Vec::new(),
        })
    }

    /// Returns the vault's name.
    pub fn get_name(&self) -> &str {
        &self.header.name
    }

    /// Returns the vault's unique identifier.
    pub fn get_id(&self) -> &Uuid {
        &self.header.id
    }

    /// Return the vault header.
    pub fn get_header(&self) -> &VaultHeader {
        &self.header
    }

    /// Return a mutable reference to the vault header.
    pub fn get_header_mut(&mut self) -> &mut VaultHeader {
        &mut self.header
    }

    /// Updates the vault's name. Fails if `new_name` exceeds `MAX_VAULT_NAME_LEN` bytes.
    pub fn set_name(&mut self, new_name: &str) -> Result<()> {
        if new_name.len() > MAX_VAULT_NAME_LEN {
            bail!("vault name to long")
        }
        self.header.name.clear();
        self.header.name.push_str(new_name);
        self.header.touch();
        Ok(())
    }

    /// Return all entries of a vault as a slice.
    pub fn get_entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Return an entry ref based on its Uuid.
    pub fn get_entry(&self, id: &Uuid) -> Option<&Entry> {
        self.entries.iter().find(|e| e.get_id() == id)
    }

    /// Return an entry mutable ref based on its Uuid.
    pub fn get_entry_mut(&mut self, id: &Uuid) -> Option<&mut Entry> {
        self.header.touch();
        self.entries.iter_mut().find(|e| e.get_id() == id)
    }

    /// Finds an entry by name (case-insensitive, trimmed) first, then by UUID.
    /// Errors if no entry matches or if multiple entries share the same name.
    pub fn find_entry(&self, query: &str) -> Result<&Entry> {
        let index = self.find_entry_index(query)?;
        Ok(&self.entries[index])
    }

    /// Mutable version of [`Self::find_entry`].
    pub fn find_entry_mut(&mut self, query: &str) -> Result<&mut Entry> {
        let index = self.find_entry_index(query)?;
        self.header.touch();
        Ok(&mut self.entries[index])
    }

    fn find_entry_index(&self, query: &str) -> Result<usize> {
        let query = query.trim();
        let name = query.to_lowercase();

        let matches: Vec<(usize, &Entry)> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.get_name().trim().to_lowercase() == name)
            .collect();

        if matches.len() == 1 {
            return Ok(matches[0].0);
        }

        if matches.len() > 1 {
            let mut message = format!(
                "Found {} entries named '{query}'. Use the ID instead:",
                matches.len()
            );
            for (_, entry) in matches {
                message.push_str(&format!(
                    "\n  {}  {}  {}",
                    entry.get_id(),
                    entry.get_name(),
                    entry.get_username()
                ));
            }
            bail!(message);
        }

        // No entry has that name, so try it as a UUID (any format works)
        let id = Uuid::parse_str(query)
            .ok()
            .with_context(|| format!("No entry named '{query}' found"))?;

        self.entries
            .iter()
            .position(|entry| entry.get_id() == &id)
            .with_context(|| format!("No entry with id '{query}' found"))
    }

    /// Add an entry to the unlocked vault.
    pub fn add_entry(&mut self, entry: Entry) -> Result<()> {
        if entry.name.trim().is_empty() {
            bail!("entry name is missing");
        }
        self.entries.push(entry);
        self.header.entries_count = self.entries.len() as u32;
        self.header.touch();
        Ok(())
    }

    /// Remove an entry from the unlocked vault.
    /// Returns None if the entry is not in the vault.
    pub fn remove_entry(&mut self, id: &Uuid) -> Option<Entry> {
        let index = self.entries.iter().position(|e| e.get_id() == id)?;
        let entry = self.entries.remove(index);
        self.header.entries_count = self.entries.len() as u32;
        self.header.touch();
        Some(entry)
    }

    /// Encrypts the entries into a new locked vault.
    /// A fresh salt and nonce are generated on every call, so a nonce is never reused with the same key.
    pub fn lock(&self, password: &str) -> Result<VaultLocked> {
        // Keep id, name and kdf params of the vault, only salt and nonce are renewed
        let mut header = self.header.clone();
        getrandom::fill(&mut header.salt)?;

        let key = derive_key(password.as_bytes(), &header.salt, header.kdf_params)?;
        self.encrypt_with_header(header, &key)
    }

    /// Encrypts the entries directly with a pre-derived 32-byte key (skips Argon2).
    /// Keeps the existing salt so `key` (and the original password) remain valid, and generates a fresh random nonce.
    pub fn lock_with_key(&self, key: &[u8; KEY_LEN]) -> Result<VaultLocked> {
        self.encrypt_with_header(self.header.clone(), key)
    }

    fn encrypt_with_header(
        &self,
        mut header: VaultHeader,
        key: &[u8; KEY_LEN],
    ) -> Result<VaultLocked> {
        header.entries_count = self.entries.len() as u32;
        getrandom::fill(&mut header.nonce)?;

        let cipher = XChaCha20Poly1305::new_from_slice(&key[..])?;

        // Each entry is prefixed with its u32 length so unlock_vault can split them again.
        // Capacity is reserved up front so no unzeroized copies are left behind by reallocations.
        let entries = &self.entries;
        let capacity = entries.iter().map(|e| 4 + e.get_byte_size()).sum();
        let mut plaintext = Zeroizing::new(Vec::with_capacity(capacity));
        for entry in entries {
            let bytes = Zeroizing::new(entry.to_bytes());
            let len: u32 = bytes.len().try_into()?;
            plaintext.extend_from_slice(&len.to_le_bytes());
            plaintext.extend_from_slice(&bytes);
        }

        // The header is authenticated as associated data, so tampering with it makes decryption fail
        let header_bytes = header.to_bytes();
        let payload = cipher.encrypt(
            &XNonce::from(header.nonce),
            Payload {
                msg: &plaintext,
                aad: &header_bytes,
            },
        )?;

        Ok(VaultLocked { header, payload })
    }
}

fn derive_key(password: &[u8], salt: &[u8], p: KdfParams) -> Result<Zeroizing<[u8; KEY_LEN]>> {
    let params = Params::new(p.m_cost, p.t_cost, p.p_cost, Some(KEY_LEN))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);

    let mut key = Zeroizing::new([0u8; KEY_LEN]);
    argon2.hash_password_into(password, salt, &mut key[..])?;
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    impl VaultUnlocked {
        pub(crate) fn new_for_test(name: &str) -> Self {
            let fast_kdf = KdfParams {
                m_cost: 8,
                t_cost: 1,
                p_cost: 1,
            };
            Self {
                header: VaultHeader::new(name, fast_kdf).unwrap(),
                entries: Vec::new(),
            }
        }
    }

    #[test]
    fn from_timestamp_roundtrips_normal_values() {
        let t = systemtime_from_timestamp(1_700_000_000);
        assert_eq!(
            t.duration_since(UNIX_EPOCH).unwrap().as_secs(),
            1_700_000_000
        );
    }

    #[test]
    fn from_timestamp_does_not_panic_on_overflow() {
        assert_eq!(systemtime_from_timestamp(u64::MAX), UNIX_EPOCH);
    }

    fn header() -> VaultHeader {
        VaultHeader {
            magic: MAGIC_BYTES,
            version: VAULT_VERSION,
            id: Uuid::new_v4(),
            nonce: [7; NONCE_LEN],
            salt: [9; SALT_LEN],
            kdf_params: KdfParams {
                m_cost: 1024,
                t_cost: 5,
                p_cost: 6,
            },
            created: current_timestamp_secs(),
            modified: current_timestamp_secs(),
            last_used: 0,
            entries_count: 67,
            name: "Personal".to_owned(),
        }
    }

    #[test]
    fn header_entries_count_survives_roundtrip() {
        let h = header(); // starts at 67
        let (r, _) = VaultHeader::from_bytes(&h.to_bytes()).unwrap();
        assert_eq!(r.get_entries_count(), 67);
    }

    #[test]
    fn header_new_starts_with_zero_entries_count() {
        let h = VaultHeader::new("Personal", KdfParams::default()).unwrap();
        assert_eq!(h.get_entries_count(), 0);
    }

    #[test]
    fn lock_writes_entries_count() {
        // unlocked_vault() has 2 entries, its header starts at 67
        let locked = unlocked_vault().lock("master").unwrap();
        assert_eq!(locked.get_header().get_entries_count(), 2);
        assert_eq!(locked.get_header().get_entries_count(), 2);
    }

    #[test]
    fn lock_updates_entries_count_after_add_and_remove() {
        let mut v = unlocked_vault();
        v.add_entry(Entry::new("GitHub", "pw", "", "", "")).unwrap();
        assert_eq!(
            v.lock("master").unwrap().get_header().get_entries_count(),
            3
        );

        let id = *v.get_entries()[0].get_id();
        v.remove_entry(&id).unwrap();
        assert_eq!(
            v.lock("master").unwrap().get_header().get_entries_count(),
            2
        );
    }

    #[test]
    fn lock_writes_zero_entries_count_for_empty_vault() {
        let mut v = unlocked_vault();
        v.entries.clear();
        assert_eq!(
            v.lock("master").unwrap().get_header().get_entries_count(),
            0
        );
    }

    #[test]
    fn entries_count_survives_disk_format() {
        let bytes = unlocked_vault().lock("master").unwrap().to_bytes();
        let locked = VaultLocked::from_bytes(&bytes).unwrap();
        assert_eq!(locked.get_header().get_entries_count(), 2);
    }

    #[test]
    fn unlock_rejects_modified_entries_count() {
        let mut locked = unlocked_vault().lock("master").unwrap();
        locked.header.entries_count = 99;
        assert!(locked.unlock("master").is_err());
    }

    #[test]
    fn kdf_params_to_bytes_is_little_endian() {
        let b = KdfParams {
            m_cost: 0x01020304,
            t_cost: 5,
            p_cost: 6,
        }
        .to_bytes();
        assert_eq!(b, [4, 3, 2, 1, 5, 0, 0, 0, 6, 0, 0, 0]);
    }

    #[test]
    fn kdf_params_roundtrip() {
        let p = KdfParams {
            m_cost: 123_456,
            t_cost: 7,
            p_cost: 8,
        };
        let r = KdfParams::from_bytes(&p.to_bytes());
        assert_eq!((r.m_cost, r.t_cost, r.p_cost), (123_456, 7, 8));
    }

    #[test]
    fn kdf_params_default_roundtrip() {
        let d = KdfParams::default();
        let r = KdfParams::from_bytes(&d.to_bytes());
        assert_eq!(
            (r.m_cost, r.t_cost, r.p_cost),
            (d.m_cost, d.t_cost, d.p_cost)
        );
    }

    #[test]
    fn header_getters_return_expected_values() {
        let mut h = header();
        h.created = 1_700_000_000;
        h.modified = 1_700_000_100;
        h.last_used = 1_700_000_200;

        assert_eq!(h.get_id(), &h.id);
        assert_eq!(h.get_version(), VAULT_VERSION);
        assert_eq!(h.get_name(), "Personal");
        assert_eq!(h.get_created(), systemtime_from_timestamp(1_700_000_000));
        assert_eq!(h.get_modified(), systemtime_from_timestamp(1_700_000_100));
        assert_eq!(h.get_last_used(), systemtime_from_timestamp(1_700_000_200));
    }

    #[test]
    fn header_new_initializes_metadata() {
        let h = VaultHeader::new("Personal", KdfParams::default()).unwrap();
        assert_eq!(h.get_name(), "Personal");
        assert_eq!(h.get_version(), VAULT_VERSION);
        assert_eq!(h.get_created(), h.get_modified());
        assert_eq!(h.get_last_used(), UNIX_EPOCH);
    }

    #[test]
    fn header_timestamps_survive_roundtrip() {
        let mut h = header();
        h.created = 1_700_000_000;
        h.modified = 1_700_000_100;
        h.last_used = 1_700_000_200;

        let (r, _) = VaultHeader::from_bytes(&h.to_bytes()).unwrap();
        assert_eq!(r.get_id(), h.get_id());
        assert_eq!(r.get_created(), h.get_created());
        assert_eq!(r.get_modified(), h.get_modified());
        assert_eq!(r.get_last_used(), h.get_last_used());
    }

    #[test]
    fn header_set_name_updates_name_and_modified() {
        let mut h = header();
        h.modified = 1_700_000_000;

        h.set_name("Work").unwrap();
        assert_eq!(h.get_name(), "Work");
        assert!(h.get_modified() > systemtime_from_timestamp(1_700_000_000));
    }

    #[test]
    fn header_set_name_rejects_too_long_name_and_keeps_old_one() {
        let mut h = header();
        h.modified = 1_700_000_000;

        assert!(h.set_name(&"a".repeat(MAX_VAULT_NAME_LEN + 1)).is_err());
        assert_eq!(h.get_name(), "Personal");
        assert_eq!(h.get_modified(), systemtime_from_timestamp(1_700_000_000));
    }

    #[test]
    fn header_set_version_updates_version_and_modified() {
        let mut h = header();
        h.modified = 1_700_000_000;

        h.set_version(2);
        assert_eq!(h.get_version(), 2);
        assert!(h.get_modified() > systemtime_from_timestamp(1_700_000_000));
    }

    #[test]
    fn header_to_bytes_layout() {
        let bytes = header().to_bytes();
        assert_eq!(bytes.len(), HEADER_FIXED_LEN + "Personal".len());
        assert_eq!(&bytes[..4], b"KUHV");
        assert_eq!(bytes[HEADER_FIXED_LEN - 1], 8);
        assert_eq!(&bytes[HEADER_FIXED_LEN..], b"Personal");
    }

    #[test]
    fn header_roundtrip() {
        let h = header();
        let bytes = h.to_bytes();
        let (r, rest) = VaultHeader::from_bytes(&bytes).unwrap();
        assert_eq!(r.magic, h.magic);
        assert_eq!(r.version, h.version);
        assert_eq!(r.nonce, h.nonce);
        assert_eq!(r.salt, h.salt);
        assert_eq!(r.kdf_params.m_cost, h.kdf_params.m_cost);
        assert_eq!(r.name, h.name);
        assert!(rest.is_empty());
    }

    #[test]
    fn header_empty_name_roundtrip() {
        let mut h = header();
        h.name.clear();
        let bytes = h.to_bytes();
        assert_eq!(bytes.len(), HEADER_FIXED_LEN);
        let (r, _) = VaultHeader::from_bytes(&bytes).unwrap();
        assert_eq!(r.name, "");
    }

    #[test]
    fn header_name_with_multibyte_chars_roundtrip() {
        let mut h = header();
        h.name = "Kühe 🐄".to_owned();
        let (r, _) = VaultHeader::from_bytes(&h.to_bytes()).unwrap();
        assert_eq!(r.name, "Kühe 🐄");
    }

    #[test]
    fn header_rejects_name_longer_than_file() {
        let bytes = header().to_bytes();
        assert!(VaultHeader::from_bytes(&bytes[..bytes.len() - 1]).is_err());
    }

    #[test]
    fn header_rejects_invalid_utf8_name() {
        let mut bytes = header().to_bytes();
        bytes[HEADER_FIXED_LEN] = 0xFF;
        assert!(VaultHeader::from_bytes(&bytes).is_err());
    }

    #[test]
    fn header_new_accepts_max_name_len() {
        let name = "a".repeat(MAX_VAULT_NAME_LEN);
        assert!(VaultHeader::new(&name, KdfParams::default()).is_ok());
    }

    #[test]
    fn header_new_rejects_too_long_name() {
        let name = "a".repeat(MAX_VAULT_NAME_LEN + 1);
        assert!(VaultHeader::new(&name, KdfParams::default()).is_err());
    }

    #[test]
    fn set_name_rejects_too_long_name_and_keeps_old_one() {
        let mut v = VaultUnlocked::new("Personal").unwrap();
        assert!(v.set_name(&"a".repeat(MAX_VAULT_NAME_LEN + 1)).is_err());
        assert_eq!(v.get_name(), "Personal");
        v.set_name("Work").unwrap();
        assert_eq!(v.get_name(), "Work");
    }

    #[test]
    fn header_rejects_bad_magic() {
        let mut h = header();
        h.magic = *b"XXXX";
        assert!(VaultHeader::from_bytes(&h.to_bytes()).is_err());
    }

    #[test]
    fn header_rejects_bad_version() {
        let mut h = header();
        h.version = VAULT_VERSION + 1;
        assert!(VaultHeader::from_bytes(&h.to_bytes()).is_err());
    }

    #[test]
    fn header_rejects_too_large_m_cost() {
        let mut h = header();
        h.kdf_params.m_cost = MAX_M_COST + 1;
        assert!(VaultHeader::from_bytes(&h.to_bytes()).is_err());
    }

    #[test]
    fn header_accepts_max_m_cost() {
        let mut h = header();
        h.kdf_params.m_cost = MAX_M_COST;
        assert!(VaultHeader::from_bytes(&h.to_bytes()).is_ok());
    }

    #[test]
    fn header_rejects_too_large_t_cost() {
        let mut h = header();
        h.kdf_params.t_cost = MAX_T_COST + 1;
        assert!(VaultHeader::from_bytes(&h.to_bytes()).is_err());
    }

    #[test]
    fn header_accepts_max_t_cost() {
        let mut h = header();
        h.kdf_params.t_cost = MAX_T_COST;
        assert!(VaultHeader::from_bytes(&h.to_bytes()).is_ok());
    }

    #[test]
    fn header_rejects_too_large_p_cost() {
        let mut h = header();
        h.kdf_params.p_cost = MAX_P_COST + 1;
        assert!(VaultHeader::from_bytes(&h.to_bytes()).is_err());
    }

    #[test]
    fn header_accepts_max_p_cost() {
        let mut h = header();
        h.kdf_params.p_cost = MAX_P_COST;
        assert!(VaultHeader::from_bytes(&h.to_bytes()).is_ok());
    }

    #[test]
    fn vault_roundtrip() {
        let h = header();
        let expected_len = HEADER_FIXED_LEN + h.name.len() + 5;
        let v = VaultLocked {
            header: h,
            payload: vec![1, 2, 3, 4, 5],
        };
        let bytes = v.to_bytes();
        assert_eq!(bytes.len(), expected_len);
        let r = VaultLocked::from_bytes(&bytes).unwrap();
        assert_eq!(r.payload, v.payload);
        assert_eq!(r.get_name(), "Personal");
        assert_eq!(r.header.nonce, v.header.nonce);
        assert_eq!(r.header.salt, v.header.salt);
    }

    #[test]
    fn vault_empty_payload() {
        let h = header();
        let v = VaultLocked {
            header: h,
            payload: vec![],
        };
        let r = VaultLocked::from_bytes(&v.to_bytes()).unwrap();
        assert!(r.payload.is_empty());
    }

    #[test]
    fn vault_too_short() {
        assert!(VaultLocked::from_bytes(&[]).is_err());
        assert!(VaultLocked::from_bytes(&[0; HEADER_FIXED_LEN - 1]).is_err());
    }

    #[test]
    fn vault_bad_header_propagates() {
        assert!(VaultLocked::from_bytes(&[0; HEADER_FIXED_LEN]).is_err());
    }

    fn unlocked_vault() -> VaultUnlocked {
        let mut h = header();
        h.kdf_params = KdfParams {
            m_cost: 8,
            t_cost: 1,
            p_cost: 1,
        };
        VaultUnlocked {
            header: h,
            entries: vec![
                Entry::new("Reddit", "hunter2", "muh", "kuh.de", ""),
                Entry::new("Facebook", "pw", "", "", "notes"),
            ],
        }
    }

    #[test]
    fn lock_unlock_roundtrip() {
        let v = unlocked_vault();
        let locked = v.lock("master").unwrap();
        let r = locked.unlock("master").unwrap();
        assert_eq!(r.entries.len(), v.entries.len());
        for (a, b) in r.entries.iter().zip(&v.entries) {
            assert_eq!(a.get_name(), b.get_name());
            assert_eq!(a.to_bytes(), b.to_bytes());
        }
    }

    #[test]
    fn lock_unlock_roundtrip_through_bytes() {
        let v = unlocked_vault();
        let bytes = v.lock("master").unwrap().to_bytes();
        let locked = VaultLocked::from_bytes(&bytes).unwrap();
        assert_eq!(locked.get_name(), "Personal");
        let r = locked.unlock("master").unwrap();
        assert_eq!(r.get_name(), "Personal");
        assert_eq!(r.entries[0].to_bytes(), v.entries[0].to_bytes());
    }

    #[test]
    fn lock_unlock_empty_vault() {
        let mut v = unlocked_vault();
        v.entries.clear();
        let locked = v.lock("master").unwrap();
        assert!(locked.unlock("master").unwrap().entries.is_empty());
    }

    #[test]
    fn unlock_rejects_wrong_password() {
        let locked = unlocked_vault().lock("master").unwrap();
        assert!(locked.unlock("wrong").is_err());
    }

    #[test]
    fn unlock_rejects_modified_payload() {
        let mut locked = unlocked_vault().lock("master").unwrap();
        locked.payload[0] ^= 1;
        assert!(locked.unlock("master").is_err());
    }

    #[test]
    fn lock_uses_fresh_salt_and_nonce() {
        let v = unlocked_vault();
        let a = v.lock("master").unwrap();
        let b = v.lock("master").unwrap();
        assert_ne!(a.header.salt, b.header.salt);
        assert_ne!(a.header.nonce, b.header.nonce);
        assert_ne!(a.payload, b.payload);
    }

    #[test]
    fn unlock_rejects_modified_header() {
        let mut locked = unlocked_vault().lock("master").unwrap();
        locked.header.version += 1;
        assert!(locked.unlock("master").is_err());
    }

    #[test]
    fn unlock_rejects_modified_name() {
        let mut locked = unlocked_vault().lock("master").unwrap();
        locked.header.name = "Evil".to_owned();
        assert!(locked.unlock("master").is_err());
    }

    fn entry_ids(v: &VaultUnlocked) -> Vec<Uuid> {
        v.get_entries().iter().map(|e| *e.get_id()).collect()
    }

    #[test]
    fn new_vault_has_no_entries() {
        let v = VaultUnlocked::new("Personal").unwrap();
        assert!(v.get_entries().is_empty());
    }

    #[test]
    fn add_entry_appends_in_insertion_order() {
        let mut v = VaultUnlocked::new("Personal").unwrap();
        let a = Entry::new("Reddit", "hunter2", "muh", "kuh.de", "");
        let b = Entry::new("Facebook", "pw", "", "", "notes");
        let (a_id, b_id) = (*a.get_id(), *b.get_id());

        v.add_entry(a).unwrap();
        assert_eq!(entry_ids(&v), [a_id]);
        v.add_entry(b).unwrap();
        assert_eq!(entry_ids(&v), [a_id, b_id]);
        assert_eq!(v.get_entries()[1].get_name(), "Facebook");
    }

    #[test]
    fn add_entry_without_name_fails() {
        let mut vault = VaultUnlocked::new("Personal").unwrap();
        let entry = Entry::new("", "pw", "", "", "");

        let result = vault.add_entry(entry);

        assert!(result.is_err());
        assert_eq!(vault.get_entries().len(), 0);
    }

    #[test]
    fn add_entry_with_only_spaces_as_name_fails() {
        let mut vault = VaultUnlocked::new("Personal").unwrap();
        let entry = Entry::new("   ", "pw", "", "", "");

        let result = vault.add_entry(entry);

        assert!(result.is_err());
        assert_eq!(vault.get_entries().len(), 0);
    }

    #[test]
    fn set_name_without_name_keeps_old_name() {
        let mut entry = Entry::new("GitHub", "pw", "", "", "");

        let result = entry.set_name("");

        assert!(result.is_err());
        assert_eq!(entry.get_name(), "GitHub");
    }

    #[test]
    fn get_entry_finds_entry_by_id() {
        let v = unlocked_vault();
        let id = *v.entries[1].get_id();
        let e = v.get_entry(&id).unwrap();
        assert_eq!(e.get_id(), &id);
        assert_eq!(e.get_name(), "Facebook");
    }

    #[test]
    fn get_entry_returns_none_for_unknown_id() {
        let v = unlocked_vault();
        assert!(v.get_entry(&Uuid::new_v4()).is_none());
    }

    #[test]
    fn get_entry_mut_changes_are_visible_in_vault() {
        let mut v = unlocked_vault();
        let id = *v.entries[0].get_id();
        v.get_entry_mut(&id).unwrap().set_password("correct horse");
        assert_eq!(v.get_entry(&id).unwrap().get_password(), "correct horse");
        // the other entry is untouched
        assert_eq!(v.entries[1].get_password(), "pw");
    }

    #[test]
    fn get_entry_mut_returns_none_for_unknown_id() {
        let mut v = unlocked_vault();
        assert!(v.get_entry_mut(&Uuid::new_v4()).is_none());
    }

    fn vault_with(entries: Vec<Entry>) -> VaultUnlocked {
        let mut vault = VaultUnlocked::new("Test").unwrap();
        for entry in entries {
            vault.add_entry(entry).unwrap();
        }
        vault
    }

    #[test]
    fn find_entry_by_name_and_id() {
        let a = Entry::new("GitHub", "pw1", "octocat", "github.com", "");
        let b = Entry::new("GitLab", "pw2", "tanuki", "gitlab.com", "");
        let a_id = *a.get_id();
        let b_id = *b.get_id();
        let vault = vault_with(vec![a, b]);

        assert_eq!(vault.find_entry("GitHub").unwrap().get_id(), &a_id);
        assert_eq!(vault.find_entry(&b_id.to_string()).unwrap().get_id(), &b_id);
        assert!(vault.find_entry("Missing").is_err());
        assert!(vault.find_entry("missing-id").is_err());
    }

    #[test]
    fn find_entry_mut_updates_entry_in_place() {
        let mut vault = vault_with(vec![
            Entry::new("GitHub", "pw1", "octocat", "github.com", ""),
            Entry::new("GitLab", "pw2", "tanuki", "gitlab.com", ""),
        ]);

        vault
            .find_entry_mut("github")
            .unwrap()
            .set_username("hubot");

        assert_eq!(vault.find_entry("GitHub").unwrap().get_username(), "hubot");
        assert_eq!(vault.find_entry("GitLab").unwrap().get_username(), "tanuki");
    }

    #[test]
    fn find_entry_errors_on_duplicate_names() {
        let personal = Entry::new("GitHub", "pw1", "octocat", "github.com", "");
        let work = Entry::new("GitHub", "pw2", "", "github.com", "");
        let personal_id = *personal.get_id();
        let work_id = *work.get_id();
        let vault = vault_with(vec![personal, work]);

        let err = vault
            .find_entry("GitHub")
            .err()
            .expect("duplicate names should error")
            .to_string();
        assert!(err.contains("Found 2 entries named 'GitHub'"), "{err}");
        assert!(err.contains(&personal_id.to_string()), "{err}");
        assert!(err.contains("octocat"), "{err}");
        assert!(err.contains(&work_id.to_string()), "{err}");

        // Duplicates can still be resolved by ID
        assert_eq!(
            vault.find_entry(&work_id.to_string()).unwrap().get_id(),
            &work_id
        );
    }

    #[test]
    fn find_entry_ignores_case_and_whitespace() {
        let github = Entry::new("GitHub", "pw1", "", "", "");
        let doctor = Entry::new("Ärztekammer ", "pw2", "", "", "");
        let github_id = *github.get_id();
        let doctor_id = *doctor.get_id();
        let vault = vault_with(vec![github, doctor]);

        for query in ["github", "GITHUB", "  GitHub  "] {
            assert_eq!(
                vault.find_entry(query).unwrap().get_id(),
                &github_id,
                "{query}"
            );
        }
        assert_eq!(
            vault.find_entry("ärztekammer").unwrap().get_id(),
            &doctor_id
        );
    }

    #[test]
    fn find_entry_errors_on_names_differing_only_in_case() {
        let vault = vault_with(vec![
            Entry::new("GitHub", "pw1", "", "", ""),
            Entry::new("github", "pw2", "", "", ""),
        ]);

        assert!(vault.find_entry("GitHub").is_err());
    }

    #[test]
    fn find_entry_accepts_any_uuid_format() {
        let a = Entry::new("GitHub", "pw1", "octocat", "github.com", "");
        let id = *a.get_id();
        let vault = vault_with(vec![a]);

        for query in [
            id.to_string().to_uppercase(),
            id.simple().to_string(),
            id.braced().to_string(),
            id.urn().to_string(),
        ] {
            assert_eq!(vault.find_entry(&query).unwrap().get_id(), &id, "{query}");
        }
        assert!(vault.find_entry(&Uuid::nil().to_string()).is_err());
    }

    #[test]
    fn find_entry_prefers_name_over_id() {
        let by_id = Entry::new("Target", "pw1", "", "", "");
        let id = by_id.get_id().to_string();
        let by_name = Entry::new(&id, "pw2", "", "", "");
        let by_name_id = *by_name.get_id();
        let vault = vault_with(vec![by_id, by_name]);

        assert_eq!(vault.find_entry(&id).unwrap().get_id(), &by_name_id);
    }

    #[test]
    fn remove_entry_returns_entry_and_keeps_order_of_others() {
        let mut v = unlocked_vault();
        v.add_entry(Entry::new("GitHub", "gh", "", "", "")).unwrap();
        let ids = entry_ids(&v);

        // Remove the first entry, so a swap_remove would reorder the rest to [2, 1]
        let removed = v.remove_entry(&ids[0]).unwrap();
        assert_eq!(removed.get_id(), &ids[0]);
        assert_eq!(removed.get_name(), "Reddit");
        assert_eq!(entry_ids(&v), [ids[1], ids[2]]);
        assert!(v.get_entry(&ids[0]).is_none());
    }

    #[test]
    fn remove_entry_returns_none_for_unknown_id() {
        let mut v = unlocked_vault();
        let before = entry_ids(&v);
        assert!(v.remove_entry(&Uuid::new_v4()).is_none());
        assert_eq!(entry_ids(&v), before);
    }

    #[test]
    fn remove_entry_twice_returns_none_the_second_time() {
        let mut v = unlocked_vault();
        let id = *v.entries[0].get_id();
        assert!(v.remove_entry(&id).is_some());
        assert!(v.remove_entry(&id).is_none());
        assert_eq!(v.get_entries().len(), 1);
    }

    #[test]
    fn entry_changes_survive_lock_unlock() {
        let mut v = unlocked_vault();
        let ids = entry_ids(&v);
        let added = Entry::new("GitHub", "gh", "octocat", "github.com", "");
        let added_id = *added.get_id();

        v.add_entry(added).unwrap();
        assert!(v.remove_entry(&ids[0]).is_some());
        v.get_entry_mut(&ids[1]).unwrap().set_username("kuh");

        let r = v.lock("master").unwrap().unlock("master").unwrap();
        assert_eq!(entry_ids(&r), [ids[1], added_id]);
        assert_eq!(r.get_entry(&ids[1]).unwrap().get_username(), "kuh");
        assert_eq!(r.get_entry(&added_id).unwrap().get_url(), "github.com");
    }

    /// A unique directory under the system temp dir that is removed again on drop.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!("kuhkey-test-{}", Uuid::new_v4()));
            std::fs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn locked_vault() -> VaultLocked {
        unlocked_vault().lock("master").unwrap()
    }

    #[test]
    fn write_read_disk_roundtrip() {
        let dir = TempDir::new();
        let path = dir.0.join("vault.barn");
        let locked = locked_vault();

        let written = locked.write_to_disk(Some(&path)).unwrap();
        assert_eq!(written, path);
        assert_eq!(std::fs::read(&path).unwrap(), locked.to_bytes());

        let read = VaultLocked::read_from_disk(&path).unwrap();
        assert_eq!(read.get_id(), locked.get_id());
        assert_eq!(read.get_name(), "Personal");
        assert_eq!(read.to_bytes(), locked.to_bytes());
    }

    #[test]
    fn unlock_after_disk_roundtrip() {
        let dir = TempDir::new();
        let v = unlocked_vault();
        let path = v
            .lock("master")
            .unwrap()
            .write_to_disk(Some(&dir.0.join("vault.barn")))
            .unwrap();

        let r = VaultLocked::read_from_disk(&path)
            .unwrap()
            .unlock("master")
            .unwrap();
        assert_eq!(r.get_id(), v.get_id());
        assert_eq!(r.entries.len(), v.entries.len());
        for (a, b) in r.entries.iter().zip(&v.entries) {
            assert_eq!(a.to_bytes(), b.to_bytes());
        }
    }

    #[test]
    fn write_to_disk_creates_missing_parent_dirs() {
        let dir = TempDir::new();
        let path = dir.0.join("nested").join("dirs").join("vault.barn");
        let locked = locked_vault();

        locked.write_to_disk(Some(&path)).unwrap();
        assert_eq!(
            VaultLocked::read_from_disk(&path).unwrap().to_bytes(),
            locked.to_bytes()
        );
    }

    #[test]
    fn write_to_disk_overwrites_existing_file() {
        let dir = TempDir::new();
        let path = dir.0.join("vault.barn");
        // Longer than the vault, so any leftover bytes would show up after the write
        std::fs::write(&path, [0xAB; 4096]).unwrap();
        let locked = locked_vault();

        locked.write_to_disk(Some(&path)).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), locked.to_bytes());
    }

    #[test]
    fn write_to_disk_leaves_no_tmp_file_behind() {
        let dir = TempDir::new();
        locked_vault()
            .write_to_disk(Some(&dir.0.join("vault.barn")))
            .unwrap();

        let files: Vec<_> = std::fs::read_dir(&dir.0)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(files, ["vault.barn"]);
    }

    #[test]
    fn write_to_disk_defaults_to_data_dir() {
        let locked = locked_vault();
        let expected = data_dir()
            .unwrap()
            .join(APP_ID)
            .join(format!("{}.barn", locked.get_id()));

        let path = locked.write_to_disk(None).unwrap();
        // Read and clean up before asserting, so a failing assert doesn't leave the file behind
        let read = VaultLocked::read_from_disk(&path);
        let _ = std::fs::remove_file(&path);

        assert_eq!(path, expected);
        assert_eq!(read.unwrap().to_bytes(), locked.to_bytes());
    }

    #[test]
    fn read_from_disk_rejects_missing_file() {
        let dir = TempDir::new();
        assert!(VaultLocked::read_from_disk(&dir.0.join("missing.barn")).is_err());
    }

    #[test]
    fn read_from_disk_rejects_non_vault_file() {
        let dir = TempDir::new();
        let path = dir.0.join("vault.barn");
        std::fs::write(&path, b"definitely not a vault").unwrap();
        assert!(VaultLocked::read_from_disk(&path).is_err());
    }

    #[test]
    fn tampered_file_on_disk_fails_to_unlock() {
        let dir = TempDir::new();
        let path = locked_vault()
            .write_to_disk(Some(&dir.0.join("vault.barn")))
            .unwrap();
        let mut bytes = std::fs::read(&path).unwrap();
        *bytes.last_mut().unwrap() ^= 1;
        std::fs::write(&path, bytes).unwrap();

        // The header is still intact so reading succeeds, but the auth tag no longer matches
        let locked = VaultLocked::read_from_disk(&path).unwrap();
        assert!(locked.unlock("master").is_err());
    }

    #[test]
    fn header_read_from_disk_matches_full_read() {
        let dir = TempDir::new();
        let path = locked_vault()
            .write_to_disk(Some(&dir.0.join("vault.barn")))
            .unwrap();

        let h = VaultHeader::read_from_disk(&path).unwrap();
        let full = VaultLocked::read_from_disk(&path).unwrap();
        assert_eq!(h.to_bytes(), full.get_header().to_bytes());
    }

    #[test]
    fn header_read_from_disk_works_on_file_smaller_than_max_len() {
        let dir = TempDir::new();
        let path = dir.0.join("vault.barn");
        let mut h = header();
        h.name.clear();
        // only 105 bytes, way less than HEADER_MAX_LEN
        std::fs::write(&path, h.to_bytes()).unwrap();

        let r = VaultHeader::read_from_disk(&path).unwrap();
        assert_eq!(r.get_id(), h.get_id());
        assert_eq!(r.get_name(), "");
    }

    #[test]
    fn header_read_from_disk_reads_max_len_name() {
        let dir = TempDir::new();
        let path = dir.0.join("vault.barn");
        let mut h = header();
        h.name = "a".repeat(MAX_VAULT_NAME_LEN);
        // header is exactly HEADER_MAX_LEN, payload after it must be ignored
        let mut bytes = h.to_bytes();
        assert_eq!(bytes.len(), HEADER_MAX_LEN);
        bytes.extend_from_slice(&[0xAB; 64]);
        std::fs::write(&path, bytes).unwrap();

        let r = VaultHeader::read_from_disk(&path).unwrap();
        assert_eq!(r.get_name(), h.get_name());
    }

    #[test]
    fn header_read_from_disk_rejects_non_vault_file() {
        let dir = TempDir::new();
        let path = dir.0.join("vault.barn");
        std::fs::write(&path, b"definitely not a vault").unwrap();
        assert!(VaultHeader::read_from_disk(&path).is_err());
    }

    #[test]
    fn header_read_from_disk_rejects_missing_file() {
        let dir = TempDir::new();
        assert!(VaultHeader::read_from_disk(&dir.0.join("missing.barn")).is_err());
    }

    #[test]
    fn unlock_and_lock_with_key_roundtrip() {
        let locked = locked_vault();
        let key = locked.derive_key("master").unwrap();

        let mut unlocked = locked.unlock_with_key(&key).unwrap();
        unlocked
            .add_entry(Entry::new("GitHub", "gh", "octo", "github.com", ""))
            .unwrap();

        let relocked = unlocked.lock_with_key(&key).unwrap();
        assert_eq!(relocked.header.salt, locked.header.salt);
        assert_ne!(relocked.header.nonce, locked.header.nonce);

        assert_eq!(relocked.unlock_with_key(&key).unwrap().entries.len(), 3);
        assert_eq!(relocked.unlock("master").unwrap().entries.len(), 3);
    }

    #[test]
    fn unlock_with_key_rejects_wrong_key() {
        let locked = locked_vault();
        assert!(locked.unlock_with_key(&[0u8; KEY_LEN]).is_err());
    }

    #[cfg(not(target_arch = "wasm32"))]
    mod async_tests {
        use super::*;

        #[tokio::test]
        async fn async_write_read_disk_roundtrip() {
            let dir = TempDir::new();
            let path = dir.0.join("vault.barn");
            let locked = locked_vault();

            let written = locked.async_write_to_disk(Some(&path)).await.unwrap();
            assert_eq!(written, path);
            assert_eq!(tokio::fs::read(&path).await.unwrap(), locked.to_bytes());

            let read = VaultLocked::async_read_from_disk(&path).await.unwrap();
            assert_eq!(read.get_id(), locked.get_id());
            assert_eq!(read.get_name(), "Personal");
            assert_eq!(read.to_bytes(), locked.to_bytes());
        }

        #[tokio::test]
        async fn async_write_to_disk_creates_missing_parent_dirs() {
            let dir = TempDir::new();
            let path = dir.0.join("nested").join("dirs").join("vault.barn");
            let locked = locked_vault();

            locked.async_write_to_disk(Some(&path)).await.unwrap();
            assert_eq!(
                VaultLocked::async_read_from_disk(&path)
                    .await
                    .unwrap()
                    .to_bytes(),
                locked.to_bytes()
            );
        }

        #[tokio::test]
        async fn async_write_to_disk_overwrites_existing_file_without_tmp_leftover() {
            let dir = TempDir::new();
            let path = dir.0.join("vault.barn");
            tokio::fs::write(&path, [0xAB; 4096]).await.unwrap();
            let locked = locked_vault();

            locked.async_write_to_disk(Some(&path)).await.unwrap();
            assert_eq!(tokio::fs::read(&path).await.unwrap(), locked.to_bytes());

            let files: Vec<_> = std::fs::read_dir(&dir.0)
                .unwrap()
                .map(|e| e.unwrap().file_name())
                .collect();
            assert_eq!(files, ["vault.barn"]);
        }

        #[tokio::test]
        async fn async_write_to_disk_defaults_to_data_dir() {
            let locked = locked_vault();
            let expected = data_dir()
                .unwrap()
                .join(APP_ID)
                .join(format!("{}.barn", locked.get_id()));

            let path = locked.async_write_to_disk(None).await.unwrap();
            let read = VaultLocked::async_read_from_disk(&path).await;
            let _ = tokio::fs::remove_file(&path).await;

            assert_eq!(path, expected);
            assert_eq!(read.unwrap().to_bytes(), locked.to_bytes());
        }

        #[tokio::test]
        async fn async_read_from_disk_rejects_missing_and_invalid_files() {
            let dir = TempDir::new();
            assert!(
                VaultLocked::async_read_from_disk(&dir.0.join("missing.barn"))
                    .await
                    .is_err()
            );

            let bad_path = dir.0.join("bad.barn");
            tokio::fs::write(&bad_path, b"not a vault").await.unwrap();
            assert!(VaultLocked::async_read_from_disk(&bad_path).await.is_err());
        }

        #[tokio::test]
        async fn async_header_read_from_disk_matches_full_read() {
            let dir = TempDir::new();
            let path = locked_vault()
                .async_write_to_disk(Some(&dir.0.join("vault.barn")))
                .await
                .unwrap();

            let h = VaultHeader::async_read_from_disk(&path).await.unwrap();
            let full = VaultLocked::async_read_from_disk(&path).await.unwrap();
            assert_eq!(h.to_bytes(), full.get_header().to_bytes());
        }

        #[tokio::test]
        async fn async_header_read_from_disk_handles_empty_and_max_len_names() {
            let dir = TempDir::new();

            // Smaller than HEADER_MAX_LEN (empty name)
            let short_path = dir.0.join("short.barn");
            let mut h_short = header();
            h_short.name.clear();
            tokio::fs::write(&short_path, h_short.to_bytes())
                .await
                .unwrap();
            let r_short = VaultHeader::async_read_from_disk(&short_path)
                .await
                .unwrap();
            assert_eq!(r_short.get_name(), "");

            // Exact HEADER_MAX_LEN + trailing payload
            let max_path = dir.0.join("max.barn");
            let mut h_max = header();
            h_max.name = "a".repeat(MAX_VAULT_NAME_LEN);
            let mut bytes = h_max.to_bytes();
            bytes.extend_from_slice(&[0xAB; 64]);
            tokio::fs::write(&max_path, bytes).await.unwrap();
            let r_max = VaultHeader::async_read_from_disk(&max_path).await.unwrap();
            assert_eq!(r_max.get_name(), h_max.get_name());
        }
    }
}
