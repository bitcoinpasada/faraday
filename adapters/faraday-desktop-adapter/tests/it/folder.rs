//! A folder standing for a stick (`FolderPlace`): its answers are the app's words and its reads
//! come in pieces. These tests were `faraday-files`' on `main`, over its `Dir`.

use faraday_desktop_adapter::FolderPlace;
use faraday_files::proto::PIECE;
use faraday_files::{Failed, Kind, MAX_READ, Place, read_part, read_whole};
use faraday_strings::EN;

fn folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("faraday-pieces-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Bytes that begin as KDBX 4 and are `len` long.
fn vault_of(len: usize) -> Vec<u8> {
    let mut b: Vec<u8> = (0..len).map(|i| (i % 251) as u8).collect();
    b[..8].copy_from_slice(&faraday_codec::vault_file::SIGNATURE);
    b[8..10].copy_from_slice(&0u16.to_le_bytes());
    b[10..12].copy_from_slice(&4u16.to_le_bytes());
    b
}

/// Invariant: A folder stick refuses in the app's own words, never the operating system's message.
/// Regression: A refusal passes the operating system's error text through to the screen.
/// Owner: adapter
///
/// A file that is not there, and a rename onto a name another file has.
#[test]
fn a_folder_refuses_in_the_apps_words() {
    let dir = std::env::temp_dir().join(format!("faraday-files-words-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.psbt"), b"a").unwrap();
    std::fs::write(dir.join("b.psbt"), b"b").unwrap();
    let mut place = FolderPlace(dir.clone());
    assert_eq!(
        place.read("gone.psbt", 1024).map_err(Failed::into_words),
        Err(faraday_text::Text::of(EN.fat_not_found))
    );
    assert_eq!(
        place.rename("a.psbt", "b.psbt").map_err(Failed::into_words),
        Err(faraday_text::Text::fill(
            EN.files_already_there,
            &["b.psbt"]
        ))
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: A folder stick refuses a file over the read's limit as too large, however it is read.
/// Regression: A way of reading skips the limit, or says the file is gone, so a long file is taken in or the person is told the wrong thing.
/// Owner: adapter
#[test]
fn a_folder_refuses_a_file_over_the_limit_as_too_large() {
    let dir = folder("limit");
    std::fs::write(dir.join("big.bin"), b"12345").unwrap();
    let mut place = FolderPlace(dir.clone());
    let read = place.read("big.bin", 4).map_err(|e| e.kind());
    assert_eq!(read, Err(Kind::TooLarge));
    let head = place.head("big.bin", 2, 4).map_err(|e| e.kind());
    assert_eq!(head, Err(Kind::TooLarge));
    let part = place.read_part("big.bin", 0, 2, 4).map_err(|e| e.kind());
    assert_eq!(part, Err(Kind::TooLarge));
    let _ = std::fs::remove_dir_all(dir);
}

/// Invariant: A vault longer than a frame is read from a folder stick in pieces and comes whole.
/// Regression: A vault longer than a frame is refused, or comes back cut at the frame's limit.
/// Owner: adapter
#[test]
fn a_vault_longer_than_a_frame_is_read_in_pieces_and_comes_whole() {
    let dir = folder("vault");
    let vault = vault_of(MAX_READ as usize + 5 * 1024 * 1024);
    std::fs::write(dir.join("big.kdbx"), &vault).unwrap();
    let mut place = FolderPlace(dir.clone());
    let mut got = Vec::new();
    loop {
        let (total, part) = read_part(&mut place, "big.kdbx", got.len() as u64, PIECE).unwrap();
        assert_eq!(total, vault.len() as u64);
        assert!(part.len() <= PIECE);
        got.extend_from_slice(&part);
        if got.len() as u64 >= total {
            break;
        }
    }
    assert!(got == vault, "the pieces are the file");
    assert!(read_whole(&mut place, "big.kdbx").unwrap() == vault);
    let _ = std::fs::remove_dir_all(dir);
}

/// Invariant: A file wiped from a folder stick is overwritten with zeros through its whole length before its name goes.
/// Regression: The wipe removes the name and leaves the bytes, or overwrites only the first block of them.
/// Owner: adapter
#[test]
fn a_wiped_file_is_zeroed_through_before_its_name_goes() {
    let dir = folder("wipe");
    std::fs::write(dir.join("seed.txt"), vec![7u8; 100_000]).unwrap();
    // A second name for the same bytes, which the wipe does not know.
    std::fs::hard_link(dir.join("seed.txt"), dir.join("witness")).unwrap();
    let mut place = FolderPlace(dir.clone());
    assert!(place.wipe("seed.txt").is_ok());
    assert!(!dir.join("seed.txt").exists());
    assert!(std::fs::read(dir.join("witness")).unwrap() == vec![0u8; 100_000]);
    let _ = std::fs::remove_dir_all(dir);
}
