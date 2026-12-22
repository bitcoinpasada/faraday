//! The secret-types check (`docs/SECRET-LEAKS.md` §6): a type that holds
//! a secret derives none of `Clone`, `PartialEq` or `Debug` and has no
//! `Display` impl, and a type with the name of a secret one derives no
//! `Debug`. The files read are those `tools/lint-secrets.sh` rules 1 and
//! 3 read: see [`debug_scope`] and [`type_scope`].
//!
//! A secret type is a `struct` or `enum` whose fields or generics name a
//! secret type (`tools/secret-names.txt`), that derives `Wipe` (faraday-crypto's
//! derive, which writes its `Drop`), `Zeroize` or `ZeroizeOnDrop`, or that has an
//! `impl Drop`, `Zeroize` or `ZeroizeOnDrop` in its file. One whose fields name a secret type of
//! its own crate (a name the crate defines once) and that has no `Drop`
//! of its own is secret too, repeated until nothing new is found.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use syn::visit::{self, Visit};

use crate::walk::{flatten, last_ident, parse, rel, rust_files};

/// faraday-crypto's derive of a secret type: it writes the type's `Zeroize`
/// and `Drop` (`docs/KEYS.md` §4).
const WIPE: &str = "Wipe";

/// A refusal: file, line, what.
pub type Hit = (String, usize, String);

/// Types named like a secret one that derive no `Debug`, unless listed in
/// [`NAMED_OK`].
const NAMED: &[&str] = &[
    "Secret",
    "Mnemonic",
    "MnemonicBytes",
    "Seed",
    "Entropy",
    "MasterKey",
    "DerivedKey",
    "PinEntry",
    "Session",
    "Key",
    "Item",
];

/// Types that carry the name of a secret type and hold none; each is public
/// data, and the exception is that file and name alone:
///
/// - slip132.rs `Key`: an extended public key, decoded
/// - fonts/mod.rs `Key`: a glyph cache key (family, size, code point)
/// - shell-api `Key`: a physical keyboard key
/// - backup_flow `Sealed`: the hash and name of a sealed vault file
/// - plan `Seed`: a seed as the plan sees it: name and flags
/// - plan `Item`: one line of the checklist
/// - settings clock.rs `Key`: a key of the Set the time field (a character, Erase, Tab, Enter,
///   Escape)
/// - guide construction.rs `Item`: a paragraph or a table of the guide's text
/// - handwriting order.rs `Item`: a word box and the line number read beside it
/// - vault-contents msg.rs `Secret`: which secret of a record an eye is on, a tag that holds no byte
/// - codec pieces.rs `Key`: one key of a wallet piece, a fingerprint, a derivation and an extended public key
/// - starter-home checks.rs `Item`: one line of the Starter's checklist (Make a stick, Start, Secure Boot on)
const NAMED_OK: &[(&str, &str)] = &[
    ("core/faraday-bip/src/slip132.rs", "Key"),
    ("kit/faraday-draw/src/fonts.rs", "Key"),
    ("core/faraday-port/src/event.rs", "Key"),
    ("app/features/faraday-backup-flow/src/sticks.rs", "Sealed"),
    ("core/faraday-plan/src/lib.rs", "Seed"),
    ("core/faraday-plan/src/lib.rs", "Item"),
    ("app/owners/faraday-settings/src/clock.rs", "Key"),
    ("core/faraday-guide/src/construction.rs", "Item"),
    ("core/faraday-handwriting/src/order.rs", "Item"),
    ("app/owners/faraday-vault-contents/src/msg.rs", "Secret"),
    ("core/faraday-codec/src/pieces.rs", "Key"),
    ("app/features/faraday-starter-home/src/checks.rs", "Item"),
];

