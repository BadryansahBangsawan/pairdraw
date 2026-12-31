//! Record-level and archive-level `.fig` patching (`packages/fig/src/record-patch/**`),
//! `renameFigArchive` (`packages/fig/src/archive.ts`), and `encodeFigFilePayload`
//! (`packages/core/src/io/formats/fig/export/payload.ts`).

#![forbid(unsafe_code)]

pub mod archive_extra;
pub mod fields;
pub mod merge;
pub mod scan;
pub mod slot_content;

pub use archive_extra::{
    FIG_FILE_PAYLOAD_VERSION, FigFileEntry, FigFilePayloadParts, encode_fig_file_payload,
    holds_file_name, rename_fig_archive,
};
pub use fields::{
    FigEntryListPatch, FigEntryPatch, FigRecordFieldPatch, Guid, entry_path_key, guid_to_string,
    is_unset_guid, patched_record, string_to_guid,
};
pub use merge::{
    FigArchiveRecordInfo, FigPatchedArchiveInput, FigRecordPatch, FigUnreadVariable, RecordInfo,
    fig_archive_component_use_pages, fig_archive_record_info, fig_component_use_pages,
    patch_fig_archive, patch_fig_archive_parts, patch_fig_message, patch_fig_records,
};
pub use scan::{append_fig_record_bytes, fig_record_bytes};
pub use slot_content::{assigned_slot_content_ids, place_new_slot_content, released_slot_content};
