use faraday_kernel::medium::Words;
use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_port::values::Anchor;
use faraday_present::Present;
use faraday_present::aids::{Aids, Hands};
use faraday_text::Text;

use faraday_devices::Devices;

use crate::state::built;
use crate::{Body, Over, Page, Press, Refusal, State};

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            Refusal::Devices(r) => r.words(show),
            Refusal::Keys(r) => r.words(show),
            Refusal::Wallets(r) => r.words(show),
            Refusal::Signing(r) => r.words(show),
            Refusal::Files(r) => r.words(show),
            Refusal::Tools(r) => r.words(show),
            Refusal::Checks(r) => r.words(show),
            Refusal::Session(r) => r.words(show),
            Refusal::Stays => Line::Fixed(show.strings().flow_refused_running),
        }
    }
}

impl Refused for Refusal {}

impl Worded for crate::Told {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            crate::Told::Matches => Line::Fixed(s.backup_your_copy_scans),
            crate::Told::WordDiffers(k) => Line::Filled(faraday_text::Text::fill(
                s.backup_your_copy_scans_but,
                &[faraday_text::Text::num(*k as u64).as_str()],
            )),
            crate::Told::AnotherSeed => Line::Fixed(s.read_another_seed),
            crate::Told::NotSeedQr => Line::Fixed(s.copy_scanned_not_seedqr),
        }
    }
}

impl Worded for crate::Saved {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Filled(match self {
            crate::Saved::InVault { what, vault } => {
                Text::fill(s.secrets_saved_to_vault, &[what, vault])
            }
            crate::Saved::Waits {
                names,
                old_stays,
                medium,
            } => {
                let on = Words::of(s, *medium).for_the();
                let waits = match names.as_slice() {
                    [name] => Text::fill(s.secrets_waits_unprotected, &[name.as_str(), on]),
                    shares => {
                        let n = Text::num(shares.len() as u64);
                        Text::fill(s.convert_shares_wait, &[n.as_str(), on])
                    }
                };
                if *old_stays {
                    Text::joined(&[waits.as_str(), s.secrets_old_stays], ". ")
                } else {
                    waits
                }
            }
        })
    }
}

/// What `present` works out for the page the frame's navigation shows.
pub fn body<'s>(state: &'s State, page: Page, view: &View<'s>, show: &Show<'s>) -> Body<'s> {
    match page {
        Page::Home => Body::Home(Box::new(faraday_home::present_with(
            &state.home,
            view,
            show,
            &state.jobs(view),
        ))),
        Page::Keys(page) => Body::Keys(Box::new(faraday_keys_area::body(
            &state.keys,
            page,
            view,
            show,
        ))),
        Page::Wallets(page) => Body::Wallets(Box::new(faraday_wallets_area::body(
            &state.wallets,
            page,
            || state.visit(view),
            view,
            show,
        ))),
        Page::Signing(page) => {
            Body::Signing(faraday_signing_area::body(&state.signing, page, view, show))
        }
        Page::Checks(page) => {
            Body::Checks(faraday_checks_area::body(&state.checks, page, view, show))
        }
        Page::Tools(page) => {
            let waits = faraday_tools_area::Waits {
                gpg: state.wallets.gpg_resumable(),
                secure_boot: state.wallets.secure_boot_resumable(),
            };
            Body::Tools(faraday_tools_area::body(
                &state.tools,
                page,
                view,
                show,
                waits,
            ))
        }
        Page::Files(page) => Body::Files(faraday_files_area::body(&state.files, page, view, show)),
    }
}

/// How a notice that stays is closed (the screen template's `Stays`, which a composite does not
/// name).
pub enum Stays {
    /// Its ×, and nothing else (the keyboards held).
    Closed(Press),
    /// Its ×, and Back or Escape before any sheet (what was plugged in at start).
    Escaped(Press),
    /// No ×, a warning: it goes when what it names is over (a stick in the way).
    Warns,
}

/// The notices that stay over the page, the first lowest (06 §4.4): what was plugged in at a
/// power-on, the keyboards held back that have not acted, and "Remove the stick to keep working"
/// while no sheet is up (`sheet_up`). `private`: the page shown declares that it may take a secret
/// (`Page::typing`, or an owner's page its own), so it has the stick's notice whenever a stick is
/// in, the one refusal it shows.
pub fn notices(
    state: &State,
    private: bool,
    view: &View<'_>,
    show: &Show<'_>,
    sheet_up: bool,
) -> Vec<(faraday_text::Text, Stays)> {
    let boot = Devices::boot_list(&state.devices, show).map(|text| {
        let close = Press::Devices(faraday_devices::Press::CloseBootList);
        (text, Stays::Escaped(close))
    });
    let held = Devices::stays(&state.devices, show).map(|text| {
        let close = Press::Devices(faraday_devices::Press::CloseNotice);
        (text, Stays::Closed(close))
    });
    let stick = (!sheet_up)
        .then(|| faraday_files_area::in_the_way(view, show, private))
        .flatten()
        .map(|text| (text, Stays::Warns));
    [boot, held, stick].into_iter().flatten().collect()
}

