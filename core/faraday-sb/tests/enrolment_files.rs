//! What the Outbox lets out as Secure Boot's files: the enrolment files and a signed image read
//! whole, and nothing that only starts like one.

use faraday_sb::{Policy, enrolment, make, pe};

/// Invariant: Each file Secure Boot's enrolment writes (`.cer`, `.esl`, `.auth`, both policies) reads as an enrolment file, and a private key, raw seed bytes, a certificate or a list with a key after it, and an empty file do not; a signed image reads as signed by its key, an unsigned one does not.
/// Regression: The Outbox let in as an enrolment file anything its reader could not name, so 32 raw seed bytes or a DER private key crossed a lock with no hold.
/// Owner: domain
#[test]
fn only_the_enrolment_files_and_a_signed_image_read_as_what_they_are() {
    const NOW: u64 = 1_791_000_000;
    let k = make(&[0x42; 32], "Golden", NOW).unwrap();
    let blind = || faraday_sb::rng::stream(&[0x43; 32], 0);
    for policy in [Policy::Windows, Policy::OwnKeysOnly] {
        for (name, bytes) in enrolment(&mut blind(), &k, policy, NOW).unwrap() {
            assert!(
                faraday_sb::efi::is_enrolment_file(&bytes),
                "{policy:?} {name} reads as an enrolment file"
            );
            let mut after = bytes.clone();
            after.extend_from_slice(&k.db.key);
            assert!(
                !faraday_sb::efi::is_enrolment_file(&after),
                "{policy:?} {name} with a private key after it is none"
            );
        }
    }
    for not in [
        k.pk.key.to_vec(),
        vec![7u8; 16],
        vec![7u8; 32],
        vec![7u8; 64],
        Vec::new(),
    ] {
        assert!(!faraday_sb::efi::is_enrolment_file(&not));
    }
    let tiny = include_bytes!("vectors/tiny.efi");
    let signed = pe::sign(&mut blind(), tiny, &k.db).unwrap();
    assert!(matches!(pe::signer(&signed), Ok(pe::Signer::By(c)) if c == k.db.cert));
    assert!(!matches!(pe::signer(tiny), Ok(pe::Signer::By(_))));
    let mut mz = b"MZ".to_vec();
    mz.extend_from_slice(b"KwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWn");
    assert!(pe::signer(&mz).is_err());
}
