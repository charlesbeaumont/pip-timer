use serde::{Deserialize, Serialize};

/// As counted by the Worker, which refuses names longer than 64.
const LONGEST_NAME: usize = 40;

/// What time is spent on. A removed one can no longer be picked, but keeps its
/// name for the entries that have it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    /// Made from the first name, and stays the same when the name changes.
    pub id: String,
    pub name: String,
    /// The name of an SF Symbol.
    pub icon: String,
    /// One of the colour schemes' label colours, halfway between its light and its
    /// dark version so it reads on any menu bar. `ui/themes.ts` has both versions.
    pub color: String,
    pub well_spent: bool,
    pub position: i64,
    pub removed: bool,
    pub updated_at: i64,
}

/// What the user fills in. Without `id` it is a new category.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryEdit {
    pub id: Option<String>,
    pub name: String,
    pub icon: String,
    pub color: String,
    pub well_spent: bool,
}

/// What a new Pip starts with. Never edited, so a change on any device wins from it.
pub(crate) fn defaults() -> Vec<Category> {
    [
        ("maker", "Maker", "hammer.fill", "#6C85B7", true),
        ("learning", "Learning", "book.fill", "#C3844B", true),
        ("manager", "Manager", "person.2.fill", "#9478AA", false),
        ("reactive", "Reactive", "tray.fill", "#C57185", false),
    ]
    .into_iter()
    .enumerate()
    .map(|(position, (id, name, icon, color, well_spent))| Category {
        id: id.into(),
        name: name.into(),
        icon: icon.into(),
        color: color.into(),
        well_spent,
        position: position as i64,
        removed: false,
        updated_at: 0,
    })
    .collect()
}

/// Colours picked before they came from the colour schemes, and what they are now.
const EARLIER_COLORS: [(&str, &str); 8] = [
    ("#3A8FB7", "#6C85B7"),
    ("#86A697", "#C3844B"),
    ("#6E75A4", "#9478AA"),
    ("#BF6766", "#C57185"),
    ("#69B0AC", "#91A4C9"),
    ("#B68E55", "#D2A378"),
    ("#72636E", "#AF9ABF"),
    ("#B9887D", "#D494A4"),
];

/// Not saved, so devices do not have to agree on who changes it.
pub(crate) fn in_scheme(category: Category) -> Category {
    let now = EARLIER_COLORS.iter().find(|(earlier, _)| earlier.eq_ignore_ascii_case(&category.color));
    Category { color: now.map_or(category.color, |(_, color)| color.to_string()), ..category }
}

/// The list after an edit, in its new order. None when the name is empty, too long or in use.
pub(crate) fn edited(mut all: Vec<Category>, edit: CategoryEdit) -> Option<Vec<Category>> {
    let name = edit.name.trim().to_string();
    let is_same = |c: &Category| c.name.to_lowercase() == name.to_lowercase();
    let in_use = all.iter().any(|c| !c.removed && Some(&c.id) != edit.id.as_ref() && is_same(c));
    if name.is_empty() || name.encode_utf16().count() > LONGEST_NAME || in_use {
        return None;
    }
    let (at, id) = match edit.id {
        Some(id) => {
            let at = all.iter().position(|c| c.id == id && !c.removed)?;
            all.remove(at);
            (at, id)
        }
        None => {
            // Adding a removed one again brings back its entries.
            let removed = all.iter().position(|c| c.removed && is_same(c));
            let id = match removed {
                Some(i) => all.remove(i).id,
                None => free_id(&name, &all),
            };
            let after_well_spent = all.iter().rposition(|c| c.well_spent && !c.removed).map_or(0, |i| i + 1);
            (if edit.well_spent { after_well_spent } else { all.len() }, id)
        }
    };
    let category = Category { id, name, icon: edit.icon, color: edit.color, well_spent: edit.well_spent, position: 0, removed: false, updated_at: 0 };
    all.insert(at, category);
    Some(all)
}

fn free_id(name: &str, all: &[Category]) -> String {
    let words: Vec<String> = name.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(Into::into).collect();
    let id = if words.is_empty() { "category".into() } else { words.join("-") };
    let is_free = |id: &String| all.iter().all(|c| c.id != *id);
    std::iter::once(id.clone()).chain((2..).map(|n| format!("{id}-{n}"))).find(is_free).unwrap_or(id)
}
