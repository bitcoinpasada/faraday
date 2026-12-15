//! The address molecule: an address whole and wrapped, in the mono face, under or beside its
//! label, and the row that opens its code (`docs/QR.md` §7.1; 09 §3.2).

use faraday_atoms::{Offered, Pressed, Shown, Ui};
use faraday_tokens::dims::{BODY_M, BODY_S, GAP_SMALL, ROW_CHEVRON_ROOM, TOUCH};
use faraday_tokens::palette::Role;

/// An address and, before it, what it is.
pub struct AddressModel<'s> {
    /// What the address is, in the muted tone; empty for the address alone.
    pub label: Shown<'s>,
    /// The address, whole and raw: the molecule groups it in fours.
    pub address: Shown<'s>,
    /// The part of the address that is marked, as a byte range of the raw address: the part a
    /// search matched, drawn in the accent. `None` for an address with nothing marked.
    pub mark: Option<(usize, usize)>,
}

/// Where an address starts beside its label.
const BESIDE: f32 = 96.0;

/// The least height of a labelled address's line.
const LINE_LEAST: f32 = 20.0;

/// Draws the address from (x, y), `w` wide. Where `offered` takes a press the row is a touch
/// target tall at least, the address in its middle, a chevron at its end; otherwise the text
/// alone. A label stands before the address where it leaves it room, else over it. Returns the
/// height, no gap under it.
pub fn draw<A: Pressed>(
    m: &AddressModel<'_>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    offered: &Offered<A>,
) -> f32 {
    ui.showing(&m.label, |ui| {
        ui.showing(&m.address, |ui| {
            ui.offered(offered, |ui, press, _| lines(m, ui, (x, y, w), press))
        })
    })
}

/// The address in groups of four, whatever whitespace it came with.
fn whole(address: &str) -> faraday_text::Text {
    let raw: String = address
        .chars()
        .filter(|c| !c.is_ascii_whitespace())
        .collect();
    faraday_atoms::grouped(&raw)
}

/// The inks of the narrow form: the full one at the ends and, where `quiet`, the quieter in the
/// middle.
#[cfg(test)]
fn narrow_inks(quiet: bool) -> (Role, Role) {
    (
        Role::OnSurface,
        if quiet {
            Role::OnSurfaceVariant
        } else {
            Role::OnSurface
        },
    )
}

/// The type of the narrow form.
fn narrow_role() -> faraday_tokens::type_roles::TypeRole {
    BODY_S.mono()
}

/// The height [`draw_narrow`] takes `w` wide.
pub fn narrow_height<A: Pressed>(address: &str, ui: &Ui<'_, A>, w: f32) -> f32 {
    ui.wrap_height_as(narrow_role(), whole(address).as_str(), w)
}

/// The address in its narrow form (DESIGN §4.5, Your choices and the other narrow places): the
/// small mono type, groups of four wrapped only between groups and never cut, the first two groups
/// and the last two in `full` and the middle in `quiet`. Drawn from (x, y), `w` wide. Returns the
/// height, no gap under it.
pub fn draw_narrow<A: Pressed>(
    address: &str,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    (full, quiet): (Role, Role),
) -> f32 {
    let grouped = whole(address);
    let text = grouped.as_str();
    let role = narrow_role();
    let laid = ui.wrapped_as(role, text, w);
    let total = text.split(' ').count();
    let line_h = ui.line_as(role);
    let mut seen = 0;
    for i in 0..laid.line_count() {
        let line = laid.line(i);
        let mut at = 0;
        for group in line.split(' ') {
            let inked = if seen < 2 || seen + 2 >= total {
                full
            } else {
                quiet
            };
            let gx = x + ui.measure_as(role, &line[..at]);
            ui.text_as(gx, y + i as f32 * line_h, role, inked, group);
            at += group.len() + 1;
            seen += 1;
        }
    }
    laid.h
}

