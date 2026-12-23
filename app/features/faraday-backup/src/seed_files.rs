//! The checklist's seeds' files (`docs/WALLETS.md` §13, `main`'s `offer_seed`): a plan saved
//! before the places kept files puts a seed's words file on the stick of files (`At::Files`).
//! **Make** offers the first seed whose file is not out yet to the Secret out sheet: its words, and
//! its SeedQR picture where the plan copies the seed as one. The words leave `faraday-keys` only
//! through its named reveal (`Reveal::OutboxFile`), and the sheet alone sends them on. The item is
//! done while each seed's file is in the Outbox, a secret there (`main`'s rule).

use faraday_bip::bip39::Language;
use faraday_bip::keys::Fingerprint;
use faraday_kernel::{Ack, Ctx, FlowFx, Keep, SecretFile, SecretOut, View};
use faraday_keys::{Part, Reveal, fp_text};
use faraday_plan::Item;
use faraday_port::bytes::Bytes;
use faraday_strings::EN;
use faraday_text::Text;

use crate::copy::Of;
use crate::{BackUp, Out, Refusal};

/// The ends of the names a seed's file goes out under: its words, its SeedQR picture, its Compact
/// SeedQR picture.
const ENDS: [&str; 3] = ["words.txt", "seedqr.png", "compactseedqr.png"];

/// The stem a wallet's files are named by: its name in lower case, anything but letters and digits
/// as a hyphen (Public files' rule).
fn stem(name: &str) -> Text {
    name.chars()
        .flat_map(char::to_lowercase)
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '-' })
        .collect()
}

/// The name of seed `fp`'s file of wallet `wallet`, ending `end`.
fn name(wallet: &str, fp: Fingerprint, end: &str) -> Text {
    Text::formatted(format_args!(
        "{}-{}-{end}",
        stem(wallet).as_str(),
        Text::lowercase(&fp_text(fp)).as_str()
    ))
}

/// The files of seed `fp` of wallet `wallet` the Outbox holds as secrets, by name.
fn out(view: &View<'_>, wallet: &str, fp: Fingerprint) -> Vec<Text> {
    let outbox = view.session.outbox();
    let names = ENDS.iter().map(|end| name(wallet, fp, end));
    names
        .filter(|n| {
            let mut files = outbox.iter();
            files.any(|f| f.secret && f.name.as_str() == n.as_str())
        })
        .collect()
}

impl BackUp {
    /// The seeds the item asks a file of: those the plan keeps as a file on the stick of files,
    /// loaded here.
    fn seeds_as_files(&self) -> Vec<usize> {
        self.mapped()
            .map(faraday_plan::Mapped::seeds_as_files)
            .unwrap_or_default()
            .into_iter()
            .filter(|&i| self.shape().seeds.get(i).is_some_and(|s| s.here))
            .collect()
    }

    /// The wallet's name, where it is loaded.
    pub(crate) fn wallet_name<'v>(&self, view: &'v View<'_>) -> Option<&'v Text> {
        self.wallet()
            .and_then(|id| view.session.wallet(id))
            .map(|w| &w.name)
    }

    /// The names of the files in the Outbox of the seeds the item asks a file of; none while one of
    /// them has none.
    pub(crate) fn seed_files_out(&self, view: &View<'_>) -> Option<Vec<Text>> {
        let wallet = self.wallet_name(view)?;
        let seeds = self.seeds_as_files();
        let files = seeds.iter().map(|&i| {
            let files = out(view, wallet.as_str(), self.fingerprint_of(i)?);
            (!files.is_empty()).then_some(files)
        });
        let files = files.collect::<Option<Vec<_>>>()?;
        (!files.is_empty()).then(|| files.into_iter().flatten().collect())
    }

