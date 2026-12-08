use faraday_codec::bolt11::{self, Fallback};
use faraday_codec::bolt12;
use faraday_kernel::session::FileKind;
use faraday_kernel::{Line, Refused, Show, StepFlow, View, Worded};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, FieldEdit, FieldModel, Offered, RevealForm, RowModel,
    Shown, Style,
};
use faraday_present::{ChoiceLine, FlowPress, Present, ShowFlow, pass_model_keyed};
use faraday_strings::Strings;
use faraday_text::Text;

use crate::{
    InvoiceFlow, InvoicePress, InvoiceRefusal, InvoiceStep, Lightning, LightningFlow,
    LightningPress, LightningRefusal, LightningStep, Model, NodeSource, Page, Read, Refusal, Said,
    State,
};
use faraday_kernel::vaults::PutRefusal;

type InvoiceOf = FlowPress<InvoiceStep, InvoicePress>;

impl Worded for Refusal {
    fn words(&self, _show: &Show<'_>) -> Line {
        match *self {}
    }
}

impl Refused for Refusal {}

impl Worded for InvoiceRefusal {
    fn words(&self, _show: &Show<'_>) -> Line {
        match *self {}
    }
}

impl Refused for InvoiceRefusal {}

impl Present for Lightning {
    type Model<'s> = Model<'s>;

    /// The page on show.
    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        match state.page {
            Page::Lightning => Model::Lightning(Box::new(<LightningFlow as Present>::present(
                &state.lightning,
                view,
                show,
            ))),
            Page::Invoice => Model::Invoice(Box::new(<InvoiceFlow as Present>::present(
                &state.invoice,
                view,
                show,
            ))),
        }
    }
}

fn fact<'s>(label: &'static str, value: Text, mono: bool) -> Block<'s, InvoiceOf> {
    Block::Fact {
        label: Shown::plain(label),
        value: Shown::made(value),
        mono,
    }
}

fn fact_made<'s>(label: Text, value: Text, mono: bool) -> Block<'s, InvoiceOf> {
    Block::Fact {
        label: Shown::made(label),
        value: Shown::made(value),
        mono,
    }
}

fn refused<'s>(line: Text) -> Block<'s, InvoiceOf> {
    Block::Refused(Shown::made(line))
}

fn button<'s>(
    label: &'static str,
    style: Style,
    press: InvoicePress,
) -> ButtonModel<'s, InvoiceOf> {
    ButtonModel {
        label: Shown::plain(label),
        style,
        offered: Offered::Yes(FlowPress::Own(press)),
        chosen: false,
        icon: None,
    }
}

fn num(n: impl Into<u64>) -> Text {
    Text::of(Text::num(n.into()).as_str())
}

fn hex(bytes: &[u8]) -> Text {
    Text::of(&faraday_crypto::hex::encode_string(bytes))
}

/// Text an invoice or offer carries, as one line: every control character, the line and
/// paragraph separators and the invisible format characters taken out and the spaces at either
/// end, so a line break in it cannot draw as another row (`main`'s `faraday_intake::wallet::
/// one_line`, which this feature may not reach).
pub(crate) fn one_line(text: &str) -> String {
    let dropped = |c: char| {
        c.is_control()
            || matches!(c,
                '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}'
                | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}'
                | '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')
    };
    let kept: String = text.chars().filter(|c| !dropped(*c)).collect();
    kept.trim().to_string()
}

/// An amount in millisatoshis, in satoshis when whole.
fn amount(msat: u64, s: &Strings) -> Text {
    if msat.is_multiple_of(1000) {
        Text::fill(s.invoice_sat, &[num(msat / 1000).as_str()])
    } else {
        Text::fill(s.invoice_msat, &[num(msat).as_str()])
    }
}

