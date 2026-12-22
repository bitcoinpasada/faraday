//! Which disks are Faraday sticks (`docs/STICK-IDENTITY.md` §5.1), on the
//! fixtures `faraday-grant`, the Starter and `stick-boot.sh` read too.

use faraday_boot::layout::{Span, is_card, is_stick, last_usable};

/// A 256 MB stick, in sectors.
const DISK: u64 = 524_288;

fn spans(parts: &[(u64, u64)]) -> Vec<Span> {
    parts
        .iter()
        .map(|&(start, size)| Span { start, size })
        .collect()
}

/// Invariant: A stick written with dd, its data partition 128 MiB, and one made for its size, its data partition running to the last usable sector, are both known as Faraday sticks.
/// Regression: The data partition's size is compared for equality, so a stick made for its size is not known, or its end is counted a sector off.
/// Owner: domain
#[test]
fn a_stick_written_with_dd_and_one_made_for_its_size_are_both_known() {
    let end = last_usable(DISK);
    assert!(is_stick(
        &spans(&[(2048, 131_072), (133_120, 262_144)]),
        end
    ));
    assert!(is_stick(
        &spans(&[(2048, 131_072), (133_120, end - 133_120 + 1)]),
        end
    ));
}

/// Invariant: A disk whose partitions are not a Faraday stick's (another count, a boot partition of another size, a data partition too small, elsewhere or past the last usable sector) is not one.
/// Regression: One of the places or sizes is no longer compared, so a person's own disk is taken for a Faraday stick.
/// Owner: domain
#[test]
fn another_layout_is_not_a_stick() {
    let end = last_usable(DISK);
    let to_the_end = end - 133_120 + 1;
    for (name, parts) in [
        (
            "data under 128 MiB",
            vec![(2048, 131_072), (133_120, 262_143)],
        ),
        (
            "data starting elsewhere",
            vec![(2048, 131_072), (135_168, 262_144)],
        ),
        (
            "data past the last usable sector",
            vec![(2048, 131_072), (133_120, to_the_end + 1)],
        ),
        (
            "a third partition",
            vec![(2048, 131_072), (133_120, 262_144), (400_000, 2048)],
        ),
        (
            "a boot partition of another size",
            vec![(2048, 133_120), (135_168, 262_144)],
        ),
        ("one partition", vec![(2048, 131_072)]),
    ] {
        assert!(!is_stick(&spans(&parts), end), "{name}");
    }
}

/// Invariant: A disk whose size could not be read is not a Faraday stick.
/// Regression: The last usable sector of a disk of no size wraps to a large number, so any end fits.
/// Owner: domain
#[test]
fn a_disk_whose_size_is_not_known_is_not_a_stick() {
    assert!(!is_stick(
        &spans(&[(2048, 131_072), (133_120, 262_144)]),
        last_usable(0)
    ));
}

/// Invariant: A Pi card is known by two partitions of the card's sizes, the second after the first, wherever they start; a card of any other layout is not one.
/// Regression: A size or the order is no longer compared, so a card image is given IDs at places that are not its own.
/// Owner: domain
#[test]
fn a_pi_card_is_known_by_its_sizes_and_no_other_layout_is_one() {
    let boot = (8192, 131_072);
    assert!(is_card(&spans(&[boot, (139_264, 262_144)])));
    for (name, parts) in [
        ("one partition", vec![boot]),
        (
            "a third partition",
            vec![boot, (139_264, 262_144), (401_408, 2048)],
        ),
        (
            "a boot partition of another size",
            vec![(8192, 98_304), (139_264, 262_144)],
        ),
        (
            "a data partition of another size",
            vec![boot, (139_264, 262_143)],
        ),
        (
            "a data partition in the boot one",
            vec![boot, (139_263, 262_144)],
        ),
        (
            "a boot partition over the table",
            vec![(0, 131_072), (139_264, 262_144)],
        ),
    ] {
        assert!(!is_card(&spans(&parts)), "{name}");
    }
}
