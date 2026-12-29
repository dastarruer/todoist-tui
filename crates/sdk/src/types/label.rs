use bon::Builder;
use serde::{Deserialize, Serialize};

use crate::types::{Color, Id};

#[derive(
    Deserialize, Serialize, Debug, Default, Clone, PartialEq, Eq, PartialOrd, Ord, Builder, Hash,
)]
#[allow(clippy::struct_excessive_bools)]
pub struct Label {
    /// The ID of the label.
    #[serde(default)]
    #[builder(into, default)]
    pub id: Id,
    /// The name of the label.
    #[builder(into)]
    pub name: String,
    /// The color of the label icon.
    #[builder(default)]
    pub color: Color,
    /// Label’s order in the label list (a number, where the smallest value
    /// should place the label at the top).
    #[serde(default)]
    #[builder(default)]
    pub item_order: i32,
    /// Label’s fractional-indexing order key: labels sort by comparing keys
    /// lexicographically. May be `None` for accounts not yet migrated.
    pub order_key: Option<String>,
    /// Whether the label is marked as deleted.
    #[serde(default)]
    #[builder(default)]
    pub is_deleted: bool,
    /// Whether the label is a favorite.
    #[serde(default)]
    #[builder(default)]
    pub is_favorite: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserialize_label() {
        let json = include_str!("./fixtures/labels/label.json");
        let label =
            serde_json::from_str::<Label>(json).expect("label should be successfully deserialized");

        let expected = Label {
            id: Id::from("2156154810"),
            name: String::from("Food"),
            color: Color::LimeGreen,
            item_order: 0,
            order_key: Some(String::from("a1V")),
            is_deleted: false,
            is_favorite: false,
        };

        pretty_assertions::assert_eq!(label, expected);
    }
}