/// A Unix time as a UTC date and time.
fn when(unix: u64, s: &Strings) -> Text {
    let days = i64::try_from(unix / 86_400).unwrap_or(0);
    let (y, m, d) = faraday_crypto::date::civil_from_days(days);
    let date = Text::formatted(format_args!("{y:04}-{m:02}-{d:02}"));
    let t = unix % 86_400;
    let time = Text::formatted(format_args!(
        "{:02}:{:02}:{:02}",
        t / 3600,
        (t / 60) % 60,
        t % 60
    ));
    Text::fill(s.invoice_utc, &[date.as_str(), time.as_str()])
}

/// An amount in a currency's minor units, with its decimal point.
fn currency_amount(units: u64, exponent: u8) -> Text {
    let e = u32::from(exponent);
    let scale = 10u64.pow(e);
    if e == 0 {
        num(units)
    } else {
        Text::formatted(format_args!(
            "{}.{:0width$}",
            units / scale,
            units % scale,
            width = e as usize
        ))
    }
}

/// A short channel id as block, transaction and output.
fn channel(id: u64) -> Text {
    Text::formatted(format_args!(
        "{}x{}x{}",
        id >> 40,
        (id >> 16) & 0xff_ffff,
        id & 0xffff
    ))
}

pub(crate) fn invoice_rows<'s>(i: &bolt11::Invoice, s: &'s Strings) -> Vec<Block<'s, InvoiceOf>> {
    let mut out = Vec::new();
    out.push(fact(s.invoice_network, Text::of(i.network.name()), false));
    out.push(fact(
        s.invoice_amount,
        i.amount_msat
            .map_or_else(|| Text::of(s.invoice_any_amount), |m| amount(m, s)),
        false,
    ));
    if let Some(d) = &i.description {
        out.push(fact(s.invoice_description, Text::of(&one_line(d)), false));
    }
    if let Some(h) = &i.description_hash {
        out.push(fact(s.invoice_description_hash, hex(h), true));
    }
    out.push(fact(s.invoice_payee, hex(&i.payee), true));
    out.push(fact(
        s.invoice_payee_from,
        Text::of(if i.payee_from_field {
            s.invoice_payee_named
        } else {
            s.invoice_payee_recovered
        }),
        false,
    ));
    out.push(fact(s.invoice_payment_hash, hex(&i.payment_hash), true));
    out.push(fact(s.invoice_payment_secret, hex(&i.payment_secret), true));
    out.push(fact(s.invoice_created, when(i.timestamp, s), false));
    out.push(fact(
        s.invoice_expires,
        when(i.timestamp.saturating_add(i.expiry), s),
        false,
    ));
    out.push(fact(
        s.invoice_final_cltv,
        Text::fill(s.invoice_blocks, &[num(i.min_final_cltv_expiry).as_str()]),
        false,
    ));
    for f in &i.fallbacks {
        let kind = match f {
            Fallback::P2pkh(_) => s.invoice_fallback_p2pkh,
            Fallback::P2sh(_) => s.invoice_fallback_p2sh,
            Fallback::Witness { .. } => s.invoice_fallback_witness,
        };
        out.push(fact(kind, Text::of(&f.address(i.network)), true));
    }
    for (n, hint) in i.route_hints.iter().enumerate() {
        for (m, hop) in hint.iter().enumerate() {
            out.push(fact_made(
                Text::fill(
                    s.invoice_route_hop,
                    &[num(n as u64 + 1).as_str(), num(m as u64 + 1).as_str()],
                ),
                Text::fill(
                    s.invoice_hop,
                    &[
                        hex(&hop.node_id).as_str(),
                        Text::formatted(format_args!("{:016x}", hop.short_channel_id)).as_str(),
                        num(hop.fee_base_msat).as_str(),
                        num(hop.fee_proportional_millionths).as_str(),
                        num(hop.cltv_expiry_delta).as_str(),
                    ],
                ),
                true,
            ));
        }
    }
    if !i.features.is_empty() {
        let bits: Vec<String> = i.features.iter().map(u16::to_string).collect();
        out.push(fact(s.invoice_features, Text::of(&bits.join(", ")), false));
    }
    if let Some(m) = &i.metadata {
        out.push(fact(s.invoice_metadata, hex(m), true));
    }
    for u in &i.unknown {
        let data: Vec<String> = u.data.iter().map(|v| format!("{v:02x}")).collect();
        out.push(fact_made(
            Text::fill(s.invoice_unknown, &[num(u.tag).as_str()]),
            Text::of(&data.join(" ")),
            true,
        ));
    }
    out
}

