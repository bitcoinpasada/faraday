//! What Faraday's Secure Boot files are, judged by other tools
//! (`docs/FLOWS.md` "Secure Boot"): `openssl` reads the certificates and verifies the
//! PKCS #7 signature in each `.auth` update; `sbverify` (sbsigntool)
//! verifies a signed image against the db certificate; `certtool` (GnuTLS) reads every
//! certificate made; `pesigcheck` (pesign, over NSS) verifies the
//! real signed binaries of `tools/reference/signed-efi/`, whose signer and
//! image hash `pesign` names too; python3-pefile reads the checksum and
//! certificate-table entry of an image. `openssl` and `sbverify` (also as
//! `FARADAY_SBVERIFY`) not on PATH fail the test. The judges added after them (`certtool`,
//! `pesign`, python3-pefile) skip, and say so, under plain `just`, and fail under `just
//! crosscheck`, which sets `FARADAY_JUDGES_REQUIRED` (docs/DEVELOPING.md names the packages).

use std::path::{Path, PathBuf};
use std::process::Command;

use faraday_sb::{Check, Keys, Policy, efi, enrolment, make, pe};
use sha2::{Digest, Sha256};

use crate::{
    CERT, COFF, NOW, OPT, OSSLSIGNCODE, SBSIGN, SECTION, TINY, blind, pair, pem, put32, run,
    sbverify_takes, scratch, tlv,
};

fn keys() -> Keys {
    make(&[0x42; 32], "Test", NOW).unwrap()
}

/// The DER encoding of signedData, id-signedData (1.2.840.113549.1.7.2).
const SIGNED_DATA_OID: [u8; 11] = [
    0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x07, 0x02,
];

/// Whether an outside judge this file added after openssl and sbverify is
/// installed (ESTABLISHED §9.2, rule 4): its tests skip with a note under
/// plain `just` and fail without it under `just crosscheck`.
fn judge_present(name: &str, cmd: &str, args: &[&str]) -> bool {
    let ok = Command::new(cmd)
        .args(args)
        .output()
        .is_ok_and(|o| o.status.success());
    if !ok {
        faraday_test_support::skip("JUDGES", &format!("{name} is not installed"));
    }
    ok
}

/// Invariant: Microsoft's KEK and db certificates Faraday carries hash to the SHA-256 recorded for each and name the common name recorded.
/// Regression: A carried Microsoft certificate is replaced or cut, so enrolment lists another certificate than the one firmware vendors ship.
/// Owner: domain
#[test]
fn microsoft_certificates_are_what_was_recorded() {
    for m in faraday_sb::MICROSOFT {
        let got: String = Sha256::digest(m.der)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(got, m.sha256, "{}", m.name);
        assert_eq!(faraday_sb::common_name(m.der).as_deref(), Some(m.name));
    }
}

/// Invariant: openssl reads every certificate made and verifies the PKCS7 signature of each `.auth` update over the bytes firmware hashes.
/// Regression: An `.auth` file signs other bytes than the name, vendor, attributes, time and list firmware hashes, so firmware refuses the update.
/// Owner: domain
#[test]
fn openssl_verifies_the_certificates_and_the_auth_signatures() {
    let dir = scratch("openssl");
    let k = keys();
    let pk = pem(&dir, "pk", &k.pk.cert);
    let kek = pem(&dir, "kek", &k.kek.cert);
    for c in [&pk, &kek] {
        let (ok, said) = run("openssl", &["verify", "-check_ss_sig", "-CAfile", c, c]);
        assert!(ok, "{said}");
    }
    let files = enrolment(&mut blind(), &k, Policy::Windows, NOW).unwrap();
    for (name, vendor, signer) in [
        ("PK", efi::GLOBAL_VARIABLE, &pk),
        ("KEK", efi::GLOBAL_VARIABLE, &pk),
        ("db", efi::IMAGE_SECURITY_DATABASE, &kek),
    ] {
        let auth = &files
            .iter()
            .find(|(n, _)| *n == format!("{name}.auth"))
            .unwrap()
            .1;
        let esl = &files
            .iter()
            .find(|(n, _)| *n == format!("{name}.esl"))
            .unwrap()
            .1;
        let len = u32::from_le_bytes(auth[16..20].try_into().unwrap()) as usize;
        let signed_data = &auth[16 + 24..16 + len];
        assert_eq!(&auth[16 + len..], esl.as_slice());
        // What the firmware hashes: name, vendor, attributes, time, data.
        let mut content: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
        content.extend_from_slice(&vendor);
        content.extend_from_slice(&0x27u32.to_le_bytes());
        content.extend_from_slice(&auth[..16]);
        content.extend_from_slice(esl);
        // openssl reads a ContentInfo around the SignedData: wrapped here
        // around the .auth's own bytes, not re-encoded by Faraday's code.
        let wrapped = tlv(
            0x30,
            &[SIGNED_DATA_OID.to_vec(), tlv(0xa0, signed_data)].concat(),
        );
        let sig = dir.join(format!("{name}.p7"));
        let data = dir.join(format!("{name}.bin"));
        std::fs::write(&sig, &wrapped).unwrap();
        std::fs::write(&data, &content).unwrap();
        let out = dir.join("out");
        let (ok, said) = run(
            "openssl",
            &[
                "cms",
                "-verify",
                "-binary",
                "-inform",
                "DER",
                "-in",
                sig.to_str().unwrap(),
                "-content",
                data.to_str().unwrap(),
                "-CAfile",
                signer,
                "-purpose",
                "any",
                "-out",
                out.to_str().unwrap(),
            ],
        );
        assert!(ok, "{name}.auth:\n{said}");
    }
}

