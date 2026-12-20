//! The Vue state of `review.ts` and `publish/dialog.ts` as plain structs holding the same values.

use js_value::JsValue;

use crate::util::{object, string_value};

/// `LibraryReviewRequest`.
#[derive(Clone, Debug, PartialEq)]
pub struct LibraryReviewRequest {
    pub library_id: String,
    pub asset_key: String,
    pub instance_ids: Vec<String>,
    pub initial_instance_id: String,
}

impl LibraryReviewRequest {
    pub fn to_value(&self) -> JsValue {
        object(vec![
            ("libraryId", string_value(&self.library_id)),
            ("assetKey", string_value(&self.asset_key)),
            (
                "instanceIds",
                JsValue::Array(
                    self.instance_ids
                        .iter()
                        .map(|id| string_value(id))
                        .collect(),
                ),
            ),
            ("initialInstanceId", string_value(&self.initial_instance_id)),
        ])
    }
}

/// `libraryReviewRequest = shallowRef<LibraryReviewRequest | null>(null)`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LibraryReviewState {
    pub request: Option<LibraryReviewRequest>,
}

impl LibraryReviewState {
    pub fn open_library_review(&mut self, request: LibraryReviewRequest) {
        self.request = Some(request);
    }

    pub fn close_library_review(&mut self) {
        self.request = None;
    }

    pub fn to_value(&self) -> JsValue {
        self.request
            .as_ref()
            .map_or(JsValue::Null, LibraryReviewRequest::to_value)
    }
}

/// `publishLibraryDialogOpen = ref(false)`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PublishDialogState {
    pub open: bool,
}

impl PublishDialogState {
    pub fn open_publish_library_dialog(&mut self) {
        self.open = true;
    }
}