fn offer_chains(chains: &[bolt12::Chain], s: &Strings) -> Text {
    use bolt12::Chain;
    if chains.is_empty() {
        return Text::of(s.invoice_chain_mainnet);
    }
    let names: Vec<String> = chains
        .iter()
        .map(|c| match c {
            Chain::Bitcoin => s.invoice_chain_mainnet.to_string(),
            Chain::Testnet3 => s.invoice_chain_testnet3.to_string(),
            Chain::Testnet4 => s.invoice_chain_testnet4.to_string(),
            Chain::Signet => s.invoice_chain_signet.to_string(),
            Chain::Regtest => s.invoice_chain_regtest.to_string(),
            Chain::Other(h) => Text::fill(s.invoice_chain_other, &[hex(h).as_str()])
                .as_str()
                .to_string(),
        })
        .collect();
    Text::of(&names.join(", "))
}

fn offer_amount(a: Option<&bolt12::Amount>, s: &Strings) -> Text {
    use bolt12::Amount;
    match a {
        None => Text::of(s.invoice_any_amount),
        Some(Amount::Bitcoin { msat }) => amount(*msat, s),
        Some(Amount::Currency {
            code,
            exponent,
            units,
        }) => Text::fill(
            s.invoice_currency_amount,
            &[currency_amount(*units, *exponent).as_str(), code],
        ),
    }
}

fn offer_rows<'s>(o: &bolt12::Offer, s: &'s Strings) -> Vec<Block<'s, InvoiceOf>> {
    use bolt12::FirstNode;
    let mut out = Vec::new();
    out.push(fact(s.invoice_kind, Text::of(s.invoice_kind_offer), false));
    out.push(fact(s.invoice_chains, offer_chains(&o.chains, s), false));
    out.push(fact(
        s.invoice_amount,
        offer_amount(o.amount.as_ref(), s),
        false,
    ));
    if let Some(d) = &o.description {
        out.push(fact(s.invoice_description, Text::of(&one_line(d)), false));
    }
    if let Some(i) = &o.issuer {
        out.push(fact(s.invoice_issuer, Text::of(&one_line(i)), false));
    }
    if let Some(k) = &o.issuer_id {
        out.push(fact(s.invoice_issuer_id, hex(k), true));
    }
    for (n, p) in o.paths.iter().enumerate() {
        let hops = num(p.hops);
        let value = match p.first {
            FirstNode::Node(k) => {
                Text::fill(s.invoice_path_node, &[hex(&k).as_str(), hops.as_str()])
            }
            FirstNode::Channel {
                short_channel_id,
                direction,
            } => Text::fill(
                s.invoice_path_channel,
                &[
                    channel(short_channel_id).as_str(),
                    num(direction).as_str(),
                    hops.as_str(),
                ],
            ),
        };
        out.push(fact_made(
            Text::fill(s.invoice_path, &[num(n as u64 + 1).as_str()]),
            value,
            false,
        ));
    }
    if let Some(t) = o.expiry {
        out.push(fact(s.invoice_expires, when(t, s), false));
    }
    if let Some(q) = o.quantity_max {
        out.push(fact(
            s.invoice_quantity,
            if q == 0 {
                Text::of(s.invoice_quantity_any)
            } else {
                Text::fill(s.invoice_quantity_up_to, &[num(q).as_str()])
            },
            false,
        ));
    }
    if !o.features.is_empty() {
        let bits: Vec<String> = o.features.iter().map(u32::to_string).collect();
        out.push(fact(s.invoice_features, Text::of(&bits.join(", ")), false));
    }
    if let Some(m) = &o.metadata {
        out.push(fact(
            s.invoice_offer_metadata,
            Text::fill(
                s.invoice_offer_metadata_len,
                &[num(m.len() as u64).as_str()],
            ),
            false,
        ));
    }
    for u in &o.unknown {
        out.push(fact_made(
            Text::fill(s.invoice_offer_unknown, &[num(u.kind).as_str()]),
            Text::fill(
                s.invoice_offer_unknown_len,
                &[num(u.data.len() as u64).as_str()],
            ),
            false,
        ));
    }
    out
}