/// The grouped address in its type, broken into lines `w` wide.
fn laid<'a, A: Pressed>(
    ui: &Ui<'_, A>,
    address: &'a str,
    w: f32,
) -> faraday_atoms::line::Wrapped<'a> {
    ui.wrapped_as(BODY_M.mono(), address, w)
}

/// The bytes of the grouped address `grouped` that hold the raw address's bytes `(from, to)`: a
/// space stands after every four, so a byte of the raw address is further on by one for each four
/// before it. None for an empty or past-the-end range.
fn grouped_mark(grouped: &str, (from, to): (usize, usize)) -> Option<(usize, usize)> {
    let raw = grouped.bytes().filter(|b| *b != b' ').count();
    (from < to && to <= raw).then(|| (from + from / 4, to + (to - 1) / 4))
}

/// The laid lines drawn with the bytes `(from, to)` of the grouped address in the accent and the
/// rest in the plain ink.
fn draw_marked<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y): (f32, f32),
    laid: &faraday_atoms::line::Wrapped<'_>,
    (from, to): (usize, usize),
) {
    let role = BODY_M.mono();
    let line_h = ui.line_as(role);
    for i in 0..laid.line_count() {
        let (start, line) = laid.line_from(i);
        let end = start + line.len();
        // The cuts of this line: where the mark starts and ends inside it.
        let a = from.clamp(start, end) - start;
        let b = to.clamp(start, end) - start;
        let top = y + i as f32 * line_h;
        for (at, part, ink) in [
            (0, &line[..a], Role::OnSurface),
            (a, &line[a..b], Role::Primary),
            (b, &line[b..], Role::OnSurface),
        ] {
            if !part.is_empty() {
                let px = x + ui.measure_as(role, &line[..at]);
                ui.text_as(px, top, role, ink, part);
            }
        }
    }
}

/// How wide `s` is in the address's type.
#[cfg(test)]
fn width_of<A: Pressed>(ui: &Ui<'_, A>, s: &str) -> f32 {
    ui.measure_as(BODY_M.mono(), s)
}

/// [`draw`] with the press the row takes, if any.
fn lines<A: Pressed>(
    m: &AddressModel<'_>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    press: Option<A>,
) -> f32 {
    let label = m.label.as_str();
    let grouped = whole(m.address.as_str());
    let address = grouped.as_str();
    // The address beside its label where the label leaves it room, else under it.
    let (ax, ay, least) = if label.is_empty() {
        (0.0, 0.0, 0.0)
    } else if ui.compact || ui.measure_as(BODY_S, label) + GAP_SMALL > BESIDE {
        (0.0, ui.advance_as(BODY_S, 20.0), LINE_LEAST)
    } else {
        (BESIDE, 0.0, LINE_LEAST)
    };
    let room = if press.is_some() {
        ROW_CHEVRON_ROOM
    } else {
        0.0
    };
    let laid = laid(ui, address, w - ax - room);
    let natural = ay + laid.h.max(least);
    // A row that opens a code is a touch target tall, its text in its middle.
    let pad = if press.is_some() {
        ((TOUCH - natural) / 2.0).max(0.0)
    } else {
        0.0
    };
    let band = natural + 2.0 * pad;
    if let Some(a) = press {
        ui.press_box(x, y, w, band, a);
        ui.row_chevron(x + w, y, band, Role::OnSurfaceVariant);
    }
    if !label.is_empty() {
        ui.text_as(x, y + pad + 2.0, BODY_S, Role::OnSurfaceVariant, label);
    }
    match m.mark.and_then(|mark| grouped_mark(address, mark)) {
        None => ui.draw_wrapped((x + ax, y + pad + ay), Role::OnSurface, &laid),
        Some(mark) => draw_marked(ui, (x + ax, y + pad + ay), &laid, mark),
    }
    band
}

