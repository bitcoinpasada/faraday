//! Reveals and what is worked out of key records: words facts, the session, entries, GPG and Secure Boot keys, loading keys, Codex32.
#![cfg_attr(not(test), warn(clippy::disallowed_methods))]

use super::*;

/// The strings, the master seed and the fingerprint of a codex32 key found
/// among the strings typed and the open vaults'.
type CodexFound = (Vec<Text>, Zeroizing<Vec<u8>>, [u8; 4]);

impl OpenVaults {
    // ---- facts worked out of the key records' words ----

    /// Costs a parse and a hash of every key record's words in open vault
    /// `id`, and a read of each record changed (for the seal's UUIDs), the
    /// first time after a change, a lookup after. Works out what
    /// `word_count`, `words_id` and `uuid_bytes` answer.
    pub fn warm(&self, c: &Compute, id: VaultId) {
        if let Some(s) = self.slot(id) {
            s.read_facts(c);
            let _ = self.uuid_bytes(id);
        }
    }

    /// Costs what `warm` costs. How many words key
    /// record `i` has; `None` for another record, or a key record that
    /// holds a seed rather than words.
    pub fn word_count(&self, c: &Compute, id: VaultId, i: usize) -> Option<usize> {
        self.slot(id)?
            .fact(c, i)
            .and_then(|f| f.words.as_ref())
            .map(|w| w.words)
    }

    /// Costs what `word_count` costs. The word list key record `i`'s
    /// words are in; `None` as for `word_count`. Public, kept with the
    /// count.
    pub fn language(
        &self,
        c: &Compute,
        id: VaultId,
        i: usize,
    ) -> Option<faraday_bip::bip39::Language> {
        self.slot(id)?
            .fact(c, i)
            .and_then(|f| f.words.as_ref())
            .map(|w| w.language)
    }

    /// Costs what `word_count` costs. What tells key record `i`'s words
    /// from other words ([`WordsId`]); `None` as for `word_count`. A
    /// lookup once the vault's key records are read.
    pub fn words_id(&self, c: &Compute, id: VaultId, i: usize) -> Option<&[u8; 32]> {
        self.slot(id)?
            .fact(c, i)
            .and_then(|f| f.words.as_ref())
            .map(|w| &*w.id)
    }

    /// Costs what `word_count` costs for a record in an open vault, a
    /// parse of the words for any other. How many words key record `r`'s
    /// seed has.
    pub fn record_word_count(&self, c: &Compute, r: RecordView<'_>) -> Option<usize> {
        match r.home() {
            Some((id, i)) if self.slot(id).is_some() => self.word_count(c, id, i),
            _ => record_words(c, r.raw()).map(|m| m.word_count()),
        }
    }

    /// Costs what `word_count` costs for a record in an open vault, a
    /// parse of the words for any other. The word list key record `r`'s
    /// words are in.
    pub fn record_language(
        &self,
        c: &Compute,
        r: RecordView<'_>,
    ) -> Option<faraday_bip::bip39::Language> {
        match r.home() {
            Some((id, i)) if self.slot(id).is_some() => self.language(c, id, i),
            _ => record_words(c, r.raw()).map(|m| m.language()),
        }
    }

    /// Costs what `words_id` costs for a record in an open vault, a parse
    /// of the words and a hash for any other. Key record `r`'s words'
    /// [`WordsId`].
    pub fn record_words_id(&self, c: &Compute, r: RecordView<'_>) -> Option<WordsId> {
        match r.home() {
            Some((id, i)) if self.slot(id).is_some() => {
                self.words_id(c, id, i).map(|x| Zeroizing::new(*x))
            }
            _ => record_words(c, r.raw()).map(|m| words_id(c, &m)),
        }
    }

    /// Costs what `word_count` costs. Key record `i`'s
    /// [`key_record_id`], kept with the facts; `None` for another record.
    pub fn record_id(&self, c: &Compute, id: VaultId, i: usize) -> Option<&[u8; 32]> {
        self.slot(id)?.fact(c, i)?.record_id.as_deref()
    }