/// One plain line for each reason an invoice is refused.
fn refusal(e: bolt11::Error, s: &Strings) -> Text {
    use bolt11::Error as E;
    match e {
        E::TooLong => Text::of(s.invoice_err_too_long),
        E::MixedCase => Text::of(s.invoice_err_mixed_case),
        E::Bech32 => Text::of(s.invoice_err_bech32),
        E::Checksum => Text::of(s.invoice_err_checksum),
        E::Prefix => Text::of(s.invoice_err_prefix),
        E::Amount => Text::of(s.invoice_err_amount),
        E::TooShort => Text::of(s.invoice_err_too_short),
        E::Truncated => Text::of(s.invoice_err_truncated),
        E::Field(c) => Text::fill(s.invoice_err_field, &[num(c).as_str()]),
        E::Duplicate(c) => Text::fill(s.invoice_err_duplicate, &[num(c).as_str()]),
        E::NoPaymentHash => Text::of(s.invoice_err_no_payment_hash),
        E::NoPaymentSecret => Text::of(s.invoice_err_no_payment_secret),
        E::Description => Text::of(s.invoice_err_description),
        E::UnknownRequiredFeature(b) => Text::fill(s.invoice_err_feature, &[num(b).as_str()]),
        E::Signature => Text::of(s.invoice_err_signature),
    }
}

/// One plain line for each reason an offer is refused.
fn offer_refusal(e: bolt12::Error, s: &Strings) -> Text {
    use bolt12::Error as E;
    let with = |t: &'static str, n: u64| Text::fill(t, &[num(n).as_str()]);
    match e {
        E::TooLong => Text::of(s.invoice_err_offer_too_long),
        E::MixedCase => Text::of(s.invoice_err_mixed_case),
        E::Join => Text::of(s.invoice_err_join),
        E::Bech32 => Text::of(s.invoice_err_bech32),
        E::Prefix => Text::of(s.invoice_err_offer_prefix),
        E::InvoiceRequest => Text::of(s.invoice_err_request),
        E::Padding => Text::of(s.invoice_err_padding),
        E::Truncated => Text::of(s.invoice_err_truncated),
        E::NotMinimal => Text::of(s.invoice_err_not_minimal),
        E::Order => Text::of(s.invoice_err_order),
        E::OutOfRange(t) => with(s.invoice_err_out_of_range, t),
        E::UnknownEven(t) => with(s.invoice_err_unknown_even, t),
        E::Field(t) => with(s.invoice_err_field, t),
        E::Text(t) => with(s.invoice_err_text, t),
        E::ChainsEmpty => Text::of(s.invoice_err_chains_empty),
        E::ChainRepeated => Text::of(s.invoice_err_chain_repeated),
        E::ChainUnknown => Text::of(s.invoice_err_chain_unknown),
        E::Currency => Text::of(s.invoice_err_currency),
        E::AmountZero => Text::of(s.invoice_err_amount_zero),
        E::AmountTooLarge => Text::of(s.invoice_err_amount_too_large),
        E::AmountWithoutDescription => Text::of(s.invoice_err_amount_no_description),
        E::CurrencyWithoutAmount => Text::of(s.invoice_err_currency_no_amount),
        E::ExpiryTooLate => Text::of(s.invoice_err_expiry_late),
        E::FeaturesNotMinimal => Text::of(s.invoice_err_features_minimal),
        E::UnknownRequiredFeature(b) => with(s.invoice_err_feature, u64::from(b)),
        E::NoIssuer => Text::of(s.invoice_err_no_issuer),
        E::Path => Text::of(s.invoice_err_path),
        E::Point(t) => with(s.invoice_err_point, t),
    }
}

