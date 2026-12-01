//! Faraday's English words for the Files page and its file menu.

macro_rules! words_files_area {
    ([$next:ident $($rest:ident)*] $($acc:tt)*) => {
        $next! {
            [$($rest)*]
            $($acc)*
    // ----- the Rename popup of a file (faraday-core/src/file_menu.rs) -----
    /// Under the Rename popup's field when the name is one Windows keeps for a device.
    rename_device: "A name cannot be one Windows keeps for a device, such as CON or COM1",
    /// The refusal to remove the `.keyx` of a made key whose vault is being sealed.
    files_area_key_pending: "A key file waiting for its vault's seal stays until the seal is done",
    /// The Files page when neither the Inbox nor the Outbox holds a file.
    files_area_nothing: "No files in Faraday",
        }
    };
}
