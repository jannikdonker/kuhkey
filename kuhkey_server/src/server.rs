use axum::{
    Json, Router,
    extract::{FromRef, FromRequestParts, State},
    http::request::Parts,
};
use kuhkey_core::auth::RawBearerToken;
use reqwest::{StatusCode, header::AUTHORIZATION};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{
    net::SocketAddr,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::SystemTime,
};
use zeroize::{Zeroize, ZeroizeOnDrop};

const BASE_VAULT_PATH: &str = "temp/vaults";
const DATABASE_PATH: &str = "temp/kuhkey_server.db";
const FILE_EXTENSION: &str = "barn";

#[derive(Clone)]
struct AppState {
    connection: Arc<Mutex<Connection>>,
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
        let user_id: Option<String> = {
            let conn = app_state
                .connection
                .lock()
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

            conn.query_row(
                "SELECT user_id FROM user_session
                             WHERE token_hash = ?1 AND expires_at > datetime('now')",
                [&hashed_bearer_token],
                |row| row.get(0),
            )
            .optional()
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        };

        match user_id {
            Some(user_id) => Ok(AuthUser { user_id }),
            None => Err(StatusCode::UNAUTHORIZED),
        }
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

/// POST /api/v1/create_tables
async fn db_create_tables(State(state): State<AppState>) -> Result<StatusCode, StatusCode> {
    let conn = state.connection.lock().unwrap();
    conn.execute_batch(
        "PRAGMA foreign_keys = ON;

        CREATE TABLE IF NOT EXISTS user (
            id         TEXT PRIMARY KEY,
            name       TEXT NOT NULL UNIQUE,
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
    Json(username): Json<String>,
) -> Result<Json<CreateUserResponse>, StatusCode> {
    // Unwrap here is safe because we are not in a multithreaded environment
    let user_id = String::from(uuid::Uuid::new_v4());
    // We have to scope the connection here so we drop the mutex on `conn` before we use .await later down
    // Create a user
    let rows = {
        let conn = state.connection.lock().unwrap();
        conn.execute(
            "INSERT INTO user (id, name) VALUES (?1, ?2) ON CONFLICT(name) DO NOTHING;",
            (&user_id, &username),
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
        let vault_bytes = tokio::fs::read(&vault_path)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        let locked_vault = kuhkey_core::VaultLocked::from_bytes(&vault_bytes)
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        if locked_vault.get_name() == &vaultname {
            return Ok(Json(vault_bytes));
        }
    }

    Err(StatusCode::NOT_FOUND)
}

/// GET /api/v1/get_all_vaults_from_user
async fn db_get_all_vaults_from_user(
    State(state): State<AppState>,
    Json(username): Json<String>,
) -> Result<Json<Vec<VaultNameIdPair>>, StatusCode> {
    let user_id = db_get_user_id(State(state), &username)
        .await
        .map_err(|_| StatusCode::NOT_FOUND)?;

    let vault_path = PathBuf::from(BASE_VAULT_PATH).join(&user_id);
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

        let vault_bytes = tokio::fs::read(&entry_path)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let locked_vault = kuhkey_core::VaultLocked::from_bytes(&vault_bytes)
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        user_vaults.push(VaultNameIdPair {
            vault_id: locked_vault.get_id().to_string(),
            vault_name: locked_vault.get_name().to_string(),
            entries_count: locked_vault.get_header().get_entries_count(),
        });
    }

    Ok(Json(user_vaults))
}

/// POST /api/v1/delete_user
async fn db_delete_user(
    State(state): State<AppState>,
    Json(username): Json<String>,
) -> Result<StatusCode, StatusCode> {
    let user_id = db_get_user_id(State(state.clone()), &username)
        .await
        .map_err(|_| StatusCode::NOT_FOUND)?;

    let vault_path = PathBuf::from(BASE_VAULT_PATH).join(&user_id);

    tokio::fs::remove_dir_all(&vault_path)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let conn = state.connection.lock().unwrap();
    conn.execute("DELETE FROM user WHERE name = ?1;", (&username,))
        .unwrap();

    Ok(StatusCode::NO_CONTENT)
}

/// POST /api/v1/delete_vault
async fn db_delete_vault(
    State(state): State<AppState>,
    Json((username, vault_id)): Json<(String, String)>,
) -> Result<StatusCode, StatusCode> {
    let user_id = db_get_user_id(State(state), &username)
        .await
        .map_err(|_| StatusCode::NOT_FOUND)?;

    let vault_name = format!("{vault_id}.{FILE_EXTENSION}");
    let vault_path = PathBuf::from(BASE_VAULT_PATH)
        .join(&user_id)
        .join(&vault_name);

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
    State(state): State<AppState>,
    Json((current_name, new_name)): Json<(String, String)>,
) -> Result<StatusCode, StatusCode> {
    let conn = state.connection.lock().unwrap();

    conn.execute(
        "UPDATE user SET name = ?1 WHERE name = ?2;",
        (&new_name, &current_name),
    )
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(StatusCode::NO_CONTENT)
}

/// GET /api/v1/is_sync_needed
async fn db_is_sync_needed(
    State(state): State<AppState>,
    Json((username, vault_id, vault_modified)): Json<(String, String, SystemTime)>,
) -> Result<Json<bool>, StatusCode> {
    let user_id = db_get_user_id(State(state), &username)
        .await
        .map_err(|_| StatusCode::NOT_FOUND)?;

    let vault_path = PathBuf::from(BASE_VAULT_PATH)
        .join(&user_id)
        .join(format!("{vault_id}.{FILE_EXTENSION}"));

    let db_vault_bytes = match tokio::fs::read(&vault_path).await {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            // When the vault does not exist on the server, the client needs to sync
            return Ok(Json(true));
        }
        Err(_) => return Err(StatusCode::INTERNAL_SERVER_ERROR),
    };

    let db_vault = kuhkey_core::VaultLocked::from_bytes(&db_vault_bytes)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let db_vault_modified = db_vault.get_header().get_modified();

    // The modified time of the client vault and the server vault are not the same => sync
    let need_sync = db_vault_modified != vault_modified;

    Ok(Json(need_sync))
}

/// POST /api/v1/sync_vault
async fn db_sync_vault(
    State(state): State<AppState>,
    Json((username, client_vault_bytes)): Json<(String, Vec<u8>)>,
) -> Result<Json<Vec<u8>>, StatusCode> {
    let user_id = db_get_user_id(State(state), &username)
        .await
        .map_err(|_| StatusCode::NOT_FOUND)?;

    let client_vault = kuhkey_core::VaultLocked::from_bytes(&client_vault_bytes)
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    let client_vault_header = client_vault.get_header();

    let client_vault_path = PathBuf::from(BASE_VAULT_PATH)
        .join(&user_id)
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

/// Local function to retrieve the user id from the DB
async fn db_get_user_id(State(state): State<AppState>, username: &str) -> rusqlite::Result<String> {
    let conn = state.connection.lock().unwrap();
    let mut statement = conn.prepare("SELECT id FROM user WHERE name = ?1")?;

    statement.query_one([username], |row| {
        let id: String = row.get(0)?;

        Ok(id)
    })
}

/// Handles routing
fn app(conn: Connection) -> Router {
    let state = AppState {
        connection: Arc::new(Mutex::new(conn)),
    };
    Router::new()
        .route(
            "/api/v1/create_tables",
            axum::routing::post(db_create_tables),
        )
        .route("/api/v1/create_user", axum::routing::post(db_create_user))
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
        .with_state(state)
}

pub async fn start_server() -> rusqlite::Result<()> {
    let connection = Connection::open(DATABASE_PATH)?;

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
    axum::serve(listener, app(connection))
        .await
        .expect("server error");

    Ok(())
}
