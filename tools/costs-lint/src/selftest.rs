//! `crypto-inventory --self-test`: the inventory over a small fixture
//! crate written to a temporary directory, as `tools/lint-guide.py
//! --self-test` does for the guide lint. It shows each rule of
//! `docs/CRYPTO-LEARN.md` §4.2 flagging what it should and nothing else,
//! the closure's input, the test functions and the call sites.
//! Standard library only.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt::Debug;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::inventory::{self, Inventory};

#[derive(Default)]
struct Checks {
    run: usize,
    failed: Vec<String>,
}

impl Checks {
    fn ok(&mut self, what: &str, cond: bool) {
        self.run += 1;
        if !cond {
            self.failed.push(what.to_string());
        }
    }

    fn eq<T: PartialEq + Debug>(&mut self, what: &str, got: T, want: T) {
        self.run += 1;
        if got != want {
            self.failed
                .push(format!("{what}: got {got:?}, wanted {want:?}"));
        }
    }
}

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Err(e) = fs::write(&path, text) {
        eprintln!("crypto-inventory: cannot write {}: {e}", path.display());
    }
}

fn manifest(name: &str, deps: &[&str]) -> String {
    let mut s = format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n\n[dependencies]\n");
    for d in deps {
        s.push_str(&format!("{d} = \"1\"\n"));
    }
    s.push_str("\n[dev-dependencies]\nbitcoin = \"1\"\n");
    s
}

// -------------------------------------------------------------------- rules

const CRYPTO_LIB: &str = r"
pub mod work {
    pub struct Compute;
}
pub struct Secret;
pub fn sha256(data: &[u8]) -> [u8; 32] {
    sha2::Sha256::digest(data).into()
}
";

const BIP_LIB: &str = r#"
use faraday_crypto::work::Compute;
use faraday_crypto::Secret;
use sha2::{Digest, Sha256};

pub use sha2;

mod inner;

pub fn token_only(_c: &Compute) -> u8 { 0 }
pub fn secret_only(_s: Secret) {}
pub fn alias_hash(data: &[u8]) -> Vec<u8> {
    let mut h = Sha256::new();
    h.update(data);
    h.finalize().to_vec()
}
pub fn full_path_hash(data: &[u8]) {
    let _ = sha2::Sha512::digest(data);
}
pub fn macro_hash(data: &[u8]) -> bool {
    assert!(sha2::Sha256::digest(data).len() == 32);
    true
}
pub fn via_crypto(data: &[u8]) -> [u8; 32] {
    faraday_crypto::sha256(data)
}
pub fn token_and_hash(_c: &Compute) {
    let _ = Sha256::new();
}
pub fn wrapper(d: &[u8]) -> usize {
    Helper::run(d).len()
}
pub fn method_wrapper(h: &Helper) -> usize {
    h.run_method().len()
}
pub fn path_wrapper(d: &[u8]) -> usize {
    inner::deep(d)
}
fn private_wrapper(d: &[u8]) -> usize {
    alias_hash(d).len()
}
pub fn plain() -> u8 { 1 }
pub fn local_shadow(alias_hash: u8) -> u8 { alias_hash }
pub fn param_call(alias_hash: &dyn Fn(&[u8]) -> usize) -> usize { alias_hash(&[]) }
pub fn shadow_call(data: &[u8]) -> usize {
    let alias_hash = alias_hash(data);
    alias_hash.len()
}
pub enum Reveal { A }
pub fn reveal_elsewhere(_w: Reveal) {}

