use dioxus::prelude::*;

// arrow down ICON
// stroke_width: the dropdown field uses a thicker one (1.75)
#[component]
pub fn ChevronDownIcon(
    #[props(default = "1.33333".to_string(), into)] stroke_width: String,
) -> Element {
    rsx! {
        svg {
            width: "16",
            height: "16",
            view_box: "0 0 16 16",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "{stroke_width}",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            path { d: "M4 6L8 10L12 6" }
        }
    }
}