#[cfg(test)]
mod tests {
    use super::*;
    use faraday_atoms::ui::testing::{P, at_rest, canvas, canvas_sized};
    use faraday_atoms::{MotionStore, Theme};

    const ADDRESS: &str = "bc1q8c6fd6u20r6m5yq9zz4kw2pvf0xtaw8c6fd6u20r6m5y";

    /// Invariant: An address that opens its code takes a press over its whole row, a touch target tall at least, and an address that opens nothing takes none.
    /// Regression: A short address's row is only as tall as its text, a target too small to press, or a change address takes a press it does not act on.
    /// Owner: kit
    #[test]
    fn an_address_that_opens_its_code_is_a_touch_target_tall() {
        let drawn = |offered: Offered<P>| {
            let mut c = canvas(160);
            let mut store = MotionStore::new();
            let pointer = at_rest(None);
            let mut ui: Ui<'_, P> =
                Ui::new(&mut c, Theme::default(), 1.0, &mut store, &pointer, true);
            let m = AddressModel {
                label: Shown::plain("Receive 0"),
                address: Shown::plain(ADDRESS),
                mark: None,
            };
            let h = draw(&m, &mut ui, (16.0, 16.0, 320.0), &offered);
            (h, ui.touch, ui.finish().hits)
        };
        let (h, touch, hits) = drawn(Offered::Yes(P(1)));
        assert_eq!(hits.len(), 1);
        assert!(h >= touch, "{h} under {touch}");
        let (_, _, none) = drawn(Offered::No);
        assert!(none.is_empty());
    }

    /// Invariant: In its narrow form the first two groups and the last two are drawn in the full ink and the middle groups in the quieter one, and the row is as tall as its lines, none cut.
    /// Regression: The whole address drawn in one ink, the ends in the quieter one, or its middle cut to fit a narrow pane.
    /// Owner: kit
    #[test]
    fn the_narrow_form_inks_the_ends_in_full_and_the_middle_quieter() {
        let role = narrow_role();
        // The pixels of the form with the middle in `quiet`, the scale, the height, and the room
        // the first line's first two groups and the last line's last two take.
        let drawn = |quiet: bool| {
            let mut c = canvas_sized(160, (300, 120));
            let mut store = MotionStore::new();
            let pointer = at_rest(None);
            let (h, f, first_two, last_two, lines, line_h) = {
                let mut ui: Ui<'_, P> =
                    Ui::new(&mut c, Theme::default(), 1.0, &mut store, &pointer, true);
                let h = draw_narrow(ADDRESS, &mut ui, (0.0, 0.0, 40.0), narrow_inks(quiet));
                let text = whole(ADDRESS);
                let laid = ui.wrapped_as(role, text.as_str(), 40.0);
                let first = laid
                    .line(0)
                    .split(' ')
                    .take(2)
                    .collect::<Vec<_>>()
                    .join(" ");
                let last = laid.line(laid.line_count() - 1);
                let groups: Vec<&str> = last.split(' ').collect();
                let tail = groups[groups.len().saturating_sub(2)..].join(" ");
                let before = last.len() - tail.len();
                (
                    h,
                    ui.f,
                    ui.measure_as(role, &first),
                    ui.measure_as(role, &last[..before]),
                    laid.line_count(),
                    ui.line_as(role),
                )
            };
            (
                c.pixels().rgba.to_vec(),
                (h, f, first_two, last_two, lines, line_h),
            )
        };
        let (full, _) = drawn(false);
        let (quiet, (h, f, first_two, last_two, lines, line_h)) = drawn(true);
        assert_eq!(h, lines as f32 * line_h);
        assert!(
            lines >= 2,
            "{lines} lines, f {f}, first two {first_two}, line {line_h}"
        );
        let differs = |x: i32, y: i32| {
            let i = ((y * 300 + x) * 4) as usize;
            full[i..i + 4] != quiet[i..i + 4]
        };
        let (first_px, last_px) = ((first_two * f) as i32, (last_two * f) as i32);
        let line_px = (line_h * f) as i32;
        let last_top = (lines as i32 - 1) * line_px;
        let mut middle_differs = false;
        for y in 0..(lines as i32 * line_px) {
            for x in 0..300 {
                let in_first_two = y < line_px && x < first_px;
                let in_last_two = y >= last_top && x >= last_px;
                if differs(x, y) {
                    assert!(
                        !in_first_two && !in_last_two,
                        "an end group is quiet at {x},{y}"
                    );
                    middle_differs = true;
                }
            }
        }
        assert!(middle_differs, "the middle groups are in the same ink");
    }

