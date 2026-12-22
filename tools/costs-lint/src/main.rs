//! The costs lint (`docs/COMPUTE.md` §8): what the types cannot hold
//! about the compute token (`faraday_crypto::work::Compute`), checked over the
//! sources. Run from the repository root; `just lint` does.
//!
//! It reads every crate's `src` under `core/`, `kit/`, `app/`, `runtime/`, `adapters/` and
//! `roots/`, the modules each crate root reaches, leaving out what is compiled for
//! tests only (`#[cfg(test)]`, and the test kit's
//! `#[cfg(any(test, feature = "testkit"))]`), and fails on:
//!
//! 1. a function that counts work (`c.count(…)`, `work::count(Work::…)`)
//!    and takes no `&Compute`;
//! 2. either constructor of `Compute` in a shipped crate's sources outside its tests,
//!    but at the sites `MINTS` lists (the runtime's two, and the thread of an adapter or a
//!    helper process that draws nothing, `docs/COMPUTE.md` section 3) and the
//!    constructor's own definition; tests and tools may mint under their own lints. A mint
//!    that no rule licenses is held at a count for each crate in
//!    `tools/costs-lint.json`, which only falls (it holds none now);
//! 3. a field, `static` or `thread_local!` holding a `Compute` (not a
//!    reference to one), but `View.fill`;
//! 4. a `.compute()` call or a `Compute::` path in a function named
//!    `render…` or in one taking a `View` (its methods included) or
//!    `&mut Ui`: drawing reaches the token only through `View`'s
//!    accessors.
//!
//! 5. a type that holds a secret deriving `Clone`, `PartialEq` or `Debug`
//!    or implementing `Display`, and a type named like a secret one
//!    deriving `Debug` (`secret_types`, `docs/SECRET-LEAKS.md` §6).
//!
//! Each finding is printed as `path:line: rule: what`; the exit status is
//! 1 when there is any.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::ExitCode;

use costs_lint::walk::{crate_sources, flatten, is_test, last_ident, module_files, parse, rel};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};

/// The places a shipped crate's sources make a token outside their tests: the token that counts
/// nothing is itself made with `new`, and the runtime mints the root thread's token in
/// `Runtime::new` and each lane's in `lane` (section 09 5.2), and the sites of the third rule of
/// `docs/COMPUTE.md` section 3.
const MINTS: &[(&str, &str)] = &[
    ("core/faraday-crypto/src/work.rs", "Compute::unchecked"),
    ("runtime/faraday-runtime/src/runtime.rs", "Runtime::new"),
    ("runtime/faraday-runtime/src/pool.rs", "lane"),
    // Rule 3 of section 3: a thread of an adapter or a helper process that draws nothing, once as
    // it starts.
    ("adapters/faraday-storage/src/worker.rs", "mint"),
    ("adapters/faraday-disk/src/main.rs", "main"),
    ("adapters/faraday-disk/src/main.rs", "pictures"),
];

/// The one field that holds a token: the runtime's, the root thread's token, minted in
/// `Runtime::new` and handed to every `Ctx` (section 05 2.4, rule R10).
const FIELDS: &[(&str, &str)] = &[("runtime/faraday-runtime/src/runtime.rs", "Runtime.compute")];

/// Every finding over the tree under `root`.
fn lint(root: &Path) -> Findings {
    let mut out = Findings::default();

    // Rules 1, 2, 3 and 4: the crate sources, test-only code left out.
    for src in crate_sources(root) {
        for (file, test) in module_files(root, &src) {
            if test {
                continue;
            }
            check_source(root, &file, &mut out);
        }
    }
    // Rule 5: the secret types.
    for (file, line, what) in costs_lint::secret_types::check(root) {
        out.add(&file, line, "rule 5", what);
    }

    // Rule 2's held mints, a ceiling for each crate.
    out.hold_mints(root);
    out
}

fn main() -> ExitCode {
    let out = lint(Path::new("."));
    if out.lines.is_empty() {
        println!("costs-lint: ok");
        ExitCode::SUCCESS
    } else {
        for l in &out.lines {
            println!("{l}");
        }
        println!(
            "costs-lint: {} finding(s) (docs/COMPUTE.md §8)",
            out.lines.len()
        );
        ExitCode::FAILURE
    }
}

