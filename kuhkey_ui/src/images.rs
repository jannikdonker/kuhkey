#[cfg(not(target_arch = "wasm32"))]
use dioxus::prelude::*;

// ext has no asset!(), it loads the logo from web/public

#[cfg(not(target_arch = "wasm32"))]
pub const LOGO: Asset = asset!("/assets/icon-accent-512.png");
#[cfg(target_arch = "wasm32")]
pub const LOGO: &str = "/icon-accent-512.png";