    /// Invariant: An address with a marked part draws that part apart from the rest, wherever it lies, across a line break too; no mark draws as before.
    /// Regression: A found address's matching part was not marked, so the person could not see where in the address the search text lay (main 254930c64).
    /// Owner: kit
    #[test]
    fn a_marked_part_of_an_address_is_drawn_apart() {
        let drawn = |mark: Option<(usize, usize)>| {
            let mut c = canvas(160);
            let mut store = MotionStore::new();
            let pointer = at_rest(None);
            {
                let mut ui: Ui<'_, P> =
                    Ui::new(&mut c, Theme::default(), 1.0, &mut store, &pointer, true);
                let m = AddressModel {
                    label: Shown::plain(""),
                    address: Shown::plain(ADDRESS),
                    mark,
                };
                let _ = draw(&m, &mut ui, (0.0, 0.0, 160.0), &Offered::No);
            }
            c.pixels().rgba.to_vec()
        };
        let plain = drawn(None);
        let early = drawn(Some((2, 9)));
        let late = drawn(Some((30, 41)));
        // Across the break between two lines: the whole address marked.
        let whole = drawn(Some((0, ADDRESS.len())));
        assert_ne!(plain, early);
        assert_ne!(plain, late);
        assert_ne!(early, late);
        assert_ne!(plain, whole);
        // A range that is empty or past the address marks nothing.
        assert_eq!(plain, drawn(Some((5, 5))));
        assert_eq!(plain, drawn(Some((0, ADDRESS.len() + 1))));
    }

    /// Invariant: An address is grouped in fours by the molecule whether it comes raw or grouped, and a line breaks only between groups, every full line holding the same number of groups.
    /// Regression: A caller passes an ungrouped address and it wraps at arbitrary characters, or groups differ between callers.
    /// Owner: kit
    #[test]
    fn an_address_is_grouped_and_breaks_between_groups() {
        const RAW: &str = "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq";
        let grouped = faraday_atoms::grouped(RAW);
        assert_eq!(whole(RAW).as_str(), grouped.as_str());
        assert_eq!(whole(grouped.as_str()).as_str(), grouped.as_str());
        let mut c = canvas(160);
        let mut store = MotionStore::new();
        let pointer = at_rest(None);
        let mut ui: Ui<'_, P> = Ui::new(&mut c, Theme::default(), 1.0, &mut store, &pointer, true);
        let (g, sp) = (width_of(&ui, "bc1q"), width_of(&ui, " "));
        let w = 4.0 * g + 3.0 * sp + (g + sp) / 2.0;
        let text = whole(RAW);
        let laid = laid(&ui, text.as_str(), w);
        let counts: Vec<usize> = (0..laid.line_count())
            .map(|i| {
                let line = laid.line(i);
                assert!(
                    line.split(' ').all(|g| !g.is_empty() && g.len() <= 4),
                    "{line}"
                );
                line.split(' ').count()
            })
            .collect();
        assert_eq!(counts, [4, 4, 3]);
        let m = AddressModel {
            label: Shown::plain(""),
            address: Shown::plain(RAW),
            mark: None,
        };
        let h = draw(&m, &mut ui, (0.0, 0.0, w), &Offered::No);
        assert_eq!(h, laid.h);
    }
}
