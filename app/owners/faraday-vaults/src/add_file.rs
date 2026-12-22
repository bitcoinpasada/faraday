//! Files' **Add to vault**, once its sheet said yes (`main`'s `vault_add_file`): the file is read
//! and kept in the open vault as the record its kind is, a text file as a note whose first line is
//! the file's name, and a seed words file as a key (marked written online where this computer is
//! online, as `main`'s `marked_online` did). A wallet file is not added here: its confirmation
//! hold is not built, so Files does not offer it.

use faraday_bip::bip39::Language;
use faraday_kernel::session::{FileKind, ReadFile};
use faraday_kernel::vaults::PutRefusal;
use faraday_kernel::{Ctx, Effects, FileId, Line, Public, Show, Worded};
use faraday_keys::vault::Staged;
use faraday_port::bytes::Bytes;
use faraday_text::{Text, text};
use faraday_vault::Record;
use faraday_vault::records::{self, field, kind};

use crate::save::Unsaved;
use crate::update::{put_staged, put_told, target};
use crate::{Msg, Out, State};

/// What Add to vault says once the file was read.
#[derive(Public)]
pub(crate) enum Added {
    /// The text file is in the vault as a note.
    Note(Text),
    /// The words file is in the vault as a key.
    Key(Text),
    /// The words file is not a seed in any list.
    NotASeed(Text),
    /// The file left Files, or could not be read, before it was added.
    Gone,
    /// The file is a secret a vault does not keep as a file (a secret wallet's file, a part of a
    /// split seed, a share): Files does not offer it, and the vault owner refuses it if asked.
    Secret(Text),
    /// The file is held as another kind than text or words: it is no note.
    NotText(Text),
    /// The vault holds a note of this file's text already: nothing is added.
    Held(Text),
}

impl Worded for Added {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Added::NotText(name) => {
                Line::Filled(Text::fill(s.vaults_file_is_no_note, &[name.as_str()]))
            }
            Added::Note(name) => Line::Filled(Text::fill(
                s.vaults_is_in_the_vault_as_a_note,
                &[name.as_str()],
            )),
            Added::Key(name) => {
                Line::Filled(Text::fill(s.vaults_file_added_as_key, &[name.as_str()]))
            }
            Added::NotASeed(name) => {
                Line::Filled(Text::fill(s.vaults_file_not_a_seed, &[name.as_str()]))
            }
            Added::Gone => Line::Fixed(s.decode_file_gone),
            Added::Secret(name) => {
                Line::Filled(Text::fill(s.vaults_file_secret_not_added, &[name.as_str()]))
            }
            Added::Held(name) => {
                Line::Filled(Text::fill(s.vaults_file_already_in_vault, &[name.as_str()]))
            }
        }
    }
}

/// The file is asked of the session; its answer comes back as `Msg::FileRead` with its name.
pub(crate) fn ask(file: FileId, name: Text) -> Effects<Msg, Out> {
    Effects::none().change(ReadFile(file), (file, name), |(file, name), done| {
        Msg::FileRead(file, name, done)
    })
}

/// Costs a parse of the words in each word list until one reads them, for a words file. The
/// session's answer: the file, if it is still in the Inbox as a text or words file, is kept in
/// the open vault with every check of a put; a put refused writes nothing and says why.
pub(crate) fn read(
    state: &mut State,
    file: FileId,
    name: Text,
    done: Result<Bytes, faraday_keys::Refusal>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let held = cx
        .view
        .session
        .inbox()
        .iter()
        .find(|f| f.id == file)
        .map(|f| f.kind);
    let (Ok(bytes), Some(held)) = (done, held) else {
        return Effects::none().note(Added::Gone);
    };
    // A secret wallet's file, a part of a split seed or a share: not a file a vault keeps, and
    // not offered by Files (`faraday-files-area`'s `offers`), refused here if asked all the same.
    if matches!(
        held,
        FileKind::SecretWallet | FileKind::SeedPart | FileKind::Share | FileKind::KeyWithSecret
    ) {
        return Effects::none().note(Added::Secret(name));
    }
    let Ok(body) = core::str::from_utf8(bytes.expose()) else {
        return Effects::none().note(Added::Gone);
    };
    let stem = name
        .as_str()
        .rsplit_once('.')
        .map_or(name.as_str(), |(s, _)| s);
    let (record, added) = match held {
        FileKind::Text => {
            let note = text!("{stem}\n{}", body.trim_end());
            (
                Record::new(kind::NOTE).with(field::NOTE, note.as_bytes()),
                Added::Note(name.clone()),
            )
        }
        FileKind::Words => {
            // The whole file is tried first, so no part of a seed is ever taken for it. Files calls
            // a file that is not a seed as a whole seed words only for a signed message's body.
            let seed_of = |text: &str| {
                let words = faraday_intake::file_words(text);
                Language::ALL
                    .iter()
                    .find_map(|l| faraday_keys::words::parse(cx.compute, *l, words.as_str()).ok())
            };
            let Some(seed) = seed_of(body).or_else(|| {
                faraday_psbt::message::parse_signed(body).and_then(|m| seed_of(m.message.as_str()))
            }) else {
                return Effects::none().note(Added::NotASeed(name));
            };
            let mut record = Record::new(kind::KEY)
                .with(field::KEY, &records::words_payload(&seed))
                .with(field::KEY_LABEL, stem.as_bytes());
            if cx.view.mode.online {
                records::mark_made_online(&mut record);
            }
            (record, Added::Key(name.clone()))
        }
        // Files offers it for no other kind; a scanned text already in Files under another kind (hex
        // digits a stick brought as a key's line) is said, not passed over.
        _ => return Effects::none().note(Added::NotText(name)),
    };
    // A file already in the vault, by the vault's own record of what it holds (the same fields
    // and bytes, never the file's name alone), says so and adds nothing. A words file's key is
    // met by the put's own refusal.
    if let Some(v) = target(state, None)
        && state
            .open
            .store
            .records(v)
            .of(record.kind)
            .any(|(_, r)| r.same_fields(&record))
    {
        return Effects::none().note(Added::Held(name));
    }
    match put_staged(state, None, Staged::Made(record), false, cx) {
        Ok(v) => put_told(state, Some(v), cx).note(added),
        Err(PutRefusal::Unwritable) if state.seal.sealing() => {
            Effects::none().note(Unsaved::Sealing)
        }
        Err(why) => Effects::none().note(Unsaved::Put(why)),
    }
}