/// The types that keep a derive: file, type, the derives it excepts
/// (`Clone`, `PartialEq`, `Debug`, `Display`; any other derive on it is
/// still refused), and why. "Fixed in a later change" means the type's
/// callers copy, compare or print it and are not yet changed to a function
/// of the type that does.
const KEPT: &[(&str, &str, &str, &str)] = &[
    (
        "core/faraday-qr/src/send.rs",
        "Source",
        "Clone",
        "what a QR view shows, held in wiping buffers: a copy is a wiping copy, made when the view's redo shows it in another format",
    ),
    (
        "app/features/faraday-codex-shares/src/types.rs",
        "DieRow",
        "Clone,PartialEq,Debug",
        "one die's two values, a Copy element of wiped buffers that the tour and the tests compare and print",
    ),
    (
        "core/faraday-port/src/bytes.rs",
        "EntropyBytes",
        "Clone",
        "Event is Clone and the snapshot and replay shells copy events",
    ),
    (
        "core/faraday-port/src/event.rs",
        "Event",
        "Clone,PartialEq",
        "its only wiping part is EntropyBytes, which wipes on drop and compares without a branch on a byte, so the derived copy and comparison are its own; the snapshot and replay shells copy events and the tests compare them",
    ),
    (
        "app/features/faraday-backup-flow/src/live.rs",
        "Live",
        "Debug",
        "holds Writing, whose Debug is its own and prints the names and sizes of what it holds; its copy is its own",
    ),
    (
        "app/features/faraday-backup-flow/src/flow.rs",
        "BackupFlow",
        "Clone,Debug",
        "holds Live, whose copy is its own and whose Debug is Writing's own",
    ),
    (
        "app/features/faraday-backup-flow/src/live.rs",
        "Reading",
        "Clone,Debug",
        "holds ReadFiles, whose Clone copies into wiping buffers and whose Debug prints a count only; a copy of a reading is taken to work on while the flow changes",
    ),
    (
        "app/features/faraday-randomness/src/screen.rs",
        "Ask",
        "Clone,Copy",
        "for it is Copy: it borrows the dice entry and holds no copy of it",
    ),
    (
        "app/features/faraday-transfer/src/lib.rs",
        "TransferArea",
        "Debug",
        "holds SendText, whose Debug is its own and prints lengths only",
    ),
    (
        "core/faraday-keys/src/vault/mod.rs",
        "Records",
        "Clone,Copy",
        "for it is Copy: a view of an open vault's records that holds references, not bytes",
    ),
    (
        "core/faraday-pgp/src/message.rs",
        "Message",
        "Debug",
        "holds Body, whose Debug is its own and prints a length only",
    ),
    (
        "core/faraday-vault/src/records.rs",
        "Record",
        "Debug",
        "holds Field, whose Debug is its own and prints a number and a length only",
    ),
    (
        "core/faraday-vault/src/contents.rs",
        "Refusal",
        "Debug,PartialEq",
        "holds KeyName, whose Debug and PartialEq are its own, written by hand over the name as text, not derived over its bytes",
    ),
    (
        "app/owners/faraday-vault-contents/src/msg.rs",
        "Press",
        "Clone,PartialEq",
        "holds Secret, which of a record's secrets an eye is on: a tag of seven names that holds no byte; the press is a copy of that name and an index",
    ),
    (
        "app/features/faraday-addresses/src/lib.rs",
        "Why",
        "PartialEq",
        "holds Secret, which kind of secret was pasted (words, a private key, a seed QR, a share): a tag that holds no byte of the text, which was emptied from the field",
    ),
    (
        "app/parts/faraday-ways-in/src/slot.rs",
        "Wants",
        "PartialEq",
        "holds SlotKey, a slot's path and extended public key, which are public data; Restore's Slot compares Wants",
    ),
    (
        "app/parts/faraday-scan-part/src/state.rs",
        "Fed",
        "Debug",
        "holds Whole, whose Debug is its own and prints its kind and length only",
    ),
    (
        "app/parts/faraday-nonce-check/src/compare.rs",
        "Review",
        "Clone,Copy",
        "for it is Copy: it borrows the PSBT under review, its inspection and the files, and holds no copy of any",
    ),
    (
        "app/features/faraday-lightning/src/msg.rs",
        "Press",
        "Clone,PartialEq",
        "holds PressOf<LightningFlow>, which of the flow's controls was pressed: a tag that holds no byte of the node key or its words",
    ),
    (
        "app/features/faraday-lightning/src/msg.rs",
        "LightningPress",
        "Clone,PartialEq",
        "holds Press-kind tags and Typed, one key in flight whose own derives are Clone, Copy and PartialEq and whose Debug shows nothing; the words and passphrase are held by the text and pass fields",
    ),
    (
        "app/features/faraday-lightning/src/msg.rs",
        "InvoicePress",
        "Clone,PartialEq",
        "holds the text field's Press, where a press landed, and Typed, one key in flight whose own derives are Clone, Copy and PartialEq and whose Debug shows nothing; an invoice is public, and its text is held by the text field",
    ),
    (
        "app/features/faraday-convert/src/msg.rs",
        "Press",
        "Clone,PartialEq",
        "holds Typed, one key in flight whose own derives are Clone, Copy and PartialEq and whose Debug shows nothing; the aezeed's words, passphrase and the share are held by the text and pass fields",
    ),
    (
        "core/faraday-vault/src/qr.rs",
        "Error",
        "Debug,PartialEq",
        "holds Refusal, whose Debug and PartialEq come from KeyName's own",
    ),
];

