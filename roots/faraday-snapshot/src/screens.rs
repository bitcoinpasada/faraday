//! The screens check (07 §5.3): at the frame after a lock, a hide, a page left and a sheet
//! closed, the frame's text is read against every text form of the planted test secrets, and a
//! kept image that still holds a frame which showed one is a hit.

use faraday_runtime::Mark;
use faraday_testkit::test_seeds;

use crate::runner::Look;

/// The text forms of the planted test secrets: each seed's phrase, and each of its words as a
/// text of its own (a word-list cell).
fn forms() -> Vec<(String, bool)> {
    let mut forms = Vec::new();
    for seed in test_seeds() {
        forms.push((String::from(seed.words), false));
        for word in seed.words.split_whitespace() {
            let form = (String::from(word), true);
            if !forms.contains(&form) {
                forms.push(form);
            }
        }
    }
    forms
}

/// Whether `now` is the frame after a lock, a hide, a page left or a sheet closed (TS17):
/// the runtime's marks, and a change of page or sheets between two frames.
#[must_use]
pub fn is_event(before: Option<&Look>, now: &Look) -> bool {
    let marked = now.marks.iter().any(|m| {
        matches!(
            m,
            Mark::LockBegun | Mark::Hidden | Mark::Hides | Mark::ModelBuilt
        )
    });
    let Some(before) = before else {
        return marked;
    };
    marked
        || before.page != now.page
        || before.sheets.len() > now.sheets.len()
        || before.sheets.iter().any(|s| !now.sheets.contains(s))
}

/// Looks for a secret the screen must not show; the step's name is for the failure.
pub fn check(before: Option<&Look>, now: &Look, step: &str) -> Result<(), String> {
    if !is_event(before, now) {
        return Ok(());
    }
    let forms = forms();
    for (text, _) in &now.texts {
        let flat = text
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        for (form, whole) in &forms {
            let hit = if *whole {
                flat == *form
            } else {
                flat.contains(form.as_str())
            };
            if hit {
                return Err(format!(
                    "step {step}: a planted secret is drawn after the event: {form}"
                ));
            }
        }
    }
    if now.kept.iter().any(|k| k.secret) {
        return Err(format!(
            "step {step}: a kept image of a frame that showed a secret is still kept after the event"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::KeptLook;

    fn showing(text: &str, page: u32) -> Look {
        Look {
            texts: vec![(String::from(text), false)],
            page: (String::from("seed"), page),
            ..Look::default()
        }
    }

    /// Invariant: A planted secret, its whole phrase or one of its words alone, still drawn at the frame after a page left, a sheet closed, a lock or a hide fails the run; with no such event it does not.
    /// Regression: One of the events is not read, or a word in a word-list cell is not looked for, so a screen that keeps a secret passes; or a seed on show fails the tour that shows it.
    /// Owner: root
    #[test]
    fn a_secret_still_drawn_after_an_event_fails() {
        let words = test_seeds()[0].words;
        let word = words.split_whitespace().next().unwrap_or_default();
        for text in [words, word] {
            let before = showing(text, 1);
            assert!(check(Some(&before), &showing(text, 1), "shown").is_ok());

            let left = showing(text, 2);
            assert!(check(Some(&before), &left, "left").is_err(), "{text}");
            let mut under = showing(text, 1);
            under.sheets = vec![(String::from("seed.Sheet"), 0)];
            assert!(check(Some(&under), &before, "closed").is_err(), "{text}");
            for mark in [Mark::LockBegun, Mark::Hides] {
                let mut marked = showing(text, 1);
                marked.marks = vec![mark];
                assert!(check(Some(&before), &marked, "marked").is_err(), "{text}");
            }
        }
        let before = showing(words, 1);
        assert!(check(Some(&before), &showing("Home", 2), "left").is_ok());
    }

    /// Invariant: A kept image of a frame that showed a secret, still kept after an event, fails the run.
    /// Regression: Only the drawn text is read, so an eye that closes over a frosted or faded copy passes.
    /// Owner: root
    #[test]
    fn a_kept_image_of_a_secret_after_a_hide_fails() {
        let mut kept = showing("Home", 1);
        kept.marks = vec![Mark::Hides];
        kept.kept = vec![KeptLook { secret: true }];
        assert!(check(None, &kept, "hide").is_err());
    }
}
