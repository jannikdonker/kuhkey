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
    let mut unlocked_vault = use_signal(|| None::<VaultUnlocked>);
    let mut creating = use_signal(|| false);

    rsx! {
        if unlocked_vault.read().is_some() {
            Home {
                vault: unlocked_vault,
                on_logout: move |_| unlocked_vault.set(None),
            }
        } else if creating() {
            CreateVault { on_back: move |_| creating.set(false) }
        }
        else {
            Login {
                on_login: move |vault| unlocked_vault.set(Some(vault)),
                on_create: move |_| creating.set(true),
            }
        }
    }
}
