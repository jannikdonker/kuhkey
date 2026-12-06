# Temporary Data

All the temporary files such as the local test database and or user vaults are saved in the kuhkey/temp directory

# Setup

Create a directory `temp` in the root directory of kuhkey

Create a `vaults` directory inside of `temp`

## GeoIP database

The caller country lookup needs the free DB-IP country database in `temp/dbip-country-lite.mmdb`.
Download it by running one of these from the root directory of kuhkey:

```sh
# Windows
powershell -ExecutionPolicy Bypass -File kuhkey_server/get_geoip.ps1

# Linux / macOS / Git Bash
sh kuhkey_server/get_geoip.sh
```

IP geolocation by [DB-IP](https://db-ip.com), licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

# API Calls

These API calls are exposed:

```rust
create_user_account(name: String) -> Result<()>;
get_user(username: String) -> Result<UserAccount>;
get_user_vault_with_id(username: String, vault_id: String) -> Result<LockedVault>;
get_user_vault_with_name(username: String, vaultname: String) -> Result<LockedVault>;
get_all_vaults_from_user(username: String) -> Result<Vec<VaultNameIdPair>>;
delete_user(name: String) -> Result<()>;
is_sync_needed(username: String, vault: LockedVault) -> Result<bool>;
sync(username: String, vault: LockedVault) -> Result<LockedVault>;
get_country() -> Result<String>; // caller's country code e.g. "DE", no auth needed
```
# Authentication

When creating an account, the server will generate a random 32 byte token. That token will be hashed and stored in the user DB.
The raw token is sent to the client so they can store it locally.

Every request from now on, expects this auth token to be provided by the request.

Each auth token has an expiry date (also stored in the DB), which, when expired, will prompt the client to issue a new token.

This could be done when logging into the app for example
