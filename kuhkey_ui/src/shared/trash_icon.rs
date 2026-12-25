use dioxus::prelude::*;

// trash can ICON
#[component]
pub fn TrashIcon(#[props(default = 16)] size: u32) -> Element {
    rsx! {
        svg {
            width: "{size}",
            height: "{size}",
            view_box: "0 0 16 16",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.33333",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            path { d: "M2 4H14" }
            path { d: "M12.6667 4V13.3333C12.6667 14 12 14.6667 11.3333 14.6667H4.66667C4 14.6667 3.33333 14 3.33333 13.3333V4" }
            path { d: "M5.33333 4V2.66667C5.33333 2 6 1.33333 6.66667 1.33333H9.33333C10 1.33333 10.6667 2 10.6667 2.66667V4" }
        }
    }
}
