//! Home's lead and the size the Pi's Home is chosen by (`main`'s Home §2, §3).

use faraday_kernel::View;
use faraday_kernel::session::{FileKind, Going, Jobs, WaitingItem};
use faraday_organisms::{Glyph, Icon};
use faraday_port::values::Display;
use faraday_strings::Strings;
use faraday_templates::screen::{Nav, nav_of};
use faraday_text::Text;

use crate::Press;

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
    use faraday_app_test::TestView;
    use faraday_kernel::FileId;
    use faraday_kernel::session::{SpendUnder, Written};
    use faraday_present::SessionPress as S;
    use faraday_strings::EN;
    use faraday_text::Text;

    use super::*;

    /// Which job a lead is: by its press, and for the three that open Files by the name in its line.
    fn which(lead: &Lead) -> &'static str {
        match &lead.press {
            Press::Session(S::CarryOn) => "spend",
            Press::FinishBackup(_) => "backup",
            Press::Sign(_) => "sign",
            Press::Session(S::Import) => "import",
            Press::Session(S::UnlockFile(_)) => "unlock",
            _ => ["WRITTEN", "CHANGED", "STICK"]
                .into_iter()
                .find(|name| lead.line.as_str().contains(name))
                .unwrap_or("other"),
        }
    }

    /// Invariant: Home's jobs stand in the order of what presses most: a signing under way, the key being backed up, a transaction to sign, a boot stick's import, the files just written, a locked vault, a changed vault and a waiting stick, the written and locked ones only while nothing is loaded.
    /// Regression: The jobs are pushed in another order, or a written or locked job leads over a loaded session.
    /// Owner: app
    #[test]
    fn the_jobs_stand_in_their_order_and_two_only_while_nothing_is_loaded() {
        let spend = SpendUnder {
            wallet: None,
            signed: 0,
            of: 1,
        };
        let held = Jobs {
            spend: Some((spend, Text::of("SPEND"))),
            import: Some(Text::of("IMPORT")),
            written: Some(Written {
                label: Text::of("WRITTEN"),
                names: Vec::new(),
            }),
            locked: vec![(FileId::minted(1), Text::of("LOCKED"))],
            changed: Some(Text::of("CHANGED")),
            stick: Some(Text::of("STICK")),
            ..Jobs::default()
        };
        let view = TestView::device()
            .with_key(faraday_app_test::test_seeds()[0])
            .with_held_key()
            .with_inbox_file("pay.psbt", FileKind::Psbt);
        let order = |fresh| {
            jobs(&view.ctx().view, &EN, &held, fresh)
                .iter()
                .map(which)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            order(true),
            [
                "spend", "backup", "sign", "import", "WRITTEN", "unlock", "CHANGED", "STICK"
            ]
        );
        assert_eq!(
            order(false),
            ["spend", "backup", "sign", "import", "CHANGED", "STICK"]
        );
    }
}
