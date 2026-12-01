mod components;
mod images;
pub mod shared;

use components::home::Home;
use components::login::Login;
use dioxus::prelude::*;
use components::create_vault::CreateVault;

#[component]
pub fn App() -> Element {
    let mut logged_in = use_signal(|| false);
    let mut creating = use_signal(|| false); 

    rsx! {
        if logged_in() {
            Home { on_logout: move |_| logged_in.set(false) }
        } else if creating() {
            CreateVault { on_back: move |_| creating.set(false) }
        }
        else {
            Login { on_login: move |_| logged_in.set(true),
            on_create: move |_| creating.set(true),
            }
        }
    }
}
