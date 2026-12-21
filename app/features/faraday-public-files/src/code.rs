//! The codes the Public files sheet offers beside its rows (`main`'s `ShowCode` and `CodePng`): a
//! wallet's text file as a code to scan, or that code as a labelled picture.

use faraday_bip::silent_wallet::SilentWallet;
use faraday_crypto::work::Compute;
use faraday_kernel::session::{WalletView, kind_line};
use faraday_kernel::{PublicCode, WalletId};
use faraday_port::bytes::Bytes;
use faraday_qr::send::{Format, PARTS, Source, frames};
use faraday_strings::{EN, fill};
use faraday_text::Text;

use faraday_present::wallet_files::wallet_label;
use crate::{Backing, Inputs, PublicFile, code_head, file_stem, file_text};

/// Costs what `file_text` costs, or `specter_diy::command`. The code of the wallet's text file
/// `what`: the multisig config, BIP 129's record or Specter DIY's command. None where the wallet
/// has none, or for a kind with no code.
pub(crate) fn file_code(
    c: &Compute,
    id: WalletId,
    inp: &Inputs,
    backing: &dyn Backing,
    what: PublicFile,
) -> Option<PublicCode> {
    let specter = what == PublicFile::SpecterDiy;
    let (text, (title, name, lines)) = if specter {
        let text = faraday_intake::specter_diy::command(inp.name(), inp.policy())?;
        let mut lines = wallet_label(inp);
        lines.push(EN.code_view_public_watch.to_string());
        let title = fill(EN.code_view_specter_diy, &[inp.name()]);
        let name = format!("{}-specter-diy.png", file_stem(inp.name()));
        (Text::of(&text), (title, name, lines))
    } else {
        let text = file_text(c, inp, backing, what)?;
        (
            Text::of(&text),
            code_head(inp.name(), &wallet_label(inp), what),
        )
    };
    Some(PublicCode {
        title: Text::of(&title),
        text,
        key: None,
        parts: specter,
        whole: specter,
        caution: None,
        wallet: Some(id),
        name: Text::of(&name),
        lines: lines.iter().map(|l| Text::of(l)).collect(),
    })
}

/// The code of a silent payments wallet's descriptor, which is its address: not checked where no
/// loaded key gives the record, which the sheet and the picture say (`main`'s `silent_marks`).
pub(crate) fn silent_code(w: &WalletView, record: &SilentWallet, checked: bool) -> PublicCode {
    let caution = (!checked).then(|| {
        let fp = faraday_keys::fp_text(record.fingerprint);
        Text::fill(EN.silent_not_checked, &[fp.as_str()])
    });
    let mut lines = vec![kind_line(&w.policy, &EN)];
    lines.extend(caution.clone());
    lines.push(Text::of(EN.code_view_public_watch));
    PublicCode {
        title: Text::fill(EN.code_view_wallet_descriptor, &[w.name.as_str()]),
        text: w.policy.to_descriptor_checksummed(),
        key: None,
        parts: false,
        whole: true,
        caution,
        wallet: Some(w.id),
        name: Text::fill("{}-descriptor.png", &[&file_stem(&w.name)]),
        lines,
    }
}

/// Costs a QR encoding and a PNG. The code as a labelled picture, by name; where it takes more
/// than one code, the words that say so.
pub(crate) fn picture(c: &Compute, code: PublicCode) -> Result<(Text, Bytes), Text> {
    let source = match code.key {
        Some(account) => Source::Key(code.text, account),
        None => Source::Text(code.text),
    };
    let made = frames(c, &source, Format::Ur, PARTS[1]).map(|(_, frames)| frames);
    let Some([one]) = made.as_deref().ok() else {
        return Err(Text::fill(EN.code_png_is_more_than, &[code.title.as_str()]));
    };
    let lines: Vec<&str> = code.lines.iter().map(Text::as_str).collect();
    let png = faraday_organisms::labelled_png(c, one, code.title.as_str(), &lines);
    Ok((code.name, png))
}
