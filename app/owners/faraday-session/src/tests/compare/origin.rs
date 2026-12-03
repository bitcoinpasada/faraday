use super::*;

/// Invariant: A key with no origin is never compared: a bare xpub, and a bare SLIP-132 key (a zpub) are each refused with the words that say the key has no fingerprint and path, a key with a fingerprint and no path is never matched (it differs, at the master), while the same key with its origin is compared (a zpub with its origin too).
/// Regression: The master path was written "m/", and a bare key was matched or differed by its bytes alone, taking the account's key for a key whose origin nobody had shown.
/// Owner: app
#[test]
fn a_key_with_no_origin_is_refused_and_with_its_origin_is_compared() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let a = account(&cx, "");
    let refused = Ok(Compared::Refused(Text::of(EN.create_scan_no_origin)));
    let mut run = |n: u32, text: &str| ask(&mut state, &cx, n, change(words(""), &a, text));

    let bare = a.xpub.to_string();
    assert_eq!(run(1, &bare), refused);
    let zpub = faraday_bip::slip132::encode_xpub(&a.xpub, ScriptType::NativeSegwit);
    assert_eq!(run(2, zpub.as_str()), refused);
    let no_path = format!("[{}]{}", a.fingerprint, a.xpub);
    assert!(matches!(
        run(3, &no_path),
        Ok(Compared::Differs(Some(_), false))
    ));

    // The same keys with their origin are compared, not refused.
    assert_eq!(
        run(4, &origin_key(a.fingerprint, &a.xpub)),
        Ok(Compared::Matches(None))
    );
    let zpub_origin = format!("[{}/84h/0h/0h]{}", a.fingerprint, zpub.as_str());
    assert_eq!(run(5, &zpub_origin), Ok(Compared::Matches(None)));
}