pub struct Helper;
impl Helper {
    fn run(d: &[u8]) -> Vec<u8> { alias_hash(d) }
    pub fn run_method(&self) -> Vec<u8> { Self::run(&[]) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn passes() {}
    #[test]
    #[ignore]
    fn slow() {}
    fn helper_in_tests(_c: &Compute) {
        let _ = Sha256::new();
    }
}

#[cfg(feature = "testkit")]
pub mod testkit {
    pub fn kit_hash(_c: &Compute) {
        let _ = Sha256::new();
    }
}

#[cfg(any(test, feature = "testkit"))]
pub fn kit_or_test_hash(_c: &Compute) {
    let _ = Sha256::new();
}
"#;

const BIP_INNER: &str = r"
pub fn deep(d: &[u8]) -> usize { crate::alias_hash(d).len() }
";

const KEYS_LIB: &str = r"
pub enum Reveal { A }
pub struct Revealed;
pub struct Held<T>(pub T);
pub struct Keys;
impl Keys {
    pub fn takes_reveal(&self, _w: Reveal) {}
    pub fn returns_held(&self) -> Option<Held<u8>> { None }
    pub fn lend(&self) -> Revealed { Revealed }
    pub fn nothing(&self) {}
}
fn private_reveal(_w: Reveal) {}
pub fn hash_it(d: &[u8]) -> [u8; 32] { faraday_crypto::sha256(d) }
pub fn uses_reveal(k: &Keys) { k.takes_reveal(Reveal::A) }
";

const CORE_LIB: &str = r"
use faraday_crypto::work::Compute;
use faraday_keys::Keys;

mod other;

pub fn passes(_c: &Compute) {}
fn hashes_here() { let _ = sha2::Sha256::new(); }
pub fn wraps() { hashes_here() }
pub fn screen_path() { let _ = faraday_keys::hash_it(&[]); }
pub fn screen_bip() { let _ = fx_bip::alias_hash(&[]); }
pub fn screen_type(k: &Keys) { Keys::takes_reveal(k, faraday_keys::Reveal::A) }
pub fn screen_method(k: &Keys) { let _ = k.returns_held(); k.nothing(); }
";

const PLAIN_LIB: &str = r"
use faraday_crypto::work::Compute;
pub fn takes(_c: &Compute) {}
#[test]
fn plain_test() {}
";

/// A crate with no primitive dependency, over `fx-bip`'s re-export.
const VIA_LIB: &str = r"
mod far;
mod loose;
mod m1;
mod m2;
mod g1;
mod g2;
mod pts;

pub fn uses_pts(p: &pts::Pts) -> u8 { p.at() }
pub fn picks() -> u8 { m1::shared() }

pub fn reexport_hash() { let _ = fx_bip::sha2::Sha256::new(); }
pub fn plain_call() -> usize { fx_bip::alias_hash(&[]).len() }
pub fn typed_caller(f: &far::Far) -> u8 { f.go() }
pub fn typed_std(f: &far::Far) { f.collect() }
pub fn plain_root() -> u8 { plain_helper() }
fn plain_helper() -> u8 { 2 }
";

const VIA_LOOSE: &str = r"
pub fn untyped_caller(x: u8) -> u8 { x.go() }
pub fn untyped_flagged(x: u8) { x.dig() }
pub fn std_named(x: u8) { x.collect() }
pub fn unnamed_at(x: u8) -> u8 { x.at() }
";

const VIA_M1: &str = "pub fn shared() -> u8 { 1 }\n";
const VIA_M2: &str = "pub fn shared() -> u8 { 2 }\n";

/// Two modules each with a free `gf_mul`; the child of the first imports
/// its parent's through `use super::gf_mul`.
const VIA_G1: &str = "mod sub;\npub fn gf_mul() -> u8 { 1 }\n";
const VIA_G1_SUB: &str = "use super::gf_mul;\npub fn sub_call() -> u8 { gf_mul() }\n";
const VIA_G2: &str = "pub fn gf_mul() -> u8 { 2 }\n";

/// A private type whose `at` reaches a hash through a helper.
const VIA_PTS: &str = r"
pub struct Pts;
impl Pts {
    fn at(&self) -> u8 { hashed() }
}
fn hashed() -> u8 { let _ = sha2::Sha256::new(); 0 }
";

const VIA_FAR: &str = r"
pub struct Far;
impl Far {
    pub fn go(&self) -> u8 { 1 }
    pub fn dig(&self) { let _ = sha2::Sha256::new(); }
    pub fn collect(&self) { let _ = sha2::Sha256::new(); }
    pub fn own(&self) -> u8 { self.go() }
}
";

fn write_fixture(root: &Path) {
    write(
        root,
        "core/faraday-crypto/Cargo.toml",
        &manifest("faraday-crypto", &["sha2"]),
    );
    write(root, "core/faraday-crypto/src/lib.rs", CRYPTO_LIB);
    write(
        root,
        "core/fx-bip/Cargo.toml",
        &manifest("fx-bip", &["sha2", "faraday-crypto"]),
    );
    write(root, "core/fx-bip/src/lib.rs", BIP_LIB);
    write(root, "core/fx-bip/src/inner.rs", BIP_INNER);
    write(
        root,
        "core/faraday-keys/Cargo.toml",
        &manifest("faraday-keys", &["faraday-crypto"]),
    );
    write(root, "core/faraday-keys/src/lib.rs", KEYS_LIB);
    write(
        root,
        "app/faraday-core/Cargo.toml",
        &manifest("faraday-core", &["faraday-crypto"]),
    );
    write(root, "app/faraday-core/src/lib.rs", CORE_LIB);
    // A method call in a file that names no type of that name: no site.
    write(
        root,
        "app/faraday-core/src/other.rs",
        "pub fn unnamed(x: u8) { let _ = x.lend(); }\n",
    );
    write(
        root,
        "kit/fx-via/Cargo.toml",
        &manifest("fx-via", &["fx-bip"]),
    );
    write(root, "kit/fx-via/src/lib.rs", VIA_LIB);
    write(root, "kit/fx-via/src/far.rs", VIA_FAR);
    write(root, "kit/fx-via/src/loose.rs", VIA_LOOSE);
    write(root, "kit/fx-via/src/m1.rs", VIA_M1);
    write(root, "kit/fx-via/src/m2.rs", VIA_M2);
    write(root, "kit/fx-via/src/g1.rs", VIA_G1);
    write(root, "kit/fx-via/src/g1/sub.rs", VIA_G1_SUB);
    write(root, "kit/fx-via/src/g2.rs", VIA_G2);
    write(root, "kit/fx-via/src/pts.rs", VIA_PTS);
    write(
        root,
        "roots/snapshot/Cargo.toml",
        &manifest("faraday-snapshot", &["faraday-crypto"]),
    );
    write(
        root,
        "roots/snapshot/src/lib.rs",
        "pub fn snapshot_hash(d: &[u8]) -> [u8; 32] { faraday_crypto::sha256(d) }\n",
    );
    write(
        root,
        "kit/faraday-plain/Cargo.toml",
        &manifest("faraday-plain", &[]),
    );
    write(root, "kit/faraday-plain/src/lib.rs", PLAIN_LIB);
    write(
        root,
        "kit/faraday-plain/tests/it.rs",
        "#[test]\nfn integration() {}\n",
    );
}

fn rules_by_id(inv: &Inventory) -> BTreeMap<String, Vec<u8>> {
    (0..inv.funcs.len())
        .filter(|&i| !inv.funcs[i].rules.is_empty())
        .map(|i| (inv.id(i), inv.funcs[i].rules.iter().copied().collect()))
        .collect()
}

fn expected_rules() -> BTreeMap<String, Vec<u8>> {
    let bip = "core/fx-bip/src/lib.rs";
    let keys = "core/faraday-keys/src/lib.rs";
    let want: Vec<(String, Vec<u8>)> = vec![
        ("core/faraday-crypto/src/lib.rs::sha256".into(), vec![3]),
        (format!("{bip}::token_only"), vec![1]),
        (format!("{bip}::alias_hash"), vec![3]),
        (format!("{bip}::full_path_hash"), vec![3]),
        (format!("{bip}::macro_hash"), vec![3]),
        (format!("{bip}::via_crypto"), vec![3]),
        (format!("{bip}::token_and_hash"), vec![1, 3]),
        (format!("{bip}::shadow_call"), vec![4]),
        ("kit/fx-via/src/lib.rs::reexport_hash".into(), vec![3]),
        ("kit/fx-via/src/far.rs::Far::dig".into(), vec![3]),
        ("kit/fx-via/src/pts.rs::hashed".into(), vec![3]),
        ("kit/fx-via/src/far.rs::Far::collect".into(), vec![3]),
        (format!("{bip}::wrapper"), vec![4]),
        (format!("{bip}::method_wrapper"), vec![4]),
        (format!("{bip}::path_wrapper"), vec![4]),
        (format!("{bip}::Helper::run_method"), vec![4]),
        ("core/fx-bip/src/inner.rs::deep".into(), vec![4]),
        (format!("{keys}::Keys::takes_reveal"), vec![2]),
        (format!("{keys}::Keys::returns_held"), vec![2]),
        (format!("{keys}::Keys::lend"), vec![2]),
        (format!("{keys}::private_reveal"), vec![2]),
        (format!("{keys}::hash_it"), vec![3]),
        (format!("{keys}::uses_reveal"), vec![4]),
        ("app/faraday-core/src/lib.rs::hashes_here".into(), vec![3]),
    ];
    want.into_iter().collect()
}

fn edge_checks(c: &mut Checks, inv: &Inventory) {
    // Method edges (§4.4): own type, a type the file names, or a flagged callee.
    let pos = |name: &str| inv.funcs.iter().position(|f| f.name == name);
    let calls = |a: &str, b: &str| match (pos(a), pos(b)) {
        (Some(a), Some(b)) => inv.funcs[a].callees.contains(&b),
        _ => false,
    };
    c.ok(
        "a method call on a value of no named type is not an edge",
        !calls("untyped_caller", "Far::go"),
    );
    let picks = pos("picks");
    let shared: Vec<usize> = (0..inv.funcs.len())
        .filter(|&k| inv.funcs[k].name == "shared")
        .collect();
    c.ok(
        "a path call through a module is an edge to that module's function only",
        picks.is_some_and(|p| {
            let hit: Vec<&str> = shared
                .iter()
                .filter(|k| inv.funcs[p].callees.contains(k))
                .map(|&k| inv.funcs[k].file.as_str())
                .collect();
            hit == ["kit/fx-via/src/m1.rs"]
        }),
    );
    c.ok(
        "a method call is an edge when the file names the type",
        calls("typed_caller", "Far::go"),
    );
    c.ok(
        "a method call is an edge on the caller's own type",
        calls("Far::own", "Far::go"),
    );
    c.ok(
        "a method call is an edge when the callee is cryptographic",
        calls("untyped_flagged", "Far::dig"),
    );
    c.ok(
        "a method call on an unknown receiver with a std name is not an edge to a cryptographic method of that name",
        !calls("std_named", "Far::collect"),
    );
    c.ok(
        "a std-named cryptographic method is an edge from a file that names its type",
        calls("typed_std", "Far::collect"),
    );
    let gf: Vec<usize> = (0..inv.funcs.len())
        .filter(|&k| inv.funcs[k].name == "gf_mul")
        .collect();
    c.ok(
        "a call through `use super::name` is an edge to the parent module's function only",
        pos("sub_call").is_some_and(|p| {
            let hit: Vec<&str> = gf
                .iter()
                .filter(|k| inv.funcs[p].callees.contains(k))
                .map(|&k| inv.funcs[k].file.as_str())
                .collect();
            hit == ["kit/fx-via/src/g1.rs"]
        }),
    );
    c.ok(
        "a std-named method is an edge from a function whose signature names its type",
        calls("uses_pts", "Pts::at"),
    );
    c.ok(
        "a std-named method is not an edge from a function that does not name its type",
        !calls("unnamed_at", "Pts::at"),
    );
    // Any crate: a root prints with what it reaches, and nothing else does.
    let none = inv.lines(false, &HashSet::new()).join("\n");
    let roots: HashSet<String> = ["kit/fx-via/src/lib.rs::plain_root".to_string()].into();
    let with = inv.lines(false, &roots).join("\n");
    c.ok(
        "a function of a plain crate is not printed without being asked",
        !none.contains("plain_root") && !none.contains("plain_helper"),
    );
    c.ok(
        "a listed root and its closure are printed in any crate",
        with.contains("::plain_root\"") && with.contains("::plain_helper\""),
    );
}

fn rule_checks(c: &mut Checks, root: &Path) {
    let inv = inventory::scan(root);
    let got = rules_by_id(&inv);
    let want = expected_rules();
    for (id, rules) in &want {
        c.eq(&format!("rules of {id}"), got.get(id), Some(rules));
    }
    let extra: Vec<&String> = got.keys().filter(|k| !want.contains_key(*k)).collect();
    c.eq(
        "functions flagged that no rule should flag",
        extra,
        Vec::new(),
    );

    let names: BTreeSet<&str> = inv.funcs.iter().map(|f| f.name.as_str()).collect();
    c.ok(
        "a function under #[cfg(test)] is left out",
        !names.contains("helper_in_tests"),
    );
    c.ok(
        "a module under cfg(feature = \"testkit\") is left out",
        !names.contains("kit_hash"),
    );
    c.ok(
        "a function under cfg(any(test, feature = \"testkit\")) is left out",
        !names.contains("kit_or_test_hash"),
    );
    c.ok(
        "a crate no shipped binary contains is left out",
        !names.contains("snapshot_hash"),
    );
    c.ok(
        "a private function that reaches a hash is not rule 4",
        !got.contains_key("core/fx-bip/src/lib.rs::private_wrapper"),
    );
    c.ok(
        "a local named like a function is not a call when used as a value",
        !got.contains_key("core/fx-bip/src/lib.rs::local_shadow"),
    );
    c.ok(
        "a call is a call although a local has the function's name",
        got.contains_key("core/fx-bip/src/lib.rs::shadow_call"),
    );
    c.ok(
        "a call of a parameter named like a function is the parameter's",
        !got.contains_key("core/fx-bip/src/lib.rs::param_call"),
    );
    c.ok(
        "a path through a crate's re-export of a primitive is a primitive path",
        got.contains_key("kit/fx-via/src/lib.rs::reexport_hash"),
    );
    c.ok(
        "a call to a function that wraps a primitive is not itself a primitive path",
        !got.contains_key("kit/fx-via/src/lib.rs::plain_call"),
    );

    // The closure's input: a private helper is printed with no rules, and a
    // function nothing cryptographic reaches is not.
    let printed = inv.lines(false, &HashSet::new()).join("\n");
    let run_line = printed
        .lines()
        .find(|l| l.contains("\"id\":\"core/fx-bip/src/lib.rs::Helper::run\""));
    c.ok(
        "a callee of a cryptographic function is printed without rules",
        run_line.is_some_and(|l| l.contains("\"rules\":[]")),
    );
    c.ok(
        "a function nothing cryptographic reaches is not printed",
        !printed.contains("private_wrapper") && !printed.contains("\"name\":\"plain\""),
    );
    let wrapper = inv.funcs.iter().position(|f| f.name == "wrapper");
    let run = inv.funcs.iter().position(|f| f.name == "Helper::run");
    c.ok(
        "a path call is a callee by its last two segments",
        matches!((wrapper, run), (Some(w), Some(r)) if inv.funcs[w].callees.contains(&r)),
    );
    let mw = inv.funcs.iter().position(|f| f.name == "method_wrapper");
    let rm = inv
        .funcs
        .iter()
        .position(|f| f.name == "Helper::run_method");
    c.ok(
        "a method call is a callee by its name",
        matches!((mw, rm), (Some(a), Some(b)) if inv.funcs[a].callees.contains(&b)),
    );
    edge_checks(c, &inv);
    let core_fn = inv.funcs.iter().find(|f| f.name == "screen_path");
    c.ok(
        "a call into another workspace crate is listed",
        core_fn.is_some_and(|f| f.cross.contains("faraday-keys::hash_it")),
    );
}

fn test_checks(c: &mut Checks, root: &Path) {
    let inv = inventory::scan(root);
    let got: Vec<String> = inv.test_lines();
    let want = [
        "core/fx-bip/src/lib.rs tests::passes ignored=false cfg=cfg(test)",
        "core/fx-bip/src/lib.rs tests::slow ignored=true cfg=cfg(test)",
        "kit/faraday-plain/src/lib.rs plain_test ignored=false cfg=",
        "kit/faraday-plain/tests/it.rs integration ignored=false cfg=",
    ];
    c.eq(
        "test functions",
        got,
        want.iter().map(|s| s.to_string()).collect(),
    );
}

fn site_checks(c: &mut Checks, root: &Path) {
    let inv = inventory::scan(root);
    let got: BTreeSet<String> = inv.site_lines().into_iter().collect();
    let core = "app/faraday-core/src/lib.rs";
    let want: BTreeSet<String> = [
        format!("{core}::screen_path -> core/faraday-keys/src/lib.rs::hash_it path"),
        format!("{core}::screen_bip -> core/fx-bip/src/lib.rs::alias_hash path"),
        format!("{core}::screen_type -> core/faraday-keys/src/lib.rs::Keys::takes_reveal path"),
        format!("{core}::screen_method -> core/faraday-keys/src/lib.rs::Keys::returns_held method"),
    ]
    .into_iter()
    .collect();
    c.eq("call sites in faraday-core", got, want);
}

// -------------------------------------------------------------- call graph

/// A callee changed: the caller names the callee, so a closure over the
/// caller sees it.
fn callee_named(c: &mut Checks, root: &Path) {
    let dir = root.join("callee");
    write(&dir, "core/hx/Cargo.toml", &manifest("hx", &["sha2"]));
    write(
        &dir,
        "core/hx/src/lib.rs",
        "pub fn body(a: u32) -> u32 { other() + a }\npub fn other() -> u32 { 7 }\n",
    );
    let inv = inventory::scan(&dir);
    let body = inv.funcs.iter().position(|f| f.name == "body");
    let other = inv.funcs.iter().position(|f| f.name == "other");
    c.ok(
        "the caller names its callee",
        matches!((body, other), (Some(x), Some(y)) if inv.funcs[x].callees.contains(&y)),
    );
}

// ---------------------------------------------------------------------- run

/// Every check, over the fixture written to a folder of this process's own.
fn checks() -> Checks {
    let root: PathBuf =
        std::env::temp_dir().join(format!("crypto-inventory-selftest-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let mut c = Checks::default();
    let fixture = root.join("fixture");
    write_fixture(&fixture);
    rule_checks(&mut c, &fixture);
    test_checks(&mut c, &fixture);
    site_checks(&mut c, &fixture);
    callee_named(&mut c, &root);
    let _ = fs::remove_dir_all(&root);
    c
}

/// Runs every check; the exit status is 1 when one failed.
pub fn run() -> ExitCode {
    let c = checks();
    if c.failed.is_empty() {
        println!("crypto-inventory self-test: ok ({} checks)", c.run);
        ExitCode::SUCCESS
    } else {
        for f in &c.failed {
            println!("crypto-inventory self-test: FAILED {f}");
        }
        println!(
            "crypto-inventory self-test: {} of {} checks failed",
            c.failed.len(),
            c.run
        );
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: The crypto inventory, over a fixture crate, names every cryptographic function, test function and call site the fixture plants and nothing else.
    /// Regression: A change to the walker or to a rule of the inventory drops a cryptographic function from it, so the standards lint passes over code no row names.
    /// Owner: domain
    #[test]
    fn the_inventory_finds_what_its_fixture_plants() {
        let c = checks();
        assert!(c.run > 0);
        assert_eq!(c.failed, Vec::<String>::new());
    }
}
