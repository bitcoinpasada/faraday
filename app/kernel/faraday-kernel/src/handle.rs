//! Handles, tickets and the enums two composites name (03 §3.3, §8.1; 09 §4.1).

use crate::message::Public;

/// A key, by id minted by the session; never reused within a build of the lock scope.
#[derive(Public, Copy, PartialEq, Eq, Hash)]
pub struct KeyId(u32);

impl KeyId {
    /// The `n`th handle of a build of the lock scope. Only the session owner counts, and never
    /// gives one number twice (03 §3.3).
    pub fn minted(n: u32) -> KeyId {
        KeyId(n)
    }
}

/// A wallet, by id minted by the session.
#[derive(Public, Copy, PartialEq, Eq, Hash)]
pub struct WalletId(u32);

impl WalletId {
    /// The `n`th handle of a build of the lock scope; the session's alone, like `KeyId::minted`.
    pub fn minted(n: u32) -> WalletId {
        WalletId(n)
    }
}

/// A file, by id minted by the session.
#[derive(Public, Copy, PartialEq, Eq, Hash)]
pub struct FileId(u32);

impl FileId {
    /// The `n`th handle of a build of the lock scope. Only the session owner counts, and never
    /// gives one number twice (03 §3.3); a test names its own.
    pub fn minted(n: u32) -> FileId {
        FileId(n)
    }
}

/// A pending job, by number minted by the kernel.
#[derive(Public, Copy, PartialEq, Eq)]
pub struct Ticket(u32);

/// One awaited answer of a feature; a part of its state.
#[derive(Public, Default)]
pub struct Waiting {
    next: u32,
    live: Option<Ticket>,
}

impl Waiting {
    /// A new ticket; any earlier one is stale.
    pub fn begin(&mut self) -> Ticket {
        self.next = self.next.wrapping_add(1);
        let t = Ticket(self.next);
        self.live = Some(t);
        t
    }

    /// True once, for the live ticket.
    pub fn take(&mut self, t: Ticket) -> bool {
        if self.live == Some(t) {
            self.live = None;
            true
        } else {
            false
        }
    }

    /// Back, Cancel, a stick that moves the screen.
    pub fn forget(&mut self) {
        self.live = None;
    }

    /// The step is running.
    pub fn live(&self) -> bool {
        self.live.is_some()
    }
}

impl crate::lock::AtLock for Waiting {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> crate::lock::Holds {
        crate::lock::Holds::NONE
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        // The count goes on, so a ticket given before the lock is never given again.
        self.live = None;
    }
}

/// What a scan asks for; the scan answers along the path the composites record from the
/// `Out::Scan` that opened it, as the camera's holder (06 §6.2).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum ScanFor {
    /// A PSBT to sign.
    Psbt,
    /// Check a signer's Sent card: a PSBT or a finished transaction.
    CheckSent,
    /// Check a signer's Returned card: a PSBT or a finished transaction.
    CheckReturned,
    /// The scan was opened for a key.
    Key,
    /// Add a key's own Scan: what a key scan takes, and Electrum's seed words, which open its
    /// Electrum form (`docs/KEY-FORMS.md` §8.1).
    AddKey,
    /// The scan was opened for a wallet.
    Wallet,
    /// The scan was opened for an address.
    Address,
    /// Sign a message's scan: plain text alone.
    Message,
    /// Check a message's scan: a signed message, or plain text.
    CheckMessage,
    /// Back up's codex32 Scan my copy: every kind goes up whole, as text, compared by the asker.
    Text,
    /// A Krux encrypted code (`docs/KEF.md`): the scan answers its bytes whole.
    Krux,
    /// The scan was opened for a file.
    File,
    /// Anything the scanner can read.
    Any,
    /// A private key to sweep (Sweep's sheet).
    Sweep,
    /// A cosigner's key, for Restore's seeds card.
    Cosigner,
    /// Key n's xpub (from 1), for Restore's key slot.
    Xpub(u8),
    /// A vault's Scan a setup code: a TOTP setup code or vault entries, no Paste.
    Entries,
    /// Restore a GPG key's Scan the paperkey: every code goes to the restore to check, no Paste,
    /// and none is read while a stick is in.
    Paperkey,
    /// A copy's Scan my copy (Back up's SeedQR and Krux code items, Convert's Check my copy): a
    /// SeedQR, a CompactSeedQR, the seed's words or a Krux code, compared by the asker and never
    /// loaded or filed; a code that is no UTF-8 goes up as its bytes whole.
    CheckCopy,
    /// Convert an xpub's, Descriptor checksum's and Miniscript's Scan: text for the field; every
    /// secret is named on the scanner.
    ToolText,
    /// Decode a Lightning invoice's Scan: a Lightning invoice or offer; every secret is named.
    Invoice,
    /// Check a timestamp's Scan on the block header: its 80 bytes, kept as read, or their hex.
    OtsHeader,
    /// Check a timestamp's Scan on the file's hash: 64 hex characters.
    OtsFileHash,
    /// Check a multisig setup's Scan: a wallet description, never filed.
    MultisigSetup,
    /// My seed makes my wallet's Compare with the wallet app's: a key, an address or a wallet,
    /// never filed; every secret is named.
    SeedCompare,
}

