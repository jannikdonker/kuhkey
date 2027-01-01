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
```

# Authentication

### User Account

A user account holds a unique name and an `Argon2id` hash of the password (including its unique random salt and parameters). The plaintext password is never stored in the database.

### Login

The login endpoint looks up the account by name and verifies the submitted password against the stored `Argon2id` hash. If the credentials are valid, it revokes the user's previous session token and issues a new auth token in a single atomic transaction—so only one active session exists per user at a time. If the name is not found or the password does not match, it returns `401 Unauthorized`.

## Tokens

When an account is created, and on every subsequent login, the server generates a random 32-byte token. The server stores only a hash of the token and sends the raw token to the client, which stores it locally.

The client includes the raw token in every request. The server hashes it and validates the hash against the database.

## Token lifetime

A token is limited in two ways:

| Limit | Duration | Measured from |
|---|---|---|
| Idle timeout | 7 days | the last request that extended the token |
| Absolute lifetime | 30 days | token creation |

Each request made with a valid token extends it:

```
expires_at = min(now + 7 days, created_at + 30 days)
```

Users who use their device at least once a week therefore stay logged in. After 30 days, the token expires regardless of activity, and the user must log in again to obtain a new one.

# Rate Limiting
A user has 5 requests before being rate limited.

After that, they get one request every 10 seconds.

So the total recovery time is 50 seconds.
