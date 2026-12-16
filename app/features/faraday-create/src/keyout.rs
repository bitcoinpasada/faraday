//! A key held here goes out of its slot to the cosigners, who need it to make the same wallet: its
//! account key as a code, a picture and a file (`main`'s `CKeyQr`, `Code::Key` and `CKeyOut`).

use faraday_bip::keys::{Fingerprint, MultisigScriptType};
use faraday_bip::origin::Path;
use faraday_kernel::session::{Admit, Placed, PublicFile, PutOutboxBeside};
use faraday_kernel::{Ctx, FlowFx, FlowMsg, PublicCode};
use faraday_port::bytes::Bytes;
use faraday_qr::send::{self, Format, PARTS, Source as Sent};
use faraday_strings::EN;
use faraday_text::{Text, text};

use crate::draft::Source;
use crate::kind::NewKind;
use crate::msg::{KeyOut, Out, Own};
use crate::names::kind_name;
use crate::refusal::{Refusal, Told};
use crate::state::MakeWallet;

impl MakeWallet {
    /// The key held here in slot `slot`, whose account key goes out: a multisig's, while the wallet
    /// is not made.
    pub(crate) fn out_key(&self, slot: u8) -> Option<Fingerprint> {
        match self.draft.slots.get(usize::from(slot)) {
            Some(Source::Here(fp)) if self.draft.kind.multi() && !self.draft.built() => Some(*fp),
            _ => None,
        }
    }

    /// Costs a key derivation. The key `fp` as the `ur:crypto-account` a coordinator reads, for a
    /// native SegWit multisig, the one script that type writes a cosigner's key under (`main`'s
    /// `account_ur_at`).
    fn account_ur(&self, fp: Fingerprint, cx: &Ctx<'_>) -> Option<Text> {
        if self.draft.kind != NewKind::Multi {
            return None;
        }
        let keys = cx.view.session.keys();
        let a = keys
            .multisig_account(
                cx.compute,
                keys.position(fp)?,
                MultisigScriptType::NativeSegwit,
                self.draft.account,
                self.draft.at_bip87(),
            )?
            .ok()?;
        let path: Vec<_> = a.path.into_iter().copied().collect();
        let cbor = faraday_qr::registry::account_cbor(a.fingerprint.0, &path, &a.xpub, false);
        Some(faraday_codec::ur::encode_single("crypto-account", &cbor))
    }

    /// Costs a key derivation. The code of slot `slot`'s account key `key`, and its picture's words
    /// (`main`'s `code_view` of `Code::Key`).
    fn key_code(&self, fp: Fingerprint, key: Text, cx: &Ctx<'_>) -> PublicCode {
        let kind = kind_name(self.draft.kind);
        let name = faraday_keys::fp_text(fp);
        let name = name.as_str();
        let network = cx.view.session.keys().network();
        let (account, bip87) = (self.draft.account, self.draft.at_bip87());
        let at = self.draft.kind.path_with(network, account, bip87);
        let label = match at.parse::<Path>() {
            Ok(p) => Text::fill(EN.key_label_key_kind_path, &[name, kind, &text!("{:#}", p)]),
            Err(_) => Text::fill(EN.key_label_key, &[name, kind]),
        };
        PublicCode {
            title: Text::fill(EN.code_view_xpub_kind, &[name, kind]),
            key: Some(self.account_ur(fp, cx)),
            text: key,
            parts: false,
            whole: false,
            caution: None,
            wallet: None,
            name: text!("xpub-{name}.png"),
            lines: vec![label, Text::of(EN.code_view_public_spends)],
        }
    }

    /// Costs a key derivation, and for the picture a code. Slot `slot`'s account key as `how` asks:
    /// the QR sheet, or a file beside any of its name in the Outbox.
    pub(crate) fn key_out(
        &self,
        slot: u8,
        how: KeyOut,
        cx: &Ctx<'_>,
    ) -> Result<FlowFx<MakeWallet>, Refusal> {
        let fp = self.out_key(slot).ok_or(Refusal::NotOffered)?;
        let key = self.held_text(slot, fp, cx)?;
        let (name, bytes, what) = match how {
            KeyOut::Code => {
                let code = self.key_code(fp, key, cx);
                return Ok(FlowFx::<MakeWallet>::none().out(Out::PublicCode(Box::new(code))));
            }
            KeyOut::File => {
                let shown = faraday_keys::fp_text(fp);
                let kind = kind_name(self.draft.kind);
                // not wording: the file's comment line, then the key as a descriptor writes it
                let file = text!(
                    "# Account xpub {}, {kind}\n{}\n",
                    shown.as_str(),
                    key.as_str()
                );
                (
                    text!("xpub-{}.txt", shown.as_str()),
                    Bytes::new(file.as_bytes().to_vec()),
                    PublicFile::AccountKey,
                )
            }
            KeyOut::Picture => {
                let code = self.key_code(fp, key, cx);
                let sent = Sent::Key(code.text, code.key.flatten());
                let (_, codes) = send::frames(cx.compute, &sent, Format::Ur, PARTS[1])
                    .map_err(|_| Refusal::NoPicture)?;
                let [one] = codes.as_slice() else {
                    return Err(Refusal::NoPicture);
                };
                let lines: Vec<&str> = code.lines.iter().map(Text::as_str).collect();
                (
                    code.name,
                    faraday_organisms::labelled_png(cx.compute, one, &code.title, &lines),
                    PublicFile::Picture,
                )
            }
        };
        let put = PutOutboxBeside {
            name,
            bytes,
            admit: Admit::Public(what),
        };
        Ok(FlowFx::<MakeWallet>::none().change(
            put,
            (),
            |(), done: Result<Placed, faraday_keys::Refusal>| {
                FlowMsg::Own(Own::KeyPlaced(done.map(|p| p.name)))
            },
        ))
    }

    /// The file of a key that went out is in the Outbox under this name, or was refused.
    pub(crate) fn key_placed(
        &mut self,
        done: Result<Text, faraday_keys::Refusal>,
        cx: &Ctx<'_>,
    ) -> FlowFx<MakeWallet> {
        let fx = FlowFx::<MakeWallet>::none();
        match done {
            Ok(name) => fx.note(Told::Waits(name, cx.view.facts.medium)),
            Err(why) => {
                self.failed = Some(Refusal::Keys(why));
                fx
            }
        }
    }
}