/// A public value a page offers as a code on the QR sheet (`docs/QR.md` §7.1): what the code
/// holds, which the sheet's title names. The text itself travels beside it.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum CodeOf {
    /// An address, exactly as the page prints it.
    Address,
    /// A public key, as hex.
    PublicKey,
    /// An extended public key, as printed.
    ExtendedKey,
    /// A wallet's descriptor with its checksum: the sheet is titled with the wallet's name, shows
    /// the text whole under the code and offers the formats a wallet reads it in.
    Descriptor(WalletId),
    /// A Lightning node's id, as hex: one static code, given out more than once, so the sheet
    /// offers its picture, which says what kind of node it names.
    NodeId(NodeKind),
    /// A silent payments address, as the page prints it, of the key with this fingerprint: one
    /// static code, given out many times; its picture names the key.
    SilentAddress([u8; 4]),
    /// A silent payments record (`silent-{fp}.txt`'s text) of the key with this fingerprint: the
    /// sheet shows it whole under the code, offers the formats a wallet reads text in, and keeps
    /// one static code as a picture, as a wallet's descriptor.
    SilentRecord([u8; 4]),
    /// The BIP-353 DNS record of a silent payments address of the key with this fingerprint: one
    /// plain code, the record line whole under it, no picture (it is entered once at the domain).
    SilentDns([u8; 4]),
    /// A finished transaction, as hex: the sheet offers the formats a wallet reads text in.
    Transaction,
    /// A signed message as its file holds it (the address, the signature and the message): the
    /// sheet is titled "Signed message" and shows no text under the code.
    Message,
}

/// Where a Lightning node's key was read from, which its picture names (`docs/QR.md` §7.1).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum NodeKind {
    /// A loaded key, read as ldk-node reads it: the key's fingerprint.
    Ldk([u8; 4]),
    /// A loaded key, read as Core Lightning reads it: the key's fingerprint.
    CoreLightningKey([u8; 4]),
    /// Core Lightning's words typed or its `hsm_secret` file.
    CoreLightning,
    /// LND's aezeed typed here.
    Lnd,
}

/// A feature's ask to show a secret; the device composite routes it to devices, and back
/// (06 §7).
#[derive(Public, Copy, PartialEq, Eq)]
pub struct Gate(u32);

impl Gate {
    /// The gates of the vault owner's own space: its high bit set. A feature inside the app mints
    /// gates below it, so an answer of the device check never matches the other's gate.
    const VAULTS: u32 = 1 << 31;

    /// The mark of an ask that puts a code (a QR) on the screen: the device check takes every
    /// secret on show off it before it answers, so the code is the only secret shown (F123 as
    /// amended).
    const CODE: u32 = 1 << 30;

    /// A gate of the app's own space, for a feature inside the app: the high bit is cleared, so
    /// no gate made here is ever a vault owner's (06 §7), and it is not a code's.
    #[must_use]
    pub fn app(n: u32) -> Gate {
        Gate(n & !(Gate::VAULTS | Gate::CODE))
    }

    /// The gate's number within its space.
    #[must_use]
    pub fn get(self) -> u32 {
        self.0 & !(Gate::VAULTS | Gate::CODE)
    }

    /// The vault owner's `n`th gate; none when the count is out of its space.
    #[must_use]
    pub fn of_vaults(n: u32) -> Option<Gate> {
        (n < Gate::CODE).then_some(Gate(Gate::VAULTS | n))
    }

    /// This gate, as the ask of a code: what it opens is drawn as a QR.
    #[must_use]
    pub fn coded(self) -> Gate {
        Gate(self.0 | Gate::CODE)
    }

    /// Whether this is the ask of a code.
    #[must_use]
    pub fn is_code(self) -> bool {
        self.0 & Gate::CODE != 0
    }

    /// Whether this is a gate of the vault owner's space.
    #[must_use]
    pub fn is_vaults(self) -> bool {
        self.0 & Gate::VAULTS != 0
    }
}