/// The names in `tools/secret-names.txt`.
pub struct SecretNames {
    exact: BTreeSet<String>,
    prefixes: Vec<String>,
}

impl SecretNames {
    /// The names in the text of the list: one a line, `#` comments, a
    /// trailing `*` for a prefix.
    pub fn parse(text: &str) -> Self {
        let mut exact = BTreeSet::new();
        let mut prefixes = Vec::new();
        for line in text.lines() {
            let l = line.trim();
            if l.is_empty() || l.starts_with('#') {
                continue;
            }
            match l.strip_suffix('*') {
                Some(p) => prefixes.push(p.to_string()),
                None => {
                    exact.insert(l.to_string());
                }
            }
        }
        Self { exact, prefixes }
    }

    fn matches(&self, id: &str) -> bool {
        self.exact.contains(id)
            || self.prefixes.iter().any(|p| {
                id.strip_prefix(p.as_str())
                    .is_some_and(|rest| rest.chars().all(|c| c.is_ascii_alphabetic()))
            })
    }
}

/// Where rule 1's output macros and this check's `Debug` on a named type
/// are read: every `src/` file of `core/`, `kit/`, `app/` and `runtime/`.
pub fn debug_scope(r: &str) -> bool {
    ["core/", "kit/", "app/", "runtime/"]
        .iter()
        .any(|d| r.starts_with(d))
        && r.contains("/src/")
}

/// Where a type that holds a secret is looked for: every source file of
/// `core/`, `kit/`, `app/`, `runtime/` and the disk, storage, scanner and
/// grant adapters but tests, examples, benches, the Starter's crates, the
/// derive crates, tools and fuzz.
pub fn type_scope(r: &str) -> bool {
    (["core/", "kit/", "app/", "runtime/"]
        .iter()
        .any(|d| r.starts_with(d))
        || [
            "adapters/faraday-disk/",
            "adapters/faraday-storage/",
            "adapters/faraday-scanner/",
            "adapters/faraday-grant/",
        ]
        .iter()
        .any(|d| r.starts_with(d)))
        && r.contains("/src/")
        && !["/tests/", "/examples/", "/benches/"]
            .iter()
            .any(|d| r.contains(d))
        && !(r.ends_with("/tests.rs") || r.ends_with("_tests.rs") || r.contains("/tests_"))
        && !r.contains("/faraday-starter")
        && !r.starts_with("app/kernel/faraday-kernel-derive/")
        && !r.starts_with("core/faraday-crypto-derive/")
}

/// The refusals over the tree under `root`.
pub fn check(root: &Path) -> Vec<Hit> {
    let names = match fs::read_to_string(root.join("tools/secret-names.txt")) {
        Ok(t) => SecretNames::parse(&t),
        Err(e) => {
            return vec![(
                "tools/secret-names.txt".into(),
                1,
                format!("cannot be read: {e}"),
            )];
        }
    };
    let mut files = Vec::new();
    let mut hits = Vec::new();
    for dir in ["core", "kit", "app", "runtime", "adapters"] {
        for p in rust_files(&root.join(dir)) {
            let r = rel(root, &p);
            if !debug_scope(&r) && !type_scope(&r) {
                continue;
            }
            match parse(&p) {
                Some(ast) => files.push((r, ast)),
                None => hits.push((r, 1, "does not parse as Rust".to_string())),
            }
        }
    }
    hits.extend(scan(&files, &names));
    hits
}

/// A `struct` or `enum` as the check sees it.
struct Ty {
    file: String,
    /// The line of its first derive, else of its name.
    line: usize,
    name: String,
    derives: Vec<String>,
    /// Holds a secret type, or derives `Zeroize`.
    direct: bool,
    /// Has an `impl Drop`, `Zeroize` or `ZeroizeOnDrop` in its file.
    drop: bool,
    /// The capitalised names in its fields and generics, in order.
    toks: Vec<String>,
}