/// Where the mints that no rule licenses yet are held at a count for each crate: `{"<crate dir>": n}`.
const MINT_CEILINGS: &str = "tools/costs-lint.json";

#[derive(Default)]
struct Findings {
    lines: BTreeSet<String>,
    /// The mints outside the listed sites, by the crate that holds them.
    mints: BTreeMap<String, BTreeSet<String>>,
}

impl Findings {
    fn add(&mut self, file: &str, line: usize, rule: &str, what: String) {
        self.lines.insert(format!("{file}:{line}: {rule}: {what}"));
    }

    /// A mint outside the listed sites: held under its crate's ceiling in `MINT_CEILINGS`, a finding
    /// above it.
    fn add_mint(&mut self, file: &str, line: usize, what: String) {
        let krate = file.split("/src/").next().unwrap_or(file).to_string();
        self.mints
            .entry(krate)
            .or_default()
            .insert(format!("{file}:{line}: rule 2: {what}"));
    }

    /// Each crate with a mint holds at most its ceiling (none when it has no line), and a ceiling
    /// above what the crate mints is lowered: a count only falls.
    fn hold_mints(&mut self, root: &Path) {
        let text = std::fs::read_to_string(root.join(MINT_CEILINGS)).unwrap_or_default();
        let mut ceilings: BTreeMap<String, usize> = BTreeMap::new();
        for entry in text
            .trim()
            .trim_start_matches('{')
            .trim_end_matches('}')
            .split(',')
        {
            let Some((k, v)) = entry.split_once(':') else {
                continue;
            };
            let k = k.trim().trim_matches('"').to_string();
            if let Ok(v) = v.trim().parse() {
                ceilings.insert(k, v);
            }
        }
        let names: BTreeSet<String> = ceilings.keys().chain(self.mints.keys()).cloned().collect();
        for name in names {
            let found = self.mints.get(&name).map_or(0, BTreeSet::len);
            let held = ceilings.get(&name).copied().unwrap_or(0);
            if found > held {
                for l in &self.mints[&name] {
                    self.lines.insert(format!(
                        "{l} (the crate holds {found} mints over its {held} in {MINT_CEILINGS})"
                    ));
                }
            } else if found < held {
                self.lines.insert(format!(
                    "{MINT_CEILINGS}: {name} mints {found}, under its {held}: lower its line"
                ));
            }
        }
    }
}

/// Whether `ty` is `&Compute` (any path ending in `Compute`).
fn is_compute_ref(ty: &syn::Type) -> bool {
    match ty {
        syn::Type::Reference(r) => last_ident(&r.elem).is_some_and(|i| i == "Compute"),
        syn::Type::Paren(p) => is_compute_ref(&p.elem),
        _ => false,
    }
}

/// Whether `ty` holds a `Compute` by value: anywhere but behind a
/// reference.
fn holds_compute(ty: &syn::Type) -> bool {
    struct V(bool);
    impl<'a> Visit<'a> for V {
        fn visit_type_reference(&mut self, _: &'a syn::TypeReference) {}
        fn visit_path_segment(&mut self, s: &'a syn::PathSegment) {
            if s.ident == "Compute" {
                self.0 = true;
            }
            visit::visit_path_segment(self, s);
        }
    }
    let mut v = V(false);
    v.visit_type(ty);
    v.0
}

/// What a function's signature says about drawing: whether it takes a
/// `View` (by reference, or as `self` in `View`'s own impl) or a
/// `&mut Ui`.
fn draws(sig: &syn::Signature, self_ty: Option<&str>) -> bool {
    sig.inputs.iter().any(|i| match i {
        syn::FnArg::Receiver(_) => self_ty == Some("View"),
        syn::FnArg::Typed(t) => match &*t.ty {
            syn::Type::Reference(r) => match last_ident(&r.elem).as_deref() {
                Some("View") => true,
                Some("Ui") => r.mutability.is_some(),
                _ => false,
            },
            _ => false,
        },
    })
}

/// The type an `impl` is for, its last name.
fn impl_name(i: &syn::ItemImpl) -> Option<String> {
    last_ident(&i.self_ty)
}

/// One crate source file: rules 1, 3, 4, and rule 2 in core.
fn check_source(root: &Path, file: &Path, out: &mut Findings) {
    let Some(ast) = parse(file) else { return };
    let r = rel(root, file);
    let mut v = Source {
        file: r.clone(),
        out,
        self_ty: Vec::new(),
        fns: Vec::new(),
        drawing: Vec::new(),
    };
    v.visit_file(&ast);
}

struct Source<'o> {
    file: String,
    out: &'o mut Findings,
    /// The type of each `impl` around, innermost last.
    self_ty: Vec<Option<String>>,
    /// Each function around: its name and whether it takes `&Compute`.
    fns: Vec<(String, bool, usize)>,
    /// Whether each function around draws (rule 4).
    drawing: Vec<bool>,
}

