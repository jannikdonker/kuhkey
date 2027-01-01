use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use axum::{
    Json, Router,
    extract::{ConnectInfo, FromRef, FromRequestParts, Request, State},
    http::request::Parts,
    middleware::{self, Next},
    response::Response,
};
use kuhkey_core::auth::RawBearerToken;
use maxminddb::{Reader, geoip2};
use reqwest::{StatusCode, header::AUTHORIZATION};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Instant, SystemTime},
};
use zeroize::{Zeroize, ZeroizeOnDrop};

const BASE_VAULT_PATH: &str = "temp/vaults";
const DATABASE_PATH: &str = "temp/kuhkey_server.db";
const FILE_EXTENSION: &str = "barn";
const GEOIP_PATH: &str = "temp/dbip-country-lite.mmdb";
const MAX_TOKEN_AMOUNT: f64 = 5.0;
const REFILL_RATE: f64 = 0.1;

struct Bucket {
    tokens: f64,
    last_refill: Instant,
}

#[derive(Clone)]
struct AppState {
    connection: Arc<Mutex<Connection>>,
    rate_buckets: Arc<Mutex<HashMap<IpAddr, Bucket>>>,
    geoip: Arc<Reader<Vec<u8>>>,
}

impl AppState {
    /// Returns `true` if the request is allowed, `false` if the user is rate limited
    fn check_rate_limit(&self, user_ip: &IpAddr) -> bool {
        let mut map = self.rate_buckets.lock().unwrap();
        let now = Instant::now();

        // If we ever have too many entries in the map, only retain those created in the last 10 minutes
        if map.len() >= 10_000 {
            map.retain(|_, b| now.duration_since(b.last_refill).as_secs() <= 60 * 10);
        }

        let Some(bucket) = map.get_mut(user_ip) else {
            // Subtract 1 because they just made a request
            let new_bucket = Bucket {
                tokens: MAX_TOKEN_AMOUNT - 1.0,
                last_refill: now,
            };
            map.insert(*user_ip, new_bucket);
            return true;
        };

        let elapsed = now.duration_since(bucket.last_refill).as_secs_f64();
        bucket.tokens = (bucket.tokens + elapsed * REFILL_RATE).min(MAX_TOKEN_AMOUNT);
        bucket.last_refill = now;

        if bucket.tokens >= 1.0 {
            bucket.tokens -= 1.0;
            true
        } else {
            false
        }
    }
}

/// Handles rate limiting before letting the request through
///
/// A user has 5 requests before being rate limited
///
/// After that, they get one request every 10 seconds
///
/// So the total recovery time is 50 seconds
async fn rate_limiter(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    request: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    let ip = addr.ip();
    let allowed = state.check_rate_limit(&ip);

    if allowed {
        Ok(next.run(request).await)
    } else {
        Err(StatusCode::TOO_MANY_REQUESTS)
    }
}

pub struct AuthUser {
    pub user_id: String,
}

// This handles authentication for before we pass in onto the handler
// which routes the request to the appropiate function
impl FromRequestParts<AppState> for AuthUser {
    type Rejection = StatusCode;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let Some(auth_header) = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
        else {
            tracing::info!("No auth header provided!");
            return Err(StatusCode::UNAUTHORIZED);
        };

        let Some(raw_token) = auth_header
            .strip_prefix("Bearer ")
            .map(str::trim)
            .filter(|t| !t.is_empty())
        else {
            tracing::info!("Unable to find token in auth header");
            return Err(StatusCode::UNAUTHORIZED);
        };

        let raw_bearer_token = RawBearerToken::from(raw_token);
        let hashed_bearer_token = RawBearerToken::hash(&raw_bearer_token);

        let app_state = AppState::from_ref(state);
        let conn = app_state
            .connection
            .lock()
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        let session: Option<(String, String)> = conn
            .query_row(
                "SELECT id, user_id FROM user_session
                     WHERE token_hash = ?1
                       AND expires_at > datetime('now')
                       AND created_at > datetime('now', '-30 days')",
                [&hashed_bearer_token],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        let Some((session_id, user_id)) = session else {
            return Err(StatusCode::UNAUTHORIZED);
        };

        // Extend the token's lifetime if possible (capped at 30 days from created_at)
        conn.execute(
            "UPDATE user_session
                 SET expires_at = MIN(datetime('now', '+7 days'), datetime(created_at, '+30 days'))
                 WHERE id = ?1
                    AND expires_at < datetime('now', '+3 days')",
            [&session_id],
        )
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        Ok(AuthUser { user_id })
    }
}

