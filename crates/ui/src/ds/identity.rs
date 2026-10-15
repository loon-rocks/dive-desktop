use super::icons::{Tone, TypeIcon};
use super::Kind;
use leptos::prelude::*;

pub fn tile_icon_size(tile: u32) -> u32 {
    (tile as f32 * 0.55).round() as u32
}

#[component]
pub fn TypeTile(
    kind: Kind,
    #[prop(default = 32)] size: u32,
    #[prop(optional)] solid: bool,
    #[prop(optional)] dashed: bool,
) -> impl IntoView {
    let class = format!(
        "ds-tile {}{}{}",
        kind.class(),
        if solid { " solid" } else { "" },
        if dashed { " dashed" } else { "" }
    );
    let tone = if solid { Tone::OnFill } else { Tone::Ink };
    view! {
        <span class=class style=format!("width: {size}px; height: {size}px")>
            <TypeIcon kind size=tile_icon_size(size) tone />
        </span>
    }
}

#[component]
pub fn TypeLabel(kind: Kind) -> impl IntoView {
    view! { <span class=format!("ds-type-label {}", kind.class())>{kind.label()}</span> }
}

#[component]
pub fn Avatar(kind: Kind) -> impl IntoView {
    view! { <TypeTile kind size=28 /> }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_icons_are_about_half_the_tile() {
        assert_eq!(tile_icon_size(24), 13);
        assert_eq!(tile_icon_size(32), 18);
        assert_eq!(tile_icon_size(40), 22);
    }
}