/// The sheets over the page, each with its anchor, the lowest first: the areas' own, the
/// Published words caution, the Secret out sheet, then the scan sheet a page's Scan opened or the
/// QR sheet a page opened to show a code.
pub fn over<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Vec<(Anchor, Over<'s>)> {
    let keys = faraday_keys_area::over(&state.keys, view, show)
        .into_iter()
        .map(|(anchor, over)| (anchor, Over::Keys(over)));
    let wallets = faraday_wallets_area::over(&state.wallets, view, show)
        .into_iter()
        .map(|(anchor, over)| (anchor, Over::Wallets(over)));
    let signing = faraday_signing_area::over(&state.signing, view, show)
        .into_iter()
        .map(|(anchor, over)| (anchor, Over::Signing(over)));
    // An area that is not built draws nothing over the page.
    let checks = built::CHECKS
        .then(|| faraday_checks_area::over(&state.checks, view, show))
        .into_iter()
        .flatten()
        .map(|(anchor, over)| (anchor, Over::Checks(over)));
    let tools = faraday_tools_area::over(&state.tools, view, show)
        .into_iter()
        .map(|(anchor, over)| (anchor, Over::Tools(over)));
    let files = faraday_files_area::over(&state.files, view, show)
        .into_iter()
        .map(|(anchor, over)| (anchor, Over::Files(over)));
    // The Published words caution comes over whatever page is open, above the areas' sheets.
    let published = crate::published::sheet(view, show)
        .map(|(anchor, dialog)| (anchor, Over::Published(dialog)))
        .into_iter();
    // Tools' GPG key tile with nothing to resume asks Make or Restore first, over the page.
    let gpg_ask = crate::gpg_ask::sheet(state, view)
        .map(|(anchor, dialog)| (anchor, Over::GpgAsk(dialog)))
        .into_iter();
    // Kept off the screen while the page that offered it is away (A13).
    let secrets = crate::sheet::secrets(&state.secrets, view)
        .filter(|_| !state.secrets_away)
        .map(|dialog| (SECRETS, Over::Secrets(Box::new(dialog))))
        .into_iter();
    // The scan and QR sheets come over everything, as the page that asked for them is under
    // them; the scan feature gives one of them at a time.
    let qr = match <faraday_scan::Scan as Present>::present(&state.scan, view, show) {
        // The scan that stands in the session pane's place takes no sheet's scrim and layer.
        model @ faraday_scan::Model::Scan(_) if model.in_pane() => Some((
            faraday_organisms::session_pane::PANE_SCAN,
            Over::Scan(model),
        )),
        model @ faraday_scan::Model::Scan(_) => Some((faraday_scan::ANCHORS[0], Over::Scan(model))),
        model @ faraday_scan::Model::Qr(_) => Some((faraday_scan::ANCHORS[1], Over::Scan(model))),
        faraday_scan::Model::Closed => None,
    }
    .into_iter();
    keys.chain(wallets)
        .chain(signing)
        .chain(checks)
        .chain(tools)
        .chain(files)
        .chain(published)
        .chain(gpg_ask)
        .chain(secrets)
        .chain(qr)
        .collect()
}

/// The page's anchor: the motion store's scope and the page turn's.
#[must_use]
pub fn anchor(page: Page) -> Anchor {
    match page {
        Page::Home => faraday_home::ANCHORS[0],
        Page::Keys(page) => faraday_keys_area::anchor(page),
        Page::Wallets(page) => faraday_wallets_area::anchor(page),
        Page::Signing(page) => signing_anchor(page),
        Page::Checks(page) => checks_anchor(page),
        Page::Tools(page) => tools_anchor(page),
        Page::Files(page) => files_anchor(page),
    }
}

/// The Secret out sheet's anchor.
pub(crate) const SECRETS: Anchor = Anchor {
    scope: "device.Secrets",
    n: 0,
};

/// The Files page's anchor.
pub(crate) const FILES: Anchor = Anchor {
    scope: "device.Files",
    n: 0,
};

/// The Catalog page's anchor.
pub(crate) const TOOLS_CATALOG: Anchor = Anchor {
    scope: "device.Tools",
    n: 0,
};

/// The Tools page's anchor.
pub(crate) const TOOLS_TOOLS: Anchor = Anchor {
    scope: "device.Tools",
    n: 1,
};

/// The Lightning page's anchor.
pub(crate) const TOOLS_LIGHTNING: Anchor = Anchor {
    scope: "device.Tools",
    n: 2,
};

/// The Invoice page's anchor.
pub(crate) const TOOLS_INVOICE: Anchor = Anchor {
    scope: "device.Tools",
    n: 3,
};

/// The OtsCheck page's anchor.
pub(crate) const TOOLS_OTS_CHECK: Anchor = Anchor {
    scope: "device.Tools",
    n: 4,
};