/// What one file holds.
#[derive(Default)]
struct Found {
    types: Vec<Ty>,
    /// The types it has an `impl Drop`, `Zeroize` or `ZeroizeOnDrop` for.
    wiped: BTreeSet<String>,
    /// Its `impl Display for`: type and line.
    display: Vec<(String, usize)>,
}

/// The refusals over files already parsed: path relative to the root, and
/// the syntax.
pub fn scan(files: &[(String, syn::File)], names: &SecretNames) -> Vec<Hit> {
    let mut hits = Vec::new();
    let mut tys: Vec<Ty> = Vec::new();
    let mut display: Vec<(String, String, usize)> = Vec::new();
    for (file, ast) in files {
        let mut v = Walk {
            file,
            names,
            found: Found::default(),
        };
        v.visit_file(ast);
        let Found {
            types,
            wiped,
            display: d,
        } = v.found;
        for mut t in types {
            t.drop = wiped.contains(&t.name);
            if debug_scope(file)
                && NAMED.contains(&t.name.as_str())
                && t.derives.iter().any(|d| d.contains("Debug"))
                && !NAMED_OK.contains(&(file.as_str(), t.name.as_str()))
            {
                hits.push((
                    file.clone(),
                    t.line,
                    format!("`{}` is named like a secret type and derives Debug", t.name),
                ));
            }
            if type_scope(file) {
                tys.push(t);
            }
        }
        if type_scope(file) {
            display.extend(d.into_iter().map(|(n, l)| (file.clone(), n, l)));
        }
    }
    hits.extend(by_type(&tys, &display));
    hits
}

fn crate_of(file: &str) -> &str {
    file.split("/src/").next().unwrap_or(file)
}

fn excepts(file: &str, name: &str) -> &'static str {
    KEPT.iter()
        .find(|(f, n, _, _)| *f == file && *n == name)
        .map_or("", |k| k.2)
}

