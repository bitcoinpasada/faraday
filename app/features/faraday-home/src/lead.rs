//! Home's lead and the size the Pi's Home is chosen by (`main`'s Home §2, §3).

use faraday_kernel::session::{FileKind, Jobs, WaitingItem};
use faraday_kernel::{Public, View};
use faraday_organisms::{Glyph, Icon};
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

/// Whether the display gets the phone's Home (`Nav::Bar`: compact and tall), its size divided by
/// `by`: the search row, the lead and the first actions in one column.
pub fn phone(display: &Display, by: f32) -> bool {
    nav_of(display.width, display.height, display.dpi, by) == Nav::Bar
}

/// Whether the display gets the Pi's menu for Home: a compact window that is short, as `main`'s
/// `Nav::Menu` (04 V10), its size divided by `by`, the Display scale times the text size's factor.
pub fn small_panel(display: &Display, by: f32) -> bool {
    nav_of(display.width, display.height, display.dpi, by) == Nav::Menu
}

/// The job Home leads with: its icon, its line (the one-column Homes' lead is one row, never the
/// line under it or a button, `docs/HOME.md` §2) and what a press does.
#[derive(Clone, PartialEq)]
pub(crate) struct Lead {
    /// The flow the job carries on, where it is one (an import or a stick is none).
    pub going: Option<Going>,
    pub icon: Glyph,
    pub line: Text,
    pub press: Press,
}

/// The first of the jobs whose flow is not shown above the lead. Where Make a new wallet is the
/// last of them it is the flow Create, as on `main`: when its own line stands above, no lead
/// stands.
pub(crate) fn pick(jobs: Vec<Lead>, shown: &[Going]) -> Option<Lead> {
    jobs.into_iter()
        .find(|j| j.going.is_none_or(|g| !shown.contains(&g)))
}

/// Make a new wallet as a lead: the small panel's last job (the wide Home has no lead: its page
/// pane is blank).
pub(crate) fn make(s: &Strings) -> Lead {
    Lead {
        going: Some(Going::Create),
        icon: Icon::Wallet.into(),
        line: Text::of(s.home_lead_make_a_new),
        press: Press::Make,
    }
}

/// The jobs in `main`'s order (`home_jobs`): a spend under way, a key made here whose backup is not
/// written, a PSBT in Files, an import put off, the last write and the first locked vault file
/// while nothing is loaded, a vault changed since it was written, and a stick waiting while
/// nothing secret is held. What the other owners hold is `held`, which the frame hands in.
pub(crate) fn jobs(view: &View<'_>, s: &Strings, held: &Jobs, fresh: bool) -> Vec<Lead> {
    use faraday_present::SessionPress as S;
    let session = |p: S| Press::Session(p);
    let mut jobs = Vec::new();
    if let Some((under, source)) = &held.spend {
        let loaded = under
            .wallet
            .is_some_and(|id| view.session.wallet(id).is_some());
        jobs.push(Lead {
            going: Some(Going::Spend),
            icon: Icon::Sign.into(),
            line: if loaded {
                Text::of(s.home_job_carry_on_spend)
            } else {
                Text::fill(s.home_job_continue_signing, &[source.as_str()])
            },
            press: session(S::CarryOn),
        });
    }
    for item in view.session.waiting() {
        if let WaitingItem::Held(id) = item
            && let Some(key) = view.session.key(*id)
        {
            jobs.push(Lead {
                going: Some(Going::Backup),
                icon: Icon::Lock.into(),
                line: Text::fill(s.backup_flow_home_lead, &[key.name.as_str()]),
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
            going: Some(Going::Spend),
            icon: Icon::Sign.into(),
            line: Text::fill(s.home_job_sign, &[file.name.as_str()]),
            press: Press::Sign(file.id),
        });
    }
    if let Some(label) = &held.import {
        jobs.push(Lead {
            going: None,
            icon: Icon::Download.into(),
            line: Text::fill(s.home_job_import_source, &[label.as_str()]),
            press: session(S::Import),
        });
    }
    if fresh && let Some(w) = &held.written {
        jobs.push(Lead {
            going: None,
            icon: Icon::Done.into(),
            line: Text::fill(s.home_job_written_target, &[w.label.as_str()]),
            press: session(S::Files),
        });
    }
    if fresh && let Some((id, name)) = held.locked.first() {
        jobs.push(Lead {
            going: None,
            icon: Icon::Lock.into(),
            line: Text::fill(s.home_job_unlock, &[name.as_str()]),
            press: session(S::UnlockFile(*id)),
        });
    }
    if let Some(name) = &held.changed {
        jobs.push(Lead {
            going: None,
            icon: Icon::Export.into(),
            line: Text::fill(
                s.home_job_write_target,
                &[
                    name.as_str(),
                    faraday_kernel::medium::Words::of(s, view.facts.medium).a_noun(),
                ],
            ),
            press: session(S::Files),
        });
    }
    if let Some(label) = &held.stick {
        jobs.push(Lead {
            going: None,
            icon: match view.facts.medium {
                faraday_port::values::Medium::SdCard => Icon::SdCard.into(),
                _ => Glyph::Stick,
            },
            line: Text::fill(s.home_job_files_on, &[label.as_str()]),
            press: session(S::Files),
        });
    }
    jobs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(going: Going) -> Lead {
        Lead {
            going: Some(going),
            icon: Icon::Wallet.into(),
            line: Text::of("x"),
            press: Press::Make,
        }
    }

    /// Invariant: The lead is the first job whose flow is not already shown above it, and Make a new wallet is the last; when Create's own flow is shown too, no lead stands.
    /// Regression: The lead repeats a flow whose line is already on the page, or falls back to Make a new wallet while its own flow is under way.
    /// Owner: app
    #[test]
    fn the_lead_skips_a_flow_shown_above_it_and_falls_back_to_create() {
        let jobs = || vec![job(Going::Backup), job(Going::Spend), job(Going::Create)];
        assert!(pick(jobs(), &[]).is_some_and(|l| l.going == Some(Going::Backup)));
        assert!(pick(jobs(), &[Going::Backup]).is_some_and(|l| l.going == Some(Going::Spend)));
        assert!(
            pick(jobs(), &[Going::Backup, Going::Spend])
                .is_some_and(|l| l.going == Some(Going::Create))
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
