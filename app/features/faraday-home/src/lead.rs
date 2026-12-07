//! Home's lead and the size the Pi's Home is chosen by (`main`'s Home §2, §3).

use faraday_kernel::session::{FileKind, WaitingItem};
use faraday_kernel::{Public, View};
use faraday_organisms::Icon;
use faraday_port::values::Display;
use faraday_strings::Strings;
use faraday_templates::screen::{Nav, nav_of};
use faraday_text::Text;

use crate::Press;

/// A flow a lead can carry on or start over: when its line already stands above the lead, the
/// lead is the next job instead (`main`'s Flows in progress).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Going {
    /// Make a new wallet.
    Create,
    /// A spend: signing a PSBT.
    Spend,
    /// A backup not finished.
    Backup,
}

/// Whether the display gets the Pi's menu for Home: a compact window that is short, as `main`'s
/// `Nav::Menu` (04 V10), its size divided by `by`, the Display scale times the text size's factor.
pub fn small_panel(display: &Display, by: f32) -> bool {
    nav_of(display.width, display.height, display.dpi, by) == Nav::Menu
}

/// The job Home leads with: its icon, its line, the line under it, the label of the button it
/// ends in and what a press does.
#[derive(Clone, PartialEq)]
pub(crate) struct Lead {
    pub going: Going,
    pub icon: Icon,
    pub line: Text,
    pub under: Text,
    pub button: &'static str,
    pub press: Press,
}

/// The first of the jobs whose flow is not shown above the lead. Where Make a new wallet is the
/// last of them it is the flow Create, as on `main`: when its own line stands above, no lead
/// stands.
pub(crate) fn pick(jobs: Vec<Lead>, shown: &[Going]) -> Option<Lead> {
    jobs.into_iter().find(|j| !shown.contains(&j.going))
}

/// Make a new wallet as a lead: the small panel's last job (the wide Home has no lead: its page
/// pane is blank).
pub(crate) fn make(s: &Strings) -> Lead {
    Lead {
        going: Going::Create,
        icon: Icon::Wallet,
        line: Text::of(s.home_lead_make_a_new),
        under: Text::of(s.home_lead_single_key),
        button: s.home_btn_make_a_wallet,
        press: Press::Make,
    }
}

/// The jobs the view holds the data for, in `main`'s order: a key made
/// here whose backup is not written, then a PSBT in Files. A spend under way, an import put
/// off, a stick's receipt, a locked vault file and a stick waiting are other owners' state and
/// are not here.
pub(crate) fn jobs(view: &View<'_>, s: &Strings) -> Vec<Lead> {
    let mut jobs = Vec::new();
    for item in view.session.waiting() {
        if let WaitingItem::Held(id) = item
            && let Some(key) = view.session.key(*id)
        {
            jobs.push(Lead {
                going: Going::Backup,
                icon: Icon::Lock,
                line: Text::fill(s.backup_flow_home_lead, &[key.name.as_str()]),
                under: Text::of(s.home_card_backup_not_finished),
                button: s.home_btn_finish,
                press: Press::FinishBackup(*id),
            });
            break;
        }
    }
    if let Some(file) = view
        .session
        .inbox()
        .iter()
        .find(|f| f.kind == FileKind::Psbt)
    {
        jobs.push(Lead {
            going: Going::Spend,
            icon: Icon::Sign,
            line: Text::fill(s.home_job_sign, &[file.name.as_str()]),
            under: Text::of(s.home_job_from_files),
            button: s.home_btn_sign,
            press: Press::Sign(file.id),
        });
    }
    jobs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(going: Going) -> Lead {
        Lead {
            going,
            icon: Icon::Wallet,
            line: Text::of("x"),
            under: Text::of(""),
            button: "",
            press: Press::Make,
        }
    }

    /// Invariant: The lead is the first job whose flow is not already shown above it, and Make a new wallet is the last; when Create's own flow is shown too, no lead stands.
    /// Regression: The lead repeats a flow whose line is already on the page, or falls back to Make a new wallet while its own flow is under way.
    /// Owner: app
    #[test]
    fn the_lead_skips_a_flow_shown_above_it_and_falls_back_to_create() {
        let jobs = || vec![job(Going::Backup), job(Going::Spend), job(Going::Create)];
        assert!(pick(jobs(), &[]).is_some_and(|l| l.going == Going::Backup));
        assert!(pick(jobs(), &[Going::Backup]).is_some_and(|l| l.going == Going::Spend));
        assert!(
            pick(jobs(), &[Going::Backup, Going::Spend]).is_some_and(|l| l.going == Going::Create)
        );
        assert!(pick(jobs(), &[Going::Backup, Going::Spend, Going::Create]).is_none());
    }

    /// Invariant: The Pi's menu is Home on a compact window that is short, whatever its density, and on no other.
    /// Regression: A short compact window gets the wide Home, with no way to Settings, or a phone-size window gets the Pi's.
    /// Owner: app
    #[test]
    fn the_menu_is_home_on_a_short_compact_window() {
        let display = |width, height, dpi| Display {
            width,
            height,
            dpi,
            orientation: faraday_port::values::Orientation::Portrait,
            rotation_offered: None,
            external: false,
            preview: None,
        };
        assert!(small_panel(&display(500, 400, 160), 1.0));
        assert!(small_panel(&display(480, 640, 286), 1.0));
        assert!(!small_panel(&display(1280, 800, 96), 1.0));
        assert!(!small_panel(&display(1080, 2400, 420), 1.0));
        assert!(!small_panel(&display(500, 400, 96), 1.0));
    }
}