    /// **Make** on the seeds' files: the first seed whose file is not out yet, offered to the
    /// Secret out sheet. Nothing where its key is not loaded or has no words.
    pub(crate) fn make_seed_file(&self, cx: &Ctx<'_>) -> Result<FlowFx<BackUp>, Refusal> {
        if let Some(why) = self.files_refusal(Item::SeedFiles, &cx.view) {
            return Err(why);
        }
        let wallet = self
            .wallet()
            .and_then(|id| cx.view.session.wallet(id))
            .ok_or(Refusal::NoWallet)?;
        let next = self.seeds_as_files().into_iter().find(|&i| {
            self.fingerprint_of(i)
                .is_some_and(|fp| out(&cx.view, wallet.name.as_str(), fp).is_empty())
        });
        let Some(out) = next.and_then(|i| self.seed_out(i, cx)) else {
            return Ok(FlowFx::<BackUp>::none());
        };
        Ok(FlowFx::<BackUp>::none().out(Out::Secret(Box::new(out))))
    }

    /// Costs a parse of the words, and for the picture a QR encoding and a PNG. Seed `i`'s file
    /// as the Secret out sheet takes it: its words on one line, as Add a key and other signers
    /// read them; its SeedQR picture beside them for English words where the plan copies the
    /// seed as a SeedQR, Standard or Compact as the copy item has it.
    fn seed_out(&self, i: usize, cx: &Ctx<'_>) -> Option<SecretOut> {
        let view = &cx.view;
        let wallet = self.wallet().and_then(|id| view.session.wallet(id))?;
        let fp = self.fingerprint_of(i)?;
        let keys = view.session.keys();
        let place = keys.position(fp)?;
        let info = keys.info(place)?;
        let words = keys.reveal(place, Reveal::OutboxFile(Part::Words));
        if words.is_empty() {
            return None;
        }
        // Sized first so that no copy is left behind by a reallocation.
        let mut text = Vec::with_capacity(words.len() + 1);
        text.extend_from_slice(words.as_bytes());
        text.push(b'\n');
        let wallet_name = wallet.name.as_str();
        let mut forms = vec![SecretFile {
            label: EN.secrets_words,
            name: name(wallet_name, fp, ENDS[0]),
            bytes: Bytes::new(text),
        }];
        let compact = self.copy().compact();
        if info.language == Language::English
            && self.copy_forms(Of::Words(i)).seedqr
            && let Some((code, count)) =
                keys.seedqr_matrix(cx.compute, place, compact, Reveal::OutboxFile(Part::SeedQr))
        {
            let fps = fp_text(fp);
            let title = Text::fill(EN.secrets_seed, &[fps.as_str()]);
            let line = Text::fill(EN.secrets_words_secret, &[&Text::num(count as u64)]);
            let png = faraday_organisms::labelled_png(cx.compute, &code, &title, &[line.as_str()]);
            let (label, end) = if compact {
                (EN.secrets_compact_seedqr, ENDS[2])
            } else {
                (EN.secrets_seedqr_png, ENDS[1])
            };
            forms.push(SecretFile {
                label,
                name: name(wallet_name, fp, end),
                bytes: png,
            });
        }
        let (need, _) = faraday_kernel::session::quorum(&wallet.policy);
        let gives = if need <= 1 {
            Text::of(EN.secrets_seed_warning)
        } else {
            let more = need - 1;
            Text::fill(
                EN.secrets_whoever_has,
                &[
                    fp_text(fp).as_str(),
                    &Text::num(more as u64),
                    if more == 1 {
                        EN.secrets_key
                    } else {
                        EN.secrets_keys
                    },
                ],
            )
        };
        let first = forms.first()?;
        let mut out = SecretOut::new(
            first.name.as_str(),
            Bytes::new(first.bytes.expose().clone()),
            EN.secrets_a_wallet_s,
            gives.as_str(),
        );
        let key = view
            .session
            .key_ids()
            .into_iter()
            .find(|&id| view.session.key(id).is_some_and(|k| k.fingerprint == fp))?;
        out.keep = Keep::Key {
            key,
            fp,
            left: Vec::new(),
        };
        out.forms = forms;
        out.ack = Ack::Seed;
        Some(out)
    }
}