/// A type is secret when it holds a secret type directly, derives `Zeroize`
/// or has a `Drop` of its own; and, repeated until nothing new is found,
/// when its fields name a type already found secret and it has no `Drop` of
/// its own (the `Drop` is what wipes it). Types are matched by name within
/// a crate, and only a name the crate defines once, since two types of one
/// name cannot be told apart here.
fn by_type(tys: &[Ty], display: &[(String, String, usize)]) -> Vec<Hit> {
    let mut defs: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    let mut secret: BTreeSet<(&str, &str)> = BTreeSet::new();
    let mut sec = vec![false; tys.len()];
    let mut nested: Vec<Option<&str>> = vec![None; tys.len()];
    for (i, t) in tys.iter().enumerate() {
        let k = (crate_of(&t.file), t.name.as_str());
        *defs.entry(k).or_default() += 1;
        if t.direct || t.drop {
            sec[i] = true;
            secret.insert(k);
        }
    }
    loop {
        let mut changed = false;
        for (i, t) in tys.iter().enumerate() {
            if sec[i] || t.drop {
                continue;
            }
            let c = crate_of(&t.file);
            let hit = t.toks.iter().find(|w| {
                secret.contains(&(c, w.as_str()))
                    && defs.get(&(c, w.as_str())) == Some(&1)
                    && **w != t.name
            });
            if let Some(w) = hit {
                sec[i] = true;
                secret.insert((c, t.name.as_str()));
                nested[i] = Some(w.as_str());
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let mut hits = Vec::new();
    let mut by_file: BTreeSet<(&str, &str)> = BTreeSet::new();
    for (i, t) in tys.iter().enumerate() {
        if !sec[i] {
            continue;
        }
        let ex: BTreeSet<&str> = excepts(&t.file, &t.name).split(',').collect();
        let bad: Vec<&str> = ["Clone", "PartialEq", "Debug"]
            .into_iter()
            .filter(|d| t.derives.iter().any(|x| x == d) && !ex.contains(d))
            .collect();
        if !bad.is_empty() {
            hits.push((
                t.file.clone(),
                t.line,
                format!(
                    "`{}` holds a secret and derives {}{}",
                    t.name,
                    bad.join(", "),
                    nested[i].map_or(String::new(), |n| format!(" (holds `{n}`)"))
                ),
            ));
        }
        by_file.insert((t.file.as_str(), t.name.as_str()));
    }
    for (file, name, line) in display {
        let ex: BTreeSet<&str> = excepts(file, name).split(',').collect();
        if by_file.contains(&(file.as_str(), name.as_str())) && !ex.contains("Display") {
            hits.push((
                file.clone(),
                *line,
                format!("`{name}` holds a secret and implements Display"),
            ));
        }
    }
    hits
}

struct Walk<'a> {
    file: &'a str,
    names: &'a SecretNames,
    found: Found,
}

/// The type names a part of an item mentions.
struct Mentions<'a> {
    names: &'a SecretNames,
    direct: bool,
    toks: Vec<String>,
}

impl<'a> Visit<'a> for Mentions<'_> {
    fn visit_path(&mut self, p: &'a syn::Path) {
        for s in &p.segments {
            let id = s.ident.to_string();
            if self.names.matches(&id) {
                self.direct = true;
            }
            if id.starts_with(|c: char| c.is_ascii_uppercase()) {
                self.toks.push(id);
            }
        }
        visit::visit_path(self, p);
    }

    fn visit_attribute(&mut self, _: &'a syn::Attribute) {}
}

/// The derives on an item with the line of the first: `derive` and the
/// `derive` inside a `cfg_attr`.
fn derives(attrs: &[syn::Attribute]) -> (Vec<String>, Option<usize>) {
    let mut out = Vec::new();
    let mut line = None;
    for a in attrs {
        let syn::Meta::List(l) = &a.meta else {
            continue;
        };
        let words: Vec<String> = l.tokens.clone().into_iter().flat_map(flatten).collect();
        let found: Vec<String> = if a.path().is_ident("derive") {
            words
        } else if a.path().is_ident("cfg_attr") {
            match words.iter().position(|w| w == "derive") {
                Some(i) => words[i + 1..].to_vec(),
                None => continue,
            }
        } else {
            continue;
        };
        line.get_or_insert(a.pound_token.spans[0].start().line);
        out.extend(found);
    }
    (out, line)
}

impl Walk<'_> {
    fn record(
        &mut self,
        attrs: &[syn::Attribute],
        ident: &syn::Ident,
        generics: &syn::Generics,
        fields: &[&syn::Fields],
    ) {
        let (derives, line) = derives(attrs);
        let wipe = derives.iter().any(|d| d == WIPE);
        let mut m = Mentions {
            names: self.names,
            direct: wipe || derives.iter().any(|d| d.contains("Zeroize")),
            toks: Vec::new(),
        };
        m.visit_generics(generics);
        for f in fields {
            m.visit_fields(f);
        }
        self.found.types.push(Ty {
            file: self.file.to_string(),
            line: line.unwrap_or(ident.span().start().line),
            name: ident.to_string(),
            derives,
            direct: m.direct,
            drop: wipe,
            toks: m.toks,
        });
    }
}

