use bon::Builder;
use serde::Serialize;
use serde_with::skip_serializing_none;

use crate::{
    command::CommandArgs,
    types::{
        Id, Uid,
        comments::{Comment, FileAttachment},
    },
};

/// Add a comment to a task.
#[skip_serializing_none]
#[derive(Serialize, Debug, Builder, Clone, PartialEq, Eq)]
#[cfg_attr(test, derive(Default))]
#[builder(on(String, into), on(Id, into))]
pub struct AddTaskComment {
    /// The ID of the task the comment belongs to.
    pub item_id: Id,
    /// The content of the comment. May contain markdown-formatted text and
    /// hyperlinks.
    pub content: String,
    /// A file attached to the comment. Upload the file first with the uploads
    /// endpoint.
    pub file_attachment: Option<FileAttachment>,
    /// User IDs to notify when the comment is posted.
    pub uids_to_notify: Option<Vec<Uid>>,
}

impl CommandArgs for AddTaskComment {
    fn command_type(&self) -> &'static str {
        "note_add"
    }
    fn creates_resource(&self) -> bool {
        true
    }
}

/// Add a comment to a project.
#[skip_serializing_none]
#[derive(Serialize, Debug, Builder, Clone, PartialEq, Eq)]
#[cfg_attr(test, derive(Default))]
#[builder(on(String, into), on(Id, into))]
pub struct AddProjectComment {
    /// The ID of the project the comment belongs to.
    pub project_id: Id,
    /// The content of the comment. May contain markdown-formatted text and
    /// hyperlinks.
    pub content: String,
    /// A file attached to the comment. Upload the file first with the uploads
    /// endpoint.
    pub file_attachment: Option<FileAttachment>,
    /// User IDs to notify when the comment is posted.
    pub uids_to_notify: Option<Vec<Uid>>,
}

impl CommandArgs for AddProjectComment {
    fn command_type(&self) -> &'static str {
        "note_add"
    }
    fn creates_resource(&self) -> bool {
        true
    }
}

/// Update an existing comment. Works for both task and project comments.
#[skip_serializing_none]
#[derive(Serialize, Debug, Builder, Clone, PartialEq, Eq)]
#[cfg_attr(test, derive(Default))]
#[builder(on(String, into), on(Id, into))]
pub struct UpdateComment {
    /// The ID of the comment to update.
    pub id: Id,
    /// The new content of the comment. May contain markdown-formatted text and
    /// hyperlinks.
    pub content: String,
    /// A file attached to the comment.
    pub file_attachment: Option<FileAttachment>,
}

impl CommandArgs for UpdateComment {
    fn command_type(&self) -> &'static str {
        "note_update"
    }
    fn creates_resource(&self) -> bool {
        false
    }
}

/// Delete an existing comment. Works for both task and project comments.
#[skip_serializing_none]
#[derive(Serialize, Debug, Builder, Clone, PartialEq, Eq)]
#[cfg_attr(test, derive(Default))]
#[builder(on(String, into), on(Id, into))]
pub struct DeleteComment {
    /// The ID of the comment to delete.
    pub id: Id,
}

impl CommandArgs for DeleteComment {
    fn command_type(&self) -> &'static str {
        "note_delete"
    }
    fn creates_resource(&self) -> bool {
        false
    }
}

impl From<Comment> for UpdateComment {
    fn from(comment: Comment) -> Self {
        Self {
            id: comment.id,
            content: comment.content,
            file_attachment: comment.file_attachment,
        }
    }
}