/// What a function body counts and touches.
#[derive(Default)]
struct Body {
    /// Line of the first count, if any.
    counts: Option<usize>,
}

impl Source<'_> {
    fn line(s: proc_macro2::Span) -> usize {
        s.start().line
    }

    fn fn_name(&self, ident: &syn::Ident) -> String {
        match self.self_ty.last() {
            Some(Some(t)) => format!("{t}::{ident}"),
            _ => ident.to_string(),
        }
    }

    fn enter_fn(&mut self, sig: &syn::Signature) {
        let takes = sig.inputs.iter().any(|i| match i {
            syn::FnArg::Typed(t) => is_compute_ref(&t.ty),
            syn::FnArg::Receiver(_) => false,
        });
        let name = self.fn_name(&sig.ident);
        let self_ty = self.self_ty.last().cloned().flatten();
        let render = sig.ident.to_string().starts_with("render");
        let d = render || draws(sig, self_ty.as_deref());
        self.fns.push((name, takes, Self::line(sig.ident.span())));
        self.drawing.push(d);
    }

    fn leave_fn(&mut self, body: Body) {
        let (name, takes, _) = self.fns.pop().unwrap_or_default();
        self.drawing.pop();
        if let Some(line) = body.counts
            && !takes
            && !counter_itself(&self.file, &name)
        {
            self.out.add(
                &self.file,
                line,
                "rule 1",
                format!("`{name}` counts costly work and takes no `&Compute`"),
            );
        }
    }

    fn in_drawing(&self) -> bool {
        self.drawing.last().copied().unwrap_or(false)
    }

    fn mint(&mut self, what: &str, line: usize) {
        let name = self.fns.last().map(|f| f.0.clone()).unwrap_or_default();
        if MINTS.iter().any(|(f, n)| *f == self.file && *n == name) {
            return;
        }
        self.out.add_mint(
            &self.file,
            line,
            format!("`Compute::{what}` in shipped code outside the sites COMPUTE.md section 3 licenses: code passes its caller's token (section 01 R2)"),
        );
    }

    fn field(&mut self, name: &str, ty: &syn::Type, line: usize) {
        if !holds_compute(ty) {
            return;
        }
        if FIELDS.iter().any(|(f, n)| *f == self.file && *n == name) {
            return;
        }
        self.out.add(
            &self.file,
            line,
            "rule 3",
            format!("`{name}` keeps a `Compute`: a token is minted where it is used"),
        );
    }

    /// Walks a function body for counts (rule 1) and token reaches
    /// (rules 2 and 4).
    fn body(&mut self, block: &syn::Block) -> Body {
        let mut b = BodyWalk {
            src: self,
            body: Body::default(),
        };
        b.visit_block(block);
        b.body
    }
}

/// The counters themselves, which count for others: `Compute::count`
/// (`faraday_crypto::work`).
fn counter_itself(file: &str, name: &str) -> bool {
    matches!(
        (file, name),
        ("core/faraday-crypto/src/work.rs", "Compute::count")
    )
}

