mod components;
mod images;
pub mod shared;
mod storage;

use components::create_vault::CreateVault;
use components::home::Home;
use components::login::Login;
use dioxus::prelude::*;
use kuhkey_core::VaultUnlocked;

#[component]
pub fn App() -> Element {
    let mut vault_session = use_signal(|| None::<(VaultUnlocked, [u8; 32])>);
    let mut creating = use_signal(|| false);
    let mut selected_vault = use_signal(String::new);

    rsx! {
        if vault_session.read().is_some() {
            Home {
                vault_session: vault_session,
                on_logout: move |_| vault_session.set(None),
                on_switch_vault: move |id| { selected_vault.set(id); vault_session.set(None); },
                on_create_vault: move |_| { vault_session.set(None); creating.set(true); },
            }
        } else if creating() {
            CreateVault { on_back: move |_| creating.set(false) }
        }
        else {
            Login {
              initial_vault: selected_vault(),
              on_login: move |(vault, key)| {
                selected_vault.set(String::new());
                vault_session.set(Some((vault, key)));
              },
                on_create: move |_| creating.set(true),
            }
        }
    }
}
