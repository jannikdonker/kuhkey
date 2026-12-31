use std::time::Duration;

mod server;
use anyhow::{anyhow, bail};
use kuhkey_core::VaultLocked;
use reqwest::StatusCode;
use server::{UserAccount, start_server};

use crate::server::{CreateUserResponse, LoginResponse, VaultNameIdPair};

const BASE_URL: &str = "http://localhost:8080/api/v1";

pub struct KuhKeyClient {
    pub client: reqwest::Client,
    auth_token: String,
}

/// Checks if the string contains illegal characters and returns an error if thats the case
#[inline]
fn string_has_illegal_chars(input: &str) -> anyhow::Result<()> {
    if input.chars().all(|c| c.is_alphanumeric()) {
        Ok(())
    } else {
        Err(anyhow!("String contains illegal characters"))
    }
}

impl KuhKeyClient {
    /// Create a new KuhKey Client
    pub fn new() -> Self {
        let client = reqwest::Client::new();
        Self {
            client,
            auth_token: String::new(),
        }
    }

    pub fn set_token(&mut self, auth_token: &str) {
        self.auth_token = auth_token.to_string();
    }

    /// Private function to create the user tables once
    ///
    /// Do not run this in your code!
    ///
    /// Just for testing
    pub async fn create_user_table(&self) -> anyhow::Result<()> {
        self.client
            .post(format!("{BASE_URL}/create_tables"))
            .send()
            .await?
            .error_for_status()?;

        Ok(())
    }

    /// Create a user account
    ///
    /// This creates an entry in the user db as well as create an empty vault directory for the user
    pub async fn create_user_account(
        &self,
        user_name: impl Into<String>,
        user_password: impl Into<String>,
    ) -> anyhow::Result<CreateUserResponse> {
        let user_name = user_name.into();
        string_has_illegal_chars(&user_name)?;

        let user_password = user_password.into();

        let response: CreateUserResponse = self
            .client
            .post(format!("{BASE_URL}/create_user"))
            .json(&(user_name, user_password))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        Ok(response)
    }

    pub async fn login(
        &self,
        user_name: impl Into<String>,
        user_password: impl Into<String>,
    ) -> anyhow::Result<LoginResponse> {
        let user_name = user_name.into();
        string_has_illegal_chars(&user_name)?;

        let user_password = user_password.into();

        let response: LoginResponse = self
            .client
            .post(format!("{BASE_URL}/login"))
            .json(&(user_name, user_password))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        Ok(response)
    }

    /// Check if the auth token of the user is still valid
    ///
    /// Returns `true` if thats the case
    pub async fn is_auth_token_valid(&self) -> anyhow::Result<bool> {
        let response = self
            .client
            .get(format!("{BASE_URL}/is_auth_token_valid"))
            .bearer_auth(&self.auth_token)
            .send()
            .await?;

        match response.status() {
            StatusCode::OK => Ok(true),
            StatusCode::UNAUTHORIZED => Ok(false),
            status => bail!("Unexpected status code: {status}"),
        }
    }

    /// Request a user
    pub async fn get_user(&self) -> anyhow::Result<UserAccount> {
        let user_account: UserAccount = self
            .client
            .get(format!("{BASE_URL}/get_user"))
            .bearer_auth(&self.auth_token)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        Ok(user_account)
    }

    /// Request a vault from a user using the vault id
    pub async fn get_user_vault_with_id(
        &self,
        vault_id: impl Into<String>,
    ) -> anyhow::Result<VaultLocked> {
        let vault_id = vault_id.into();

        string_has_illegal_chars(&vault_id)?;

        let user_vault: Vec<u8> = self
            .client
            .get(format!("{BASE_URL}/get_user_vault_with_id"))
            .bearer_auth(&self.auth_token)
            .json(&vault_id)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        kuhkey_core::VaultLocked::from_bytes(&user_vault)
    }