struct BodyWalk<'s, 'o> {
    src: &'s mut Source<'o>,
    body: Body,
}

impl<'a> Visit<'a> for BodyWalk<'_, '_> {
    // A nested function or impl is its own item: the source walker reads
    // it.
    fn visit_item(&mut self, i: &'a syn::Item) {
        self.src.visit_item(i);
    }

    fn visit_expr_method_call(&mut self, m: &'a syn::ExprMethodCall) {
        if m.method == "count"
            && m.args.len() == 1
            && quote::quote!(#m).to_string().contains("Work ::")
        {
            self.body
                .counts
                .get_or_insert(Source::line(m.method.span()));
        }
        if m.method == "compute" && m.args.is_empty() && self.src.in_drawing() {
            let name = self.src.fns.last().map(|f| f.0.clone()).unwrap_or_default();
            self.src.out.add(
                &self.src.file,
                Source::line(m.method.span()),
                "rule 4",
                format!("`{name}` draws and mints a token (`.compute()`): drawing reaches costly work through `View`'s accessors"),
            );
        }
        visit::visit_expr_method_call(self, m);
    }

    fn visit_expr_call(&mut self, c: &'a syn::ExprCall) {
        if let syn::Expr::Path(p) = &*c.func
            && p.path.segments.last().is_some_and(|s| s.ident == "count")
            && c.args.len() == 1
            && quote::quote!(#c).to_string().contains("Work ::")
        {
            self.body.counts.get_or_insert(Source::line(c.span()));
        }
        visit::visit_expr_call(self, c);
    }

    fn visit_path(&mut self, p: &'a syn::Path) {
        let segs: Vec<String> = p.segments.iter().map(|s| s.ident.to_string()).collect();
        if let Some(i) = segs.iter().position(|s| s == "Compute")
            && i + 1 < segs.len()
        {
            let line = Source::line(p.span());
            if self.src.in_drawing() {
                let name = self.src.fns.last().map(|f| f.0.clone()).unwrap_or_default();
                self.src.out.add(
                    &self.src.file,
                    line,
                    "rule 4",
                    format!("`{name}` draws and names `Compute::{}`: drawing reaches costly work through `View`'s accessors", segs[i + 1]),
                );
            }
            if segs[i + 1] == "new" || segs[i + 1] == "unchecked" {
                let what = segs[i + 1].clone();
                self.src.mint(&what, line);
            }
        }
        visit::visit_path(self, p);
    }

    fn visit_macro(&mut self, m: &'a syn::Macro) {
        // Macro bodies are tokens: `format!`, `assert!` and the like hold
        // expressions this walk would otherwise not see.
        if let Ok(args) = m.parse_body_with(
            syn::punctuated::Punctuated::<syn::Expr, syn::Token![,]>::parse_terminated,
        ) {
            for a in &args {
                self.visit_expr(a);
            }
        }
        visit::visit_macro(self, m);
    }
}

impl<'a> Visit<'a> for Source<'_> {
    fn visit_item(&mut self, i: &'a syn::Item) {
        let attrs: &[syn::Attribute] = match i {
            syn::Item::Fn(f) => &f.attrs,
            syn::Item::Impl(x) => &x.attrs,
            syn::Item::Mod(x) => &x.attrs,
            syn::Item::Struct(x) => &x.attrs,
            syn::Item::Enum(x) => &x.attrs,
            syn::Item::Static(x) => &x.attrs,
            syn::Item::Trait(x) => &x.attrs,
            syn::Item::Macro(x) => &x.attrs,
            syn::Item::Const(x) => &x.attrs,
            _ => &[],
        };
        if is_test(attrs) {
            return;
        }
        // A file module is read as its own file.
        if let syn::Item::Mod(m) = i
            && m.content.is_none()
        {
            return;
        }
        visit::visit_item(self, i);
    }

    fn visit_item_impl(&mut self, i: &'a syn::ItemImpl) {
        self.self_ty.push(impl_name(i));
        for it in &i.items {
            self.visit_impl_item(it);
        }
        self.self_ty.pop();
    }

    fn visit_impl_item(&mut self, i: &'a syn::ImplItem) {
        if let syn::ImplItem::Fn(f) = i {
            if is_test(&f.attrs) {
                return;
            }
            self.enter_fn(&f.sig);
            let b = self.body(&f.block);
            self.leave_fn(b);
        } else {
            visit::visit_impl_item(self, i);
        }
    }

    fn visit_item_fn(&mut self, f: &'a syn::ItemFn) {
        // A free function: no impl around it, even nested in a method.
        self.self_ty.push(None);
        self.enter_fn(&f.sig);
        let b = self.body(&f.block);
        self.leave_fn(b);
        self.self_ty.pop();
    }

    fn visit_trait_item_fn(&mut self, f: &'a syn::TraitItemFn) {
        if is_test(&f.attrs) {
            return;
        }
        self.enter_fn(&f.sig);
        let b = match &f.default {
            Some(block) => self.body(block),
            None => Body::default(),
        };
        self.leave_fn(b);
    }

    fn visit_item_trait(&mut self, t: &'a syn::ItemTrait) {
        self.self_ty.push(Some(t.ident.to_string()));
        visit::visit_item_trait(self, t);
        self.self_ty.pop();
    }

    fn visit_item_struct(&mut self, s: &'a syn::ItemStruct) {
        for (n, f) in s.fields.iter().enumerate() {
            let name = match &f.ident {
                Some(i) => format!("{}.{i}", s.ident),
                None => format!("{}.{n}", s.ident),
            };
            self.field(&name, &f.ty, Source::line(f.span()));
        }
    }

    fn visit_item_enum(&mut self, e: &'a syn::ItemEnum) {
        for v in &e.variants {
            for (n, f) in v.fields.iter().enumerate() {
                let name = match &f.ident {
                    Some(i) => format!("{}::{}.{i}", e.ident, v.ident),
                    None => format!("{}::{}.{n}", e.ident, v.ident),
                };
                self.field(&name, &f.ty, Source::line(f.span()));
            }
        }
    }

    fn visit_item_static(&mut self, s: &'a syn::ItemStatic) {
        self.field(&s.ident.to_string(), &s.ty, Source::line(s.ident.span()));
    }

    fn visit_item_macro(&mut self, m: &'a syn::ItemMacro) {
        thread_local(self, &m.mac);
    }

    fn visit_stmt_macro(&mut self, m: &'a syn::StmtMacro) {
        thread_local(self, &m.mac);
    }
}

/// Rule 3 for a `thread_local!`: any `Compute` named in it.
fn thread_local(src: &mut Source<'_>, m: &syn::Macro) {
    if !m
        .path
        .segments
        .last()
        .is_some_and(|s| s.ident == "thread_local")
    {
        return;
    }
    let words: Vec<String> = m.tokens.clone().into_iter().flat_map(flatten).collect();
    if words.iter().any(|w| w == "Compute") {
        src.out.add(
            &src.file,
            Source::line(m.path.span()),
            "rule 3",
            "a `thread_local!` keeps a `Compute`: a token is minted where it is used".into(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tree of one crate under `core/` with these files, and the lint's findings over it.
    fn findings(name: &str, files: &[(&str, &str)]) -> Vec<String> {
        let root = std::env::temp_dir().join(format!("costs-lint-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let manifest = (
            "core/faraday-x/Cargo.toml",
            "[package]\nname = \"faraday-x\"\n",
        );
        let names = ("tools/secret-names.txt", "Secret\n");
        for (path, text) in [manifest, names].iter().chain(files) {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().expect("a folder")).expect("a folder made");
            std::fs::write(path, text).expect("a file written");
        }
        let found = lint(&root).lines.into_iter().collect();
        let _ = std::fs::remove_dir_all(&root);
        found
    }

    /// The findings of one rule, each as `path:line` and the rest of its line.
    fn of<'a>(found: &'a [String], rule: &str) -> Vec<&'a str> {
        let rule = format!(": {rule}: ");
        found
            .iter()
            .filter(|l| l.contains(&rule))
            .map(String::as_str)
            .collect()
    }

    const LIB: &str = "core/faraday-x/src/lib.rs";

    /// Invariant: A function of a shipped module that counts work and takes no `&Compute` is found, and one that takes it, or is compiled for tests, is not.
    /// Regression: The walk stops at the crate's root file, or a count in a `match` arm or a macro is not read, so work is counted with no token and nothing says so.
    /// Owner: domain
    #[test]
    fn work_counted_with_no_token_is_found() {
        let found = findings(
            "count",
            &[
                (
                    LIB,
                    "mod child;\n#[cfg(test)]\nmod tests { fn t(c: &C) { c.count(Work::A); } }\n",
                ),
                (
                    "core/faraday-x/src/child.rs",
                    "fn held(c: &Compute) { c.count(Work::A); }\n\
                     fn method(c: &C) { c.count(Work::A); }\n\
                     fn path() { assert!({ work::count(Work::B); true }); }\n",
                ),
            ],
        );
        let rule = of(&found, "rule 1");
        assert_eq!(rule.len(), 2, "{found:?}");
        assert!(
            rule[0].contains("child.rs:2:") && rule[1].contains("child.rs:3:"),
            "{rule:?}"
        );
    }

    /// Invariant: A token made outside the licensed sites is found when its crate mints more than its held count, and a held count above what the crate mints is to be lowered.
    /// Regression: A mint is taken as licensed by its function's name alone, or the held counts are not compared, so a crate makes its own token.
    /// Owner: domain
    #[test]
    fn a_token_made_in_shipped_code_is_found() {
        let found = findings("mint", &[(LIB, "fn lane() { let c = Compute::new(); }\n")]);
        assert_eq!(of(&found, "rule 2").len(), 1, "{found:?}");
        let held = |n| {
            findings(
                "held",
                &[
                    (LIB, "fn f() { let c = Compute::unchecked(); }\n"),
                    ("tools/costs-lint.json", n),
                ],
            )
        };
        assert!(held("{\"core/faraday-x\": 1}").is_empty());
        assert_eq!(held("{\"core/faraday-x\": 2}").len(), 1);
    }

    /// Invariant: A field, a `static` or a `thread_local!` that keeps a token is found, and a reference to one is not.
    /// Regression: Only a struct's named fields are read, so a token is kept in an enum, a static or a thread's own storage.
    /// Owner: domain
    #[test]
    fn a_token_kept_is_found() {
        let found = findings(
            "kept",
            &[(
                LIB,
                "struct A<'a> { r: &'a Compute }\n\
                 struct B { c: Option<Compute> }\n\
                 enum C { D(Compute) }\n\
                 static E: Compute = make();\n\
                 thread_local!(static F: Compute = make());\n",
            )],
        );
        assert_eq!(of(&found, "rule 3").len(), 4, "{found:?}");
    }

    /// Invariant: Drawing code, a `render` function or one that takes a `View` or a `&mut Ui`, that mints or names a token is found.
    /// Regression: One of the three ways a function is taken as drawing is dropped, so a page does costly work as it is drawn.
    /// Owner: domain
    #[test]
    fn a_token_taken_while_drawing_is_found() {
        let found = findings(
            "draw",
            &[(
                LIB,
                "fn render_page(s: &S) { s.compute(); }\n\
                 fn page(v: &View) { v.compute(); }\n\
                 fn part(ui: &mut Ui) { Compute::check(ui); }\n\
                 fn update(s: &S) { s.compute(); }\n",
            )],
        );
        assert_eq!(of(&found, "rule 4").len(), 3, "{found:?}");
    }

    /// Invariant: The lint reads the tree's secret types: one that derives Clone fails it.
    /// Regression: The secret-types check is no longer part of the run, or reads no file of the tree.
    /// Owner: domain
    #[test]
    fn a_secret_type_in_the_tree_is_found() {
        let found = findings(
            "secret",
            &[(LIB, "#[derive(Clone)]\nstruct A { s: Secret<u8> }\n")],
        );
        assert_eq!(of(&found, "rule 5").len(), 1, "{found:?}");
    }
}
