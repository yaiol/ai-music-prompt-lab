//! The owner's own icons: files copied from the icon library (`res/icons/lib/custom/`), never typed in here.

use dioxus::prelude::*;

// The three lettered copy glyphs (title / style / lyrics): one copy icon carrying a T / S / L.
pub const COPY_TITLE: &str = include_str!("../assets/icon-yaiol-copy-title.svg");
pub const COPY_STYLE: &str = include_str!("../assets/icon-yaiol-copy-style.svg");
pub const COPY_LYRICS: &str = include_str!("../assets/icon-yaiol-copy-lyrics.svg");

/// An icon that is a file: its shapes are put in the page as real elements, so it takes the button's colour.
/// The file's root element is dropped, so its line style (Lucide's) is set again here.
#[component]
pub fn FileIcon(svg: &'static str, #[props(default = 14)] size: u32) -> Element {
    let (view_box, shapes) = file_icon_parts(svg);
    rsx! {
        svg {
            width: "{size}",
            height: "{size}",
            view_box: "{view_box}",
            xmlns: "http://www.w3.org/2000/svg",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            "aria-hidden": "true",
            dangerous_inner_html: "{shapes}",
        }
    }
}

fn file_icon_parts(svg: &str) -> (&str, &str) {
    let open = svg.find("<svg").unwrap_or(0);
    let head_end = svg[open..].find('>').map_or(svg.len(), |i| open + i);
    let head = &svg[open..head_end];
    let view_box = head
        .find("viewBox=\"")
        .map(|i| &head[i + 9..])
        .and_then(|rest| rest.find('"').map(|end| &rest[..end]))
        .unwrap_or("0 0 24 24");
    let body_start = (head_end + 1).min(svg.len());
    let body_end = svg.rfind("</svg>").unwrap_or(svg.len()).max(body_start);
    (view_box, &svg[body_start..body_end])
}