impl InvoiceFlow {
    /// The rows of what was read, or the refusal's line.
    pub(crate) fn rows<'s>(&self, s: &'s Strings) -> Vec<Block<'s, InvoiceOf>> {
        match self.read() {
            None => Vec::new(),
            Some(Read::Invoice(i)) => invoice_rows(i, s),
            Some(Read::Offer(o)) => offer_rows(o, s),
            Some(Read::Refused(e)) => vec![refused(refusal(*e, s))],
            Some(Read::OfferRefused(e)) => vec![refused(offer_refusal(*e, s))],
        }
    }

    fn input_card<'s>(&'s self, view: &View<'s>, s: &'s Strings) -> Vec<Block<'s, InvoiceOf>> {
        let r = self.field().read(0);
        let e = r.window_edit();
        let mut blocks = vec![Block::Field(FieldModel {
            keys: faraday_organisms::KeyFn::root(),
            label: Some(Shown::plain(s.invoice_field)),
            text: Shown::made(Text::of(r.window())),
            focused: true,
            error: None,
            offered: Offered::No,
            edit: Some(FieldEdit {
                first: r.first(),
                caret: e.caret,
                anchor: e.anchor,
            }),
        })];
        let mut ways = vec![button(s.invoice_scan, Style::Tonal, InvoicePress::Scan)];
        if view.facts.abilities.clipboard {
            ways.push(button(s.scan_paste, Style::Tonal, InvoicePress::Paste));
        }
        blocks.push(Block::Buttons(ways));
        let files: Vec<RowModel<'s, InvoiceOf>> = view
            .session
            .inbox()
            .iter()
            .filter(|f| f.kind == FileKind::Text && !f.secret)
            .map(|f| RowModel {
                headline: Shown::made(f.name.duplicate()),
                supporting: Shown::plain(""),
                trailing: None,
                offered: Offered::Yes(FlowPress::Own(InvoicePress::File(f.id))),
                chosen: false,
                whole: false,
                chevron: true,
            })
            .collect();
        if !files.is_empty() {
            blocks.push(Block::Heading(Shown::plain(s.invoice_in_files)));
            blocks.push(Block::Rows(files));
        }
        if !self.field().is_empty() {
            blocks.push(Block::Buttons(vec![button(
                s.invoice_clear,
                Style::Tonal,
                InvoicePress::Clear,
            )]));
        }
        blocks
    }
}

impl ShowFlow for InvoiceFlow {
    type Press = InvoicePress;

    fn onward_label(&self, at: InvoiceStep, _view: &View<'_>, show: &Show<'_>) -> &'static str {
        match at {
            InvoiceStep::Input => show.strings().invoice_decode,
            InvoiceStep::Result => show.strings().flow_done,
        }
    }

    fn title(&self, step: InvoiceStep, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Fixed(match step {
            InvoiceStep::Input => s.invoice_title,
            InvoiceStep::Result => s.decode_card_result,
        })
    }

    fn choice(&self, a: &Text, _show: &Show<'_>) -> ChoiceLine {
        ChoiceLine::plain(Line::Filled(a.duplicate()))
    }

    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Content<'s, InvoiceOf> {
        let s = show.strings();
        Content(match self.at() {
            InvoiceStep::Input => self.input_card(view, s),
            InvoiceStep::Result => {
                let mut blocks = self.rows(s);
                blocks.push(Block::Buttons(vec![button(
                    s.invoice_clear,
                    Style::Tonal,
                    InvoicePress::Clear,
                )]));
                blocks
            }
        })
    }
}

type LightningOf = FlowPress<LightningStep, LightningPress>;

