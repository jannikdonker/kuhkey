use crate::images::LOGO;
use dioxus::prelude::*;

// https://acp.kuhkey.de --> kuhkey.de

fn base_domain(url: &str) -> String {
    let mut host = url.trim();

    // cut https://
    if let Some(pos) = host.find("://") {
        host = &host[pos + 3..];
    }
    // cut path and port
    if let Some(pos) = host.find('/') {
        host = &host[..pos];
    }
    if let Some(pos) = host.find(':') {
        host = &host[..pos];
    }

    let host = host.to_lowercase();

    // psl knows stuff like co.uk (public suffix list)
    match psl::domain_str(&host) {
        Some(domain) => domain.to_owned(),
        None => String::new(),
    }
}


#[component]
pub fn EntryLogo(url: String) -> Element {
    // domain whose icon didnt load
    let mut failed = use_signal(|| String::new());

    let domain = base_domain(&url);

    // no domain or icon broke -> kuhkey logo
    // TODO: show first letter of the entry name instead #182
    if domain.is_empty() || failed() == domain {
        return rsx! {
            img { class: "w-20 h-20", src: LOGO, alt: "" }
        };
    }

    let src = format!("https://www.google.com/s2/favicons?domain={domain}&sz=128");

    rsx! {
        // same size box, icon smaller inside so it doesnt get blurry
        div { class: "w-20 h-20 border-2 border-neutral-500 rounded-xl flex items-center justify-center",
            img {
                class: "w-12 h-12",
                src: "{src}",
                alt: "",
                onerror: move |_| failed.set(domain.clone()),
            }
        }
    }
}