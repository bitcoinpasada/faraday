//! Save: what Convert made, offered to the Secret out sheet (`main`'s `convert::save` and
//! `set::save`). The sheet is the composite's; Convert only builds the offer and moves it up. Its
//! value stays in the flow until the card is done, as before.

use faraday_bip::bip39::Language;
use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::{RecordSet, SetMade};
use faraday_kernel::{Ctx, Keep, SecretOut};
use faraday_port::bytes::Bytes;
use faraday_strings::{EN, Strings};
use faraday_text::{Text, text};

use crate::Convert;
use crate::present::secret_name;
use crate::set::{SetAct, SetState, facts_of};
use crate::target::Target;
use crate::value::Value;

/// How many of a set's files recover the key.
enum Needed {
    /// This many of the files.
    Some(u8),
    /// All of the files.
    All,
    /// The files of this many of this many groups, each with its own threshold.
    Groups(u8, u8),
}

impl Needed {
    /// The sheet's line for a set of `files` files: what whoever has this many can do.
    fn gives(&self, files: usize, apart: bool) -> Text {
        let what = if apart {
            EN.convert_gives_apart
        } else {
            EN.convert_gives_every
        };
        let n = |v: u64| Text::num(v);
        match self {
            Needed::Some(k) => Text::fill(EN.convert_gives_some, &[&n(u64::from(*k)), what]),
            Needed::All => Text::fill(EN.convert_gives_all, &[&n(files as u64), what]),
            Needed::Groups(t, g) => Text::fill(
                EN.convert_gives_groups,
                &[&n(u64::from(*t)), &n(u64::from(*g)), what],
            ),
        }
    }
}

/// What the file's name holds beside the fingerprint.
fn file_of(t: Target) -> &'static str {
    match t {
        Target::SeedHex => "seed-hex",
        Target::Xprv => "xprv",
        Target::Words => "words",
        Target::SeedQr => "seedqr",
        Target::CompactSeedQr => "compactseedqr",
        Target::HexEntropy => "entropy",
        Target::WordNumbers => "word-numbers",
        Target::Starts => "starts",
        Target::SeedXor => "seed-xor",
        Target::SlipOne => "slip39",
        Target::SlipSet => "slip39-set",
        Target::Codex32 => "codex32",
    }
}

/// The file's name part: the list's name after it for a key not on the English list whose value
/// carries none.
fn file_for(t: Target, lang: Language) -> Text {
    if t.lacks_list() && lang != Language::English {
        text!("{}-{}", file_of(t), lang.name())
    } else {
        Text::of(file_of(t))
    }
}

/// What a set share's file is named: the set's identifier and what it holds.
fn set_file(id: u16, x: &SetState) -> Text {
    if x.act == Some(SetAct::Rotate) {
        text!("{id:04x}-slip39-set.txt")
    } else {
        text!(
            "{id:04x}-slip39-group-{}-member-{}.txt",
            x.group + 1,
            x.member + 1
        )
    }
}

/// The set's mark in a file name: codex32's identifier, a SLIP-39 set's, or a Seed XOR's first
/// part's fingerprint.
fn set_mark(target: Target, parts: &[Text], made: Option<&SetMade>) -> Text {
    let first = parts.first().map_or("", |p| p.as_str());
    match target {
        Target::Codex32 => first.get(4..8).map_or_else(Text::new, Text::of),
        Target::SlipSet | Target::SlipOne => faraday_bip::slip39::Share::parse(first)
            .map_or_else(|_| Text::new(), |sh| text!("{:04x}", sh.identifier())),
        _ => match made {
            Some(SetMade::Xor(f)) => f.parts.first().map_or_else(Text::new, |fp| {
                Text::lowercase(&format!(
                    "{:02x}{:02x}{:02x}{:02x}",
                    fp[0], fp[1], fp[2], fp[3]
                ))
            }),
            _ => Text::new(),
        },
    }
}

/// A line of text and its newline, in a buffer that wipes.
fn line(part: &str) -> Bytes {
    let mut one = Vec::with_capacity(part.len() + 1);
    one.extend_from_slice(part.as_bytes());
    one.push(b'\n');
    Bytes::new(one)
}

