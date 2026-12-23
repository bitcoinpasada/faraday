//! The records as a lock keeps them (`main`'s `encode` and `decode`, `backups/mod.rs:231-539`): a
//! `backup` line per wallet, then its `spot`, `check` and other lines, fields split by tabs. A
//! line that does not read is skipped; a place's name is never written.

use faraday_kernel::{CarryName, CarryValue, Public};
use faraday_plan::{At, Tag, hex32, read_hex32};
use faraday_port::bytes::Bytes;
use faraday_text::{Text, text};

use crate::record::{KefMark, Record, Spot};

/// What a lock carries of the records.
pub const KEPT: CarryName = CarryName::new("backups_list.records", false, true);

/// The records as the carried bytes hold them.
#[derive(Public, PartialEq, Eq)]
pub struct Kept(Vec<u8>);

impl Kept {
    /// Encodes the records into the carried bytes.
    pub fn of(records: &[Record]) -> Kept {
        Kept(encode(records))
    }

    /// Decodes the carried bytes into records.
    pub fn records(&self) -> Vec<Record> {
        decode(&self.0)
    }
}

impl CarryValue for Kept {
    fn encode(&self) -> Bytes {
        Bytes::new(self.0.clone())
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        Some(Kept(bytes.to_vec()))
    }
}

/// A field of the kept records: no tab, line break or separator.
fn kept_field(s: &str) -> Text {
    s.chars()
        .map(|c| {
            if matches!(c, '\t' | '\n' | '\r' | '\u{1f}') {
                ' '
            } else {
                c
            }
        })
        .collect()
}

/// A place as the record keeps it: a stick is its place's.
fn at_text(at: At) -> Text {
    match at {
        At::Place(p) | At::Stick(p, _) => text!("place{p}"),
        At::Vault(0) => Text::of("vault"),
        At::Vault(v) => text!("vault{v}"),
        At::Files => Text::of("files"),
        At::Software => Text::of("software"),
        At::Away => Text::of("away"),
    }
}

fn at_read(s: &str) -> Option<At> {
    Some(match s {
        "vault" => At::Vault(0),
        "files" => At::Files,
        "software" => At::Software,
        "away" => At::Away,
        v if v.starts_with("vault") => At::Vault(v.strip_prefix("vault")?.parse().ok()?),
        p => At::Place(p.strip_prefix("place")?.parse().ok()?),
    })
}

/// Only the three names the map writes; any other string is not a tag.
fn tag_read(s: &str) -> Option<Tag> {
    [Tag::Secret, Tag::Sealed, Tag::Public]
        .into_iter()
        .find(|t| t.name() == s)
}

fn hex4(b: [u8; 4]) -> Text {
    Text::of(&faraday_crypto::hex::encode_string(&b))
}

fn read_hex4(s: &str) -> Option<[u8; 4]> {
    faraday_crypto::hex::decode_exact(s)
}

/// A flag as the record writes it: `0` or `1`.
fn read_flag(s: &str) -> Option<bool> {
    match s {
        "0" => Some(false),
        "1" => Some(true),
        _ => None,
    }
}

/// A `kef` line's fields into the last record `out` holds; a field that does not read drops the
/// line.
fn read_kef(out: &mut [Record], f: [&str; 10]) {
    let [
        fp,
        png,
        file,
        checked,
        sha,
        low,
        label,
        scanned,
        side,
        paper,
    ] = f;
    if let (Some(fp), Some(sha), Some(r)) = (read_hex4(fp), read_hex32(sha), out.last_mut())
        && !file.is_empty()
        && let (Some(checked), Some(low), Some(label), Some(scanned), Ok(side), Some(paper)) = (
            read_flag(checked),
            read_flag(low),
            read_flag(label),
            read_flag(scanned),
            side.parse::<u16>(),
            read_flag(paper),
        )
    {
        r.kefs.push((
            fp,
            KefMark {
                png: (!png.is_empty()).then(|| Text::of(png)),
                file: Text::of(file),
                checked,
                sha,
                low,
                label,
                scanned,
                side,
                paper,
            },
        ));
    }
}

/// A `kef` line's fields after its tag: seven fields (kept before the drawn copy and the side
/// were) read as not scanned, side unknown; nine (kept before Paper was) as not on Paper; ten as
/// they are; any other count drops the line.
fn read_kef_line(out: &mut [Record], rest: &[&str]) {
    if matches!(rest.len(), 7 | 9 | 10) {
        let mut f = ["0"; 10];
        f[..rest.len()].copy_from_slice(rest);
        read_kef(out, f);
    }
}

