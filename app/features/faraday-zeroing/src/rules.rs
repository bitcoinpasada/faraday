//! What a chosen file is, and when the sheet's button is a hold (`main`'s `wipe.rs`).

use faraday_port::storage::{StickId, StickInfo};
use faraday_text::Text;

use crate::msg::What;
use crate::state::{Delete, State};

/// A vault by its contents when the listing was made, or named `.kdbx`, whatever it holds:
/// erring safe.
fn is_vault_name(stick: Option<&StickInfo>, file: &str) -> bool {
    stick.is_some_and(|s| s.vaults.iter().any(|v| faraday_fat::same_name(v, file)))
        || file.to_ascii_lowercase().ends_with(".kdbx")
}

/// A `.keyx` file, or a file in `used`, the files chosen as a key file since the last lock.
fn is_key_file(used: &[Text], file: &str) -> bool {
    file.to_ascii_lowercase().ends_with(".keyx")
        || used.iter().any(|k| faraday_fat::same_name(k, file))
}

fn chosen_any(d: &Delete, is: impl Fn(&Text) -> bool) -> bool {
    d.chosen.iter().any(is)
}

/// Whether the sheet's button is a hold: a vault or a vault's key file is among the files chosen,
/// or the free space or the whole partition is zeroed.
pub(crate) fn holds(state: &State, sticks: &[StickInfo], used: &[Text]) -> bool {
    let Some(d) = state.ask() else { return false };
    match d.what {
        What::Files => {
            let stick = sticks.iter().find(|s| s.id == d.stick);
            chosen_any(d, |f| is_vault_name(stick, f) || is_key_file(used, f))
        }
        What::Free | What::Whole => true,
    }
}

/// Whether the files chosen are a vault's key file and no vault: its hold says so.
pub(crate) fn key_file_only(state: &State, sticks: &[StickInfo], used: &[Text]) -> bool {
    let Some(d) = state.ask().filter(|d| d.what == What::Files) else {
        return false;
    };
    let stick = sticks.iter().find(|s| s.id == d.stick);
    !chosen_any(d, |f| is_vault_name(stick, f)) && chosen_any(d, |f| is_key_file(used, f))
}

/// Whether the boot import still waits for the read of a file of `stick`: the one named `name`,
/// or any for `None`. FAT names match whatever their case.
pub(crate) fn import_reads(state: &State, stick: &StickId, name: Option<&Text>) -> bool {
    state.reading().iter().any(|(s, f)| {
        s == stick && name.is_none_or(|n| faraday_fat::same_name(f.as_str(), n.as_str()))
    })
}

/// Whether the sheet's button would delete or zero something the import still reads.
pub(crate) fn being_imported(state: &State) -> bool {
    let Some(d) = state.ask() else { return false };
    match d.what {
        What::Files => d
            .chosen
            .iter()
            .any(|n| import_reads(state, &d.stick, Some(n))),
        What::Whole => import_reads(state, &d.stick, None),
        What::Free => false,
    }
}
