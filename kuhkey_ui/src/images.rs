#[cfg(not(target_arch = "wasm32"))]
use dioxus::prelude::*;

// ext has no asset!(), it loads the logo from web/public

#[cfg(not(target_arch = "wasm32"))]
pub const LOGO: Asset = asset!("/assets/icon-accent-512.png");
#[cfg(target_arch = "wasm32")]
pub const LOGO: &str = "/icon-accent-512.png";

// cow with the lock, for the empty vault
#[cfg(not(target_arch = "wasm32"))]
pub const MARK: Asset = asset!("/assets/kuhkey-mark.svg");
#[cfg(target_arch = "wasm32")]
pub const MARK: &str = "/kuhkey-mark.svg";

// "KuhKey" text for the header
#[cfg(not(target_arch = "wasm32"))]
pub const WORDMARK: Asset = asset!("/assets/kuhkey-wordmark.svg");
#[cfg(target_arch = "wasm32")]
pub const WORDMARK: &str = "/kuhkey-wordmark.svg";
