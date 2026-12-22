//! The words of the scanner sheet and its read card beyond what the scan part says of a code
//! (`faraday_scan_part::said`): the camera's failures, the ways over (`main`'s `Way::label`),
//! the card's facts and the sent codes' lines.

use faraday_kernel::NodeKind;
use faraday_kernel::session::{WalletView, kind_line};
use faraday_scan_part::{Fact, Way};
use faraday_strings::Strings;
use faraday_text::Text;

/// The line in the picture's place for why the camera gives none: the three the camera says by
/// name, and the one line for a camera that is not there or gives nothing the scan reads.
pub fn camera_failed(why: faraday_port::camera::Failure, s: &'static Strings) -> Text {
    use faraday_port::camera::Failure;
    Text::of(match why {
        Failure::Refused => s.scan_camera_refused,
        Failure::InUse => s.scan_camera_in_use,
        Failure::NotFound => s.scan_no_camera_found,
        Failure::Unavailable | Failure::Unsupported | Failure::Adapter => s.event_no_camera,
    })
}

/// A way over's button label.
pub fn way(way: &Way, s: &'static Strings) -> Text {
    match way {
        Way::Key => Text::of(s.read_go_key),
        Way::Share => Text::of(s.read_go_share),
        Way::Sweep => Text::of(s.catalog_sweep_key),
        Way::Lightning => Text::of(s.read_go_lightning),
        Way::AddTo(_, v) => Text::fill(s.read_go_vault, &[v]),
        Way::Unlock(_, v) => Text::fill(s.read_go_unlock, &[v]),
        Way::MakeVault => Text::of(s.read_go_make_vault),
        Way::Sign => Text::of(s.read_go_sign),
        Way::Collect => Text::of(s.read_go_collect),
        Way::Decode | Way::Invoice => Text::of(s.read_go_decode),
        Way::Wallet => Text::of(s.read_go_wallet),
        Way::Restore => Text::of(s.read_go_restore),
        Way::Check => Text::of(s.read_go_check),
        Way::SignMessage => Text::of(s.read_go_message),
        Way::Note => Text::of(s.read_go_note),
        Way::Keep => Text::of(s.read_keep),
        Way::UseKey => Text::of(s.read_go_use_key),
        Way::RestoreGpg => Text::of(s.gpg_restore_files_action),
        Way::Open => Text::of(s.kef_open),
        Way::NotEncrypted => Text::of(s.kef_not_encrypted),
    }
}

/// A line of fact on the card.
pub fn fact(fact: &Fact, s: &'static Strings) -> Text {
    match fact {
        Fact::Key(fp) => Text::fill(s.read_key_fact, &[fp]),
        Fact::Totp(issuer, account) => Text::fill(s.read_totp_fact, &[issuer, account]),
        Fact::Psbt(inputs, wallet) => {
            let inputs = if *inputs == 1 {
                Text::of(s.read_psbt_input)
            } else {
                Text::fill(s.read_psbt_inputs, &[&Text::num(*inputs as u64)])
            };
            match wallet {
                Some(name) => Text::fill(s.read_psbt_fact, &[&inputs, name]),
                None => inputs,
            }
        }
        Fact::Wallet(shape) => shape.clone(),
        Fact::Share { index, id, needed } => Text::fill(s.read_share_fact, &[index, id, needed]),
        Fact::Account {
            master,
            path: Some(path),
        } => Text::fill(s.read_account_fact, &[master, path]),
        Fact::Account { master, path: None } => master.clone(),
        Fact::KruxVersion(version, name) => Text::fill(
            s.kef_version_fact,
            &[&Text::num(u64::from(*version)), *name],
        ),
        Fact::KruxVersionId(version, id) => Text::fill(
            s.kef_version_fact,
            &[
                &Text::num(u64::from(*version)),
                &Text::fill(s.kef_id_fact, &[id]),
            ],
        ),
        Fact::KruxId(id) => Text::fill(s.kef_id_fact, &[id]),
        Fact::KruxCount(count) => Text::fill(s.kef_count_only, &[&Text::num(u64::from(*count))]),
        Fact::KruxHigh => Text::of(s.kef_count_high),
    }
}

/// The line under a QR view's title: what the codes are.
pub fn made(made: faraday_qr::send::Made, s: &'static Strings) -> Text {
    use faraday_qr::send::Made;
    let n = |k: usize| Text::num(k as u64);
    let letter = |t: char| faraday_text::text!("{t}");
    let what = |file: bool| {
        if file {
            s.of_file_ur_bytes
        } else {
            s.qr_ur_bytes_name
        }
    };
    match made {
        Made::UrPsbtOne => Text::of(s.of_ur_crypto_psbt_one),
        Made::UrPsbtFrames(k) => Text::fill(s.of_ur_crypto_psbt_frames, &[&n(k)]),
        Made::TextOne => Text::of(s.of_text_one_code),
        Made::KeyOne => Text::of(s.of_key_one_code),
        Made::UrAccount => Text::of(s.of_ur_crypto_account),
        Made::UrBytesOne { file } => Text::fill(s.ur_bytes_frames_one, &[what(file)]),
        Made::UrBytesFrames { file, frames } => {
            Text::fill(s.ur_bytes_frames_frames, &[what(file), &n(frames)])
        }
        Made::BbqrOne(t) => Text::fill(s.bbqr_frames_bbqr_one, &[&letter(t)]),
        Made::BbqrFrames(t, k) => Text::fill(s.bbqr_frames_bbqr_frames, &[&letter(t), &n(k)]),
        Made::PartsOne => Text::of(s.parts_frames_text_one),
        Made::PartsNumbered(k) => Text::fill(s.parts_frames_numbered, &[&n(k)]),
    }
}

