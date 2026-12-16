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
    // cut query and #anchor
    if let Some(pos) = host.find('?') {
        host = &host[..pos];
    }
    if let Some(pos) = host.find('#') {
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

fn first_letter(name: &str) -> String {
    let name = name.trim();

    match name.chars().next() {
        Some(c) => c.to_uppercase().to_string(),
        None => String::new(),
    }
}

#[component]
pub fn EntryLogo(
    url: String,
    name: String,
    #[props(default)] small: bool, // smal for the list view, and big for the detailed view
    #[props(default)] selected: bool,
) -> Element {
    // domain whose icon didnt load
    let mut failed = use_signal(|| String::new());

    let domain = base_domain(&url);

    let box_class = if !small {
        "w-20 h-20 border-2 border-neutral-500 rounded-xl"
    } else if selected {
        "w-8 h-8 shrink-0 rounded-[10px] bg-brand-udder-pink"
    } else {
        "w-8 h-8 shrink-0 rounded-[10px] bg-accent-subtle"
    };
    let icon_class = if small { "w-5 h-5" } else { "w-12 h-12" };
    let letter_class = if small {
        "text-[13px]"
    } else {
        "bg-brand-udder-pink text-4xl"
    };
    let logo_class = if small {
        "w-8 h-8 shrink-0"
    } else {
        "w-20 h-20"
    };

    // no domain or icon broke -> first letter
    // TODO: settings toggle between logo or first letter
    if domain.is_empty() || failed() == domain {
        let letter = first_letter(&name);

        // also no name we take the kuhkey logo
        if letter.is_empty() {
            return rsx! {
                img { class: "{logo_class}", src: LOGO, alt: "" }
            };
        }
        return rsx! {
            div { class: "{box_class} flex items-center justify-center text-brand-ink {letter_class} font-bold",
                "{letter}"
            }
        };
    }

    let src = format!("https://www.google.com/s2/favicons?domain={domain}&sz=128");

    rsx! {
        // same size box, icon smaller inside so it doesnt get blurry
        div { class: "{box_class} flex items-center justify-center",
            img {
                class: "{icon_class}",
                src: "{src}",
                alt: "",
                onerror: move |_| failed.set(domain.clone()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{base_domain, first_letter};

    #[test]
    fn plain_domain_stays_same() {
        assert_eq!(base_domain("github.com"), "github.com");
    }

    #[test]
    fn subdomain_gets_cut() {
        assert_eq!(base_domain("app.youtube.com"), "youtube.com");
        assert_eq!(base_domain("a.b.c.youtube.com"), "youtube.com");
    }

    #[test]
    fn https_and_path_get_cut() {
        assert_eq!(
            base_domain("https://app.youtube.com/watch?v=abc"),
            "youtube.com"
        );
        assert_eq!(base_domain("http://github.com/"), "github.com");
    }

    #[test]
    fn port_gets_cut() {
        assert_eq!(base_domain("kuhkey.de:8080/login"), "kuhkey.de");
    }

    #[test]
    fn query_without_path_gets_cut() {
        assert_eq!(base_domain("youtube.com?v=abc"), "youtube.com");
    }

    #[test]
    fn uppercase_and_spaces_get_cleaned() {
        assert_eq!(base_domain("  HTTPS://GitHub.COM  "), "github.com");
    }

    // naive "last two parts" would give co.uk here
    #[test]
    fn two_part_suffix_works() {
        assert_eq!(base_domain("www.bbc.co.uk"), "bbc.co.uk");
    }

    #[test]
    fn empty_url_gives_empty_string() {
        assert_eq!(base_domain(""), "");
        assert_eq!(base_domain("   "), "");
    }

    #[test]
    fn first_letter_gets_uppercase() {
        assert_eq!(first_letter("github"), "G");
        assert_eq!(first_letter("Netflix"), "N");
    }

    #[test]
    fn spaces_in_front_get_cut() {
        assert_eq!(first_letter("  netflix"), "N");
    }

    // &name[..1] would crash here, ü is 2 bytes
    #[test]
    fn umlaut_and_emoji_work() {
        assert_eq!(first_letter("über"), "Ü");
        assert_eq!(first_letter("🐮 cow"), "🐮");
    }

    #[test]
    fn number_stays_number() {
        assert_eq!(first_letter("1password"), "1");
    }

    #[test]
    fn empty_name_gives_empty_string() {
        assert_eq!(first_letter(""), "");
        assert_eq!(first_letter("   "), "");
    }
}