impl From<Comment> for DeleteComment {
    fn from(comment: Comment) -> Self {
        Self { id: comment.id }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::types::comments::UploadState;

    use super::*;

    #[test]
    fn command_types() {
        pretty_assertions::assert_eq!(AddTaskComment::default().command_type(), "note_add");
        pretty_assertions::assert_eq!(AddProjectComment::default().command_type(), "note_add");
        pretty_assertions::assert_eq!(UpdateComment::default().command_type(), "note_update");
        pretty_assertions::assert_eq!(DeleteComment::default().command_type(), "note_delete");
    }

    #[test]
    fn creates_resource() {
        assert!(AddTaskComment::default().creates_resource());
        assert!(AddProjectComment::default().creates_resource());
        assert!(!UpdateComment::default().creates_resource());
        assert!(!DeleteComment::default().creates_resource());
    }

    #[test]
    fn add_task_comment_serializes_to_item_id() {
        let command = AddTaskComment::builder()
            .item_id("6X7gfV9G7rWm5hW8")
            .content("Note1")
            .build();

        pretty_assertions::assert_eq!(
            serde_json::to_value(&command).unwrap(),
            json!({
                "item_id": "6X7gfV9G7rWm5hW8",
                "content": "Note1",
            })
        );
    }

    #[test]
    fn add_project_comment_serializes_to_project_id() {
        let command = AddProjectComment::builder()
            .project_id("6Jf8VQXxpwv56VQ7")
            .content("Note1")
            .build();

        pretty_assertions::assert_eq!(
            serde_json::to_value(&command).unwrap(),
            json!({
                "project_id": "6Jf8VQXxpwv56VQ7",
                "content": "Note1",
            })
        );
    }

    #[test]
    fn add_comment_with_file_and_notifications() {
        let file = FileAttachment::builder()
            .file_name("File1.txt")
            .file_type("text/plain")
            .file_url("https://example.com/File1.txt")
            .file_size(1234)
            .upload_state(UploadState::Completed)
            .build();

        let command = AddTaskComment::builder()
            .item_id("6X7gfV9G7rWm5hW8")
            .content("Note1")
            .file_attachment(file)
            .uids_to_notify(vec![Uid::from("2671362")])
            .build();

        pretty_assertions::assert_eq!(
            serde_json::to_value(&command).unwrap(),
            json!({
                "item_id": "6X7gfV9G7rWm5hW8",
                "content": "Note1",
                "file_attachment": {
                    "file_name": "File1.txt",
                    "file_size": 1234,
                    "file_type": "text/plain",
                    "file_url": "https://example.com/File1.txt",
                    "upload_state": "completed",
                },
                "uids_to_notify": ["2671362"],
            })
        );
    }

    #[test]
    fn update_comment_serializes_id_and_content() {
        let command = UpdateComment::builder()
            .id("6X7gfQHG59V8CJJV")
            .content("Updated Note1")
            .build();

        pretty_assertions::assert_eq!(
            serde_json::to_value(&command).unwrap(),
            json!({
                "id": "6X7gfQHG59V8CJJV",
                "content": "Updated Note1",
            })
        );
    }

    #[test]
    fn delete_comment_serializes_id() {
        let command = DeleteComment::builder().id("6X7hH7Gpwr3w7jX9").build();

        pretty_assertions::assert_eq!(
            serde_json::to_value(&command).unwrap(),
            json!({ "id": "6X7hH7Gpwr3w7jX9" })
        );
    }

    #[test]
    fn update_comment_from_comment_keeps_id_content_and_file() {
        let comment = Comment::builder()
            .id("6X7gfQHG59V8CJJV")
            .item_id("6X7gfV9G7rWm5hW8")
            .content("Note1")
            .build();

        let command = UpdateComment::from(comment);

        pretty_assertions::assert_eq!(
            command,
            UpdateComment::builder()
                .id("6X7gfQHG59V8CJJV")
                .content("Note1")
                .build()
        );
    }

    #[test]
    fn delete_comment_from_comment_keeps_id() {
        let comment = Comment::builder()
            .id("6X7hH7Gpwr3w7jX9")
            .item_id("6X7gfV9G7rWm5hW8")
            .build();

        pretty_assertions::assert_eq!(
            DeleteComment::from(comment),
            DeleteComment::builder().id("6X7hH7Gpwr3w7jX9").build()
        );
    }
}
