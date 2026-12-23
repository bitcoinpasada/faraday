//! The presentation kernel: `Present`, `Page`, `ShowFlow`, the step-flow fill and the helpers
//! every `present` shares. Section 09 §4.2 and section 04 §2 to §5.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

pub mod account;
pub mod aids;
pub mod backup_row;
pub mod board;
pub mod check_string;
pub mod confirm;
pub mod correction;
pub mod descriptor_row;
pub mod end_card;
pub mod fee_bump;
pub mod file_says;
pub mod file_sheet;
pub mod flow;
pub mod help;
pub mod how_view;
pub mod keep;
pub mod kef_code;
pub mod kef_options;
pub mod key_block;
pub mod krux_way;
pub mod lock_read;
pub mod making;
pub mod nonce_card;
pub mod ots_words;
pub mod paperkey;
mod parts;
pub mod pick;
pub mod plain_sheet;
pub mod plan_row;
pub mod psbt_words;
pub mod randomness_row;
pub mod reason_words;
pub mod refused;
pub mod reveal;
pub mod screen;
pub mod session_press;
pub mod stages;
pub mod stick_way;
pub mod take_away;
pub mod vault_first;
pub mod vault_keys;
pub mod vault_machines;
pub mod vault_open;
pub mod vault_put;
pub mod vault_words;
pub mod wallet_files;
mod words;
pub mod worksheet;

/// The kit's press bound and its derive, for a feature's `msg` module, which names no kit crate
/// (01 §5).
pub use faraday_organisms::Pressed;

/// What a flow's last step declares to take away (the template places and draws it).
pub use faraday_templates::flow::{
    Take, TakeCode, TakeFile, TakeNext, TakeState, TakeWrite, WriteState,
};
pub use flow::{
    AccountLine, AddressLine, ChipLine, ChoiceLine, ConfirmLine, ConfirmTicks, FlowPress,
    FlowSheet, KeepLine, KeyLine, LeadLine, NoticeLine, PlainLine, PressOf, Question, RegisterLine,
    ShowFlow, fill,
};
/// The container's own Continue, for a test to read. Only a dev-dependency turns it on.
#[cfg(feature = "test-support")]
pub fn onward_button<'s, F: ShowFlow>(
    inner: &F,
    view: &faraday_kernel::View<'_>,
    show: &faraday_kernel::Show<'s>,
) -> Option<faraday_organisms::ButtonModel<'s, PressOf<F>>>
where
    <F as faraday_kernel::StepFlow>::Own: From<<F as ShowFlow>::Press>,
{
    flow::onward_button(inner, view, show)
}
/// The register sheet as the fill places it, for a test to draw. Only a dev-dependency turns it
/// on.
#[cfg(feature = "test-support")]
pub fn register_sheet_of<'s, F: ShowFlow>(
    inner: &'s F,
    view: &faraday_kernel::View<'s>,
    show: &faraday_kernel::Show<'s>,
) -> Option<faraday_organisms::sheet::DialogModel<'s, PressOf<F>>>
where
    <F as faraday_kernel::StepFlow>::Own: From<<F as ShowFlow>::Press>,
{
    flow::register_sheet_of(inner, view, show)
}
pub use descriptor_row::descriptor_row;
/// The step's pick as the fill builds it, for a test to draw. Only a dev-dependency turns it on.
#[cfg(feature = "test-support")]
pub fn pick_of<'s, F: ShowFlow>(
    inner: &'s F,
    at: F::Step,
    view: &faraday_kernel::View<'s>,
    show: &faraday_kernel::Show<'s>,
) -> Option<faraday_templates::flow::Pick<'s, PressOf<F>>>
where
    <F as faraday_kernel::StepFlow>::Own: From<<F as ShowFlow>::Press>,
{
    flow::pick_of(inner, at, view, show)
}
pub use help::{
    Ways, busy, button, compact_window, foot, line, memory_short, mib, never_real_seed,
    number_field_model, offer, own_offer, pass_field_model, pass_model_keyed, plain_hold, refused,
    small_panel, text_field_model, text_size, wallet_key_added, ways_model, window_by,
};
pub use ots_words::ots_error_words;
pub use parts::{part_clash, part_problem, parts_in, parts_in_marked, string_is};
pub use pick::{PickDecl, PickTake};
pub use psbt_words::{psbt_error_words, psbt_reason_words, psbt_unchecked_words};
pub use randomness_row::{own_count, own_nouns, own_status, randomness_row};
pub use reason_words::system_reason_words;
pub use screen::{Drawn, GuideDrawn, NoteOn, ScreenModel, draw, note_on, refused_line, way_back};
pub use session_press::{SearchPress, SessionPress, SessionRefusal, keys_wait};
pub use stages::{Page, Present};
pub use vault_words::{unlock_why, vault_error, vault_export_error, vault_stopped};
pub use words::{Grid, word_fault, word_grid};

#[cfg(test)]
mod correction_tests;
#[cfg(test)]
mod gate_tests;
#[cfg(test)]
mod keep_tests;
#[cfg(test)]
mod key_name_tests;
#[cfg(test)]
mod nonce_card_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod words_tests;