/// The tools a menu page opens (06 §3.3): one variant per tile of `main`'s Tools catalog (`Go`),
/// each of which `faraday-tools-area` gives a name, a line and a group.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Tool {
    /// Sign a PSBT.
    Sign,
    /// The tool that creates a wallet from keys.
    CreateWallet,
    /// The tool that adds a key to the session.
    AddKey,
    /// The tool that generates a new key.
    NewKey,
    /// The check page, which lists the checks of keys, wallets and backups.
    Check,
    /// Read or make a SeedQR.
    SeedQr,
    /// Split a key into new shares.
    NewShares,
    /// Restore a SLIP-39 set.
    RestoreSlip39,
    /// Sweep a key's funds.
    Sweep,
    /// Read a codex32 share.
    Codex32,
    /// Combine a Seed XOR set.
    SeedXor,
    /// The tool that makes a set of codex32 shares from a key.
    MakeCodex32,
    /// The tool that splits a key into a Seed XOR set.
    MakeSeedXor,
    /// Explore a key or an address.
    Explore,
    /// The tool that checks a seed against its words and checksum.
    SeedCheck,
    /// Derive a child with BIP 85.
    Bip85,
    /// Convert between forms.
    Convert,
    /// The tool that makes a Krux encrypted code of a key.
    KruxCode,
    /// Search for a vanity address.
    Vanity,
    /// Make a silent payment key.
    Silent,
    /// Work with a Lightning node key.
    LightningNode,
    /// Make a single-key wallet.
    SingleKey,
    /// Make a multisig wallet.
    Multisig,
    /// Make a taproot multisig wallet.
    TaprootMultisig,
    /// Make a MuSig2 wallet.
    Musig2,
    /// The tool that restores a wallet from a backup.
    RestoreWallet,
    /// The tool that backs up a wallet.
    BackUpWallet,
    /// The tool that reads a wallet exported by Bitcoin Core.
    ReadCoreWallet,
    /// Check a multisig wallet.
    MultisigCheck,
    /// Spend from a backup.
    SpendBackup,
    /// The tool that checks the nonce a signer uses.
    NonceCheck,
    /// The tool that checks a signing device.
    SignerCheck,
    /// Decode a transaction or a code.
    Decode,
    /// Read an invoice.
    Invoice,
    /// The tool that checks an address against a key or wallet.
    CheckAddress,
    /// The tool that signs a message with a key.
    SignMessage,
    /// Check a signed message.
    CheckMessage,
    /// The tool that checks an OpenTimestamps proof.
    CheckTimestamp,
    /// Open the vaults.
    Vaults,
    /// Make or read codes.
    Codes,
    /// Make a Diceware passphrase.
    Diceware,
    /// The tool that makes a GPG key from a key.
    GpgKey,
    /// Work on Secure Boot.
    SecureBoot,
    /// Export to KeePass.
    KeepassExport,
    /// Compute hashes.
    Hashes,
    /// Encode and decode.
    Encodings,
    /// Read or build a descriptor.
    Descriptor,
    /// Convert an extended public key.
    ConvertXpub,
    /// Convert units.
    Units,
    /// Work with miniscript.
    Miniscript,
    /// Pick BIP 39 words.
    Bip39Words,
    /// Pick from the large EFF list.
    EffLarge,
    /// Pick from the first short EFF list.
    EffShort1,
    /// Pick from the second short EFF list.
    EffShort2,
    /// Scan a code.
    Scan,
}

/// A published sample a device feature asks for: the online composite routes it to the strip,
/// which loads it and answers the feature that asked; the device app drops it (09 §2.1).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum SampleAsk {
    /// The codex32 sample (BIP 93's second vector), for the share worksheet.
    Codex32,
    /// The loaded sample wallet's spend, read as a scanned PSBT.
    Spend,
    /// The sample signed message, put in the Inbox for Check a signed message.
    Message,
    /// The open tool's sample text, typed into its field.
    ToolText(Tool),
}

#[cfg(test)]
mod tests {
    use super::{Gate, Waiting};
    use crate::lock::AtLock;

    /// Invariant: An answer is taken once and only under the ticket of the latest ask; an earlier ticket, a forgotten one and a second take of the same answer change nothing.
    /// Regression: `take` accepted any ticket, or a ticket twice, so an answer of a cancelled or repeated ask was acted on.
    /// Owner: app
    #[test]
    fn a_ticket_is_taken_once_and_only_while_it_is_the_latest() {
        let mut w = Waiting::default();
        assert!(!w.live());
        let first = w.begin();
        assert!(w.live());
        let second = w.begin();
        assert!(!w.take(first));
        assert!(w.live());
        assert!(w.take(second));
        assert!(!w.live());
        assert!(!w.take(second));
        let third = w.begin();
        w.forget();
        assert!(!w.live());
        assert!(!w.take(third));
        let fourth = w.begin();
        w.at_lock();
        assert!(!w.take(fourth));
    }

    /// Invariant: A gate made for a feature inside the app is never a vault owner's gate, whatever number it is given.
    /// Regression: `Gate` had a public field, so any crate could mint a gate in the vault owner's space and be answered as it.
    /// Owner: app
    #[expect(
        clippy::disallowed_methods,
        reason = "the test makes vault gates to compare them with in-app ones"
    )]
    #[test]
    fn an_in_app_gate_never_equals_a_vault_gate() {
        for n in [0, 1, 4, 1 << 30, (1 << 31) - 1, 1 << 31, u32::MAX] {
            let app = Gate::app(n);
            assert!(!app.is_vaults());
            if let Some(v) = Gate::of_vaults(n) {
                assert!(v.is_vaults());
                assert_ne!(app, v);
            }
        }
        assert!(Gate::of_vaults(1 << 31).is_none());
    }
}
