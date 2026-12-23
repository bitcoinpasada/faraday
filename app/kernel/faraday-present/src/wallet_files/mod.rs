//! A wallet's public files, made from owned public inputs (`main`'s `public_files.rs` and
//! `wallet_backup.rs`): the descriptor, the sheets, the shares and their pictures, the other
//! software's files, and what Back up's checklist asks to be made. One making serves every place
//! that writes them: the wallet's Public files, Back up's checklist and a vault wallet's Save to a
//! stick. Everything is public: the inputs hold a wallet's public policy and fingerprints.

mod backing;
mod checklist;
mod files;
mod kind;
mod pictures;
mod seed;
mod sheets;
mod stick;

pub use backing::Backing;
pub use checklist::{Order, address_waits, for_software, inputs_of, kinds, parts, quorum_keys};
pub use files::{
    FilesMade, Inputs, Part, Shown, code_head, file_stem, file_text, files, made, parts_made,
    sheet_admit,
};
pub use kind::{CodeRow, MORE, OFFERED, PublicFile, offers};
pub use pictures::{Codes, Picture, part_line, pictures, pngs, specter_diy_parts, wallet_label};
pub use seed::{codex32qr_png, seed_stick_name, seedqr_png};
pub use sheets::{Built, vault_shares};
pub use stick::{OnStick, ReadBack, StickFile, on_stick};
