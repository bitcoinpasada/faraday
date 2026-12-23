//! A wallet's description from Files, and a description of another network (03 §7.4, A36).
//! Files' Load the wallet begins the flow again on the description the file holds, read as a
//! scanned one is. A whole description of another network is not refused while the session can
//! follow it: `Follow` asks the session, `Same` reads it, and `Moves` keeps it for the next lock,
//! which carries its public descriptor and name to the build in the new mode, where it is read
//! again and the page shown. The entry is lines of tab-separated fields; one that does not read
//! whole is none.

use faraday_bip::keys::Network;
use faraday_kernel::session::{Follow, Followed, ReadFile};
use faraday_kernel::{CarryName, CarryValue, Ctx, FileId, FlowFx, FlowMsg, Losses, Public, Ticket};
use faraday_port::bytes::Bytes;
use faraday_present::confirm::given_checksum;
use faraday_text::{Text, text};

use crate::config::Unread;
use crate::state::Described;
use crate::vault_sheets::FromVaults;
use crate::{NotRead, Out, Own, Restore, Step};

/// What a move carries of Restore: put only in the build that answered `Moves`.
pub const WALLET: CarryName = CarryName::new("restore.wallet", false, true);

/// The first line of the entry: what it is and its version.
const VERSION: &str = "wallet\t1";

/// A whole description of another network, as a move carries it: public values only.
#[derive(Public, PartialEq, Eq)]
pub struct Kept {
    /// The wallet's descriptor with its checksum: public keys and their origins.
    pub(crate) descriptor: Text,
    /// The name the description carried.
    pub(crate) name: Option<Text>,
    /// The checksum the description gave, which its confirmation sheet shows as given.
    pub(crate) given: Option<Text>,
}

/// A field the entry can hold: no tab and no line break.
fn field(t: &str) -> Option<&str> {
    (!t.is_empty() && !t.contains(['\t', '\n', '\r'])).then_some(t)
}

impl CarryValue for Kept {
    fn encode(&self) -> Bytes {
        let mut out = Text::of(VERSION);
        // A descriptor that would not read back is not written: the entry then does not read.
        out.push_str(&text!(
            "\ndescriptor\t{}",
            field(&self.descriptor).unwrap_or("")
        ));
        // A name that would not read back is left out; the session names the wallet then.
        if let Some(name) = self.name.as_deref().and_then(field) {
            out.push_str(&text!("\nname\t{name}"));
        }
        if let Some(given) = self.given.as_deref().and_then(field) {
            out.push_str(&text!("\ngiven\t{given}"));
        }
        out.push_str("\n");
        Bytes::new(out.as_bytes().to_vec())
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        let text = core::str::from_utf8(bytes).ok()?;
        let mut lines = text.lines();
        if lines.next()? != VERSION {
            return None;
        }
        let (mut descriptor, mut name, mut given) = (None, None, None);
        for line in lines {
            match line.split_once('\t')? {
                ("descriptor", d) if descriptor.is_none() => descriptor = Some(Text::of(field(d)?)),
                ("name", n) if name.is_none() => name = Some(Text::of(field(n)?)),
                ("given", g) if given.is_none() => given = Some(Text::of(field(g)?)),
                _ => return None,
            }
        }
        Some(Kept {
            descriptor: descriptor?,
            name,
            given,
        })
    }
}

/// What a text read for a description came to.
pub(crate) enum Read {
    /// Taken: a piece kept, or the whole wallet's slots open.
    Taken,
    /// A whole description of another network: the session is asked to follow it.
    Elsewhere(Network, Kept),
}

impl Restore {
    /// Files' Load the wallet: the flow begins again, and the file's bytes are asked for.
    pub(crate) fn file(&mut self, id: FileId, cx: &Ctx<'_>) -> FlowFx<Restore> {
        self.begin_again();
        self.file_name = cx
            .view
            .session
            .inbox()
            .iter()
            .find(|f| f.id == id)
            .map(|f| f.name.clone());
        let ticket = self.reading.begin();
        FlowFx::<Restore>::none().change(ReadFile(id), ticket, |ticket, done| {
            FlowMsg::Own(Own::FileRead {
                ticket,
                got: done.ok(),
            })
        })
    }

    /// Home's Scan read a wallet description: the flow begins again and reads it as Scan it's
    /// description is read.
    pub(crate) fn described(&mut self, text: &str, cx: &Ctx<'_>) -> FlowFx<Restore> {
        self.begin_again();
        self.scanned(text, cx)
    }

    /// The file's bytes came: read as a scanned description is. A late answer is dropped; a file
    /// gone, or bytes that are no text, are no description.
    pub(crate) fn file_read(
        &mut self,
        ticket: Ticket,
        got: Option<Bytes>,
        cx: &Ctx<'_>,
    ) -> FlowFx<Restore> {
        if !self.reading.take(ticket) {
            return FlowFx::<Restore>::none();
        }
        let name = self.file_name.take();
        match got.as_ref().map(|b| core::str::from_utf8(b.expose())) {
            Some(Ok(text)) => self.read_text(text, name, cx),
            _ => FlowFx::<Restore>::none().note(NotRead::NotAWallet(None)),
        }
    }

