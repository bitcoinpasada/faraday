//! The ways in from a stick a page draws: one place decides when one can be pressed, what it is
//! called and what stands in its place, so no page keeps a gate of its own (`main`'s
//! `nothing_to_work_on`, `entry_stick` and `restore_sources`). The press goes up as the page's
//! own and begins a visit of the stick (`faraday_stick_visit::Msg::Visit`), which refuses by the
//! same rule.

use faraday_kernel::{Line, Public, Refused, Show, View, Worded};
use faraday_organisms::content::Block;
use faraday_organisms::{ButtonModel, Offered, Pressed, Shown, Style};
use faraday_port::values::Medium;
use faraday_text::Text;

/// Whether a visit from a page may begin: a stick is listed and nothing secret is held or typed.
fn free(view: &View<'_>) -> bool {
    let holds = &view.facts.holds;
    !view.facts.sticks.listed.is_empty() && !holds.kept && !holds.typed
}

/// The ways to a file a tool with nothing to work on offers beside its Scan (`main`'s
/// `nothing_to_work_on`): **Open Files**, and **Bring in from** the stick that is in.
#[must_use]
pub fn files<'s, P: Pressed>(
    view: &View<'_>,
    show: &Show<'_>,
    open: P,
    stick: P,
) -> Vec<ButtonModel<'s, P>> {
    let open = ButtonModel::new(
        Shown::plain(show.strings().parts_open_files),
        Style::Outlined,
        Offered::Yes(open),
    );
    core::iter::once(open)
        .chain(bring_in(view, show, stick))
        .collect()
}

/// **Bring in from** the stick, by its name, beside a tool's Scan and Open Files: drawn while a
/// stick is in and nothing secret is held, else none.
#[must_use]
pub fn bring_in<'s, P: Pressed>(
    view: &View<'_>,
    show: &Show<'_>,
    press: P,
) -> Option<ButtonModel<'s, P>> {
    let stick = view.facts.sticks.listed.first().filter(|_| free(view))?;
    Some(ButtonModel::new(
        Shown::made(Text::fill(
            show.strings().parts_bring_in_from,
            &[&stick.label],
        )),
        Style::Outlined,
        Offered::Yes(press),
    ))
}

/// Add a key's way in from a stick: **Import a key file** while one is in, whatever is held (the
/// file loads once the stick is pulled), else the line that says to plug it in.
#[must_use]
pub fn key_file<'s, P: Pressed>(view: &View<'_>, show: &Show<'_>, press: P) -> Block<'s, P> {
    let s = show.strings();
    if view.facts.sticks.listed.is_empty() {
        return Block::Heading(Shown::made(Text::fill(
            s.entry_stick_from_plug,
            &[show.medium(view.facts.medium).a_noun()],
        )));
    }
    Block::Buttons(vec![ButtonModel::new(
        Shown::plain(s.entry_stick_copy_files),
        Style::Outlined,
        Offered::Yes(press),
    )])
}

/// Why a flow's **Copy files in** waits (`main`'s `restore_sources`): no stick, or what is held,
/// which only a lock puts away.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Waits {
    /// No stick is in.
    Insert(Medium),
    /// A key is loaded.
    KeyLoaded,
    /// A vault is open.
    VaultOpen,
    /// A secret is typed.
    Typed,
}

impl Worded for Waits {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Waits::Insert(medium) => Line::Filled(Text::fill(
                s.restore_sources_insert,
                &[show.medium(*medium).noun()],
            )),
            Waits::KeyLoaded => Line::Fixed(s.restore_sources_key_loaded),
            Waits::VaultOpen => Line::Fixed(s.restore_sources_vault_open),
            Waits::Typed => Line::Fixed(s.restore_sources_secret_typed),
        }
    }
}

impl Refused for Waits {}

/// Why **Copy files in** cannot be pressed now, if it cannot.
#[must_use]
pub fn copy_waits(view: &View<'_>) -> Option<Waits> {
    if view.facts.sticks.listed.is_empty() {
        Some(Waits::Insert(view.facts.medium))
    } else if free(view) {
        None
    } else if view.session.keys().holds_secret() {
        Some(Waits::KeyLoaded)
    } else if view.vaults.current().is_some() {
        Some(Waits::VaultOpen)
    } else {
        Some(Waits::Typed)
    }
}

/// **Copy files in** from a stick, refused with its reason where it waits, and **Lock** beside it
/// while a stick is in over something held.
#[must_use]
pub fn copy_in<'s, P: Pressed>(
    view: &View<'_>,
    show: &Show<'_>,
    press: P,
    lock: P,
) -> Block<'s, P> {
    let s = show.strings();
    let waits = copy_waits(view);
    let offered = match &waits {
        None => Offered::Yes(press),
        Some(why) => Offered::Refused(press, crate::refused(why)),
    };
    let mut ways = vec![ButtonModel::new(
        Shown::plain(s.restore_sources_copy_files),
        Style::Outlined,
        offered,
    )];
    if !matches!(waits, None | Some(Waits::Insert(_))) {
        ways.push(ButtonModel::new(
            Shown::plain(s.restore_sources_lock),
            Style::Outlined,
            Offered::Yes(lock),
        ));
    }
    Block::Buttons(ways)
}