    /// Costs what `word_count` costs. Whether key record `i` of open vault
    /// `id` holds session key `k`'s seed, as words or as a master seed,
    /// and with `with_pass` stores its passphrase too, or none where it
    /// has none: lookups once the vault's records are read. (The app's
    /// `vault_holds_seed` hashes again at each call, and asks only a key
    /// with a passphrase whether the record stores it.)
    pub fn key_record_holds(
        &self,
        c: &Compute,
        keys: &Keys,
        id: VaultId,
        r: (usize, RecordView<'_>),
        k: usize,
        with_pass: bool,
    ) -> bool {
        let (i, view) = r;
        let words = keys
            .words_id(c, k)
            .is_some_and(|w| self.words_id(c, id, i).is_some_and(|x| *x == *w));
        let seed = keys
            .seed_record_id_kept(k)
            .is_some_and(|s| self.record_id(c, id, i) == Some(s));
        (words || seed) && (!with_pass || self.stores_passphrase_as(view, keys, k))
    }

    /// Costs what `word_count` costs. Whether key record `r` of open vault
    /// `id` is session key `k`: loaded from the record, it is the same key.
    /// An Electrum key's master seed alone is (`docs/KEY-FORMS.md` §8.4),
    /// though it keeps no words and no extension; BIP-39 words without
    /// their passphrase are another key.
    pub fn key_record_is(
        &self,
        c: &Compute,
        keys: &Keys,
        id: VaultId,
        r: (usize, RecordView<'_>),
        k: usize,
    ) -> bool {
        self.key_record_holds(c, keys, id, r, k, false) && Self::passphrase_is(r.1, keys, k)
    }

    /// Costs a parse of the words and a hash of each key record the file
    /// has, for a vault edited since it was opened; what `key_record_is`
    /// costs for any other. The session keys, by place, the file open vault
    /// `id` was opened from holds, as `key_record_is` says it of a record: a
    /// key put in since is not in it, and one taken out or changed since is
    /// there as it was.
    pub fn file_keys(&self, c: &Compute, keys: &Keys, id: VaultId) -> Vec<usize> {
        let all = 0..keys.all().count();
        if self.version(id) == 0 {
            let records = self.records(id);
            return all
                .filter(|&k| {
                    records
                        .of(kind::KEY)
                        .any(|r| self.key_record_is(c, keys, id, r, k))
                })
                .collect();
        }
        // The facts kept by place are of the records as they are now: these are read anew.
        let read: Vec<_> = self
            .file_records(id, kind::KEY)
            .map(|r| {
                let seed = key_record_id(r).map(Zeroizing::new);
                (r, self.record_words_id(c, r), seed)
            })
            .collect();
        all.filter(|&k| {
            let words = keys.words_id(c, k);
            let seed = keys.seed_record_id_kept(k);
            read.iter().any(|(r, w, s)| {
                let same = |a: Option<&[u8; 32]>, b: &Option<WordsId>| {
                    a.zip(b.as_deref()).is_some_and(|(a, b)| a == b)
                };
                (same(words, w) || same(seed, s)) && Self::passphrase_is(*r, keys, k)
            })
        })
        .collect()
    }

    /// Whether session key `k` has the passphrase key record `r` stores, or
    /// none where the record stores none.
    fn passphrase_is(r: RecordView<'_>, keys: &Keys, k: usize) -> bool {
        match r.raw().text(field::KEY_PASSPHRASE) {
            Some(p) => keys.passphrase_matches(k, p),
            None => keys.info(k).is_some_and(|key| !key.has_passphrase),
        }
    }

    /// Whether key record `r` stores a passphrase as session key `k` has
    /// one: the same passphrase, or none for a key with none. An Electrum
    /// key's extension counts as its passphrase: a record of its master
    /// seed alone does not store it.
    fn stores_passphrase_as(&self, r: RecordView<'_>, keys: &Keys, k: usize) -> bool {
        match r.raw().text(field::KEY_PASSPHRASE) {
            Some(p) => keys.passphrase_matches(k, p),
            None => {
                keys.info(k).is_some_and(|key| !key.has_passphrase)
                    && (!keys.has_extension(k) || r.has(field::KEY_EXTENSION))
            }
        }
    }

    // ---- key records and the session ----

    /// Costs what `record_words_id` and `Keys::words_id` cost. Whether key
    /// record `r` holds the words of session key `key`, from whichever
    /// list: told by the hash of each one's entropy, all 32 bytes.
    pub fn same_words(&self, c: &Compute, keys: &Keys, r: RecordView<'_>, key: usize) -> bool {
        keys.words_id(c, key)
            .is_some_and(|id| self.record_words_id(c, r).is_some_and(|x| *x == *id))
    }

    /// Whether key record `r` stores the BIP-39 passphrase session key `k`
    /// has loaded with.
    pub fn stores_passphrase_of(&self, r: RecordView<'_>, keys: &Keys, k: usize) -> bool {
        r.raw()
            .text(field::KEY_PASSPHRASE)
            .is_some_and(|p| keys.passphrase_matches(k, p))
    }

    /// Whether passphrase record `r` (type 14) holds the passphrase of
    /// session key `k`, or an Electrum key's extension; a record with none
    /// holds that of a key with none.
    pub fn passphrase_record_is(&self, r: RecordView<'_>, keys: &Keys, k: usize) -> bool {
        match r.raw().text(field::PASSPHRASE) {
            Some(t) => keys.passphrase_or_extension_is(k, t),
            None => keys.info(k).is_some_and(|key| !key.has_passphrase),
        }
    }

    /// Costs a comparison, and for a codex32 string the session does not hold what
    /// `Keys::codex32_of_seed` costs. What is known of the secret of record `i` of open vault `id`,
    /// a passphrase kept alone (type 14) or a codex32 share (type 15), which its name does not
    /// tell: a set made anew under the old one's identifier has strings of the same names. It is
    /// compared with the session's; a string the session does not hold is proved with the others it
    /// holds of the key's set, never with the vaults', whose old strings rebuild the same seed
    /// among themselves. While its key is not here it is what was found of that very record while the
    /// key last was; a key that is here and can tell nothing of it leaves nothing known, then and
    /// after it is gone, as it may have been loaded from another set. `None` for any other record.
    pub fn secret_is(&self, c: &Compute, keys: &Keys, id: VaultId, i: usize) -> Option<SecretIs> {
        let s = self.slot(id)?;
        let r = RecordView::of(s.records.get(i)?);
        let at = |f: u8| {
            let fp = <[u8; 4]>::try_from(r.public(f)?).ok()?;
            keys.position_of(fp)
        };
        let (key, found) = match r.kind() {
            kind::PASSPHRASE => {
                let key = at(field::PASSPHRASE_KEY);
                (key, key.map(|k| self.passphrase_record_is(r, keys, k)))
            }
            kind::CODEX32_SHARE => {
                let key = at(field::CODEX32_KEY);
                (key, key.and_then(|k| string_is_of(c, r, keys, k)))
            }
            _ => return None,
        };
        let last = s.compared.get(i)?;
        if key.is_some() {
            last.set(found);
        }
        Some(match (last.get(), key) {
            (Some(true), _) => SecretIs::TheKeys,
            (Some(false), _) => SecretIs::Another,
            (None, None) => SecretIs::NoKey,
            (None, Some(_)) => SecretIs::FewStrings,
        })
    }

    /// Costs what `key_record_holds` costs per session key for a key record, a comparison
    /// otherwise. Whether the session or another open vault holds the secret of record `i` of open
    /// vault `id`, a key's, a passphrase's kept alone or a codex32 share's: the same secret, not
    /// one of the same name. A key's record is held where its words are and, where it stores a
    /// passphrase, that passphrase with them.
    pub fn held_beside(&self, c: &Compute, keys: &Keys, id: VaultId, i: usize) -> bool {
        let Some(r) = self.slot(id).and_then(|s| s.records.get(i)) else {
            return false;
        };
        let view = RecordView::of(r);
        let secrets: &[u8] = match r.kind {
            kind::KEY => &[
                field::KEY,
                field::KEY_ELECTRUM,
                field::KEY_PASSPHRASE,
                field::KEY_EXTENSION,
            ],
            kind::PASSPHRASE => &[field::PASSPHRASE_KEY, field::PASSPHRASE],
            kind::CODEX32_SHARE => &[field::CODEX32_KEY, field::CODEX32_STRING],
            _ => return false,
        };
        let here = match r.kind {
            kind::KEY => {
                let with = view.has(field::KEY_PASSPHRASE) || view.has(field::KEY_EXTENSION);
                (0..keys.len()).any(|k| self.key_record_holds(c, keys, id, (i, view), k, with))
            }
            kind::PASSPHRASE => view
                .public(field::PASSPHRASE_KEY)
                .and_then(|fp| keys.position_of(<[u8; 4]>::try_from(fp).ok()?))
                .is_some_and(|k| self.passphrase_record_is(view, keys, k)),
            _ => view
                .public(field::CODEX32_KEY)
                .and_then(|fp| keys.position_of(<[u8; 4]>::try_from(fp).ok()?))
                .is_some_and(|k| string_is(view, keys, k) == Some(true)),
        };
        let same = |o: &Record| {
            o.kind == r.kind
                && secrets.iter().all(|&f| match (r.field(f), o.field(f)) {
                    (None, _) => true,
                    (Some(a), Some(b)) if f == field::CODEX32_STRING => a.eq_ignore_ascii_case(b),
                    (a, b) => a == b,
                })
        };
        here || self
            .slots
            .iter()
            .filter(|s| s.id != id)
            .any(|s| s.records.iter().any(same))
    }

    /// Costs a parse of each open vault's key records' words (see
    /// `word_count`). Whether any key record of any open vault holds the
    /// words of session key `i`, as the payload a key record keeps.
    pub fn holds_session_words(&self, c: &Compute, keys: &Keys, i: usize) -> bool {
        let held: Vec<&[u8]> = self
            .slots
            .iter()
            .flat_map(|s| s.records.iter().filter(|r| r.kind == kind::KEY))
            .filter_map(|r| r.field(field::KEY))
            .collect();
        keys.words_payload_among(c, i, &held)
    }

    /// Costs a parse of the record's words and, with `accept`, a PBKDF2
    /// and a master key for the fingerprint, then what `add_mnemonic`
    /// costs. Loads key record `at` of open vault `id` into `keys` with
    /// `passphrase`, in place of the one stored with it. With `accept`,
    /// the key it gives is loaded only when `accept` takes its
    /// fingerprint; otherwise the fingerprint is handed back
    /// ([`KeyLoad::Refused`]) and nothing loads. `None` where the record
    /// holds no words.
    pub fn load_key_with_passphrase(
        &self,
        c: &Compute,
        keys: &mut Keys,
        at: (VaultId, usize),
        passphrase: &str,
        accept: Option<&dyn Fn(Fingerprint) -> bool>,
    ) -> Option<KeyLoad> {
        let r = self.slot(at.0)?.records.get(at.1)?;
        if r.kind != kind::KEY {
            return None;
        }
        let m = record_words(c, r)?;
        if let Some(accept) = accept {
            let fp = fingerprint(c, Material::Words(&m), passphrase, keys.network())?;
            if !accept(fp) {
                return Some(KeyLoad::Refused(fp));
            }
        }
        let label = Text::of(r.text(field::KEY_LABEL).unwrap_or(""));
        let loaded = keys.add_mnemonic(c, &m, passphrase, &label, None);
        // A key already held takes the record's parent link and mark too.
        if let Err(Refusal::Duplicate(fp)) = &loaded {
            keys.take_child_of(*fp, child_of_of(r));
            if faraday_vault::records::is_made_online(r) {
                keys.note_made_online(*fp);
            }
        }
        if let Ok(fp) = &loaded {
            keys.set_child_of(keys.len() - 1, child_of_of(r));
            keys.take_child_of(*fp, child_of_of(r));
            keys.set_xor(keys.len() - 1, xor_of_record(r));
            keys.set_slip39(keys.len() - 1, slip39_of_record(r));
            if faraday_vault::records::is_made_online(r) {
                keys.note_made_online(*fp);
            }
        }
        Some(KeyLoad::Done(loaded))
    }

    /// Costs a parse of the words. Key record `r`'s words, held until
    /// they are dropped, for the reason `why` (a SeedQR picture, a file to
    /// a stick, the words on screen). `None` for a record that holds a
    /// seed rather than words, and for any reason but those that lend words
    /// (the words, a SeedQR, a record's words on screen, a file or a stick).
    pub fn words_of(&self, c: &Compute, r: RecordView<'_>, why: Reveal) -> Option<Held<Mnemonic>> {
        let words = |p: Part| matches!(p, Part::Words | Part::SeedQr);
        let served = match why {
            Reveal::Words | Reveal::SeedQr => true,
            Reveal::VaultEntry(p) | Reveal::OutboxFile(p) | Reveal::BackupStick(p) => words(p),
            _ => false,
        };
        if !served {
            return None;
        }
        record_words(c, r.raw()).map(Held::of)
    }

    /// Costs what `words_of` costs for words. Field `number` of record `i`
    /// of open vault `id`, lent while the guard lives, for the reason
    /// `why`: a key's words (a parse of them) or stored passphrase, a
    /// passphrase record's passphrase, a note's text, an entry's
    /// password, TOTP secret or notes. Empty where the field is not
    /// secret, is not there, or `why` names another part.
    pub fn reveal(
        &self,
        c: &Compute,
        id: VaultId,
        i: usize,
        number: u8,
        why: Reveal,
    ) -> Revealed<'_> {
        let Some(r) = self.slot(id).and_then(|s| s.records.get(i)) else {
            return Revealed::lent("");
        };
        if !is_secret(r.kind, number) {
            return Revealed::lent("");
        }
        let Some(part) = why.part() else {
            return Revealed::lent("");
        };
        let lent = |p: Part| -> &str {
            if part == p {
                r.text(number).unwrap_or("")
            } else {
                ""
            }
        };
        match (r.kind, number) {
            (kind::KEY, field::KEY) if matches!(part, Part::Words | Part::SeedQr) => {
                match record_words(c, r) {
                    Some(m) => Revealed::made(phrase_of(&m)),
                    None => Revealed::lent(""),
                }
            }
            (kind::KEY, field::KEY_PASSPHRASE) | (kind::PASSPHRASE, field::PASSPHRASE) => {
                Revealed::lent(lent(Part::Passphrase))
            }
            (kind::NOTE, field::NOTE) => Revealed::lent(lent(Part::Note)),
            (kind::ENTRY, field::PASSWORD) => Revealed::lent(lent(Part::Password)),
            (kind::ENTRY, field::NOTES) => Revealed::lent(lent(Part::EntryNotes)),
            (kind::ENTRY, field::TOTP) => Revealed::lent(lent(Part::Totp)),
            _ => Revealed::lent(""),
        }
    }

    /// Cheap: a lookup. Field `number` of record `i` of open vault `id`, the
    /// store's own text lent for as long as the borrow of the store lives, for
    /// the reason `why`, which must be `Reveal::VaultLent` of the field's
    /// part: a key's stored passphrase, a passphrase record's passphrase, an
    /// entry's password, TOTP secret or notes, a note's text. Empty where the
    /// field is not secret, is not there, is a key's words (they cost a parse:
    /// [`OpenVaults::reveal`]), or `why` names another reason or part. Nothing
    /// is copied: the text is drawn from this borrow and never kept.
    pub fn lend(&self, id: VaultId, i: usize, number: u8, why: Reveal) -> &str {
        let Reveal::VaultLent(part) = why else {
            return "";
        };
        let Some(r) = self.slot(id).and_then(|s| s.records.get(i)) else {
            return "";
        };
        if !is_secret(r.kind, number) {
            return "";
        }
        let wanted = match (r.kind, number) {
            (kind::KEY, field::KEY_PASSPHRASE) | (kind::PASSPHRASE, field::PASSPHRASE) => {
                Part::Passphrase
            }
            (kind::NOTE, field::NOTE) => Part::Note,
            (kind::ENTRY, field::PASSWORD) => Part::Password,
            (kind::ENTRY, field::NOTES) => Part::EntryNotes,
            (kind::ENTRY, field::TOTP) => Part::Totp,
            _ => return "",
        };
        if part == wanted {
            r.text(number).unwrap_or("")
        } else {
            ""
        }
    }

    // ---- entries ----

    /// Cheap: one HMAC. The code entry `i` of open vault `id` gives at
    /// `now`, and the account its TOTP secret's label names; `None` for a
    /// record with no TOTP secret. `now` is `None` while the clock is not
    /// checked: `Ok(None)` where the secret reads and there is no code to
    /// show yet. The code is revealed for `VaultEntry(Part::Totp)`.
    pub fn totp(&self, id: VaultId, i: usize, now: Option<u64>, why: Reveal) -> Option<Totp> {
        if !matches!(why, Reveal::VaultEntry(Part::Totp)) {
            return None;
        }
        let s = self.slot(id)?;
        let r = s.records.get(i)?;
        if r.kind != kind::ENTRY {
            return None;
        }
        let account = |t: &str| {
            fv::entries::otpauth_names(t)
                .map(|(_, a)| a)
                .filter(|a| !a.is_empty())
        };
        // An entry as read has its TOTP worked out over every field it
        // may be in; one changed here is read from its `otp` field, and
        // from the same fields as when read where it has none (Faraday
        // writes only `otp` and never rewrites a field it did not make).
        // An `otp` field taken out here leaves no code: the entry is no
        // longer read from its other fields.
        let had_otp = |item: usize| {
            s.opened.read().items.get(item).is_some_and(
                |it| matches!(&it.body, Body::Record(o) if o.field(field::TOTP).is_some()),
            )
        };
        let own = s.dirty[i]
            && (r.field(field::TOTP).is_some()
                || matches!(s.origin.get(i), Some(Origin::Entry { item, .. }) if had_otp(*item)));
        if let (false, Some(Origin::Entry { item, .. })) = (own, s.origin.get(i)) {
            let read = s.opened.read().items.get(*item)?.totp.as_ref()?;
            return Some(Totp {
                account: r.text(field::TOTP).and_then(account),
                code: match read {
                    Ok(t) => Ok(crate::totp::shown_of(t, now)),
                    Err(e) => Err(*e),
                },
            });
        }
        let t = r.text(field::TOTP)?;
        Some(Totp {
            account: account(t),
            code: crate::totp::shown(t, now),
        })
    }

    /// A vault holding one item to write on another thread, for a KeePass
    /// app (`docs/VAULT.md` §8): record `at` as it is kept, a person's
    /// entry in the root group, in a new
    /// vault `id` named `label`, under `passphrase`, moved in, at `cost`,
    /// with `random` for the seal and `uuids` for the entry and its group.
    /// A line of the notes that is a BIP-85 path is left out, so a password
    /// BIP-85 made goes without its index (F172), and the title is `title`.
    /// `None` where the record is no entry: a key, a seed or any other kind
    /// stays in the vault (F70).
    #[expect(
        clippy::too_many_arguments,
        reason = "each is a value the new file states; the caller draws them all"
    )]
    pub fn kdbx_job(
        &self,
        at: (VaultId, usize),
        title: &str,
        (id, label, now): ([u8; 16], &str, Option<u64>),
        passphrase: faraday_text::secret::SecretText,
        cost: fv::Cost,
        random: Zeroizing<[u8; SEAL_RANDOM_LEN]>,
        uuids: [u8; 32],
    ) -> Option<crate::job::KdbxJob> {
        let (vid, i) = at;
        let r = self.slot(vid)?.records.get(i)?;
        if r.kind != kind::ENTRY {
            return None;
        }
        let mut record = r.duplicate();
        record.set(field::TITLE, title.as_bytes());
        if let Some(n) = r.text(field::NOTES) {
            // Sized to the notes up front, so no growing leaves a copy.
            let mut kept = Zeroizing::new(Vec::with_capacity(n.len()));
            for l in n
                .split_inclusive('\n')
                .filter(|l| !l.trim_start().starts_with(BIP85_PATH))
            {
                kept.extend_from_slice(l.as_bytes());
            }
            record.set(field::NOTES, &kept);
        }
        body_of(&record)?;
        let mut u = [0u8; 16];
        let mut g = [0u8; 16];
        u.copy_from_slice(&uuids[..16]);
        g.copy_from_slice(&uuids[16..]);
        #[expect(clippy::disallowed_methods, reason = "the names are public")]
        let names = self.names.clone();
        Some(crate::job::KdbxJob::new(
            record,
            names,
            (id, Text::of(label), now),
            (u, g),
            passphrase,
            cost,
            random,
        ))
    }

    // ---- GPG keys ----

    /// Costs Ed25519 signatures. The public certificate (packets) of GPG
    /// record `i` of open vault `id`, signed at `at`, with its expiry
    /// `expiry` when given.
    pub fn gpg_certificate(
        &self,
        id: VaultId,
        i: usize,
        at: u32,
        expiry: Option<u32>,
    ) -> Option<Vec<u8>> {
        let mut key = gpg_key(self.slot(id)?.records.get(i)?)?;
        if let Some(e) = expiry {
            key.expiry = e;
        }
        Some(crate::gpg::certificate(&key, at))
    }

    /// Costs an Ed25519 signature and what [`OpenVaults::fits`] costs.
    /// Makes the revocation certificate GPG record `i` of open vault `id`
    /// keeps, signed at `at` with no reason, and keeps it in the record,
    /// as GnuPG keeps one at key generation. `Ok(false)` for a record that
    /// is no GPG key or keeps one already; `Err` where the vault would not
    /// fit its size with it, and nothing is kept ([`NotSet`]).
    pub fn gpg_keep_revocation(
        &mut self,
        c: &Compute,
        id: VaultId,
        i: usize,
        at: u32,
    ) -> Result<bool, NotSet> {
        let Some(r) = self.slot(id).and_then(|s| s.records.get(i)) else {
            return Ok(false);
        };
        if r.field(gpg_field::REVOCATION).is_some() {
            return Ok(false);
        }
        let Some(key) = gpg_key(r) else {
            return Ok(false);
        };
        let rev = Zeroizing::new(crate::gpg::revocation(
            &key,
            at,
            faraday_pgp::Reason::Unspecified,
            "",
        ));
        self.edit_record_in(c, id, i, |r| {
            r.set(gpg_field::REVOCATION, &rev);
            Ok(())
        })?;
        Ok(true)
    }

    /// Costs what `gpg_key` costs. The revocation certificate GPG record
    /// `i` of open vault `id` keeps, as the file GnuPG keeps it in, for `why` (`Reveal::OutboxFile` of
    /// `Part::Revocation`). `None` for a record that keeps none, or a
    /// reason that names another part.
    pub fn gpg_revocation_file(&self, id: VaultId, i: usize, why: Reveal) -> Option<Held<Text>> {
        if why.part() != Some(Part::Revocation) {
            return None;
        }
        let r = self.slot(id)?.records.get(i)?;
        let rev = r.field(gpg_field::REVOCATION)?;
        let key = gpg_key(r)?;
        Some(Held::of(crate::gpg::revocation_file(&key, rev)))
    }

    /// Costs an Ed25519 signature. A new revocation certificate for GPG
    /// record `i` of open vault `id`, signed at `at` for `reason` and
    /// `text` (`gpg --generate-revocation`), as the file GnuPG writes, for
    /// `why` (`Reveal::OutboxFile` of `Part::Revocation`). The kept one
    /// is not replaced. `None` for a record that is no GPG key, or a
    /// reason that names another part.
    pub fn gpg_new_revocation_file(
        &self,
        id: VaultId,
        i: usize,
        at: u32,
        reason: faraday_pgp::Reason,
        text: &str,
        why: Reveal,
    ) -> Option<Held<Text>> {
        if why.part() != Some(Part::Revocation) {
            return None;
        }
        let key = gpg_key(self.slot(id)?.records.get(i)?)?;
        let rev = Zeroizing::new(crate::gpg::revocation(&key, at, reason, text));
        Some(Held::of(crate::gpg::revocation_file(&key, &rev)))
    }

    /// Costs an Ed25519 signature. The signature over `data` by GPG record
    /// `i` of open vault `id`'s signing subkey, at `at`, armoured.
    pub fn gpg_sign_armored(&self, id: VaultId, i: usize, data: &[u8], at: u32) -> Option<Text> {
        let key = gpg_key(self.slot(id)?.records.get(i)?)?;
        Some(crate::gpg::sign_armored(&key, data, at))
    }

    /// Costs what `gpg_key` costs and a paperkey encoding. The paperkey
    /// text of GPG record `r`: secret, made only to be shown,
    /// wiped when dropped (`Reveal::GpgPaperkey`).
    pub fn gpg_paperkey(&self, r: RecordView<'_>, why: Reveal) -> Option<Held<Text>> {
        if why != Reveal::GpgPaperkey {
            return None;
        }
        let key = gpg_key(r.raw())?;
        Some(Held::of(crate::gpg::paperkey(&key)))
    }

    // ---- Secure Boot keys ----

    /// Costs RSA signatures. The enrolment files, by name, for Secure Boot
    /// record `i` of open vault `id` under `policy`, the signing blinded
    /// from `blind_seed`. `None` for a record that is no readable set of
    /// owner keys.
    pub fn sb_enrolment(
        &self,
        id: VaultId,
        i: usize,
        blind_seed: &[u8; 32],
        policy: faraday_sb::Policy,
        now: u64,
    ) -> Option<Result<Enrolment, faraday_sb::Error>> {
        let keys = sb_keys(self.slot(id)?.records.get(i)?)?;
        Some(
            crate::secure_boot::enrolment(blind_seed, &keys, policy, now).map(|files| {
                files
                    .into_iter()
                    .map(|(name, bytes)| (Text::of(&name), bytes))
                    .collect()
            }),
        )
    }

    /// Costs a SHA-256 of `pe` and an RSA signature. The boot program `pe`
    /// signed by the db key of Secure Boot record `i` of open vault `id`,
    /// the signing blinded from `blind_seed`, only when it is the file the
    /// checked `release` names (F134). `None` for a record that is no
    /// readable set of owner keys.
    pub fn sb_sign_image(
        &self,
        id: VaultId,
        i: usize,
        blind_seed: &[u8; 32],
        release: &faraday_sb::release::Release,
        pe: &[u8],
    ) -> Option<Result<Vec<u8>, faraday_sb::Error>> {
        let keys = sb_keys(self.slot(id)?.records.get(i)?)?;
        Some(crate::secure_boot::sign_image(
            blind_seed, pe, &keys, release,
        ))
    }

    // ---- loading keys into the session ----

    /// Costs a parse of each key record's words in `set`, and what
    /// [`KeysJob::run`] and [`Keys::adopt_loaded`] cost. Loads the key
    /// records of open vault `id` whose places `set` names into `keys`:
    /// the words (with the passphrase stored beside them, or the one an
    /// open vault keeps alone for them that `chosen` names for the
    /// record's place, the first by default) or the master seed. Returns the
    /// fingerprints of the keys that loaded; a key the store refuses is
    /// left out.
    pub fn load_from_vault(
        &self,
        c: &Compute,
        keys: &mut Keys,
        id: VaultId,
        set: &BTreeSet<usize>,
        chosen: &std::collections::BTreeMap<usize, usize>,
    ) -> Vec<Fingerprint> {
        let job = self.load_job(c, keys.network(), id, set, chosen);
        keys.adopt_loaded(c, job.run(c))
    }

    /// Costs a parse of each key record's words in `set`, and an
    /// HMAC-SHA512 for each that keeps Electrum's words. The part of
    /// [`OpenVaults::load_from_vault`] that stretches the keys, as a job
    /// for the worker: the words, seeds and kept passphrases of the key
    /// records of open vault `id` whose places `set` names, with `chosen`
    /// as `load_from_vault` takes it, to be worked out on `network` by
    /// [`KeysJob::run`] and added by [`Keys::adopt_loaded`]. It holds
    /// secrets and gives none back.
    pub fn load_job(
        &self,
        c: &Compute,
        network: Network,
        id: VaultId,
        set: &BTreeSet<usize>,
        chosen: &std::collections::BTreeMap<usize, usize>,
    ) -> KeysJob {
        let mut job = KeysJob::new(network);
        let Some(slot) = self.slot(id) else {
            return job;
        };
        // Each mnemonic is held inline: reserved once, so a growing vector
        // never frees an earlier copy of the word indices unwiped.
        let count = slot
            .records
            .iter()
            .enumerate()
            .filter(|(i, r)| r.kind == kind::KEY && set.contains(i))
            .count();
        job.words.reserve_exact(count);
        for (i, r) in slot
            .records
            .iter()
            .enumerate()
            .filter(|(i, r)| r.kind == kind::KEY && set.contains(i))
        {
            let label =
                crate::texts::wiped_bytes(r.text(field::KEY_LABEL).unwrap_or("").as_bytes());
            let codex32 = codex32_set_of(r);
            if let Some(m) = record_words(c, r) {
                job.words.push(WordsToLoad {
                    phrase: crate::texts::wiped_bytes(phrase_of(&m).as_bytes()),
                    mnemonic: m,
                    // Stored with the key, or kept alone in an open vault.
                    own: r
                        .text(field::KEY_PASSPHRASE)
                        .map(|p| crate::texts::wiped_bytes(p.as_bytes())),
                    chosen: chosen.get(&i).copied().unwrap_or(0),
                    label,
                    codex32,
                    child: child_of_of(r),
                    xor: xor_of_record(r),
                    slip39: slip39_of_record(r),
                    online: faraday_vault::records::is_made_online(r),
                });
            } else if let Some(seed) = seed_of(r) {
                job.seeds.push(SeedToLoad {
                    seed,
                    electrum: crate::electrum::kept_of(r),
                    label,
                    codex32,
                    xor: xor_of_record(r),
                    slip39: slip39_of_record(r),
                    online: faraday_vault::records::is_made_online(r),
                });
            }
        }
        if job.words.iter().any(|w| w.own.is_none()) {
            for s in &self.slots {
                for r in s.records.iter().filter(|r| r.kind == kind::PASSPHRASE) {
                    if let (Some(fp), Some(p)) =
                        (r.field(field::PASSPHRASE_KEY), r.text(field::PASSPHRASE))
                    {
                        #[expect(
                            clippy::disallowed_methods,
                            reason = "the key is a fingerprint, which is public"
                        )]
                        job.kept
                            .push((fp.to_vec(), crate::texts::wiped_bytes(p.as_bytes())));
                    }
                }
            }
        }
        job
    }

    /// Costs a parse of the record's words. The part of
    /// [`OpenVaults::load_key_with_passphrase`] that stretches the key, as a job for the worker:
    /// key record `at` of open vault `id` with `passphrase` typed for it, in place of any kept.
    /// It holds secrets and gives none back; `None` where the record holds no words.
    pub fn passphrase_job(
        &self,
        c: &Compute,
        network: Network,
        id: VaultId,
        at: usize,
        passphrase: &str,
    ) -> Option<KeysJob> {
        let r = self.slot(id)?.records.get(at)?;
        if r.kind != kind::KEY {
            return None;
        }
        let m = record_words(c, r)?;
        let mut job = KeysJob::new(network);
        job.words.push(WordsToLoad {
            phrase: crate::texts::wiped_bytes(phrase_of(&m).as_bytes()),
            mnemonic: m,
            own: Some(crate::texts::wiped_bytes(passphrase.as_bytes())),
            chosen: 0,
            label: crate::texts::wiped_bytes(r.text(field::KEY_LABEL).unwrap_or("").as_bytes()),
            codex32: codex32_set_of(r),
            child: child_of_of(r),
            xor: xor_of_record(r),
            slip39: slip39_of_record(r),
            online: faraday_vault::records::is_made_online(r),
        });
        Some(job)
    }

    /// Costs a parse of the record's words, what `add_mnemonic` or
    /// `add_seed` costs, and an HMAC-SHA512 for a record that keeps
    /// Electrum's words. Loads key record `at` of open vault `id` into
    /// `keys`, an Electrum seed's with its words, extension and seed type. `None` where the record is no key record, or holds neither
    /// words nor a seed.
    pub fn load_key_record(
        &self,
        c: &Compute,
        keys: &mut Keys,
        id: VaultId,
        at: usize,
    ) -> Option<Result<Fingerprint, Refusal>> {
        let r = self.slot(id)?.records.get(at)?;
        if r.kind != kind::KEY {
            return None;
        }
        let label = Text::of(r.text(field::KEY_LABEL).unwrap_or(""));
        let loaded = match record_words(c, r) {
            Some(m) => {
                // Stored with the key, or kept alone in an open vault
                // (`docs/BACKUP-FLOW.md` §17.12 item 4).
                let p = match r.text(field::KEY_PASSPHRASE) {
                    Some(p) => crate::texts::wiped(p),
                    None => self.passphrase_kept_for(c, keys, &m, 0).unwrap_or_default(),
                };
                Some(keys.add_mnemonic(c, &m, &p, &label, None))
            }
            None => seed_of(r).map(|seed| keys.add_seed(c, &seed, &label)),
        };
        // A key already held takes the record's parent link and mark too.
        if let Some(Err(Refusal::Duplicate(fp))) = &loaded {
            keys.take_child_of(*fp, child_of_of(r));
            if faraday_vault::records::is_made_online(r) {
                keys.note_made_online(*fp);
            }
        }
        if let Some(Ok(fp)) = &loaded {
            keys.set_codex32(keys.len() - 1, codex32_set_of(r));
            keys.set_child_of(keys.len() - 1, child_of_of(r));
            keys.take_child_of(*fp, child_of_of(r));
            keys.set_xor(keys.len() - 1, xor_of_record(r));
            keys.set_slip39(keys.len() - 1, slip39_of_record(r));
            if let Some((seed_type, kept)) = crate::electrum::kept_of(r) {
                keys.set_electrum(keys.len() - 1, seed_type, kept);
            }
            if faraday_vault::records::is_made_online(r) {
                keys.note_made_online(*fp);
            }
        }
        loaded
    }

    /// Costs a parse of the words of each key held, and, with a key held
    /// that has no words, a PBKDF2 and a master key for each marked key record
    /// of words or one naming a parent, once; and a master key for each
    /// marked seed record. A fingerprint a marked codex32 share record
    /// names, and the fingerprint of a marked seed record, is marked, held or
    /// not (a key added later with it is marked already, until Lock). A
    /// marked record of words is matched to a key by its words, held now or
    /// added later ([`Self::note_made_online_added`]): no PBKDF2 here for
    /// a key not held; the fingerprints of those records, for a key
    /// with no words or a parent held nowhere, are worked out in a job
    /// ([`Self::made_online_job`]). Every key the session holds with the words of such a
    /// record takes its mark and, where it has none, its parent link, with
    /// the parent's mark, for any passphrase of the words
    /// ([`Keys::note_made_online`]); a key with no words is matched by its
    /// fingerprint, under the passphrase the record keeps or none. A key
    /// already held takes these here, as one does from a share record in
    /// [`Self::gather_codex32`]. Nothing is loaded.
    pub fn note_made_online_keys(&self, c: &Compute, keys: &mut Keys) {
        let payloads: Vec<(usize, Zeroizing<Vec<u8>>)> = (0..keys.len())
            .filter_map(|i| keys.words_payload(c, i).map(|p| (i, p)))
            .collect();
        let wordless = (0..keys.len()).any(|i| !keys.has_words(i));
        for slot in &self.slots {
            // A share record names its key: a key held takes the mark, and
            // one not held yet takes it when it is added.
            for r in slot.records.iter().filter(|r| {
                r.kind == kind::CODEX32_SHARE && faraday_vault::records::is_made_online(r)
            }) {
                if let Some(fp) = r
                    .field(field::CODEX32_KEY)
                    .and_then(|b| <[u8; 4]>::try_from(b).ok())
                {
                    keys.note_made_online(Fingerprint(fp));
                }
            }
            for r in slot.records.iter().filter(|r| r.kind == kind::KEY) {
                let online = faraday_vault::records::is_made_online(r);
                let of = child_of_of(r);
                if !online && of.is_none() {
                    continue;
                }
                // The keys held the record is of, whatever their passphrase.
                let mut hits: Vec<Fingerprint> = Vec::new();
                if let Some(s) = seed_of(r) {
                    if let Some(fp) = fingerprint(c, Material::Seed(&s), "", keys.network()) {
                        // Held or not: a key added later with it takes the
                        // mark (SLIP-39 shares, a codex32 string).
                        if online {
                            keys.note_made_online(fp);
                        }
                        if keys.position(fp).is_some() {
                            hits.push(fp);
                        }
                    }
                } else if let Some(held) = r.field(field::KEY) {
                    for (i, p) in &payloads {
                        if p.as_slice() == held
                            && let Some(info) = keys.info(*i)
                        {
                            hits.push(info.fingerprint);
                        }
                    }
                    // A held key with no words (a 64-byte seed) has the
                    // record's key by its fingerprint alone.
                    if wordless
                        && let Some(m) = record_words(c, r)
                        && let Some(fp) = fingerprint(
                            c,
                            Material::Words(&m),
                            r.text(field::KEY_PASSPHRASE).unwrap_or(""),
                            keys.network(),
                        )
                        && keys.position(fp).is_some_and(|i| !keys.has_words(i))
                        && !hits.contains(&fp)
                    {
                        hits.push(fp);
                    }
                }
                for fp in hits {
                    keys.take_child_of(fp, of);
                    if online {
                        keys.note_made_online(fp);
                    }
                }
            }
        }
    }

    /// Costs a parse of the words of each key in `added`, none when no open
    /// vault holds a record of words. The keys added
    /// since `Keys::take_added` last said (typed, scanned, read from a file,
    /// a codex32 or SLIP-39 set, a BIP-85 child, a vault's load) are
    /// matched to the open vaults' key records of words by the words, as
    /// [`Self::note_made_online_keys`] matches the keys held at unlock: a
    /// marked record of the words marks the key, under any passphrase, and
    /// a record of them naming a parent gives it the parent link and what
    /// the parent's mark gives. No PBKDF2 here: a key with no words is
    /// marked when its fingerprint was marked already, or when the job of
    /// [`Self::made_online_job`] names it.
    pub fn note_made_online_added(&self, c: &Compute, keys: &mut Keys, added: &[Fingerprint]) {
        // No record of words in any open vault: nothing to match, so no
        // parse.
        if !self
            .slots
            .iter()
            .flat_map(|s| s.records.iter())
            .any(|r| r.kind == kind::KEY)
        {
            return;
        }
        for fp in added {
            let Some(i) = keys.position(*fp) else {
                continue;
            };
            let Some(payload) = keys.words_payload(c, i) else {
                continue;
            };
            for r in self
                .slots
                .iter()
                .flat_map(|s| s.records.iter())
                .filter(|r| r.kind == kind::KEY && r.field(field::KEY) == Some(&payload[..]))
            {
                let online = faraday_vault::records::is_made_online(r);
                let of = child_of_of(r);
                keys.take_child_of(*fp, of);
                if online {
                    keys.note_made_online(*fp);
                }
            }
        }
    }

    /// Costs a parse of the words of each marked record of words, only when
    /// a job is needed. The job that works out those records' fingerprints,
    /// under the passphrase each keeps or none (a PBKDF2 for each, in
    /// [`MadeOnlineJob::run`]), when it is needed and not done for this set
    /// of open vaults: a key held names a parent that is held nowhere
    /// (or held with no words) and unmarked, or a key held has no words and
    /// is unmarked (however long ago it was added: a key added while
    /// another job ran is still found). Answers `None` otherwise, and for every call
    /// after the job was made, until a vault opens or closes or a lock
    /// stops ([`Self::made_online_again`]).
    /// [`Self::note_made_online_done`] takes its answer.
    pub fn made_online_job(&self, c: &Compute, keys: &Keys) -> Option<MadeOnlineJob> {
        if self.slots.is_empty() || self.marked_done.get() == Some(self.epoch) {
            return None;
        }
        let orphan = (0..keys.len())
            .filter_map(|i| keys.info(i).and_then(|k| k.child_of))
            .map(|o| Fingerprint(o.parent))
            .any(|p| !keys.made_online(p) && keys.position(p).is_none_or(|i| !keys.has_words(i)));
        let wordless = (0..keys.len()).any(|i| {
            !keys.has_words(i)
                && keys
                    .info(i)
                    .is_some_and(|k| !keys.made_online(k.fingerprint))
        });
        if !orphan && !wordless {
            return None;
        }
        let records: Vec<_> = self
            .slots
            .iter()
            .flat_map(|s| s.records.iter())
            .filter(|r| r.kind == kind::KEY && faraday_vault::records::is_made_online(r))
            .filter_map(|r| {
                let m = record_words(c, r)?;
                let pass = crate::texts::wiped_bytes(
                    r.text(field::KEY_PASSPHRASE).unwrap_or("").as_bytes(),
                );
                Some((m, pass))
            })
            .collect();
        // Once per set of open vaults, a job or none: with no marked
        // record of words there is nothing to find until the set changes.
        self.marked_done.set(Some(self.epoch));
        if records.is_empty() {
            return None;
        }
        Some(MadeOnlineJob {
            epoch: self.epoch,
            network: keys.network(),
            records,
        })
    }

    /// Notes each fingerprint a [`MadeOnlineJob`] worked out as made online
    /// ([`Keys::note_made_online`]): a key held with it takes the mark, one
    /// not held takes it when added, until Lock, and a child of it, loaded
    /// before or after, takes it from its parent. An answer for a set of
    /// open vaults that has changed since is dropped; any other is taken,
    /// a stale one too (Back leaves the job running; a Lock that stops asks
    /// for it again).
    pub fn note_made_online_done(&self, keys: &mut Keys, done: MadeOnlineDone) {
        if done.epoch != self.epoch {
            return;
        }
        for fp in done.prints {
            keys.note_made_online(fp);
        }
    }

    /// The job of [`Self::made_online_job`] is to be made again for this
    /// set of open vaults: its busy screen went with a lock that stopped
    /// with the vaults open, so a key could be saved before its answer.
    pub fn made_online_again(&self) {
        self.marked_done.set(None);
    }

    /// The strings and master seed of the key `typed` makes with the open
    /// vaults' strings, and the key's fingerprint: what
    /// [`Self::codex32_with_typed`] says, before it loads anything.
    fn codex32_found(
        &self,
        c: &Compute,
        typed: &[faraday_bip::codex32::Codex32],
    ) -> Option<Result<CodexFound, Refusal>> {
        let first = typed.first()?;
        let need = usize::from(first.threshold());
        if need < 2 || typed.len() >= need {
            return None;
        }
        // Each key's records with those typed, until one makes the key
        // its records name; never strings of two keys together.
        let typed_texts: Vec<Text> = typed
            .iter()
            .map(|s| crate::texts::wiped(s.encode().as_str()))
            .collect();
        let fixed: Vec<&str> = typed_texts.iter().map(|t| t.as_str()).collect();
        let mut tried = false;
        let mut found = None;
        for (fp, more) in self.codex32_more_of(typed) {
            let pool: Vec<&str> = more.iter().map(|t| t.as_str()).collect();
            let Some(made) = codex32_find(c, fp, need, &fixed, &pool) else {
                continue;
            };
            tried = true;
            if let Some((seed, picked)) = made {
                // What made the key, then the key's other strings at
                // indices none of those has.
                #[expect(
                    clippy::disallowed_methods,
                    reason = "the copy is Zeroizing, wiped on drop"
                )]
                let mut texts = typed_texts.clone();
                texts.extend(picked.into_iter().skip(typed.len()));
                for t in more.iter() {
                    let at = t.as_bytes().get(8);
                    if !texts.iter().any(|x| x.as_bytes().get(8) == at) {
                        #[expect(
                            clippy::disallowed_methods,
                            reason = "the copy is Zeroizing, wiped on drop"
                        )]
                        texts.push(t.clone());
                    }
                }
                found = Some((texts, seed, fp));
                break;
            }
        }
        let Some(found) = found else {
            return tried.then(|| {
                Err(Refusal::Words(Text::of(
                    faraday_strings::EN.c32_vault_other_seed,
                )))
            });
        };
        Some(Ok(found))
    }

    /// Costs what `codex32_with_typed` costs before it loads the key. The
    /// master seed the strings typed make with the open vaults' strings of
    /// their set, for a check that loads nothing: `None` while the strings
    /// typed are `k` or more, or fewer than `k` are in; a refusal as
    /// `codex32_with_typed` refuses.
    pub fn codex32_seed_with_typed(
        &self,
        c: &Compute,
        typed: &[faraday_bip::codex32::Codex32],
    ) -> Option<Result<Zeroizing<Vec<u8>>, Refusal>> {
        Some(self.codex32_found(c, typed)?.map(|(_, seed, _)| seed))
    }

    /// Costs a parse of each codex32 share record's string and, for each
    /// set enough of them make, an interpolation, an HMAC-SHA512 and what
    /// `add_seed` costs. The strings the share records of every open vault
    /// keep (`docs/VAULT.md` §7 type 15), gathered towards their keys
    /// (`docs/CODEX32.md` §9.5, Getting the seed back), as the codex32 form
    /// gathers typed ones: one set, distinct indices. A key the session
    /// holds keeps the strings of its set ([`Keys::keep_codex32`]). A key
    /// it does not hold loads once `k` strings of one set are in across
    /// the open vaults and the seed they make has the fingerprint the
    /// records name; its set's facts are the strings found. Returns the
    /// fingerprints of the keys loaded.
    pub fn gather_codex32(&self, c: &Compute, keys: &mut Keys) -> Vec<Fingerprint> {
        use faraday_bip::codex32::Codex32;
        use fv::codex32::{SetFacts, State};
        // Each set, by the fingerprint the records name and its
        // identifier: its strings, one per index, and the other strings
        // of an index it has more than one of.
        type Strings = Vec<(Codex32, Text)>;
        type Set = ([u8; 4], Strings, Strings, bool);
        let mut sets: Vec<Set> = Vec::new();
        for slot in &self.slots {
            for r in slot
                .records
                .iter()
                .filter(|r| r.kind == kind::CODEX32_SHARE)
            {
                let (Some(text), Some(fp)) = (
                    r.text(field::CODEX32_STRING),
                    r.field(field::CODEX32_KEY)
                        .and_then(|b| <[u8; 4]>::try_from(b).ok()),
                ) else {
                    continue;
                };
                let Ok(share) = Codex32::parse(text) else {
                    continue;
                };
                let at = match sets.iter().position(|(f, list, _, _)| {
                    *f == fp
                        && list
                            .first()
                            .is_some_and(|(x, _)| x.identifier() == share.identifier())
                }) {
                    Some(at) => at,
                    None => {
                        sets.push((fp, Vec::new(), Vec::new(), false));
                        sets.len() - 1
                    }
                };
                let (_, list, others, online) = &mut sets[at];
                // Any share written on an online computer marks the key.
                *online |= faraday_vault::records::is_made_online(r);
                let text = crate::texts::wiped(text);
                let same = |(x, t): &(Codex32, Text)| {
                    x.share_index() == share.share_index() && t.eq_ignore_ascii_case(&text)
                };
                if list.iter().any(&same) || others.iter().any(&same) {
                    continue;
                }
                if list
                    .iter()
                    .any(|(x, _)| x.share_index() == share.share_index())
                {
                    others.push((share, text));
                } else {
                    list.push((share, text));
                }
            }
        }
        let mut loaded = Vec::new();
        for (fp, list, others, online) in sets {
            if let Some(k) = keys.position_of(fp) {
                let texts: Vec<&str> = list
                    .iter()
                    .chain(&others)
                    .map(|(_, t)| t.as_str())
                    .collect();
                keys.keep_codex32(c, k, &texts);
                // Shares an online computer wrote mark the key already loaded.
                if online {
                    keys.note_made_online(Fingerprint(fp));
                }
                continue;
            }
            let Some((first, _)) = list.first() else {
                continue;
            };
            let need = usize::from(first.threshold());
            if need < 2 || list.len() < need {
                continue;
            }
            let Some((seed, texts)) = codex32_pick(c, fp, need, &list, &others) else {
                continue;
            };
            let Ok(got) = keys.add_seed(c, &seed, "") else {
                continue;
            };
            let at = keys.len() - 1;
            let facts = SetFacts {
                threshold: first.threshold(),
                identifier: first.identifier(),
                length: u8::try_from(texts.first().map_or(0, |t| t.len())).unwrap_or(0),
                unknown: 0,
                strings: list
                    .iter()
                    .map(|(x, _)| (x.share_index(), State::Placed))
                    .collect(),
            };
            keys.set_codex32(at, Some(facts));
            keys.keep_codex32(c, at, &texts);
            if online {
                keys.note_made_online(got);
            }
            loaded.push(got);
        }
        loaded
    }

    /// Costs a parse of each codex32 share record's string. The share strings
    /// every open vault keeps of the set `typed` is of (its identifier,
    /// threshold and length), at indices none of `typed` has, as their
    /// text (`docs/CODEX32.md` §9.5), grouped by the key each record
    /// names: one group per fingerprint, every distinct string in it
    /// (an index may have two, and the right one is found by the seed
    /// they make). Strings of two seeds may share an identifier, a
    /// threshold and a length; only one group's strings are ever
    /// combined. A record that names no key is in none. None where
    /// `typed` is empty or the secret alone.
    fn codex32_more_of(
        &self,
        typed: &[faraday_bip::codex32::Codex32],
    ) -> Vec<([u8; 4], Vec<Text>)> {
        use faraday_bip::codex32::Codex32;
        let Some(first) = typed.first().filter(|f| f.threshold() >= 2) else {
            return Vec::new();
        };
        // Each key's strings, by fingerprint.
        type Group = ([u8; 4], Vec<Text>);
        let mut out: Vec<Group> = Vec::new();
        for r in self.slots.iter().flat_map(|s| s.records.iter()) {
            if r.kind != kind::CODEX32_SHARE {
                continue;
            }
            let (Some(text), Some(fp)) = (
                r.text(field::CODEX32_STRING),
                r.field(field::CODEX32_KEY)
                    .and_then(|b| <[u8; 4]>::try_from(b).ok()),
            ) else {
                continue;
            };
            let Ok(s) = Codex32::parse(text) else {
                continue;
            };
            let i = s.share_index();
            let same = s.identifier() == first.identifier()
                && s.threshold() == first.threshold()
                && s.payload().len() == first.payload().len();
            if !same || s.is_secret() || typed.iter().any(|t| t.share_index() == i) {
                continue;
            }
            let at = match out.iter().position(|(f, _)| *f == fp) {
                Some(at) => at,
                None => {
                    out.push((fp, Vec::new()));
                    out.len() - 1
                }
            };
            let group = &mut out[at].1;
            if !group.iter().any(|t| t.eq_ignore_ascii_case(text)) {
                group.push(crate::texts::lower(text));
            }
        }
        out
    }

    /// Costs what `Keys::codex32_of_seed` costs, and a parse of each
    /// codex32 share record's string. Whether the first of `strings`, a
    /// share whose header is that of `set`, whichever set key `i` knows, is of key
    /// `i`'s seed (`docs/CODEX32.md` §9.5), with the others of them, the
    /// strings of its set this session holds for the key and those the open
    /// vaults keep: `None` where fewer than `k` are here to rebuild it.
    pub fn codex32_of_seed(
        &self,
        c: &Compute,
        keys: &Keys,
        i: usize,
        strings: &[faraday_bip::codex32::Codex32],
        set: &faraday_vault::codex32::SetFacts,
    ) -> Option<bool> {
        let (string, more) = self.codex32_beside(keys, i, strings)?;
        keys.codex32_of_seed_in(c, i, string, &more, Some(set))
    }

    /// Costs what `Keys::keep_codex32` costs, and a parse of each codex32
    /// share record's string. Keeps `strings`, shares whose header is
    /// that of key `i`'s codex32 set, with key `i` where they are proved of
    /// the key's seed from one another, the strings this session holds for
    /// the key and those the open vaults keep (`docs/CODEX32.md` §9.5); a
    /// string not proved is not kept. Whether the first was kept.
    pub fn keep_codex32(
        &self,
        c: &Compute,
        keys: &mut Keys,
        i: usize,
        strings: &[faraday_bip::codex32::Codex32],
    ) -> bool {
        let Some((first, more)) = self.codex32_beside(keys, i, strings) else {
            return false;
        };
        let texts: Vec<Text> = strings
            .iter()
            .map(|s| crate::texts::wiped(s.encode().as_str()))
            .collect();
        let texts: Vec<&str> = texts.iter().map(|t| t.as_str()).collect();
        keys.keep_codex32_among(c, i, &texts, &more);
        keys.holds_codex32(i, first.share_index())
    }

    /// Costs what `codex32_of_key` costs. The first of `strings`, and what
    /// may prove it of key `i`: the others of them and the open vaults'
    /// strings of its set. `None` for no string or no such key.
    fn codex32_beside<'s>(
        &self,
        keys: &Keys,
        i: usize,
        strings: &'s [faraday_bip::codex32::Codex32],
    ) -> Option<(&'s faraday_bip::codex32::Codex32, Vec<Text>)> {
        let (first, others) = strings.split_first()?;
        // The strings given before the vaults', so that what proves the first is tried in one order
        // where it is asked about and where it is kept.
        let others = others
            .iter()
            .filter(|s| s.share_index() != first.share_index());
        let mut more: Vec<Text> = others
            .map(|s| crate::texts::wiped(s.encode().as_str()))
            .collect();
        more.extend(self.codex32_of_key(keys, i, first)?);
        Some((first, more))
    }

    /// Costs a parse of each codex32 share record's string. The open vaults'
    /// strings of the set `string` is of that belong to key `i`'s own
    /// seed: strings of the same set header kept for another seed never
    /// join it. `None` for no such key.
    fn codex32_of_key(
        &self,
        keys: &Keys,
        i: usize,
        string: &faraday_bip::codex32::Codex32,
    ) -> Option<Vec<Text>> {
        let fp = keys.info(i)?.fingerprint.0;
        Some(
            self.codex32_more_of(std::slice::from_ref(string))
                .into_iter()
                .find(|(f, _)| *f == fp)
                .map(|(_, g)| g)
                .unwrap_or_default(),
        )
    }

    /// Costs a parse of each codex32 share record's string. How many strings
    /// of the set `typed` is of the open vaults add to it: at indices
    /// none of `typed` has, one per index, of the one key whose records
    /// hold the most (`docs/CODEX32.md` §9.5). Public: a count.
    pub fn codex32_count(&self, typed: &[faraday_bip::codex32::Codex32]) -> usize {
        self.codex32_more_of(typed)
            .iter()
            .map(|(_, g)| {
                let mut at: Vec<u8> = g
                    .iter()
                    .filter_map(|t| t.as_bytes().get(8).copied())
                    .collect();
                at.sort_unstable();
                at.dedup();
                at.len()
            })
            .max()
            .unwrap_or(0)
    }

    /// Costs a parse of each codex32 share record's string and, for each
    /// key whose records make up `k` with those typed, and each of at
    /// most 16 choices among its strings, an interpolation, an HMAC-SHA512
    /// and a fingerprint, and what `add_seed` costs.
    /// Strings typed into the codex32 form gathered with the open vaults'
    /// strings of their set (`docs/CODEX32.md` §9.5), one key's records
    /// at a time: once `typed` and those make `k`, and the seed they make
    /// has the fingerprint the records name, it loads as a key labelled
    /// `label`, its set's facts the indices of both and its strings kept
    /// ([`Keys::keep_codex32`]). `None` while fewer than `k` are in; a
    /// refusal where no key's records make their own key with those
    /// typed, or the key does not load.
    pub fn codex32_with_typed(
        &self,
        c: &Compute,
        keys: &mut Keys,
        typed: &[faraday_bip::codex32::Codex32],
        label: &str,
    ) -> Option<Result<Fingerprint, Refusal>> {
        self.codex32_with_typed_as(c, keys, typed, label, None)
    }

    /// Costs what `codex32_with_typed` costs, and a fingerprint with
    /// `expect`. As `codex32_with_typed`, refusing before it loads anything
    /// when the seed the strings make is not the key with fingerprint
    /// `expect`.
    fn codex32_with_typed_as(
        &self,
        c: &Compute,
        keys: &mut Keys,
        typed: &[faraday_bip::codex32::Codex32],
        label: &str,
        expect: Option<Fingerprint>,
    ) -> Option<Result<Fingerprint, Refusal>> {
        use fv::codex32::{SetFacts, State};
        let first = typed.first()?;
        let (texts, seed, of) = match self.codex32_found(c, typed)? {
            Ok(f) => f,
            Err(e) => return Some(Err(e)),
        };
        if let Some(e) = expect
            && crate::identity::fingerprint_of_seed(c, &seed) != Some(e)
        {
            return Some(Err(Refusal::Words(Text::of(
                faraday_strings::EN.c32_vault_other_seed,
            ))));
        }
        let fp = match keys.add_seed(c, &seed, label) {
            Ok(fp) => fp,
            Err(e) => return Some(Err(e)),
        };
        // A share of the key written on an online computer marks it,
        // as when the vault's shares alone load it.
        let online = self
            .slots
            .iter()
            .flat_map(|s| s.records.iter())
            .filter(|r| r.kind == kind::CODEX32_SHARE)
            .filter(|r| r.field(field::CODEX32_KEY) == Some(&of[..]))
            .any(faraday_vault::records::is_made_online);
        if online {
            keys.note_made_online(fp);
        }
        let at = keys.len() - 1;
        // Those typed are on paper; those in a vault are placed there.
        let strings = texts
            .iter()
            .enumerate()
            .filter_map(|(n, t)| Some((*t.as_bytes().get(8)?, n)))
            .map(|(i, n)| {
                (
                    i,
                    if n < typed.len() {
                        State::Made
                    } else {
                        State::Placed
                    },
                )
            })
            .collect();
        keys.set_codex32(
            at,
            Some(SetFacts {
                threshold: first.threshold(),
                identifier: first.identifier(),
                length: u8::try_from(texts[0].len()).unwrap_or(0),
                unknown: 0,
                strings,
            }),
        );
        let refs: Vec<&str> = texts.iter().map(|t| t.as_str()).collect();
        keys.keep_codex32(c, at, &refs);
        Some(Ok(fp))
    }

    /// Costs what `codex32_with_typed` costs. Keep this key for a check
    /// read from codex32 strings typed fewer than `k`: the key loads, and
    /// its set's facts and strings are kept, exactly as Add a key keeps
    /// them for the same strings. Refused, with nothing loaded, when the
    /// seed they make is not the key checked. `None` where the check holds
    /// no such strings; the check is erased once the key loads.
    pub fn check_keep_codex32(
        &self,
        c: &Compute,
        keys: &mut Keys,
        label: &str,
    ) -> Option<Result<Fingerprint, Refusal>> {
        let (typed, fp) = keys.check_codex32_typed()?;
        let r = self.codex32_with_typed_as(c, keys, &typed, label, Some(fp))?;
        if r.is_ok() {
            keys.check_forget();
        }
        Some(r)
    }

    /// Whether open vault `id` keeps a codex32 share record of the key
    /// with fingerprint `fp` at share index `index` (a bech32 character,
    /// lower case) of the set `set` (its threshold and identifier): a
    /// string of another set of the same key is not it. A lookup.
    pub fn holds_codex32(&self, id: VaultId, fp: [u8; 4], set: (u8, [u8; 4]), index: u8) -> bool {
        self.slot(id).is_some_and(|s| {
            s.records
                .iter()
                .any(|r| codex32_share_is(RecordView::of(r), fp, set, Some(index)))
        })
    }

    /// Costs a fingerprint for each passphrase record. The passphrase
    /// records (type 14) the open vaults keep alone for the key the words
    /// `m` make with them, found by the fingerprint each names: the vault
    /// and the place, in the order the vaults are held.
    pub fn passphrases_kept_for(
        &self,
        c: &Compute,
        keys: &Keys,
        m: &Mnemonic,
    ) -> Vec<(VaultId, usize)> {
        let mut found = Vec::new();
        for slot in &self.slots {
            for (i, r) in slot
                .records
                .iter()
                .enumerate()
                .filter(|(_, r)| r.kind == kind::PASSPHRASE)
            {
                let (Some(fp), Some(p)) =
                    (r.field(field::PASSPHRASE_KEY), r.text(field::PASSPHRASE))
                else {
                    continue;
                };
                let Some(got) = fingerprint(c, Material::Words(m), p, keys.network()) else {
                    continue;
                };
                if got.0[..] == *fp {
                    found.push((slot.id, i));
                }
            }
        }
        found
    }

    /// A lookup. What open vault `id` already holds that `r` would be
    /// related to (a codex32 share of the same threshold, identifier, index
    /// and key): false where `r` is no share, no other share of its set is
    /// held, or the same share is.
    pub fn relates(&self, id: VaultId, r: &impl Fit) -> bool {
        let Some(s) = self.slot(id) else {
            return false;
        };
        let r = r.record_of(Inside(()));
        let Some(key) = share_set_of(r) else {
            return false;
        };
        let mut held = false;
        for o in &s.records {
            if share_set_of(o).is_some_and(|v| v == key) {
                // The same share again is no second one.
                if o.field(field::CODEX32_STRING) == r.field(field::CODEX32_STRING) {
                    return false;
                }
                held = true;
            }
        }
        held
    }

    /// Costs `identity` for the source key record and for each key record
    /// of the target whose fields differ, a PBKDF2 and two elliptic-curve
    /// multiplications each unless `identity` kept them. Whether open vault
    /// `to` holds the item record `i` of open vault `from`: a record of its
    /// kind with every field the same or, for two key records, the same
    /// identity (a key whose other fields differ). Compared here, so that
    /// no secret passes the caller: `identity` is given a key record and
    /// answers what tells its key from another (its fingerprint and master
    /// id), `None` where its material cannot be read; two records with no
    /// identity are not the same.
    pub fn holds_same<I: PartialEq>(
        &self,
        from: VaultId,
        i: usize,
        to: VaultId,
        identity: impl Fn(RecordView<'_>) -> Option<I>,
    ) -> bool {
        let (Some(a), Some(t)) = (
            self.slot(from).and_then(|s| s.records.get(i)),
            self.slot(to),
        ) else {
            return false;
        };
        let fields_same = |o: &Record| {
            o.fields.len() == a.fields.len()
                && o.fields
                    .iter()
                    .zip(&a.fields)
                    .all(|(x, y)| x.number == y.number && *x.bytes == *y.bytes)
        };
        let id = |r: &Record| identity(RecordView::of(r));
        let mut mine = None;
        t.records.iter().filter(|o| o.kind == a.kind).any(|o| {
            fields_same(o)
                || (a.kind == kind::KEY && {
                    let m = mine.get_or_insert_with(|| id(a));
                    m.is_some() && id(o) == *m
                })
        })
    }

    /// A lookup. Whether record `i` of open vault `id` is an entry that
    /// carries what Faraday does not read and keeps in its place in the
    /// vault (§7.1: attachments, tags, an icon, a person's other fields and
    /// custom data), which a copy of it elsewhere does not take. False for
    /// a record made here, a plan, and a record not held.
    pub fn carries_unread(&self, id: VaultId, i: usize) -> bool {
        fn find<'a>(
            g: &'a fv::kdbx::xml::Group,
            uuid: &[u8; 16],
        ) -> Option<&'a fv::kdbx::xml::Entry> {
            g.entries()
                .find(|e| e.uuid() == *uuid)
                .or_else(|| g.groups().find_map(|s| find(s, uuid)))
        }
        let Some(s) = self.slot(id) else {
            return false;
        };
        let Some(Origin::Entry { uuid, item, .. }) = s.origin.get(i) else {
            return false;
        };
        let read = s.opened.read();
        read.items.get(*item).is_some_and(|it| !it.extra.is_empty())
            || find(s.opened.document().root(), uuid).is_some_and(|e| e.carries_unread())
    }

    /// Costs what [`Records::passphrases_kept_for`] costs, and a parse of
    /// the record's words. The passphrase records the open vaults keep
    /// alone for key record `i` of open vault `id`: none where the record
    /// holds its own passphrase or is no words.
    pub fn passphrases_of_key(
        &self,
        c: &Compute,
        keys: &Keys,
        id: VaultId,
        i: usize,
    ) -> Vec<(VaultId, usize)> {
        let Some(r) = self.slot(id).and_then(|s| s.records.get(i)) else {
            return Vec::new();
        };
        if r.kind != kind::KEY || r.text(field::KEY_PASSPHRASE).is_some() {
            return Vec::new();
        }
        record_words(c, r).map_or_else(Vec::new, |m| self.passphrases_kept_for(c, keys, &m))
    }

    /// Costs what [`Records::passphrases_kept_for`] costs. The passphrase
    /// an open vault keeps alone for the key the words `m` make: the
    /// `chosen`th of those found (the first when it names none).
    pub fn passphrase_kept_for(
        &self,
        c: &Compute,
        keys: &Keys,
        m: &Mnemonic,
        chosen: usize,
    ) -> Option<Text> {
        let found = self.passphrases_kept_for(c, keys, m);
        let (id, i) = *found.get(chosen).or_else(|| found.first())?;
        let r = self.slot(id)?.records.get(i)?;
        Some(crate::texts::wiped(r.text(field::PASSPHRASE)?))
    }
}