    /// Files' Restore on a file of a seed (`main`'s `restore_open_on_seed_file`): a restore whose
    /// wallet is not made keeps what it has, one that is made begins again; Seeds opens, and Add
    /// a key takes the file for the slot, with what the slots refuse.
    pub(crate) fn seed_file(&mut self, id: FileId) -> FlowFx<Restore> {
        if self.made.is_some() {
            self.begin_again();
        }
        self.account_ask = None;
        self.confirm = None;
        self.close_field();
        self.problem = None;
        self.at = Step::Seeds;
        self.slot_from(None, Some(id))
    }

    /// Files' Restore from the share files (`main`'s `restore_open_on_shares`): a restore still
    /// without its description keeps the pieces it has, any other begins again; Description opens
    /// and each file is read in turn.
    pub(crate) fn sheets(&mut self, ids: Vec<FileId>, cx: &Ctx<'_>) -> FlowFx<Restore> {
        // A wallet the vaults made whole is no answer of the person's: their pieces stay.
        if self.made.is_some()
            || !self.on_the_vaults() && (self.described.is_some() || self.done[Step::Seeds.index()])
        {
            self.begin_again();
        }
        self.account_ask = None;
        self.close_field();
        self.wallet_changed();
        if self.vault.answer().is_some() && !self.on_the_vaults() {
            self.at = Step::Description;
        }
        self.sheets = ids;
        self.sheet_unread = None;
        self.next_sheet(cx)
    }

    /// The next share file's bytes asked for; none once every one was read, or the pieces say the
    /// whole wallet. Where they do not, the open vaults are asked (`ask_vaults`), and, where that
    /// leaves it short still, why the first file that gave nothing did not is said too.
    fn next_sheet(&mut self, cx: &Ctx<'_>) -> FlowFx<Restore> {
        if self.sheets.is_empty() || (self.described.is_some() && !self.on_the_vaults()) {
            self.sheets.clear();
            self.ask_vaults(cx);
            let fx = FlowFx::<Restore>::none();
            return match self.sheet_unread.take() {
                Some(why) if self.described.is_none() => fx.note(why),
                _ => fx,
            };
        }
        let id = self.sheets.remove(0);
        let ticket = self.reading.begin();
        FlowFx::<Restore>::none().change(ReadFile(id), ticket, |ticket, done| {
            FlowMsg::Own(Own::SheetRead {
                ticket,
                got: done.ok(),
            })
        })
    }

    /// Costs what `vault_sheets::of_vaults` costs, and a parse of the wallet it makes whole. What the
    /// open vaults' share sheets say beside the pieces, worked out again. A wallet they make whole
    /// is what the page stands on, the pieces staying what the person gave; the same one as before
    /// the person's last sheet stands as it did, its slots with it. Anything else is shown on
    /// Description while it holds. A wallet the page stands on already, whoever gave it, is not
    /// asked about: a change of the vaults alone takes none away.
    pub(crate) fn ask_vaults(&mut self, cx: &Ctx<'_>) {
        let stood = self.stood.take();
        self.from_vaults = FromVaults::Nothing;
        if self.described.is_some() || self.made.is_some() {
            return;
        }
        let open = cx.view.vaults.open();
        let say = crate::vault_sheets::of_vaults(cx.compute, open, &self.pieces);
        let FromVaults::Whole(policy) = say else {
            self.from_vaults = say;
            return;
        };
        if let Some((described, taken)) = stood
            && described.policy.same_text() == policy.same_text()
        {
            self.described = Some(described);
            self.taken = taken;
            self.go_to_seeds();
            return;
        }
        let network = cx.view.session.keys().network();
        let made = Described::of(*policy, self.pieces.name(), network);
        let taken = made.and_then(|mut described| {
            described.from_vaults = true;
            self.stand_on(described)
        });
        if let Err(why) = taken {
            self.from_vaults = FromVaults::NotTaken(Box::new(NotRead::from(why)));
        }
    }

    /// Costs a read of the text as a piece, and a parse of the wallet once the pieces say all of
    /// it. A share file's bytes: a sheet that agrees with those read before it is kept, one of
    /// another wallet, gone or no text is passed over, and said once all were read.
    pub(crate) fn sheet_read(
        &mut self,
        ticket: Ticket,
        got: Option<Bytes>,
        cx: &Ctx<'_>,
    ) -> FlowFx<Restore> {
        if !self.reading.take(ticket) {
            return FlowFx::<Restore>::none();
        }
        let text = got
            .as_ref()
            .and_then(|b| core::str::from_utf8(b.expose()).ok());
        // A file gone, or bytes that are no text, are no sheet.
        let read = match text {
            Some(text) => self.read_description(text, given_checksum(text), cx),
            None => Err(Unread::Piece(faraday_codec::pieces::Refusal::NotAPiece)),
        };
        match read {
            Err(why) => {
                self.sheet_unread.get_or_insert(NotRead::from(why));
            }
            Ok(Read::Elsewhere(net, kept)) => return self.follow(net, kept),
            Ok(Read::Taken) => {}
        }
        self.next_sheet(cx)
    }

