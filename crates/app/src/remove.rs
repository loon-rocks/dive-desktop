use graph_runtime::ops::remove::{ItemKind, ItemRef, Removal};
use loon_dive_ipc::{DraftKind, EditItem, ItemRemoval};

pub fn kind(kind: DraftKind) -> ItemKind {
    match kind {
        DraftKind::Agent => ItemKind::Agent,
        DraftKind::Plan => ItemKind::Plan,
        DraftKind::Tool => ItemKind::Tool,
    }
}

fn item(kind: ItemKind, name: &str) -> EditItem {
    EditItem {
        kind: match kind {
            ItemKind::Agent => DraftKind::Agent,
            ItemKind::Plan => DraftKind::Plan,
            ItemKind::Tool => DraftKind::Tool,
        },
        name: name.to_string(),
    }
}

pub fn view(removal: &Removal) -> ItemRemoval {
    ItemRemoval {
        item: item(removal.kind, &removal.name),
        path: crate::workspace::abbreviate(std::path::Path::new(&removal.path)),
        overrides: removal.overrides,
        takes_over: removal
            .takes_over
            .as_ref()
            .map(|source| match source.as_str() {
                "built-in" => source.clone(),
                path => crate::workspace::abbreviate(std::path::Path::new(path)),
            }),
        users: removal
            .users
            .iter()
            .map(|ItemRef { kind, name }| item(*kind, name))
            .collect(),
    }
}
