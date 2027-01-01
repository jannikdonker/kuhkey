use super::login::load_vaults;
use crate::images::{LOGO, WORDMARK};
use crate::shared::{GeneratorIcon, IconButton, LockIcon, SettingsIcon, VaultOption, VaultSelect};
use dioxus::prelude::*;

// top bar when a vault is unlocked
#[component]
pub fn Header(
    vault: String,
    vault_id: String,
    entries: u32,
    on_switch_vault: EventHandler<String>,
    on_create_vault: EventHandler<()>,
    on_settings: EventHandler<()>,
    on_generator: EventHandler<()>,
    on_lock: EventHandler<()>,
) -> Element {
    let vaults_resource = use_resource(load_vaults);
    let vaults = match &*vaults_resource.read() {
        Some(Ok(loaded)) => loaded
            .iter()
            .map(|v| VaultOption {
                label: v.get_name().to_string(),
                value: v.get_id().to_string(),
                entries: if v.get_id().to_string() == vault_id {
                    entries
                } else {
                    v.get_header().get_entries_count()
                },
            })
            .collect(),
        _ => Vec::new(),
    };
    let current_id = vault_id.clone();

    rsx! {
        header { class: "flex h-14 shrink-0 items-center gap-2 border-b border-neutral-300 bg-brand-white pl-4 pr-3",
            //logo & name
            div { class: "flex items-center gap-2",
                img { src: LOGO, class: "size-7", alt: "" }
                img { src: WORDMARK, class: "h-5", alt: "KuhKey" }
            }

            //pushes the rest to the right
            div { class: "flex-1" }

            div { class: "w-[200px] shrink-0",
                VaultSelect {
                    value: vault_id,
                    vaults,
                    placeholder: vault,
                    unlocked: true,
                    onchange: move |id| if id != current_id { on_switch_vault.call(id) },
                    on_create: on_create_vault,
                    on_open_file: move |_| {}, // TODO: kuhkey_core, pick a vault file and open it
                }
            }

            //open the generator
            IconButton { title: "Generator", onclick: move |_| on_generator.call(()), GeneratorIcon {} }

            //for now the settings button switches light / dark mode
            IconButton { title: "Settings", onclick: move |_| on_settings.call(()), SettingsIcon {} }

            IconButton { title: "Lock", onclick: move |_| on_lock.call(()), LockIcon {} }
        }
    }
}