    /// Everything in hand goes: the flow stands on Kind as new, past the Vault question if it was
    /// answered (the answer kept), else on the question, which comes first as in every way in. What a move
    /// would carry stays. No file read asked before is awaited any more, and its answer is known as
    /// late.
    fn begin_again(&mut self) {
        let moved = self.moved.take();
        let vault = core::mem::take(&mut self.vault);
        self.end();
        self.moved = moved;
        self.vault = vault;
        // An answer already given is not asked again; none is asked first, the description kept.
        self.past_vault();
    }

    /// The restore is over: Keys' field is wiped and everything in hand goes, the Vault question's
    /// answer too. No file read asked before is awaited any more, and its answer is known as late.
    pub(crate) fn end(&mut self) {
        let reading = self.reading.carry();
        self.close_field();
        *self = Restore::new();
        self.reading = reading;
    }

    /// A whole description of another network: the session follows its network first. Restore
    /// holds nothing a move loses (its seeds are the session's keys, and the session moves only
    /// when it holds none).
    pub(crate) fn follow(&mut self, net: Network, kept: Kept) -> FlowFx<Restore> {
        self.following = true;
        FlowFx::<Restore>::none().change(Follow(net, Losses::NONE), kept, |kept, done| {
            FlowMsg::Own(Own::Followed(kept, done))
        })
    }

    /// The session answered `Follow`: on `Same` the description is read; on `Moves` it is kept
    /// for the carry, in this update (A36), and nothing more is asked here; a refusal says the
    /// wallet is of another network.
    pub(crate) fn followed(
        &mut self,
        kept: Kept,
        answer: Result<Followed, faraday_keys::Refusal>,
        cx: &Ctx<'_>,
    ) -> FlowFx<Restore> {
        self.following = false;
        match answer {
            Ok(Followed::Same) => self.read_followed(kept, cx),
            Ok(Followed::Moves(_)) => {
                self.moved = Some(kept);
                FlowFx::<Restore>::none()
            }
            Err(_) => FlowFx::<Restore>::none().note(NotRead::Network),
        }
    }

    /// A description the session follows now: read, and never followed again, so a session that
    /// answers `Same` and still differs refuses it.
    fn read_followed(&mut self, kept: Kept, cx: &Ctx<'_>) -> FlowFx<Restore> {
        match self.read_description(&kept.descriptor, kept.given, cx) {
            Ok(Read::Taken) => {
                if let Some(d) = self.described.as_mut()
                    && d.name.is_none()
                {
                    d.name = kept.name;
                }
                FlowFx::<Restore>::none()
            }
            Ok(Read::Elsewhere(..)) => FlowFx::<Restore>::none().note(NotRead::Network),
            Err(why) => FlowFx::<Restore>::none().note(NotRead::from(why)),
        }
    }

    /// Only after `Moves`: the description, for the build in the mode moved to.
    pub(crate) fn carry_moved(&mut self, into: &mut faraday_kernel::Carried) {
        if let Some(kept) = self.moved.take() {
            into.put(WALLET, &kept);
        }
    }

    /// After a move, the description it carried: the page shown and the description read again
    /// on the session's network now. A build that began as a move moves no further, so one still
    /// of another network is refused. Else a new flow.
    pub(crate) fn start_carried(
        carried: &mut faraday_kernel::Carried,
        cx: &Ctx<'_>,
    ) -> (Restore, FlowFx<Restore>) {
        let mut flow = Restore::new();
        let Some(kept) = carried.take::<Kept>(WALLET) else {
            return (flow, FlowFx::<Restore>::none());
        };
        // A flow carried across a move asks the Vault question first, as every way in does; the
        // description it carries is read and kept for the answer.
        let fx = FlowFx::<Restore>::none().out(Out::Open);
        let again = match flow.read_description(&kept.descriptor, kept.given, cx) {
            Ok(Read::Taken) => {
                if let Some(d) = flow.described.as_mut()
                    && d.name.is_none()
                {
                    d.name = kept.name;
                }
                FlowFx::<Restore>::none()
            }
            Ok(Read::Elsewhere(..)) => FlowFx::<Restore>::none().note(NotRead::Network),
            Err(why) => FlowFx::<Restore>::none().note(NotRead::from(why)),
        };
        (flow, fx.and(again))
    }
}
