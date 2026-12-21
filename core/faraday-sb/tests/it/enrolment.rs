//! What the Outbox lets out as Secure Boot's files: the enrolment files read whole, and nothing
//! that only starts like one.

use faraday_sb::efi::{CERT_X509, is_enrolment_file, signature_lists};
use faraday_sb::{Policy, enrolment, make};

use crate::{NOW, blind};

/// Invariant: Each file Secure Boot's enrolment writes (`.cer`, `.esl`, `.auth`) reads as an enrolment file, and a private key, raw seed bytes, an empty file, one of the files with a key after it and a list with a key in a certificate's place do not.
/// Regression: The Outbox let in as an enrolment file anything its reader could not name, so 32 raw seed bytes or a DER private key crossed a lock with no hold.
/// Owner: domain
#[test]
fn only_the_enrolment_files_read_as_enrolment_files() {
    let k = make(&[0x42; 32], "Golden", NOW).unwrap();
    for (name, bytes) in enrolment(&mut blind(), &k, Policy::Windows, NOW).unwrap() {
        assert!(is_enrolment_file(&bytes), "{name}");
        let after = [&bytes[..], &k.db.key].concat();
        assert!(!is_enrolment_file(&after), "{name} and a private key");
    }
    let list = signature_lists(&[(k.owner, &k.db.key)]);
    assert!(list.starts_with(&CERT_X509));
    for (what, bytes) in [
        ("a private key", &k.pk.key[..]),
        ("a seed", &[7; 32]),
        ("nothing", &[]),
        ("a list of a private key", &list),
    ] {
        assert!(!is_enrolment_file(bytes), "{what}");
    }
}