impl Worded for LightningRefusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            LightningRefusal::Practice => Line::Fixed(s.practice_refused),
            LightningRefusal::Stick => {
                Line::Filled(Text::fill(s.stick_keys_keys_load, &[s.medium_stick_inline]))
            }
            LightningRefusal::NoNode => Line::Fixed(s.lightning_this_key),
            LightningRefusal::ThisKey => Line::Fixed(s.lightning_this_key),
            LightningRefusal::NoFile => Line::Fixed(s.lightning_no_hsm_file),
            LightningRefusal::NoVault => Line::Fixed(s.lightning_no_vault),
        }
    }
}

impl Worded for Said {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Said::InVault => Line::Fixed(s.lightning_the_node),
            Said::Refused(why, name) => {
                let name = || name.clone().unwrap_or_else(|| Text::of(s.vaults_vault));
                Line::Filled(match why {
                    PutRefusal::Holds => Text::fill(s.vault_holds_key, &[&name()]),
                    PutRefusal::AsksFirst => Text::fill(s.vault_holds_share, &[&name()]),
                    PutRefusal::NoRoom => Text::of(s.vaults_slot_too_small),
                    PutRefusal::Unwritable => Text::of(s.vaults_cannot_write),
                    PutRefusal::Short(need) => faraday_present::memory_short(s, *need, None),
                    PutRefusal::NoVault => Text::of(s.lightning_no_vault),
                })
            }
        }
    }
}

impl Refused for LightningRefusal {
    fn drawn(&self) -> faraday_kernel::Drawn {
        match self {
            LightningRefusal::Practice => faraday_kernel::Drawn::AsUsual,
            LightningRefusal::Stick
            | LightningRefusal::NoNode
            | LightningRefusal::ThisKey
            | LightningRefusal::NoFile
            | LightningRefusal::NoVault => faraday_kernel::Drawn::Dimmed,
        }
    }
}

fn node_button<'s>(
    flow: &LightningFlow,
    view: &View<'_>,
    label: Shown<'s>,
    style: Style,
    press: LightningPress,
) -> ButtonModel<'s, LightningOf> {
    let own = crate::LightningOwn::from(press.clone());
    let offered = match <LightningFlow as StepFlow>::refuses(flow, &own, view) {
        None => Offered::Yes(FlowPress::Own(press)),
        Some(why) => Offered::Refused(FlowPress::Own(press), faraday_present::refused(&why)),
    };
    ButtonModel {
        label,
        style,
        offered,
        chosen: false,
        icon: None,
    }
}

fn refused_line<'s>(line: Text) -> Block<'s, LightningOf> {
    Block::Refused(Shown::made(line))
}