impl<'a> Visit<'a> for Walk<'_> {
    fn visit_item_struct(&mut self, i: &'a syn::ItemStruct) {
        self.record(&i.attrs, &i.ident, &i.generics, &[&i.fields]);
        visit::visit_item_struct(self, i);
    }

    fn visit_item_enum(&mut self, i: &'a syn::ItemEnum) {
        let fields: Vec<&syn::Fields> = i.variants.iter().map(|v| &v.fields).collect();
        self.record(&i.attrs, &i.ident, &i.generics, &fields);
        visit::visit_item_enum(self, i);
    }

    fn visit_item_impl(&mut self, i: &'a syn::ItemImpl) {
        if let Some((_, tr, _)) = &i.trait_
            && let Some(t) = tr.segments.last().map(|s| s.ident.to_string())
            && let Some(name) = last_ident(&i.self_ty)
        {
            if ["Drop", "Zeroize", "ZeroizeOnDrop"].contains(&t.as_str()) {
                self.found.wiped.insert(name.clone());
            }
            if t == "Display" {
                self.found
                    .display
                    .push((name, i.impl_token.span.start().line));
            }
        }
        visit::visit_item_impl(self, i);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: &str = "# names\nSecret\nZeroizing\nHeld*\nMasterKey\n";

    /// What the check refuses in one file at `path`, one line each.
    fn refused(path: &str, src: &str) -> Vec<String> {
        let ast = syn::parse_file(src).expect("fixture parses");
        scan(&[(path.to_string(), ast)], &SecretNames::parse(NAMES))
            .into_iter()
            .map(|(_, l, w)| format!("{l}: {w}"))
            .collect()
    }

    const CORE: &str = "core/faraday-x/src/a.rs";

    /// Invariant: A type named like a secret one that derives Debug is refused by the costs lint.
    /// Regression: The check reads only types that hold a secret and lets a type named for one print.
    /// Owner: domain
    #[test]
    fn debug_on_a_type_named_like_a_secret_is_refused() {
        let r = refused(CORE, "#[derive(Debug)]\npub struct Seed(u8);\n");
        assert_eq!(r.len(), 1, "{r:?}");
        assert!(r[0].starts_with("1:") && r[0].contains("`Seed`"));
    }

    /// Invariant: A type that carries a secret's name and holds public data may derive Debug when the list names its file and name.
    /// Regression: The list of public types named like secrets is read by name alone, so a same-named type in another file escapes or the listed one is refused.
    /// Owner: domain
    #[test]
    fn debug_on_a_named_public_type_listed_is_allowed() {
        let r = refused(
            "core/faraday-plan/src/lib.rs",
            "#[derive(Debug, Clone)]\npub struct Seed { pub name: u8 }\n",
        );
        assert!(r.is_empty(), "{r:?}");
    }

    /// Invariant: A type holding a secret that derives Clone or PartialEq is refused.
    /// Regression: A derive on a secret-holding type is judged only by its own fields' names, not by what they hold.
    /// Owner: domain
    #[test]
    fn derives_on_a_type_holding_a_secret_are_refused() {
        let r = refused(
            CORE,
            "#[derive(Clone, PartialEq)]\npub struct Wrap { s: Secret<u8> }\n",
        );
        assert_eq!(r.len(), 1, "{r:?}");
        assert!(r[0].contains("`Wrap`") && r[0].contains("Clone, PartialEq"));
    }

    /// Invariant: A type that holds a Held key or names a secret type in a generic bound is a secret type.
    /// Regression: Holding a secret is read from the field types alone, so a Held field or a bound escapes.
    /// Owner: domain
    #[test]
    fn a_held_type_and_a_generic_bound_count_as_secret() {
        assert_eq!(
            refused(CORE, "#[derive(Debug)] struct A(HeldSet);").len(),
            1
        );
        assert_eq!(
            refused(CORE, "#[derive(Debug)] struct B<T: Secret>(T);").len(),
            1
        );
    }

    /// Invariant: A type that holds a secret type through nested containers is a secret type and refused its derives.
    /// Regression: The check reads a field's outer type only, so a secret inside a Vec or Option escapes.
    /// Owner: domain
    #[test]
    fn a_type_holding_a_secret_type_through_nesting_is_refused() {
        let r = refused(
            CORE,
            "struct Inner { s: Zeroizing<u8> }\nimpl Drop for Inner { fn drop(&mut self) {} }\n\
             #[derive(Clone)]\nstruct Outer { i: Vec<Inner> }\n",
        );
        assert_eq!(r.len(), 1, "{r:?}");
        assert!(r[0].contains("`Outer`") && r[0].contains("holds `Inner`"));
    }

    /// Invariant: A type with a Drop of its own wipes what it holds, so a type holding it is not secret by nesting.
    /// Regression: Nesting is followed through a type that wipes itself and refuses its owners for no reason.
    /// Owner: domain
    #[test]
    fn a_type_with_a_drop_of_its_own_stops_the_nesting() {
        let r = refused(
            CORE,
            "struct Inner { s: Secret<u8> }\n\
             #[derive(Clone)]\nstruct Outer { i: Inner }\nimpl Drop for Outer { fn drop(&mut self) {} }\n",
        );
        assert_eq!(r.len(), 1, "{r:?}");
        assert!(r[0].contains("`Outer`") && !r[0].contains("(holds"));
    }

    /// Invariant: A type that derives Zeroize or has a Drop that wipes is a secret type.
    /// Regression: A type is taken as secret by its field types only and a wiping type escapes.
    /// Owner: domain
    #[test]
    fn a_zeroize_derive_or_a_drop_makes_a_type_secret() {
        assert_eq!(
            refused(CORE, "#[derive(Zeroize, Debug)] struct A(u8);").len(),
            1
        );
        assert_eq!(
            refused(
                CORE,
                "#[derive(PartialEq)] struct B(u8);\nimpl Drop for B { fn drop(&mut self) {} }"
            )
            .len(),
            1
        );
    }

    /// Invariant: A type that derives `Wipe` is a secret type: it is refused a Clone, and so is a type that holds it.
    /// Regression: The `Wipe` derive writes the `Drop` the check looks for by hand, so a type moved onto it dropped out of the check and could derive Clone.
    /// Owner: domain
    #[test]
    fn the_wipe_derive_makes_a_type_secret() {
        let r = refused(CORE, "#[derive(Wipe, Clone)] struct A([u8; 32]);");
        assert_eq!(r.len(), 1, "{r:?}");
        assert!(r[0].contains("`A`") && r[0].contains("Clone"));
        let r = refused(
            CORE,
            "#[derive(faraday_crypto::Wipe)] struct Inner([u8; 32]);\n#[derive(Clone)] struct Outer { i: Inner }\n",
        );
        assert_eq!(r.len(), 1, "{r:?}");
        assert!(r[0].contains("`Outer`") && r[0].contains("holds `Inner`"));
    }

    /// Invariant: A Display impl of a secret type is refused.
    /// Regression: The check reads derives alone and a hand-written Display prints a secret.
    /// Owner: domain
    #[test]
    fn display_on_a_secret_type_is_refused() {
        let r = refused(
            CORE,
            "struct A { s: MasterKey }\n\
             impl std::fmt::Display for A { fn fmt(&self, f: &mut F) -> R { Ok(()) } }\n",
        );
        assert_eq!(r.len(), 1, "{r:?}");
        assert!(r[0].starts_with("2:") && r[0].contains("Display"));
    }

    /// Invariant: A Display impl of a type that holds nothing secret is allowed.
    /// Regression: Every Display impl is refused and a plain type's text cannot be written.
    /// Owner: domain
    #[test]
    fn display_on_a_type_holding_nothing_secret_is_allowed() {
        let r = refused(
            CORE,
            "#[derive(Clone, Debug)] struct A { n: u8 }\nimpl Display for A { fn fmt(&self) {} }\n",
        );
        assert!(r.is_empty(), "{r:?}");
    }

    /// Invariant: A derive the list keeps for a type is allowed and any other derive on it is refused.
    /// Regression: A kept entry excuses every derive of the type instead of the listed ones.
    /// Owner: domain
    #[test]
    fn a_kept_derive_is_allowed_and_another_on_it_is_refused() {
        let path = "core/faraday-vault/src/records.rs";
        assert!(refused(path, "#[derive(Debug)] struct Record { f: Secret<u8> }").is_empty());
        let r = refused(
            path,
            "#[derive(Debug, Clone)] struct Record { f: Secret<u8> }",
        );
        assert_eq!(r.len(), 1, "{r:?}");
        assert!(r[0].contains("derives Clone") && !r[0].contains("Debug"));
    }

    /// Invariant: Test files, the Starter's crates and the adapters outside the key-holding ones are not read by the secret-types check.
    /// Regression: The scope reads every file under a shipped directory and refuses test data.
    /// Owner: domain
    #[test]
    fn tests_the_starter_and_the_shells_are_not_read() {
        for p in [
            "core/faraday-x/tests/a.rs",
            "app/composites/faraday-starter/src/a.rs",
            "adapters/faraday-x/src/a.rs",
        ] {
            let r = refused(p, "#[derive(Clone)] struct A { s: Secret<u8> }");
            assert!(r.is_empty(), "{p}: {r:?}");
        }
    }

    /// Invariant: A type name that a crate defines twice is not followed, so one of the two is not judged by the other.
    /// Regression: A name defined in two modules is resolved to the wrong type.
    /// Owner: domain
    #[test]
    fn a_name_the_crate_defines_twice_is_not_followed() {
        let r = refused(
            CORE,
            "mod a { struct Inner { s: Secret<u8> } }\nmod b { struct Inner(u8); }\n\
             #[derive(Clone)] struct Outer(Inner);",
        );
        assert!(r.is_empty(), "{r:?}");
    }

    /// Invariant: A secret type's name in a string or a comment is not a field that holds it.
    /// Regression: The check reads text rather than types and refuses a comment.
    /// Owner: domain
    #[test]
    fn a_secret_name_in_a_string_or_a_comment_is_not_a_field() {
        let r = refused(
            CORE,
            "#[derive(Clone)]\nstruct A { /* Secret<u8> */ s: u8 }\nconst X: &str = \"Secret\";",
        );
        assert!(r.is_empty(), "{r:?}");
    }
}