/// The Check page's anchor.
pub(crate) const CHECKS_CHECK: Anchor = Anchor {
    scope: "device.Checks",
    n: 0,
};

/// The SeedCheck page's anchor.
pub(crate) const CHECKS_SEED_CHECK: Anchor = Anchor {
    scope: "device.Checks",
    n: 1,
};

/// The MultisigCheck page's anchor.
pub(crate) const CHECKS_MULTISIG_CHECK: Anchor = Anchor {
    scope: "device.Checks",
    n: 2,
};

/// The Spend page's anchor.
pub(crate) const SIGNING_SPEND: Anchor = Anchor {
    scope: "device.Signing",
    n: 0,
};

/// The Decode page's anchor.
pub(crate) const SIGNING_DECODE: Anchor = Anchor {
    scope: "device.Signing",
    n: 1,
};

/// The NonceCheck page's anchor.
pub(crate) const SIGNING_NONCE_CHECK: Anchor = Anchor {
    scope: "device.Signing",
    n: 2,
};

/// The SignerCheck page's anchor.
pub(crate) const SIGNING_SIGNER_CHECK: Anchor = Anchor {
    scope: "device.Signing",
    n: 3,
};

/// The Message page's anchor.
pub(crate) const SIGNING_MESSAGE: Anchor = Anchor {
    scope: "device.Signing",
    n: 4,
};

/// The CheckMessage page's anchor.
pub(crate) const SIGNING_CHECK_MESSAGE: Anchor = Anchor {
    scope: "device.Signing",
    n: 5,
};

/// The files area names no anchor of its own yet, so the composite names one per page.
fn files_anchor(page: faraday_files_area::Page) -> Anchor {
    use faraday_files_area::Page as P;
    match page {
        P::Files => FILES,
    }
}

/// The tools area names no anchor of its own yet, so the composite names one per page.
fn tools_anchor(page: faraday_tools_area::Page) -> Anchor {
    use faraday_tools_area::Page as P;
    match page {
        P::Catalog => TOOLS_CATALOG,
        P::Tools => TOOLS_TOOLS,
        P::Lightning => TOOLS_LIGHTNING,
        P::Invoice => TOOLS_INVOICE,
        P::OtsCheck => TOOLS_OTS_CHECK,
    }
}

/// The checks area names no anchor of its own yet, so the composite names one per page.
fn checks_anchor(page: faraday_checks_area::Page) -> Anchor {
    use faraday_checks_area::Page as P;
    match page {
        P::Check => CHECKS_CHECK,
        P::SeedCheck => CHECKS_SEED_CHECK,
        P::MultisigCheck => CHECKS_MULTISIG_CHECK,
    }
}

/// The signing area names no anchor of its own yet, so the composite names one per page.
fn signing_anchor(page: faraday_signing_area::Page) -> Anchor {
    use faraday_signing_area::Page as P;
    match page {
        P::Spend => SIGNING_SPEND,
        P::Decode => SIGNING_DECODE,
        P::NonceCheck => SIGNING_NONCE_CHECK,
        P::SignerCheck => SIGNING_SIGNER_CHECK,
        P::Message => SIGNING_MESSAGE,
        P::CheckMessage => SIGNING_CHECK_MESSAGE,
    }
}

impl<'s> Hands<'s, Press> for Body<'s> {
    fn aids(&self, view: &View<'s>, show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            Body::Home(m) => <faraday_home::Home as faraday_present::Present>::aids(m, view, show)
                .lifted(Press::Home),
            Body::Keys(body) => body.aids(view, show).lifted(Press::Keys),
            Body::Wallets(body) => body.aids(view, show).lifted(Press::Wallets),
            Body::Signing(body) => body.aids(view, show).lifted(Press::Signing),
            Body::Checks(body) => body.aids(view, show).lifted(Press::Checks),
            Body::Tools(body) => body.aids(view, show).lifted(Press::Tools),
            Body::Files(body) => body.aids(view, show).lifted(Press::Files),
        }
    }
}

impl<'s> Hands<'s, Press> for Over<'s> {
    fn aids(&self, view: &View<'s>, show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            Over::Keys(over) => over.aids(view, show).lifted(Press::Keys),
            Over::Wallets(over) => over.aids(view, show).lifted(Press::Wallets),
            Over::Signing(over) => over.aids(view, show).lifted(Press::Signing),
            Over::Checks(over) => over.aids(view, show).lifted(Press::Checks),
            Over::Tools(over) => over.aids(view, show).lifted(Press::Tools),
            Over::Files(over) => over.aids(view, show).lifted(Press::Files),
            // Published and Secrets are the frame's own dialogs, no feature's page.
            Over::Published(dialog) => Aids::of_no_page(dialog),
            Over::GpgAsk(dialog) => Aids::of_no_page(dialog),
            Over::Secrets(dialog) => Aids::of_no_page(&**dialog),
            Over::Scan(model) => {
                <faraday_scan::Scan as faraday_present::Present>::aids(model, view, show)
                    .lifted(Press::Scan)
            }
        }
    }
}