impl LightningFlow {
    fn source_card<'s>(&'s self, view: &View<'s>, s: &'s Strings) -> Vec<Block<'s, LightningOf>> {
        let keys = view.session.keys();
        let mut blocks = Vec::new();
        for i in 0..keys.len() {
            let Some(info) = keys.info(i) else { continue };
            blocks.push(Block::Buttons(vec![
                node_button(
                    self,
                    view,
                    Shown::made(Text::fill(s.lightning_ldk_node, &[info.label.as_str()])),
                    Style::Tonal,
                    LightningPress::Pick(NodeSource::Key(info.fingerprint.0)),
                ),
                node_button(
                    self,
                    view,
                    Shown::made(Text::fill(s.lightning_cln_node, &[info.label.as_str()])),
                    Style::Tonal,
                    LightningPress::Pick(NodeSource::KeyCln(info.fingerprint.0)),
                ),
            ]));
        }
        blocks.push(Block::Buttons(vec![
            node_button(
                self,
                view,
                Shown::plain(s.lightning_lnd_type),
                Style::Tonal,
                LightningPress::Pick(NodeSource::Aezeed),
            ),
            node_button(
                self,
                view,
                Shown::plain(s.lightning_cln_type),
                Style::Tonal,
                LightningPress::Pick(NodeSource::CoreLightning),
            ),
        ]));
        blocks
    }

    /// Core Lightning's `hsm_secret` files in Files, a row each to read it, or the line saying
    /// there are none (`main`'s `hsm_files`): a file of no other kind, of a secret's or a word
    /// file's length.
    fn hsm_files<'s>(&'s self, view: &View<'s>, s: &'s Strings) -> Block<'s, LightningOf> {
        let lengths =
            faraday_keys::hsm_secret::PLAIN_LEN..=faraday_keys::hsm_secret::MNEMONIC_MAX_LEN;
        let rows: Vec<RowModel<'s, LightningOf>> = view
            .session
            .inbox()
            .iter()
            .filter(|f| {
                matches!(f.kind, FileKind::Other | FileKind::Text)
                    && view
                        .session
                        .file_len(f.id)
                        .is_some_and(|n| lengths.contains(&n))
            })
            .map(|f| {
                let press = LightningPress::File(f.id);
                let own = crate::LightningOwn::from(press.clone());
                let offered = match <LightningFlow as StepFlow>::refuses(self, &own, view) {
                    None => Offered::Yes(FlowPress::Own(press)),
                    Some(why) => {
                        Offered::Refused(FlowPress::Own(press), faraday_present::refused(&why))
                    }
                };
                RowModel {
                    headline: Shown::made(Text::fill(s.lightning_use_file, &[f.name.as_str()])),
                    supporting: Shown::plain(""),
                    trailing: None,
                    offered,
                    chosen: self.file().is_some_and(|(id, _)| id == f.id),
                    whole: false,
                    chevron: false,
                }
            })
            .collect();
        if rows.is_empty() {
            Block::Heading(Shown::plain(s.lightning_no_hsm_file))
        } else {
            Block::Rows(rows)
        }
    }

    fn words_card<'s>(&'s self, view: &View<'s>, s: &'s Strings) -> Vec<Block<'s, LightningOf>> {
        let aezeed = self.source() == Some(NodeSource::Aezeed);
        let mut blocks = Vec::new();
        if !aezeed {
            blocks.push(self.hsm_files(view, s));
        }
        match self.file() {
            // A file that asks for nothing is read when it is chosen; one that asks, its
            // passphrase alone.
            Some((_, false)) => {}
            Some((_, true)) => blocks.push(self.pass_block(view)),
            None => {
                blocks.extend(self.words_blocks(s, aezeed));
                blocks.push(self.pass_block(view));
            }
        }
        if let Some(line) = self.error() {
            blocks.push(refused_line(line.duplicate()));
        }
        blocks
    }

    /// The passphrase's field.
    fn pass_block<'s>(&'s self, view: &View<'s>) -> Block<'s, LightningOf> {
        let typing = view.facts.may_load_keys();
        let mut pass = pass_model_keyed(
            self.pass()
                .read(faraday_pass_field::Which::First, typing, view),
            |p| FlowPress::Own(LightningPress::Pass(p)),
            faraday_organisms::KeyFn::new(|t| FlowPress::Own(LightningPress::PassKey(t))),
        );
        pass.focused &= self.pass_focus();
        Block::Pass(pass)
    }

    /// The words' field and its count: LND's 24, or Core Lightning's 12 to 24.
    fn words_blocks<'s>(&'s self, s: &'s Strings, aezeed: bool) -> Vec<Block<'s, LightningOf>> {
        let r = self.words().read(0);
        let e = r.window_edit();
        let typed = num(self.words().secret().as_str().split_whitespace().count() as u64);
        vec![
            Block::Field(FieldModel {
                keys: faraday_organisms::KeyFn::new(|t| {
                    FlowPress::Own(LightningPress::WordsKey(t))
                })
                .placed(words_placed),
                label: Some(Shown::plain(if aezeed {
                    s.lightning_the_24_words
                } else {
                    s.lightning_the_words
                })),
                text: Shown::made(Text::of(r.window())),
                focused: !self.pass_focus(),
                error: None,
                offered: Offered::Yes(FlowPress::Own(LightningPress::Words(
                    faraday_text_field::Press::Field,
                ))),
                edit: Some(FieldEdit {
                    first: r.first(),
                    caret: e.caret,
                    anchor: e.anchor,
                }),
            }),
            Block::Heading(Shown::made(Text::fill(
                if aezeed {
                    s.lightning_word_count
                } else {
                    s.lightning_words_typed
                },
                &[typed.as_str()],
            ))),
        ]
    }

    fn node_card<'s>(&'s self, view: &View<'s>, s: &'s Strings) -> Vec<Block<'s, LightningOf>> {
        let mut blocks = Vec::new();
        if let Some(line) = self.error() {
            blocks.push(refused_line(line.duplicate()));
        }
        if let Some(node) = self.node() {
            blocks.push(Block::Fact {
                label: Shown::plain(s.lightning_node_id),
                value: Shown::made(hex(node.public())),
                mono: true,
            });
            let show = node_button(
                self,
                view,
                Shown::plain(s.lightning_show),
                Style::Tonal,
                LightningPress::Show,
            );
            blocks.push(faraday_present::reveal::block(
                self.reveal(),
                (),
                vec![(Shown::plain(s.lightning_private_key), self.private())],
                true,
                RevealForm::Button {
                    offered: show.offered,
                    show: Shown::plain(s.lightning_show),
                    hide: Shown::plain(s.lightning_hide),
                },
            ));
            if self.shown() {
                blocks.push(Block::Caution(CautionModel {
                    text: Shown::plain(s.lightning_whoever_has),
                    size: CautionSize::Body,
                }));
            }
            let vault =
                crate::lightning::vault_label(view).unwrap_or_else(|| Text::of(s.vaults_vault));
            blocks.push(Block::Buttons(vec![
                node_button(
                    self,
                    view,
                    Shown::made(Text::fill(s.lightning_save_into, &[vault.as_str()])),
                    Style::Filled,
                    LightningPress::Save,
                ),
                node_button(
                    self,
                    view,
                    Shown::plain(s.lightning_out_unprotected),
                    Style::Text,
                    LightningPress::Out,
                ),
            ]));
        }
        blocks.push(Block::Buttons(vec![node_button(
            self,
            view,
            Shown::plain(s.lightning_another),
            Style::Tonal,
            LightningPress::Another,
        )]));
        blocks
    }
}