/// What is known of the secret of a passphrase kept alone or a codex32 share
/// ([`OpenVaults::secret_is`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecretIs {
    /// The one its key has: compared with the session's, or proved to rebuild the key.
    TheKeys,
    /// Another of the same name.
    Another,
    /// Not known: its key is not loaded.
    NoKey,
    /// Not known: its key is loaded without that string, and without enough others to prove it.
    FewStrings,
}

/// Costs what `Keys::codex32_of_seed` costs where the session does not hold the string. Whether
/// codex32 share record `r` is of session key `k`'s set: the string the key holds at its place, or
/// one that rebuilds the key with those it holds; `None` where it can be neither compared nor
/// proved.
fn string_is_of(c: &Compute, r: RecordView<'_>, keys: &Keys, k: usize) -> Option<bool> {
    string_is(r, keys, k).or_else(|| {
        let text = r.raw().text(field::CODEX32_STRING)?;
        let string = faraday_bip::codex32::Codex32::parse(text).ok()?;
        keys.codex32_of_seed(c, k, &string, &[])
    })
}

/// Whether codex32 share record `r` is the string session key `k` holds at its place of the same
/// set (threshold and identifier); `None` where the session holds none there.
fn string_is(r: RecordView<'_>, keys: &Keys, k: usize) -> Option<bool> {
    let (threshold, id, index) = codex32_share_header(r)?;
    let set = keys.info(k)?.codex32.as_ref()?;
    if set.threshold != threshold || !set.identifier.eq_ignore_ascii_case(&id) {
        return None;
    }
    let string = r.raw().field(field::CODEX32_STRING)?;
    keys.codex32_reads_as(k, index.to_ascii_lowercase(), string)
}