#[derive(Serialize, Deserialize, Debug)]
pub struct UserAccount {
    pub id: String,
    pub name: String,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct VaultNameIdPair {
    pub vault_id: String,
    pub vault_name: String,
    pub entries_count: u32,
}

#[derive(Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct CreateUserResponse {
    pub auth_token: String,
    pub user_id: String,
}

#[derive(Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct LoginResponse {
    pub auth_token: String,
}

/// POST /api/v1/create_tables
async fn db_create_tables(State(state): State<AppState>) -> Result<StatusCode, StatusCode> {
    let conn = state.connection.lock().unwrap();
    conn.execute_batch(
        "PRAGMA foreign_keys = ON;

        CREATE TABLE IF NOT EXISTS user (
            id         TEXT PRIMARY KEY,
            name       TEXT NOT NULL UNIQUE,
            hash       TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        );

        CREATE TABLE IF NOT EXISTS user_session (
            id           TEXT PRIMARY KEY,
            user_id      TEXT NOT NULL REFERENCES user(id) ON DELETE CASCADE,
            token_hash   TEXT NOT NULL UNIQUE,
            expires_at   TEXT NOT NULL,
            created_at   TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        );

        CREATE INDEX IF NOT EXISTS idx_user_session_user_id ON user_session(user_id);",
    )
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    // Custom indexes allow binary search:
    // idx_user_session_user_id -> Speeds up SELECT * FROM user_session WHERE user_id = ?

    Ok(StatusCode::CREATED)
}