    /// Request a vault from a user using the vault name
    pub async fn get_user_vault_with_name(
        &self,
        vault_name: impl Into<String>,
    ) -> anyhow::Result<VaultLocked> {
        let vault_name = vault_name.into();

        string_has_illegal_chars(&vault_name)?;

        let user_vault: Vec<u8> = self
            .client
            .get(format!("{BASE_URL}/get_user_vault_with_name"))
            .bearer_auth(&self.auth_token)
            .json(&vault_name)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        kuhkey_core::VaultLocked::from_bytes(&user_vault)
    }

    /// Request all the vaults from a user
    pub async fn get_all_vaults_from_user(&self) -> anyhow::Result<Vec<VaultNameIdPair>> {
        let vaults_from_user: Vec<VaultNameIdPair> = self
            .client
            .get(format!("{BASE_URL}/get_all_vaults_from_user"))
            .bearer_auth(&self.auth_token)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        Ok(vaults_from_user)
    }

    /// Delete a user
    pub async fn delete_user(&self) -> anyhow::Result<()> {
        self.client
            .post(format!("{BASE_URL}/delete_user"))
            .bearer_auth(&self.auth_token)
            .send()
            .await?
            .error_for_status()?;

        Ok(())
    }

    /// Delete a vault from a user by passing the vault id
    pub async fn delete_vault(&self, vault_id: impl Into<String>) -> anyhow::Result<()> {
        let vault_id = vault_id.into();

        string_has_illegal_chars(&vault_id)?;

        self.client
            .post(format!("{BASE_URL}/delete_vault"))
            .bearer_auth(&self.auth_token)
            .json(&vault_id)
            .send()
            .await?
            .error_for_status()?;

        Ok(())
    }

    /// Change the username of a user
    pub async fn change_user_name(&self, new_name: impl Into<String>) -> anyhow::Result<()> {
        let new_name = new_name.into();

        string_has_illegal_chars(&new_name)?;

        self.client
            .post(format!("{BASE_URL}/change_user_name"))
            .bearer_auth(&self.auth_token)
            .json(&new_name)
            .send()
            .await?
            .error_for_status()?;

        Ok(())
    }

    /// Returns true if either the client or the server needs to sync with each other
    ///
    /// Note: This function does not care which of the two is out of sync!
    pub async fn is_sync_needed(&self, vault: VaultLocked) -> anyhow::Result<bool> {
        let vault_header = vault.get_header();

        let sync_needed: bool = self
            .client
            .get(format!("{BASE_URL}/is_sync_needed"))
            .bearer_auth(&self.auth_token)
            .json(&(
                &vault_header.get_id().to_string(),
                &vault_header.get_modified(),
            ))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        Ok(sync_needed)
    }

    /// Synchronizes the local client vault with the server's copy.
    ///
    /// Depending on which copy is newer, the server resolves the sync as follows:
    ///
    /// - **Server is newer:** Returns the server's vault so the client can overwrite its local copy.
    /// - **Client is newer:** Overwrites the server's copy with the client's vault and returns it.
    /// - **Equal timestamps:** Both copies are already in sync; returns the vault unchanged.
    ///
    /// # Note
    /// If the vault does not exist on the server yet, the server stores the client's vault
    /// and returns it.
    pub async fn sync_vault(&self, vault: VaultLocked) -> anyhow::Result<VaultLocked> {
        let vault_bytes = vault.to_bytes();
        let synced_vault: Vec<u8> = self
            .client
            .post(format!("{BASE_URL}/sync_vault"))
            .bearer_auth(&self.auth_token)
            .json(&vault_bytes)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        kuhkey_core::VaultLocked::from_bytes(&synced_vault)
    }

    /// request the country code of the caller (e.g. "CZ")
    // TODO: temp for testing, remove together with the endpoint
    pub async fn get_country(&self) -> anyhow::Result<String> {
        let country: String = self
            .client
            .get(format!("{BASE_URL}/get_country"))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        Ok(country)
    }
}