/// [`TINY`] as a PE32 image, for a 32-bit PC: its optional header is 16 bytes shorter, and what
/// follows its first fields lies elsewhere.
pub fn tiny32() -> Vec<u8> {
    let mut image = TINY.to_vec();
    let section = image[SECTION..SECTION + 40].to_vec();
    image[COFF..COFF + 2].copy_from_slice(&0x014cu16.to_le_bytes());
    image[COFF + 16..COFF + 18].copy_from_slice(&224u16.to_le_bytes());
    image[OPT..OPT + 2].copy_from_slice(&0x10bu16.to_le_bytes());
    image[OPT + 72..0x200].fill(0);
    put32(&mut image, OPT + 92, 16); // NumberOfRvaAndSizes
    image[OPT + 224..OPT + 264].copy_from_slice(&section);
    image
}

/// [`TINY`] with a second section, whose entry comes after the first one's and whose bytes
/// before them.
fn sections_out_of_order() -> Vec<u8> {
    let mut image = TINY.to_vec();
    image.resize(0x600, 0x22);
    image[COFF + 2] = 2;
    let section = image[SECTION..SECTION + 40].to_vec();
    image[SECTION + 40..SECTION + 80].copy_from_slice(&section);
    put32(&mut image, SECTION + 20, 0x400);
    put32(&mut image, SECTION + 40 + 12, 0x2000); // VirtualAddress
    put32(&mut image, OPT + 56, 0x3000); // SizeOfImage
    image
}

/// Invariant: An image signed here, 64-bit or 32-bit, its sections in any order, bytes after them or not, is one sbverify takes and Check calls valid, with the image hash it had unsigned; with a byte of its code changed neither does.
/// Regression: The image hash leaves out or takes twice what firmware hashes in one of those layouts, so a boot program signed here does not start.
/// Owner: domain
#[test]
fn a_signed_image_checks_and_an_altered_one_does_not() {
    let db = pair(1);
    let padded = [TINY, &[0x11, 0x22, 0x33]].concat();
    for (name, image) in [
        ("pe32plus", TINY.to_vec()),
        ("pe32", tiny32()),
        ("order", sections_out_of_order()),
        ("padded", padded),
    ] {
        assert_eq!(pe::check(&image, &db.cert), Ok(Check::Unsigned), "{name}");
        let signed = pe::sign(&mut blind(), &image, &db).unwrap();
        assert_eq!(pe::check(&signed, &db.cert), Ok(Check::Valid), "{name}");
        assert!(sbverify_takes(name, &signed, &db.cert), "{name}");
        assert_eq!(
            pe::image_hash(&signed),
            pe::hash_as_signed(&image),
            "{name}"
        );
        let mut altered = signed;
        altered[0x200] ^= 1;
        assert_eq!(pe::check(&altered, &db.cert), Ok(Check::Altered), "{name}");
        assert!(!sbverify_takes(name, &altered, &db.cert), "{name}");
    }
}

/// Invariant: Signing an image that is signed replaces its signature: the file is no longer, and its signer is the new key's certificate, not the old one's.
/// Regression: Signing appends a second signature after the first, and firmware and Check judge the old one.
/// Owner: domain
#[test]
fn signing_again_replaces_the_signature() {
    let (first, second) = (pair(1), pair(2));
    let signed = pe::sign(&mut blind(), TINY, &first).unwrap();
    assert_eq!(pe::signer(&signed), Ok(pe::Signer::By(first.cert.clone())));
    let again = pe::sign(&mut blind(), &signed, &second).unwrap();
    assert_eq!(again.len(), signed.len());
    assert_eq!(pe::signer(&again), Ok(pe::Signer::By(second.cert)));
    assert_eq!(pe::check(&again, &first.cert), Ok(Check::OtherSigner));
}