/// POST /api/v1/create_user
async fn db_create_user(
    State(state): State<AppState>,
    Json((username, password)): Json<(String, String)>,
) -> Result<Json<CreateUserResponse>, StatusCode> {
    let user_id = String::from(uuid::Uuid::new_v4());

    // Create the password hash
    let argon2 = Argon2::default();

    let password_hash = tokio::task::spawn_blocking(move || {
        argon2
            .hash_password(password.as_bytes())
            .map(|h| h.to_string())
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)??;

    // We have to scope the connection here so we drop the mutex on `conn` before we use .await later down
    // Create a user
    let rows = {
        let conn = state.connection.lock().unwrap();
        conn.execute(
            "INSERT INTO user (id, name, hash) VALUES (?1, ?2, ?3) ON CONFLICT(name) DO NOTHING;",
            (&user_id, &username, &password_hash),
        )
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    };
    // The username did already exist
    if rows == 0 {
        return Err(StatusCode::CONFLICT);
    }

    // Create a session for the user
    let session_id = String::from(uuid::Uuid::new_v4());
    let raw_auth_token =
        RawBearerToken::generate().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let hashed_token = raw_auth_token.hash();

    // TODO: When this fails, we don't clean up the already added user in DB
    // TODO: Make this an atomic transaction
    {
        let conn = state.connection.lock().unwrap();
        // Tokens expire 7 days from point of creation
        conn.execute(
            "INSERT INTO user_session (id, user_id, token_hash, expires_at) VALUES (?1, ?2, ?3, datetime('now', '+7 days'));"
            , (&session_id, &user_id, &hashed_token),).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    };
    // Safe to await now because the Mutex has been dropped
    let result = tokio::fs::create_dir(format!("{BASE_VAULT_PATH}/{}", user_id)).await;
    match result {
        Ok(_) => Ok(Json(CreateUserResponse {
            auth_token: raw_auth_token.get_token().to_string(),
            user_id,
        })),
        Err(err) => {
            eprintln!("Error while creating vault directory for user: {:?}", err);
            eprintln!("Removing DB entry...");

            // When unable to create a vault dir for the user, also delete the DB entry we just created
            // This should really never fail...
            // No need to unwrap this or return an error for this because we error the next line anyway
            let conn = state.connection.lock().unwrap();
            let _ = conn.execute("DELETE FROM user WHERE name = ?1;", (&username,));
            let _ = conn.execute("DELETE FROM user_session WHERE user_id = ?1;", (&user_id,));

            Err(StatusCode::INTERNAL_SERVER_ERROR)
        }
    }
}

async fn db_login(
    State(state): State<AppState>,
    Json((username, userpassword)): Json<(String, String)>,
) -> Result<Json<LoginResponse>, StatusCode> {
    // fetch user_id and stored PHC hash by username
    let (user_id, stored_hash) = {
        let conn = state.connection.lock().unwrap();
        let mut statement = conn
            .prepare("SELECT id, hash FROM user WHERE name = ?1")
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        statement
            .query_row([&username], |row| {
                let user_id: String = row.get(0)?;
                let hash: String = row.get(1)?;
                Ok((user_id, hash))
            })
            .map_err(|err| match err {
                rusqlite::Error::QueryReturnedNoRows => StatusCode::UNAUTHORIZED,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            })?
    };

    // verify password against the stored PHC string
    let is_valid = tokio::task::spawn_blocking(move || {
        let parsed_hash =
            PasswordHash::new(&stored_hash).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        let result = Argon2::default().verify_password(userpassword.as_bytes(), &parsed_hash);

        match result {
            Ok(_) => Ok::<bool, StatusCode>(true),
            Err(_) => Ok(false),
        }
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)??;

    if !is_valid {
        return Err(StatusCode::UNAUTHORIZED);
    }

    // generate new session token
    let session_id = uuid::Uuid::new_v4().to_string();
    let raw_auth_token =
        RawBearerToken::generate().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let hashed_token = raw_auth_token.hash();

    // replace session atomically
    {
        let mut conn = state.connection.lock().unwrap();
        let tx = conn
            .transaction()
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        tx.execute("DELETE FROM user_session WHERE user_id = ?1", (&user_id,))
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        tx.execute(
            "INSERT INTO user_session (id, user_id, token_hash, expires_at) VALUES (?1, ?2, ?3, datetime('now', '+7 days'));",
            (&session_id, &user_id, &hashed_token),
        )
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        tx.commit().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    }

    Ok(Json(LoginResponse {
        auth_token: raw_auth_token.get_token().to_string(),
    }))
}

/// GET /api/v1/is_auth_token_valid
async fn db_is_auth_token_valid(_auth: AuthUser) -> Result<StatusCode, StatusCode> {
    // Since axum runs the authentication logic on every request, that means that if we get here our token is still valid
    // Very simple, yet useful function
    Ok(StatusCode::OK)
}

/// GET /api/v1/get_user
async fn db_get_user(
    auth: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<UserAccount>, StatusCode> {
    let conn = state
        .connection
        .lock()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let mut statement = conn
        .prepare("SELECT * FROM user WHERE id = ?1")
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let user = statement
        .query_one([&auth.user_id], |row| {
            let user_id: String = row.get(0)?;
            let username: String = row.get(1)?;

            Ok(UserAccount {
                id: user_id,
                name: username,
            })
        })
        .map_err(|err| match err {
            rusqlite::Error::QueryReturnedNoRows => StatusCode::NOT_FOUND,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        })?;

    Ok(Json(user))
}

/// GET /api/v1/get_user_vault_with_id
async fn db_get_user_vault_with_id(
    auth: AuthUser,
    Json(vault_id): Json<String>,
) -> Result<Json<Vec<u8>>, StatusCode> {
    let vault_name = format!("{}.{FILE_EXTENSION}", &vault_id);
    let path = PathBuf::from(BASE_VAULT_PATH)
        .join(&auth.user_id)
        .join(&vault_name);

    if !path.exists() {
        return Err(StatusCode::NOT_FOUND);
    }

    let vault_bytes = tokio::fs::read(&path)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(vault_bytes))
}

/// GET /api/v1/get_user_vault_with_name
async fn db_get_user_vault_with_name(
    auth: AuthUser,
    Json(vaultname): Json<String>,
) -> Result<Json<Vec<u8>>, StatusCode> {
    let user_vault_dir = PathBuf::from(BASE_VAULT_PATH).join(&auth.user_id);
    let mut entries = tokio::fs::read_dir(&user_vault_dir)
        .await
        .map_err(|_| StatusCode::NOT_FOUND)?;

    while let Some(entry) = entries
        .next_entry()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    {
        let vault_path = entry.path();
        let header = kuhkey_core::VaultHeader::async_read_from_disk(&vault_path)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        // only read the whole file if the name matches
        if header.get_name() == &vaultname {
            let vault_bytes = tokio::fs::read(&vault_path)
                .await
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            return Ok(Json(vault_bytes));
        }
    }

    Err(StatusCode::NOT_FOUND)
}

/// GET /api/v1/get_all_vaults_from_user
async fn db_get_all_vaults_from_user(
    auth: AuthUser,
) -> Result<Json<Vec<VaultNameIdPair>>, StatusCode> {
    let vault_path = PathBuf::from(BASE_VAULT_PATH).join(&auth.user_id);
    let mut entries = tokio::fs::read_dir(&vault_path)
        .await
        .map_err(|_| StatusCode::NOT_FOUND)?;
    let mut user_vaults = Vec::new();

    while let Some(entry) = entries
        .next_entry()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    {
        let entry_path = entry.path();
        let is_file = tokio::fs::metadata(&entry_path)
            .await
            .map(|file| file.is_file())
            .unwrap_or(false);

        // Safety check so we only try to read files
        // This should never not be true!
        if !is_file {
            eprintln!("[INFO]: Tried to read something different than a file!");
            continue;
        }

        let header = kuhkey_core::VaultHeader::async_read_from_disk(&entry_path)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        user_vaults.push(VaultNameIdPair {
            vault_id: header.get_id().to_string(),
            vault_name: header.get_name().to_string(),
            entries_count: header.get_entries_count(),
        });
    }

    Ok(Json(user_vaults))
}

/// POST /api/v1/delete_user
async fn db_delete_user(
    auth: AuthUser,
    State(state): State<AppState>,
) -> Result<StatusCode, StatusCode> {
    let vault_path = PathBuf::from(BASE_VAULT_PATH).join(&auth.user_id);

    tokio::fs::remove_dir_all(&vault_path)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let conn = state.connection.lock().unwrap();
    conn.execute("DELETE FROM user WHERE id = ?1;", (&auth.user_id,))
        .unwrap();

    Ok(StatusCode::NO_CONTENT)
}

/// POST /api/v1/delete_vault
async fn db_delete_vault(
    auth: AuthUser,
    Json(vault_id): Json<String>,
) -> Result<StatusCode, StatusCode> {
    let vault_path = format!("{vault_id}.{FILE_EXTENSION}");
    let vault_path = PathBuf::from(BASE_VAULT_PATH)
        .join(&auth.user_id)
        .join(&vault_path);

    if !vault_path.exists() {
        return Err(StatusCode::NOT_FOUND);
    }

    tokio::fs::remove_file(&vault_path)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(StatusCode::NO_CONTENT)
}

/// POST /api/v1/change_user_name
async fn db_change_user_name(
    auth: AuthUser,
    State(state): State<AppState>,
    Json(new_name): Json<String>,
) -> Result<StatusCode, StatusCode> {
    let conn = state.connection.lock().unwrap();

    conn.execute(
        "UPDATE user SET name = ?1 WHERE id = ?2;",
        (&new_name, &auth.user_id),
    )
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(StatusCode::NO_CONTENT)
}

/// GET /api/v1/is_sync_needed
async fn db_is_sync_needed(
    auth: AuthUser,
    Json((vault_id, vault_modified)): Json<(String, SystemTime)>,
) -> Result<Json<bool>, StatusCode> {
    let vault_path = PathBuf::from(BASE_VAULT_PATH)
        .join(&auth.user_id)
        .join(format!("{vault_id}.{FILE_EXTENSION}"));

    // When the vault does not exist on the server, the client needs to sync
    if !vault_path.exists() {
        return Ok(Json(true));
    }

    let header = kuhkey_core::VaultHeader::async_read_from_disk(&vault_path)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let db_vault_modified = header.get_modified();

    // The modified time of the client vault and the server vault are not the same => sync
    let need_sync = db_vault_modified != vault_modified;

    Ok(Json(need_sync))
}

/// POST /api/v1/sync_vault
async fn db_sync_vault(
    auth: AuthUser,
    Json(client_vault_bytes): Json<Vec<u8>>,
) -> Result<Json<Vec<u8>>, StatusCode> {
    let client_vault = kuhkey_core::VaultLocked::from_bytes(&client_vault_bytes)
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    let client_vault_header = client_vault.get_header();

    let client_vault_path = PathBuf::from(BASE_VAULT_PATH)
        .join(&auth.user_id)
        .join(format!("{}.{FILE_EXTENSION}", client_vault_header.get_id()));

    let server_vault_bytes = tokio::fs::read(&client_vault_path).await;

    // This holds the synced vault:
    //
    // Client synced a vault that does not exist on the server -> Save client vault to server and return it
    //
    // Server has a newer modified timestamp -> Return the vault from the server
    //
    // Client has a newer modified timestamp -> Save client vault to server and return it
    let synced_vault: Vec<u8> = match server_vault_bytes {
        Ok(server_bytes) => {
            let db_vault = kuhkey_core::VaultLocked::from_bytes(&server_bytes)
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

            let client_vault_timestamp = client_vault_header.get_modified();
            let db_vault_timestamp = db_vault.get_header().get_modified();

            if db_vault_timestamp.lt(&client_vault_timestamp) {
                // Server is outdated
                tokio::fs::write(&client_vault_path, &client_vault_bytes)
                    .await
                    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
                client_vault_bytes
            } else if db_vault_timestamp.gt(&client_vault_timestamp) {
                // Client is outdated
                server_bytes
            } else {
                // Both the client and server are in sync
                client_vault_bytes
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            // Client vault does not exist on the server, so copy it from the client
            tokio::fs::write(&client_vault_path, &client_vault_bytes)
                .await
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            client_vault_bytes
        }
        Err(_) => {
            return Err(StatusCode::INTERNAL_SERVER_ERROR);
        }
    };

    Ok(Json(synced_vault))
}

/// GET /api/v1/get_country
// TODO: only for testing on a real server, remove once country_id gets stored on create_user
async fn get_country(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
) -> Result<Json<String>, StatusCode> {
    let ip = addr.ip();

    // search the ip in the db
    let result = match state.geoip.lookup(ip) {
        Ok(result) => result,
        Err(_) => return Err(StatusCode::INTERNAL_SERVER_ERROR),
    };

    // read the country data from the entry
    let data: Option<geoip2::Country> = match result.decode() {
        Ok(data) => data,
        Err(_) => return Err(StatusCode::INTERNAL_SERVER_ERROR),
    };

    // no entry for this ip, e.g. 127.0.0.1 when testing localy
    let Some(data) = data else {
        return Err(StatusCode::NOT_FOUND);
    };

    // entry found but no country code in it
    let Some(code) = data.country.iso_code else {
        return Err(StatusCode::NOT_FOUND);
    };

    Ok(Json(code.to_string()))
}

/// Handles routing
fn app(conn: Connection) -> Router {
    // load the db once at startup
    let geoip = Reader::open_readfile(GEOIP_PATH)
        .expect("geoip db missing, run kuhkey_server/get_geoip.ps1");

    let state = AppState {
        connection: Arc::new(Mutex::new(conn)),
        rate_buckets: Arc::new(Mutex::new(HashMap::new())),
        geoip: Arc::new(geoip),
    };
    Router::new()
        .route(
            "/api/v1/create_tables",
            axum::routing::post(db_create_tables),
        )
        .route(
            "/api/v1/create_user",
            axum::routing::post(db_create_user)
                .layer(middleware::from_fn_with_state(state.clone(), rate_limiter)),
        )
        .route(
            "/api/v1/login",
            axum::routing::post(db_login)
                .layer(middleware::from_fn_with_state(state.clone(), rate_limiter)),
        )
        .route(
            "/api/v1/is_auth_token_valid",
            axum::routing::get(db_is_auth_token_valid),
        )
        .route("/api/v1/get_user", axum::routing::get(db_get_user))
        .route(
            "/api/v1/get_user_vault_with_id",
            axum::routing::get(db_get_user_vault_with_id),
        )
        .route(
            "/api/v1/get_user_vault_with_name",
            axum::routing::get(db_get_user_vault_with_name),
        )
        .route(
            "/api/v1/get_all_vaults_from_user",
            axum::routing::get(db_get_all_vaults_from_user),
        )
        .route("/api/v1/delete_user", axum::routing::any(db_delete_user))
        .route("/api/v1/delete_vault", axum::routing::any(db_delete_vault))
        .route(
            "/api/v1/change_user_name",
            axum::routing::post(db_change_user_name),
        )
        .route(
            "/api/v1/is_sync_needed",
            axum::routing::get(db_is_sync_needed),
        )
        .route("/api/v1/sync_vault", axum::routing::post(db_sync_vault))
        .route("/api/v1/get_country", axum::routing::get(get_country))
        .with_state(state)
}

pub async fn start_server() -> rusqlite::Result<()> {
    let connection = Connection::open(DATABASE_PATH)?;
    connection.execute_batch("PRAGMA foreign_keys = ON;")?;

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    // Bind to localhost only for now — not reachable from other machines.
    let addr = SocketAddr::from(([127, 0, 0, 1], 8080));
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("failed to bind port 8080");

    tracing::info!("KuhKey server listening on http://{addr}");
    axum::serve(
        listener,
        app(connection).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
    .expect("server error");

    Ok(())
}
