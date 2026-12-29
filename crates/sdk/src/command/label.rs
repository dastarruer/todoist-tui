use bon::Builder;
use serde::Serialize;
use serde_with::skip_serializing_none;

use crate::{
    command::CommandArgs,
    types::{Color, Id, label::Label},
};

/// Add a personal label.
#[skip_serializing_none]
#[derive(Serialize, Debug, Builder, Clone, PartialEq, Eq)]
#[cfg_attr(test, derive(Default))]
#[builder(on(String, into), on(Id, into))]
pub struct AddLabel {
    /// The name of the label.
    pub name: String,
    /// The color of the label icon.
    pub color: Option<Color>,
    /// The label's order in the label list (smallest value sits at the top).
    pub item_order: Option<i32>,
    /// Fractional-indexing order key for the new label. When omitted, the
    /// backend places the label at the bottom of the list. If another label
    /// already uses the requested key, the backend stores an adjusted key
    /// placing the label immediately after that position.
    pub order_key: Option<String>,
    /// Whether the label is a favorite.
    pub is_favorite: Option<bool>,
}

impl CommandArgs for AddLabel {
    fn command_type(&self) -> &'static str {
        "label_add"
    }
    fn creates_resource(&self) -> bool {
        true
    }
}

/// Update an existing personal label.
#[skip_serializing_none]
#[derive(Serialize, Debug, Builder, Clone, PartialEq, Eq)]
#[cfg_attr(test, derive(Default))]
#[builder(on(String, into), on(Id, into))]
pub struct UpdateLabel {
    /// The ID of the label to update.
    pub id: Id,
    /// The name of the label.
    pub name: Option<String>,
    /// The color of the label icon.
    pub color: Option<Color>,
    /// The label's order in the label list.
    pub item_order: Option<i32>,
    /// Fractional-indexing order key. When omitted, the current key is kept.
    pub order_key: Option<String>,
    /// Whether the label is a favorite.
    pub is_favorite: Option<bool>,
}

impl CommandArgs for UpdateLabel {
    fn command_type(&self) -> &'static str {
        "label_update"
    }
    fn creates_resource(&self) -> bool {
        false
    }
}

/// Controls whether deleting a personal label also removes it from tasks.
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Cascade {
    /// Remove the label from the account and from all tasks, including tasks
    /// in shared projects. This is the server default.
    #[default]
    All,
    /// Remove the label from the account, but keep it on tasks as a shared
    /// label.
    None,
}

/// Delete a personal label.
#[skip_serializing_none]
#[derive(Serialize, Debug, Builder, Clone, PartialEq, Eq)]
#[cfg_attr(test, derive(Default))]
#[builder(on(String, into), on(Id, into))]
pub struct DeleteLabel {
    /// The ID of the label to delete.
    pub id: Id,
    /// Whether to remove the label from tasks. Defaults to `Cascade::All` on
    /// the server.
    pub cascade: Option<Cascade>,
}

impl CommandArgs for DeleteLabel {
    fn command_type(&self) -> &'static str {
        "label_delete"
    }
    fn creates_resource(&self) -> bool {
        false
    }
}

/// Rename a shared label. Tasks carrying `name_old` are updated to `name_new`.
#[skip_serializing_none]
#[derive(Serialize, Debug, Builder, Clone, PartialEq, Eq)]
#[cfg_attr(test, derive(Default))]
#[builder(on(String, into))]
pub struct RenameSharedLabel {
    /// The current name of the label.
    pub name_old: String,
    /// The new name for the label.
    pub name_new: String,
}

impl CommandArgs for RenameSharedLabel {
    fn command_type(&self) -> &'static str {
        "label_rename"
    }
    fn creates_resource(&self) -> bool {
        false
    }
}

/// Delete all occurrences of a shared label from active tasks.
#[skip_serializing_none]
#[derive(Serialize, Debug, Builder, Clone, PartialEq, Eq)]
#[cfg_attr(test, derive(Default))]
#[builder(on(String, into))]
pub struct DeleteSharedLabelOccurrences {
    /// The name of the label to remove.
    pub name: String,
}

impl CommandArgs for DeleteSharedLabelOccurrences {
    fn command_type(&self) -> &'static str {
        "label_delete_occurrences"
    }
    fn creates_resource(&self) -> bool {
        false
    }
}

/// Update the item order of multiple labels.
///
/// Deprecated by the API in favor of setting `order_key` via [`UpdateLabel`].
#[skip_serializing_none]
#[derive(Serialize, Debug, Builder, Clone, PartialEq, Eq)]
#[cfg_attr(test, derive(Default))]
#[builder(on(String, into), on(Id, into))]
pub struct UpdateLabelOrders {
    /// Map of label ID to its new `item_order`.
    pub id_order_mapping: std::collections::HashMap<Id, i32>,
}

impl CommandArgs for UpdateLabelOrders {
    fn command_type(&self) -> &'static str {
        "label_update_orders"
    }
    fn creates_resource(&self) -> bool {
        false
    }
}

impl From<Label> for UpdateLabel {
    fn from(label: Label) -> Self {
        let Label {
            id,
            name,
            color,
            item_order,
            order_key,
            is_deleted: _,
            is_favorite,
        } = label;

        Self {
            id,
            name: Some(name),
            color: Some(color),
            item_order: Some(item_order),
            order_key,
            is_favorite: Some(is_favorite),
        }
    }
}

impl From<Label> for DeleteLabel {
    fn from(label: Label) -> Self {
        Self {
            id: label.id,
            cascade: Some(Cascade::All),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_types() {
        pretty_assertions::assert_eq!(AddLabel::default().command_type(), "label_add");
        pretty_assertions::assert_eq!(UpdateLabel::default().command_type(), "label_update");
        pretty_assertions::assert_eq!(DeleteLabel::default().command_type(), "label_delete");
        pretty_assertions::assert_eq!(RenameSharedLabel::default().command_type(), "label_rename");
        pretty_assertions::assert_eq!(
            DeleteSharedLabelOccurrences::default().command_type(),
            "label_delete_occurrences"
        );
        pretty_assertions::assert_eq!(
            UpdateLabelOrders::default().command_type(),
            "label_update_orders"
        );
    }

    #[test]
    fn creates_resource() {
        assert!(AddLabel::default().creates_resource());
        assert!(!UpdateLabel::default().creates_resource());
        assert!(!DeleteLabel::default().creates_resource());
        assert!(!RenameSharedLabel::default().creates_resource());
        assert!(!DeleteSharedLabelOccurrences::default().creates_resource());
        assert!(!UpdateLabelOrders::default().creates_resource());
    }
}
