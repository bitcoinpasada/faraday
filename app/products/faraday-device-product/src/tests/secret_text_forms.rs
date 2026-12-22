//! A seed file another tool saved is found secret whatever text form it took: a byte-order mark,
//! UTF-16 of either order, Latin-1, capitals; bytes that read as no text take the hold as a
//! secret does; a plain note stays plain. SECURITY-MODEL, "What counts as secret text".

use faraday_strings::EN;

use super::{Kit, Run, files_press_visit, go_to};

/// BIP-39's published Spanish vector for the entropy `80` × 16, with its accent (`álbum`).
const SPANISH: &str =
    "lino admitir bolero abrir \u{e1}lbum dejar acelga aprender lino admitir bolero abogado";
/// BIP-39's published French vector for the entropy `80` × 16, with its accents.
const FRENCH: &str = "indexer acompte bolide abrasif agr\u{e9}able d\u{e9}dale abusif appuyer indexer acompte bolide abolir";
/// BIP-39's published English vector for the entropy `00` × 16.
const ENGLISH: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

/// `text` in Latin-1: each character one byte, which every character of it must fit.
fn latin1(text: &str) -> Vec<u8> {
    assert!(!text.is_ascii(), "the phrase has a letter beyond ASCII");
    text.chars()
        .map(|c| u8::try_from(u32::from(c)).expect("a Latin-1 character"))
        .collect()
}

/// `text` in UTF-16 with its byte-order mark, little-endian or big-endian.
fn utf16(text: &str, little: bool) -> Vec<u8> {
    let mut out = if little {
        vec![0xFF, 0xFE]
    } else {
        vec![0xFE, 0xFF]
    };
    for unit in text.encode_utf16() {
        out.extend(if little {
            unit.to_le_bytes()
        } else {
            unit.to_be_bytes()
        });
    }
    out
}

/// Each word with a capital first letter.
fn capitalised(text: &str) -> String {
    text.split(' ')
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect::<String>())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The product on the wide display with a stick holding the one file `name`, on Files, the file
/// copied in by the visit's Copy and the stick left in.
#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away"
)]
fn copied_from_a_stick(name: &str, body: &[u8]) -> (Run, Kit) {
    let dir = std::env::temp_dir().join(format!(
        "device-product-secret-text-forms-{name}-{}",
        std::process::id()
    ));
    let stick = dir.join("stick");
    std::fs::create_dir_all(&stick).expect("the kit folder");
    std::fs::write(stick.join(name), body).expect("the file");
    let kit = Kit(dir);
    let mut run = Run::start_kit(&kit.0, 1280, 800, 160);
    run.watch_text();
    go_to(
        &mut run,
        faraday_device::Page::FILES,
        faraday_home::Place::Files,
    );
    run.rest();
    run.touch_where(files_press_visit(|p| {
        matches!(p, faraday_stick_visit::Press::Copy(_))
    }));
    run.rest();
    (run, kit)
}

/// Whether the visit says `name` reads as a secret and was not copied.
fn not_copied(run: &Run, name: &str) -> bool {
    let line = faraday_text::Text::fill(EN.storage_event_seed_not_copied, &[name]);
    run.texts().join(" ").contains(line.as_str())
}

/// Whether In Faraday lists the one file the stick held, brought in.
fn brought_in(run: &Run) -> bool {
    run.texts()
        .iter()
        .any(|t| t.starts_with(EN.medium_from_the_stick) && t.ends_with(" · 1"))
}

/// Invariant: Copy from a stick finds seed files in Latin-1 (Spanish, French, capitalised), in UTF-16 of either order with a byte-order mark, in UTF-8 with a byte-order mark and in capitals, and a file of bytes that read as no text, each a secret it does not copy in unasked; plain notes, in UTF-8 and in Latin-1, are copied in as plain files.
/// Regression: Only lower-case UTF-8 was read for seed words, so these seed files read as plain text and came in, and could leave again, with no secret mark.
/// Owner: app
#[test]
fn seed_files_in_any_text_form_and_unreadable_bytes_are_secret_and_notes_stay_plain() {
    let secrets: Vec<(&str, Vec<u8>)> = vec![
        ("semilla.txt", latin1(SPANISH)),
        ("mots.txt", latin1(FRENCH)),
        ("semilla-caps.txt", latin1(&capitalised(SPANISH))),
        ("le.txt", utf16(ENGLISH, true)),
        ("be.txt", utf16(ENGLISH, false)),
        (
            "bom.txt",
            [b"\xEF\xBB\xBF".as_slice(), ENGLISH.as_bytes()].concat(),
        ),
        ("caps.txt", capitalised(ENGLISH).into_bytes()),
        (
            "blob.bin",
            vec![0x00, 0x01, 0x02, 0x03, 0x80, 0x81, 0xFE, 0x7F],
        ),
    ];
    let plain: Vec<(&str, Vec<u8>)> = vec![
        ("notes.txt", b"Buy bread and milk.\n".to_vec()),
        ("cafe.txt", latin1("Caf\u{e9} cr\u{e8}me, deux sucres.\n")),
    ];
    for (name, body) in &secrets {
        let (run, _kit) = copied_from_a_stick(name, body);
        assert!(
            not_copied(&run, name) && !brought_in(&run),
            "{name} reads as a secret: {:?}",
            run.texts()
        );
    }
    for (name, body) in &plain {
        let (run, _kit) = copied_from_a_stick(name, body);
        assert!(
            !not_copied(&run, name) && brought_in(&run),
            "{name} is a plain note: {:?}",
            run.texts()
        );
    }
}
