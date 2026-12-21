use std::collections::HashMap;

use bon::Builder;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::types::{Id, Uid};

#[derive(Deserialize, Serialize, Debug, Default, Clone, PartialEq, Eq, Builder)]
pub struct Comment {
    /// The ID of the comment.
    #[serde(default)]
    #[builder(into, default)]
    pub id: Id,
    /// The ID of the user that posted the comment.
    #[serde(default)]
    #[builder(into, default)]
    pub posted_uid: Uid,
    /// The ID of the item (task or project) the comment belongs to.
    #[builder(into)]
    pub item_id: Id,
    /// The content of the comment. May contain markdown-formatted text and
    /// hyperlinks.
    #[builder(into, default)]
    pub content: String,
    /// A file attached to the comment.
    #[serde(default)]
    pub file_attachment: Option<FileAttachment>,
    /// User IDs to notify when the comment is posted.
    #[serde(default)]
    #[builder(default)]
    pub uids_to_notify: Vec<Uid>,
    /// Whether the comment is marked as deleted.
    #[serde(default)]
    #[builder(default)]
    pub is_deleted: bool,
    /// The date the comment was posted.
    #[builder(default = Utc::now())]
    pub posted_at: DateTime<Utc>,
    /// List of emoji reactions and corresponding user IDs.
    #[serde(default)]
    #[builder(default)]
    pub reactions: HashMap<String, Vec<Uid>>,
}

/// Thumbnail information, serialized as a JSON array of `[url, width, height]`.
/// Width and height are in pixels.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Thumbnail(pub String, pub u32, pub u32);

#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Default)]
#[serde(rename_all = "lowercase")]
pub enum UploadState {
    #[default]
    Pending,
    Completed,
}

/// A file attachment. The file may point to a document previously uploaded by
/// the uploads/add API call, or to any external resource.
#[derive(
    Deserialize, Serialize, Debug, Default, Clone, PartialEq, Eq, PartialOrd, Ord, Builder,
)]
pub struct FileAttachment {
    /// The name of the file.
    #[builder(into)]
    pub file_name: String,
    /// The size of the file in bytes.
    #[serde(default)]
    #[builder(default)]
    pub file_size: u64,
    /// MIME type (for example text/plain or image/png). This is
    /// important for Todoist to render the proper preview for the given
    /// attachment.
    #[builder(into)]
    pub file_type: String,
    /// The URL where the file is located. Note that Todoist does not cache the
    /// remote content on our servers and stream or expose files directly from
    /// third party resources. In particular, this means that you should avoid
    /// providing links to non-encrypted (plain HTTP) resources, as exposing
    /// these files in Todoist may issue a browser warning.
    #[builder(into)]
    pub file_url: String,
    /// Upload completion state (for example pending or completed).
    #[builder(into, default)]
    pub upload_state: UploadState,

    // NOTE: Now yes, the following could be better designed but I'll get to it if I ever need to use this myself.
    // Image file properties
    /// Large thumbnail (a list that contains the URL, the width and the height
    /// of the thumbnail).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tn_l: Option<Thumbnail>,
    /// Medium thumbnail (a list that contains the URL, the width and the height
    /// of the thumbnail).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tn_m: Option<Thumbnail>,
    /// Small thumbnail (a list that contains the URL, the width and the height
    /// of the thumbnail).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tn_s: Option<Thumbnail>,

    // Audio file properties
    /// Duration of the audio file in seconds, which takes an integer value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_duration: Option<u32>,
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use chrono::DateTime;

    use super::*;

    #[test]
    fn deserialize_comment() {
        let json = r#"
        {
            "id": "6X7gfQHG59V8CJJV",
            "posted_uid": "2671355",
            "item_id": "6X7gfV9G7rWm5hW8",
            "content": "Note",
            "file_attachment": {
                "file_type": "text/plain",
                "file_name": "File1.txt",
                "file_size": 1234,
                "file_url": "https://example.com/File1.txt",
                "upload_state": "completed"
            },
            "uids_to_notify": ["84129"],
            "is_deleted": false,
            "posted_at": "2014-10-01T14:54:55.000000Z",
            "reactions": { "❤️": ["2671362"], "👍": ["2671362", "2671366"] }
        }
        "#;

        let comment = serde_json::from_str::<Comment>(json)
            .expect("comment should be successfully deserialized");

        let expected = Comment {
            id: Id(String::from("6X7gfQHG59V8CJJV")),
            posted_uid: Uid::from("2671355"),
            item_id: Id(String::from("6X7gfV9G7rWm5hW8")),
            content: String::from("Note"),
            file_attachment: Some(FileAttachment {
                file_name: String::from("File1.txt"),
                file_size: 1234,
                file_type: String::from("text/plain"),
                file_url: String::from("https://example.com/File1.txt"),
                upload_state: UploadState::Completed,
                ..Default::default()
            }),
            uids_to_notify: vec![Uid::from("84129")],
            is_deleted: false,
            posted_at: DateTime::from_str("2014-10-01T14:54:55.000000Z")
                .expect("`posted_at` timestamp should be valid"),
            reactions: HashMap::from([
                (String::from("❤️"), vec![Uid::from("2671362")]),
                (
                    String::from("👍"),
                    vec![Uid::from("2671362"), Uid::from("2671366")],
                ),
            ]),
        };

        pretty_assertions::assert_eq!(comment, expected);
    }
}