/// Invariant: Images that sbsign and osslsigncode signed are read as theirs: the unsigned program's image hash, the signer named, the signature valid, and moved onto the unsigned bytes it gives the same file.
/// Regression: Faraday's reading of a signed image only works on the layout its own signer writes.
/// Owner: domain
///
/// `tests/vectors/make.sh` made them, under a test key whose certificate is `cert.der`.
#[test]
fn images_signed_by_sbsign_and_osslsigncode_are_read_and_their_signer_named() {
    for (tool, signed) in [("sbsign", SBSIGN), ("osslsigncode", OSSLSIGNCODE)] {
        assert_eq!(pe::image_hash(signed), pe::hash_as_signed(TINY), "{tool}");
        assert_eq!(pe::check(signed, CERT), Ok(Check::Valid), "{tool}");
        assert_eq!(
            pe::signer(signed),
            Ok(pe::Signer::By(CERT.to_vec())),
            "{tool}"
        );
        assert_eq!(pe::transplant(TINY, signed), Ok(signed.to_vec()), "{tool}");
    }
}

/// Invariant: The key generator's first bytes are RFC 8439's ChaCha20 keystream of test vector A.1, and one seed gives different streams for different names.
/// Regression: The generator's stream drifts from ChaCha20, or two keys of one seed are drawn from one stream.
/// Owner: domain
///
/// Appendix A.1, test vector 1: an all-zero key, counter 0 and a zero nonce.
#[test]
fn the_generator_gives_the_keystream_of_rfc_8439() {
    use rand_core::TryRng;
    let mut ours = [0u8; 64];
    faraday_sb::rng::stream(&[0; 32], 0)
        .try_fill_bytes(&mut ours)
        .unwrap();
    let expected = [
        0x76u8, 0xb8, 0xe0, 0xad, 0xa0, 0xf1, 0x3d, 0x90, 0x40, 0x5d, 0x6a, 0xe5, 0x53, 0x86, 0xbd,
        0x28, 0xbd, 0xd2, 0x19, 0xb8, 0xa0, 0x8d, 0xed, 0x1a, 0xa8, 0x36, 0xef, 0xcc, 0x8b, 0x77,
        0x0d, 0xc7, 0xda, 0x41, 0x59, 0x7c, 0x51, 0x57, 0x48, 0x8d, 0x77, 0x24, 0xe0, 0x3f, 0xb8,
        0xd8, 0x4a, 0x37, 0x6a, 0x43, 0xb8, 0xf4, 0x15, 0x18, 0xa1, 0x1c, 0xc3, 0x87, 0xb6, 0x69,
        0xb2, 0xee, 0x65, 0x86,
    ];
    assert_eq!(ours, expected);
    let seed: [u8; 32] = core::array::from_fn(|i| i as u8);
    let mut one = [0u8; 32];
    let mut two = [0u8; 32];
    faraday_sb::rng::stream(&seed, 1)
        .try_fill_bytes(&mut one)
        .unwrap();
    faraday_sb::rng::stream(&seed, 2)
        .try_fill_bytes(&mut two)
        .unwrap();
    assert_ne!(one, two);
}

/// Invariant: openssl's key check accepts a Secure Boot private key as it is kept: p and q prime, n their product and d the inverse of e.
/// Regression: A key is assembled from parts that do not form a valid RSA key.
/// Owner: domain
#[test]
fn openssl_checks_a_private_key_made() {
    let dir = scratch("pkey");
    let path = dir.join("key.der");
    std::fs::write(&path, &pair(1).key[..]).unwrap();
    let path = path.to_str().unwrap();
    let (ok, said) = run(
        "openssl",
        &["pkey", "-inform", "DER", "-in", path, "-check", "-noout"],
    );
    assert!(ok && said.contains("valid"), "{said}");
}

/// Invariant: GnuTLS's certtool reads each of an owner's three certificates as a CA's that may sign, under RSA-SHA256, and named for the owner and what it is for.
/// Regression: The certificate loses the extension some firmware wants of a PK or KEK, or the three are named alike, so the person enrols one in another's place.
/// Owner: domain
#[test]
fn certtool_reads_every_certificate_made() {
    if !judge_present("certtool (gnutls-bin)", "certtool", &["--version"]) {
        return;
    }
    let dir = scratch("certtool");
    let k = keys();
    for (name, pair) in [("PK", &k.pk), ("KEK", &k.kek), ("db", &k.db)] {
        let path = dir.join(format!("{name}.der"));
        std::fs::write(&path, &pair.cert).unwrap();
        let (ok, said) = run(
            "certtool",
            &["-i", "--inder", "--infile", path.to_str().unwrap()],
        );
        assert!(ok, "certtool {name}:\n{said}");
        for wanted in [
            &format!("Subject: CN=Test {name}\n"),
            "RSA-SHA256",
            "Certificate Authority (CA): TRUE",
            "Certificate signing.",
        ] {
            assert!(said.contains(wanted), "{name}, {wanted}:\n{said}");
        }
    }
}