/// The records as the kept state holds them.
pub fn encode(all: &[Record]) -> Vec<u8> {
    let list = |v: &[Text]| {
        let fields: Vec<Text> = v.iter().map(|s| kept_field(s)).collect();
        Text::joined(&fields, "\u{1f}")
    };
    let mut out = Text::default();
    for r in all {
        out.push_str(&text!(
            "backup\t{}\t{}\t{}\n",
            &*kept_field(&r.sum),
            &*kept_field(&r.name),
            u8::from(r.shown)
        ));
        if !r.id.is_empty() {
            out.push_str(&text!("wid\t{}\n", &*r.id));
        }
        for s in &r.spots {
            let copies: Vec<Text> = s.copies.iter().map(|c| hex4(*c)).collect();
            out.push_str(&text!(
                "spot\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                &*at_text(s.at),
                s.tag.name(),
                &*list(&s.holds),
                &*Text::joined(&copies, ","),
                &*list(&s.files),
                &*list(&s.secret),
                u8::from(s.untold)
            ));
        }
        if r.printed || r.envelopes {
            out.push_str(&text!(
                "marks\t{}\t{}\n",
                u8::from(r.printed),
                u8::from(r.envelopes)
            ));
        }
        for fp in &r.passphrases {
            out.push_str(&text!("pass\t{}\n", &*hex4(*fp)));
        }
        for (fp, n) in &r.checks {
            out.push_str(&text!("check\t{}\t{n}\n", &*hex4(*fp)));
        }
        for (fp, id) in &r.ids {
            out.push_str(&text!("id\t{}\t{}\n", &*hex4(*fp), &*hex32(id)));
        }
        for (fp, k) in &r.kefs {
            out.push_str(&text!(
                "kef\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                &*hex4(*fp),
                &*kept_field(k.png.as_deref().unwrap_or("")),
                &*kept_field(&k.file),
                u8::from(k.checked),
                &*hex32(&k.sha),
                u8::from(k.low),
                u8::from(k.label),
                u8::from(k.scanned),
                k.side,
                u8::from(k.paper)
            ));
        }
        if !r.answers.is_empty() {
            let packed: Text = r
                .answers
                .trim_end()
                .chars()
                .map(|c| if c == '\n' { ';' } else { c })
                .collect();
            out.push_str(&text!("plan\t{}\n", &*kept_field(&packed)));
        }
    }
    out.as_bytes().to_vec()
}

/// The records read back; a line that does not read is skipped. `wid`, `marks`, `plan`, `pass`,
/// `check`, `id` and `kef` attach only to the last `backup` line.
pub fn decode(bytes: &[u8]) -> Vec<Record> {
    let text = Text::from_utf8_lossy(bytes);
    let list = |s: &str| -> Vec<Text> {
        s.split('\u{1f}')
            .filter(|x| !x.is_empty())
            .map(Text::of)
            .collect()
    };
    let mut out: Vec<Record> = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        match f[..] {
            ["backup", sum, name, shown] => out.push(Record {
                sum: Text::of(sum),
                name: Text::of(name),
                shown: shown == "1",
                ..Record::default()
            }),
            ["wid", id] => {
                if let Some(r) = out.last_mut() {
                    r.id = Text::of(id);
                }
            }
            ["spot", at, tag, holds, copies, files, secret, ref rest @ ..] if rest.len() <= 1 => {
                let (Some(at), Some(tag), Some(r)) = (at_read(at), tag_read(tag), out.last_mut())
                else {
                    continue;
                };
                r.spots.push(Spot {
                    at,
                    holds: list(holds),
                    tag,
                    copies: copies.split(',').filter_map(read_hex4).collect(),
                    // Not said, or not as it is written: nothing is told.
                    untold: rest.first().and_then(|f| read_flag(f)).unwrap_or(true),
                    files: list(files),
                    secret: list(secret),
                });
            }
            ["pass", fp] => {
                if let (Some(fp), Some(r)) = (read_hex4(fp), out.last_mut()) {
                    r.passphrases.push(fp);
                }
            }
            ["marks", printed, envelopes] => {
                if let Some(r) = out.last_mut() {
                    r.printed = printed == "1";
                    r.envelopes = envelopes == "1";
                }
            }
            ["plan", answers] => {
                if let Some(r) = out.last_mut() {
                    r.answers = answers
                        .chars()
                        .map(|c| if c == ';' { '\n' } else { c })
                        .collect();
                }
            }
            ["id", fp, id] => {
                if let (Some(fp), Some(id), Some(r)) =
                    (read_hex4(fp), read_hex32(id), out.last_mut())
                {
                    r.ids.push((fp, id));
                }
            }
            ["kef", ref rest @ ..] => read_kef_line(&mut out, rest),
            ["check", fp, n] => {
                if let (Some(fp), Ok(n), Some(r)) = (read_hex4(fp), n.parse(), out.last_mut()) {
                    r.checks.push((fp, n));
                }
            }
            _ => {}
        }
    }
    out
}
