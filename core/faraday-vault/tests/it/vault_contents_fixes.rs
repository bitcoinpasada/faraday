//! Inside a vault: the name a vault's key file is put under (`docs/VAULT.md`), however many
//! numbered names other files already have.

/// Whether a file of Files or the Outbox already has `name`: the key file of `keyed.kdbx` and
/// every numbered one from 2 to 100, in any case.
fn first_hundred_held(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name == "keyed.keyx" || (2..=100).any(|n| name == format!("keyed-{n}.keyx"))
}

/// Invariant: a vault's key file is put under a name no file already has, numbered past the hundredth where every lower name is held.
/// Regression: the numbering stopped at the hundredth and handed out `{stem}-100.keyx` though a file already had it (main 5258e5b1e)
/// Owner: domain
#[test]
fn a_key_file_is_numbered_past_the_hundredth_to_a_free_name() {
    let name = faraday_vault::file::free_keyx("keyed.kdbx", first_hundred_held);
    assert!(!first_hundred_held(name.as_str()));
    assert_eq!(name.as_str(), "keyed-101.keyx");
}