/// Two binaries as a distribution ships them (Ubuntu's shim-signed
/// 1.59+15.8-0ubuntu2, `tools/reference/signed-efi/README.md`): signed by
/// Microsoft and by Canonical.
const REAL: [(&str, &str); 2] = [
    ("shimx64.efi", "Microsoft Windows UEFI Driver Publisher"),
    ("fbx64.efi", "Canonical Ltd. Secure Boot Signing (2022 v1)"),
];

fn real_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/reference/signed-efi")
        .join(name)
}

/// Invariant: Shim binaries a distribution ships, signed by Microsoft and by Canonical, check as valid under the certificate Faraday names, which pesign names too, with pesign's image hash.
/// Regression: Real signed binaries, with their certificate chains and padding, are read otherwise than pesign reads them.
/// Owner: domain
#[test]
fn real_signed_binaries_are_read_and_their_signer_named_as_pesign_names_it() {
    if !judge_present("pesign", "pesign", &["--help"]) {
        return;
    }
    let dir = scratch("real");
    for (name, signer) in REAL {
        let path = real_path(name);
        let image = std::fs::read(&path).unwrap();
        let pe::Signer::By(cert) = pe::signer(&image).unwrap() else {
            panic!("{name}: Faraday does not read its signature");
        };
        assert_eq!(
            faraday_sb::common_name(&cert).as_deref(),
            Some(signer),
            "{name}"
        );
        assert_eq!(pe::check(&image, &cert).unwrap(), Check::Valid, "{name}");
        let (ok, said) = run("pesign", &["-S", "-i", path.to_str().unwrap()]);
        assert!(ok, "{said}");
        let line = format!("The signer's common name is {signer}");
        assert!(said.lines().any(|l| l == line), "{name}:\n{said}");
        // The image hash pesign works out is Faraday's.
        let (ok, said) = run("pesign", &["-h", "-i", path.to_str().unwrap()]);
        assert!(ok, "{said}");
        let hash: String = pe::image_hash(&image)
            .unwrap()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(
            said.split_whitespace().next(),
            Some(hash.as_str()),
            "{name}"
        );
        // pesigcheck accepts it under the certificate Faraday named.
        let der = dir.join(format!("{name}.cert.der"));
        std::fs::write(&der, &cert).unwrap();
        let (ok, said) = run(
            "pesigcheck",
            &[
                "-n",
                "1",
                "-c",
                der.to_str().unwrap(),
                "-i",
                path.to_str().unwrap(),
            ],
        );
        assert!(ok, "pesigcheck {name}:\n{said}");
    }
}

/// An image's checksum field, certificate-table entry and the checksum
/// pefile works out for it, as pefile reads them.
fn pefile_fields(path: &Path) -> (u32, u32, u32, u32) {
    let (ok, said) = run(
        "python3",
        &[
            "-I",
            "-c",
            "import sys, pefile\n\
             pe = pefile.PE(sys.argv[1])\n\
             d = pe.OPTIONAL_HEADER.DATA_DIRECTORY[4]\n\
             print(pe.OPTIONAL_HEADER.CheckSum, d.VirtualAddress, d.Size, pe.generate_checksum())",
            path.to_str().unwrap(),
        ],
    );
    assert!(ok, "python3-pefile:\n{said}");
    let n: Vec<u32> = said
        .split_whitespace()
        .map(|w| w.parse().unwrap())
        .collect();
    (n[0], n[1], n[2], n[3])
}

/// Invariant: pefile finds the certificate table where Faraday's signing put it, after the image and running to the end of the file, and a moved signature's checksum is the one pefile works out.
/// Regression: Signing places the table where firmware does not look, or a moved signature leaves the release's checksum, which is the unsigned file's.
/// Owner: domain
#[test]
fn pefile_finds_the_certificate_table_where_faraday_put_it_and_the_moved_checksum_is_right() {
    if !judge_present("python3-pefile", "python3", &["-c", "import pefile"]) {
        return;
    }
    let dir = scratch("pefile");
    let path = dir.join("image.efi");
    let signed = pe::sign(&mut blind(), TINY, &pair(1)).unwrap();
    std::fs::write(&path, &signed).unwrap();
    let (_, at, size, _) = pefile_fields(&path);
    assert_eq!(at as usize, TINY.len());
    assert_eq!(at as usize + size as usize, signed.len());
    std::fs::write(&path, pe::transplant(TINY, SBSIGN).unwrap()).unwrap();
    let (sum, _, _, worked_out) = pefile_fields(&path);
    assert_eq!(sum, worked_out);
}