// TODO: This will later be a lib.rs file, exposing just the Server struct and its's calls
//
// For now, leave this here so we can test the server and it's functions
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Spawn the server in a background task
    tokio::spawn(async {
        if let Err(e) = start_server().await {
            eprintln!("Server error: {e}");
        }
    });

    // Give the background task a tiny moment
    tokio::time::sleep(Duration::from_millis(50)).await;

    let mut client = KuhKeyClient::new();
    let mut buffer = String::new();

    println!("KuhKey Server Test environment");

    loop {
        println!("[1] To set up tables in the DB");
        println!("[2] To create a test account");
        println!("[3] To request a test account");
        println!("[4] To request a test account vault with ID of the vault");
        println!("[5] To request a test account vault with the name of the vault");
        println!("[6] To request all the vaults from the test account");
        println!("[7] To delete a test account and their vaults");
        println!("[9] To change the username for a test account");
        println!("[10] To see if your auth token is still valid");
        println!("[11] To check the rate limiter");
        println!("[12] To login");
        println!("[q] to exit");

        // This is only here for testing so .expect() is fine
        std::io::stdin()
            .read_line(&mut buffer)
            .expect("failed to read from stdin");

        match buffer.trim() {
            "1" => client.create_user_table().await?,
            "2" => {
                println!("What should the test account be named?");
                let mut name_buffer = String::new();
                std::io::stdin().read_line(&mut name_buffer).unwrap();

                println!("Enter a password:");
                let mut password_buffer = String::new();
                std::io::stdin().read_line(&mut password_buffer).unwrap();

                let response = client
                    .create_user_account(name_buffer.trim(), password_buffer.trim())
                    .await?;
                client.set_token(&response.auth_token);
            }
            "3" => {
                let user = client.get_user().await.unwrap();
                println!("Got user: {user:?}");
            }
            "4" => {
                println!("Enter vault ID: ");
                let mut vault_buffer = String::new();
                std::io::stdin().read_line(&mut vault_buffer).unwrap();

                let user_vault = client
                    .get_user_vault_with_id(vault_buffer.trim())
                    .await
                    .unwrap();
                println!("Got user vault: {}", user_vault.get_name());
            }
            "5" => {
                println!("Enter vault name: ");
                let mut vault_buffer = String::new();
                std::io::stdin().read_line(&mut vault_buffer).unwrap();

                let user_vault = client
                    .get_user_vault_with_name(vault_buffer.trim())
                    .await
                    .unwrap();
                println!("Got user vault: {}", user_vault.get_name());
            }
            "6" => {
                let all_user_vaults = client.get_all_vaults_from_user().await.unwrap();
                println!("Got all user vaults: {all_user_vaults:?}");
            }
            "7" => {
                client.delete_user().await?;
            }
            "9" => {
                println!("New username");
                let mut new_buffer = String::new();
                std::io::stdin().read_line(&mut new_buffer).unwrap();

                client.change_user_name(new_buffer.trim()).await?;
            }
            "10" => {
                let is_valid = client.is_auth_token_valid().await?;

                if is_valid {
                    println!("My auth token is still valid, yuhuuu!");
                } else {
                    println!("Auth token no longer valid... sad");
                }
            }
            "11" => {
                println!("Testing rate limiter on /api/v1/create_user...");
                // for i in 1..=10 {
                //     let name = format!("ratelimitTest{i}");
                //     match client.create_user_account(&name).await {
                //         Ok(_) => println!("[{i}] 200 OK - allowed"),
                //         Err(err) => {
                //             let msg = err.to_string();
                //             if msg.contains("429") {
                //                 println!("[{i}] 429 Too Many Requests - RATE LIMITED!");
                //             } else {
                //                 println!("[{i}] Other error: {msg}");
                //             }
                //         }
                //     }
                // }
            }
            "12" => {
                print!("login");
                println!("What should the test account be named?");
                let mut name_buffer = String::new();
                std::io::stdin().read_line(&mut name_buffer).unwrap();

                println!("Enter a password:");
                let mut password_buffer = String::new();
                std::io::stdin().read_line(&mut password_buffer).unwrap();

                let response = client
                    .login(name_buffer.trim(), password_buffer.trim())
                    .await?;
                client.set_token(&response.auth_token);
                println!("New Auth token after login: {}", &response.auth_token);
            }
            "q" => break,
            _ => {
                println!("Unknown command");
            }
        }

        println!("\n\n");
        buffer.clear();
    }
    Ok(())
}
