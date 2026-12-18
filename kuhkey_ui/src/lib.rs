mod components;
mod images;
pub mod shared;

use components::create_vault::CreateVault;
use components::home::Home;
use components::login::Login;
use dioxus::prelude::*;
use kuhkey_core::VaultUnlocked;

#[component]
pub fn App() -> Element {
    let mut vault_session = use_signal(|| None::<(VaultUnlocked, [u8; 32])>);
    let mut creating = use_signal(|| false);

    rsx! {
        if vault_session.read().is_some() {
            Home {
                vault_session: vault_session,
                on_logout: move |_| vault_session.set(None),
            }
        } else if creating() {
            CreateVault { on_back: move |_| creating.set(false) }
        }
        else {
            Login {
              on_login: move |(vault, key)| {
                vault_session.set(Some((vault, key)));
              },
                on_create: move |_| creating.set(true),
            }
        }
    }
}