/// Why the sender made no codes, as the sheet says it.
pub(crate) fn cannot(fault: crate::qr::Fault, s: &'static Strings) -> &'static str {
    use crate::qr::{Enveloped as E, Fault};
    match fault {
        Fault::TooLargeForBbqr => s.bbqr_frames_too_large,
        Fault::Code => s.qr_send_code_failed,
        Fault::Envelope(e) => match e {
            E::Size => s.envelope_size,
            E::Kind => s.envelope_kind,
            E::Name => s.envelope_name,
            E::TooLarge => s.envelope_too_large,
            E::NotEnvelope => s.envelope_not,
            E::NoName => s.envelope_no_name,
            E::NoKind => s.envelope_no_kind,
            E::NoData => s.envelope_no_data,
            E::NotBase64 => s.envelope_not_base64,
            E::Mismatch => s.envelope_mismatch,
        },
    }
}

/// A public code as a picture: its file's name, the title over the lines and the lines under the
/// code. The words a file holds are its content, made where the file is made.
pub(crate) struct Picture {
    pub(crate) name: Text,
    pub(crate) title: Text,
    pub(crate) lines: Vec<Text>,
}

/// A wallet's descriptor code as a picture (`main`'s `code_view` of `Code::Descriptor`):
/// `{stem}-descriptor.png`, titled as the sheet is, with the wallet's shape (its network beside
/// it off Mainnet), its keys' fingerprints, the checksum and that it is public. Not for a silent
/// payments wallet, whose descriptor is its address: its caller offers none.
pub(crate) fn descriptor_picture(w: &WalletView, s: &'static Strings) -> Picture {
    let mut shape = kind_line(&w.policy, s);
    if !w.network.is_mainnet() {
        shape.push_str(" · ");
        shape.push_str(w.network.name());
    }
    let mut lines = vec![shape];
    let fps: Vec<Text> = w
        .policy
        .keys()
        .iter()
        .filter_map(|k| k.fingerprint())
        .map(|fp| faraday_organisms::fp_text(fp.0))
        .collect();
    if !fps.is_empty() {
        let word = if fps.len() == 1 {
            s.wallet_label_key
        } else {
            s.wallet_label_keys
        };
        let mut line = Text::of(word);
        for (n, fp) in fps.iter().enumerate() {
            line.push_str(if n == 0 { " " } else { " · " });
            line.push_str(fp.as_str());
        }
        lines.push(line);
    }
    lines.push(Text::fill(s.code_view_descriptor, &[w.policy.checksum()]));
    lines.push(Text::of(s.code_view_public_watch));
    let stem: Text = w
        .name
        .chars()
        .flat_map(char::to_lowercase)
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    Picture {
        name: Text::fill("{}-descriptor.png", &[stem.as_str()]),
        title: Text::fill(s.code_view_wallet_descriptor, &[w.name.as_str()]),
        lines,
    }
}

/// A Lightning node id's code as a picture (`docs/QR.md` §7.1): `lightning-{first 8 hex}.png`,
/// titled "Lightning node id", with the node's kind and that it is public.
pub(crate) fn node_picture(kind: NodeKind, id: &str, s: &'static Strings) -> Picture {
    let fp = |fp: [u8; 4]| faraday_organisms::fp_text(fp);
    let kind_line = match kind {
        NodeKind::Ldk(k) => Text::fill(s.lightning_ldk_node, &[fp(k).as_str()]),
        NodeKind::CoreLightningKey(k) => Text::fill(s.lightning_cln_node, &[fp(k).as_str()]),
        NodeKind::CoreLightning => Text::of(s.code_view_node_cln),
        NodeKind::Lnd => Text::of(s.code_view_node_lnd),
    };
    Picture {
        name: Text::fill("lightning-{}.png", &[id.get(..8).unwrap_or(id)]),
        title: Text::of(s.code_view_node_id),
        lines: vec![kind_line, Text::of(s.code_view_public_node)],
    }
}

/// A silent payments address's code as a picture: `silent-{fp}.png`, titled as the sheet is.
pub(crate) fn silent_picture(fp: [u8; 4], s: &'static Strings) -> Picture {
    let fp = faraday_organisms::fp_text(fp);
    Picture {
        name: Text::fill("silent-{}.png", &[fp.as_str()]),
        title: Text::fill(s.silent_silent_payment, &[fp.as_str()]),
        lines: Vec::new(),
    }
}

/// A silent payments record's code as a picture (`main`'s `silent-{fp}-record`): titled as the
/// sheet is, with the key it is of and that it is public.
pub(crate) fn silent_record_picture(fp: [u8; 4], s: &'static Strings) -> Picture {
    let fp = faraday_organisms::fp_text(fp);
    Picture {
        name: Text::fill("silent-{}-record.png", &[fp.as_str()]),
        title: Text::of(s.silent_silent_payments_record),
        lines: vec![
            Text::fill(s.silent_silent_payment, &[fp.as_str()]),
            Text::of(s.silent_public_watch),
        ],
    }
}