impl ShowFlow for LightningFlow {
    type Press = LightningPress;

    fn onward_label(&self, at: LightningStep, _view: &View<'_>, show: &Show<'_>) -> &'static str {
        match at {
            LightningStep::Words => show.strings().lightning_read_button,
            LightningStep::Source | LightningStep::Node => show.strings().flow_done,
        }
    }

    fn title(&self, step: LightningStep, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Fixed(match step {
            LightningStep::Source => s.lightning_lightning_node,
            LightningStep::Words if self.source() == Some(NodeSource::Aezeed) => {
                s.lightning_the_24_words
            }
            LightningStep::Words => s.lightning_the_words,
            LightningStep::Node => s.lightning_node_id,
        })
    }

    fn choice(&self, a: &Text, _show: &Show<'_>) -> ChoiceLine {
        ChoiceLine::plain(Line::Filled(a.duplicate()))
    }

    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Content<'s, LightningOf> {
        let s = show.strings();
        Content(match self.at() {
            LightningStep::Source => self.source_card(view, s),
            LightningStep::Words => self.words_card(view, s),
            LightningStep::Node => self.node_card(view, s),
        })
    }
}

/// The press that puts the words field's caret where a press on it landed.
fn words_placed(p: faraday_organisms::Place) -> FlowPress<LightningStep, LightningPress> {
    FlowPress::Own(LightningPress::Words(faraday_text_field::Press::placed(
        p.to, p.double, p.drag,
    )))
}