impl Convert {
    /// Save's label: every share, one file each, for a result of several, else the file.
    pub(crate) fn save_label(&self, s: &'static Strings) -> &'static str {
        if self.part_of().is_some() {
            s.convert_save_shares
        } else {
            s.convert_save
        }
    }

    /// How many of the files of a set made (`target`; None: a rotated SLIP-39 set) recover the
    /// key; None where one file does.
    fn files_needed(&self, target: Option<Target>) -> Option<Needed> {
        match target {
            Some(Target::Codex32) if self.k >= 2 => Some(Needed::Some(self.k)),
            Some(Target::SeedXor) => Some(Needed::All),
            Some(Target::SlipSet) | None => match self.slip.as_slice() {
                [(k, _)] if *k >= 2 => Some(Needed::Some(*k)),
                [_] => None,
                groups => Some(Needed::Groups(self.slip_t, groups.len() as u8)),
            },
            Some(_) => None,
        }
    }

    /// Costs a picture for a code, and for a Seed XOR set a PBKDF2 and a derivation for each part.
    /// What was made, as the Secret out sheet takes it: the value alone, or the code's picture,
    /// which no vault is offered. A whole set's public facts ride on the offer and go on the key
    /// only when its files are written. `None` where there is nothing to offer.
    pub(crate) fn secret_out(&self, cx: &Ctx<'_>) -> Option<SecretOut> {
        let held = self.held.as_ref()?;
        let keys = cx.view.session.keys();
        if let Some(x) = self.set.as_ref() {
            return self.set_out(held, x, cx, keys.slip39_set_facts()?);
        }
        let (target, key) = (self.target?, self.key?);
        let (_, k) = self.source(keys)?;
        let (lang, apart) = (
            k.language,
            k.has_passphrase && target.keeps_passphrase_apart(),
        );
        let fp = file_fp(key);
        let mut also = Vec::new();
        let mut recorded = None;
        let (name, bytes, keep) = match held {
            Value::Set(parts) => {
                // One file for each share, never the whole set in one.
                let n = parts.len();
                recorded = facts_of(cx.compute, target, parts);
                let mark = set_mark(target, parts, recorded.as_ref());
                let mut files = parts.iter().enumerate().map(|(i, part)| {
                    let name = if n > 1 {
                        text!(
                            "{}-{}-{}-{}-of-{}.txt",
                            &*fp,
                            &*file_for(target, lang),
                            &*mark,
                            i + 1,
                            n
                        )
                    } else {
                        text!("{}-{}.txt", &*fp, &*file_for(target, lang))
                    };
                    (name, line(part.as_str()))
                });
                let (name, first) = files.next()?;
                also = files.collect();
                (name, first, Keep::Note)
            }
            Value::Text(text) => (
                text!("{}-{}.txt", &*fp, &*file_for(target, lang)),
                Bytes::new(text.as_str().as_bytes().to_vec()),
                Keep::Note,
            ),
            Value::Code(grid, words) => {
                // The picture says whose seed it is and what it gives, as a code kept on paper
                // must: "Seed <fingerprint>", then the words and that they spend.
                let title = Text::fill(EN.secrets_seed, &[&*fp]);
                let lines = [Text::fill(
                    EN.secrets_words_secret,
                    &[&Text::num(*words as u64)],
                )];
                let lines: Vec<&str> = lines.iter().map(Text::as_str).collect();
                (
                    text!("{}-{}.png", file_of(target), &*fp),
                    faraday_organisms::labelled_png(cx.compute, grid, &title, &lines),
                    Keep::None,
                )
            }
        };
        let gives = if apart {
            EN.convert_secret_gives_apart
        } else {
            EN.convert_secret_gives
        };
        let mut out = SecretOut::new(name.as_str(), bytes, secret_name(&EN, target), gives);
        if let Some(need) = self.files_needed(Some(target)).filter(|_| !also.is_empty()) {
            out.gives = need.gives(also.len() + 1, apart);
        }
        out.keep = if also.is_empty() { keep } else { Keep::None };
        out.also = also;
        // A whole Seed XOR or SLIP-39 set of a loaded key: its public facts go on the key once
        // the files are written, never a part or a share.
        out.made = recorded.map(|made| RecordSet { key, made });
        Some(out)
    }

    /// The offer of a SLIP-39 share or set made of the set held.
    fn set_out(
        &self,
        held: &Value,
        x: &SetState,
        cx: &Ctx<'_>,
        f: &faraday_keys::slip39_set::SetFacts,
    ) -> Option<SecretOut> {
        let n = held.count();
        let mut rotated = None;
        // One file for each share, never the whole set in one.
        let files: Vec<(Text, Bytes)> = match held {
            Value::Set(parts) => {
                if x.act == Some(SetAct::Rotate)
                    && let Some(SetMade::Slip39(new)) = facts_of(cx.compute, Target::SlipSet, parts)
                {
                    rotated = Some(SetMade::Slip39Rotated {
                        old: Box::new(f.clone()),
                        new,
                    });
                }
                parts
                    .iter()
                    .enumerate()
                    .map(|(i, p)| {
                        let id = faraday_bip::slip39::Share::parse(p.as_str())
                            .ok()
                            .map_or(f.identifier, |sh| sh.identifier());
                        let mut name = set_file(id, x);
                        if n > 1 {
                            name = text!(
                                "{}-share-{}-of-{}.txt",
                                name.trim_end_matches(".txt"),
                                i + 1,
                                n
                            );
                        }
                        (name, line(p.as_str()))
                    })
                    .collect()
            }
            Value::Text(t) => vec![(set_file(f.identifier, x), line(t.as_str()))],
            Value::Code(..) => return None,
        };
        let mut files = files.into_iter();
        let (name, bytes) = files.next()?;
        let mut out = SecretOut::new(
            name.as_str(),
            bytes,
            EN.convert_secret_slip39,
            EN.convert_secret_gives,
        );
        out.also = files.collect();
        if x.act == Some(SetAct::Rotate)
            && !out.also.is_empty()
            && let Some(need) = self.files_needed(None)
        {
            out.gives = need.gives(out.also.len() + 1, false);
        }
        // The key is not used for a rotated set: the key is the one that holds the set.
        out.made = rotated.map(|made| RecordSet {
            key: Fingerprint([0; 4]),
            made,
        });
        out.keep = if out.also.is_empty() {
            Keep::Note
        } else {
            Keep::None
        };
        Some(out)
    }
}

/// A fingerprint as eight lower-case hex digits.
fn file_fp(fp: Fingerprint) -> Text {
    Text::of(&format!(
        "{:02x}{:02x}{:02x}{:02x}",
        fp.0[0], fp.0[1], fp.0[2], fp.0[3]
    ))
}
