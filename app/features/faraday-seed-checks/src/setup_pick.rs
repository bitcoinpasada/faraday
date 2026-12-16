//! Check a multisig setup's Setup card's pick (`main`'s From Files and A wallet loaded here): the
//! files of Files that read as a wallet and the wallets of several keys loaded here, each a row
//! the step-flow fill draws (04 §12.6.10). A file's bytes are asked of the session under a ticket
//! of their own (`Flow::setup_taking`) and read as the Scan's text is; a wallet loaded here is
//! read from its own descriptor. Nothing here is a secret: a file that holds one is not listed,
//! and the reader refuses a setup that holds one.

use faraday_kernel::session::{FileKind, FoundWallet, Read, TakeFile, WalletView};
use faraday_kernel::{Ctx, FileId, FlowFx, FlowMsg, Ticket, WalletId};
use faraday_keys::Refusal as KeysRefusal;
use faraday_port::bytes::Bytes;
use faraday_strings::EN;
use faraday_text::Text;

use crate::Own;
use crate::flow::{Flow, Problem};

/// Whether a file of Files is offered as a setup: one read as a wallet that holds no secret.
pub(crate) fn offered(kind: FileKind, secret: bool) -> bool {
    kind == FileKind::Wallet && !secret
}

/// Whether a loaded wallet is offered as a setup: one of several keys.
pub(crate) fn several(w: &WalletView) -> bool {
    w.policy.keys().len() > 1
}

/// Whether the session holds a wallet of several keys, and a file that reads as a wallet, for
/// the pick to list: the pick declares the groups that have rows, and says there is no setup to
/// check where neither has.
pub(crate) fn waiting(session: &dyn Read) -> (bool, bool) {
    let wallets = session.wallets().iter().any(several);
    let files = session
        .inbox()
        .iter()
        .any(|f| offered(f.kind, f.secret) && file_wallet(session, f.id).is_some());
    (wallets, files)
}

/// What the Inbox's files say of the wallet file `id`: the wallet it describes (its shape, its
/// keys). `None` where the files give no wallet for it: a file that does not read is not listed.
pub(crate) fn file_wallet(session: &dyn Read, id: FileId) -> Option<&FoundWallet> {
    session
        .found()
        .wallets
        .iter()
        .find(|w| w.files.contains(&id))
}

/// A file of the pick, or of Files' own menu, which offers one waiting for the stick too (`main`'s
/// `item_text`): its bytes are asked of the session. A file that is not offered, or is gone, is
/// not asked for.
pub(crate) fn take_file(f: &mut Flow, id: FileId, cx: &Ctx<'_>) -> FlowFx<Flow> {
    let session = cx.view.session;
    let offered = session
        .inbox()
        .iter()
        .chain(session.outbox())
        .find(|file| file.id == id && offered(file.kind, file.secret));
    let Some(file) = offered else {
        return FlowFx::<Flow>::none();
    };
    f.setup_name = Some(file.name.clone());
    let ticket = f.setup_taking.begin();
    FlowFx::<Flow>::none().change(TakeFile(id), ticket, |ticket, done| {
        FlowMsg::Own(Own::SetupTaken(ticket, done))
    })
}

/// Costs what [`crate::update::setup_text`] costs. The file's bytes, read as text, are the setup,
/// named by the file; an answer to an ask that is not the live one is dropped.
pub(crate) fn taken(
    f: &mut Flow,
    ticket: Ticket,
    done: Result<Bytes, KeysRefusal>,
    cx: &Ctx<'_>,
) -> FlowFx<Flow> {
    if !f.begun || !f.setup_taking.take(ticket) {
        return FlowFx::<Flow>::none();
    }
    let name = f.setup_name.take().unwrap_or_default();
    match done {
        Ok(bytes) => {
            let text = Text::from_utf8_lossy(bytes.expose());
            crate::update::setup_text(f, text.as_str(), name, cx);
        }
        Err(why) => {
            f.problem = Some(Problem::Setup(crate::present::keys_text(&why, &EN)));
        }
    }
    FlowFx::<Flow>::none()
}

/// Costs what [`crate::update::setup_text`] costs. A wallet of several keys loaded here is the
/// setup, read from its own descriptor and named by the wallet.
pub(crate) fn take_wallet(f: &mut Flow, id: WalletId, cx: &Ctx<'_>) {
    let Some(w) = cx.view.session.wallets().iter().find(|w| w.id == id) else {
        return;
    };
    if !several(w) {
        return;
    }
    let text = w.policy.to_descriptor();
    crate::update::setup_text(f, text.as_str(), w.name.clone(), cx);
}

/// A wallet's name from its setup's source: the file's stem less `-wallet`, its words split at `-`
/// and `_` and each begun in a capital (`main`'s `name_of_file`: `savings-wallet.txt` is
/// "Savings").
pub(crate) fn name_of_file(source: &str) -> Text {
    let stem = match source.rfind('.') {
        Some(i) if i > 0 => &source[..i],
        _ => source,
    };
    let stem = stem.strip_suffix("-wallet").unwrap_or(stem);
    let mut name = Text::with_room(stem.len());
    for (n, word) in stem.split(['-', '_']).enumerate() {
        if n > 0 {
            name.push(' ');
        }
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            name.push(first.to_ascii_uppercase());
            name.push_str(chars.as_str());
        }
    }
    name
}
