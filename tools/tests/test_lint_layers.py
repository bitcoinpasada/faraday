"""Tests of tools/lint-layers.py: each rule has a fixture workspace that breaks it, which the lint
must refuse under that rule's number, and the same workspace mended, which must pass whole."""

import json
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fixture import Crate, Workspace, app, kit, load  # noqa: E402

ll = load("lint-layers")


def dom(name, **kw):
    return Crate(name, "domain", **kw)


class Base(unittest.TestCase):
    def rules(self, crates):
        ws = Workspace(crates)
        self.addCleanup(ws.close)
        _, items = ll.run(ws.meta, ws.root)
        return items

    def refused(self, rule, crates, where=None):
        items = self.rules(crates)
        hit = [i for i in items if i[0] == rule and (where is None or where in i[1])]
        self.assertTrue(hit, f"{rule} not refused; got {items}")

    def clean(self, crates):
        self.assertEqual(self.rules(crates), [])


class Metadata(Base):
    def test_crate_without_layer(self):
        """Invariant: A workspace crate that declares no layer is refused.
        Regression: A new crate lands with no `layer` and no rule applies to it.
        Owner: tool"""
        bad = Crate("a", "domain")
        bad.md = {}
        self.refused("§1", [bad], "a")
        self.clean([dom("a")])

    def test_unknown_key_and_misplaced_key(self):
        """Invariant: A metadata key the table does not allow, or one on the wrong layer, is refused.
        Regression: A typo such as `no-std` or `owner` on a kit crate passes and holds nothing.
        Owner: tool"""
        self.refused("§1", [dom("a", nostd=True)])
        self.refused("§1", [dom("a", owner=True)])
        self.refused("§1", [dom("a", wording="yes")])
        self.clean([dom("a", wording=True)])

    def test_kit_needs_level_and_app_needs_role(self):
        """Invariant: A kit crate names its level and an application crate its role.
        Regression: A crate without them is checked against no row of the table.
        Owner: tool"""
        self.refused("K1", [Crate("k", "kit")])
        self.refused("§1", [Crate("a", "app")])

    def test_renamed_workspace_dependency(self):
        """Invariant: No workspace dependency is renamed.
        Regression: A rename hides a crate's path from the module rule, which reads exact paths.
        Owner: tool"""
        a, b = dom("a", deps=["b"], rename={"b": "bee"}), dom("b")
        self.refused("09 §1.2", [a, b])
        self.clean([dom("a", deps=["b"]), b])

    def test_no_std_crates_carry_the_key_and_the_attribute(self):
        """Invariant: A crate that is `no_std` on `main` says so, and its root has the attribute.
        Regression: The metadata says `no_std` while the root drops the attribute.
        Owner: tool"""
        self.refused("D2", [dom("faraday-text")])
        ok = dom("faraday-text", no_std=True)
        self.clean([ok])
        w = Workspace([ok])
        self.addCleanup(w.close)
        (Path(w.root) / "domain/faraday-text/src/lib.rs").write_text("")
        _, items = ll.run(w.meta, w.root)
        self.assertTrue([i for i in items if i[0] == "D2" and "#![no_std]" in i[2]])


class Edges(Base):
    def test_domain_edges(self):
        """Invariant: A domain crate depends on domain crates and the tokens only.
        Regression: A domain crate takes a type from the port, the kit or the application.
        Owner: tool"""
        self.refused("D1", [dom("a", deps=["p"]), Crate("p", "port")])
        self.refused("§6.3", [dom("a", deps=["k"]), kit("k", "atoms")])
        self.clean([dom("a", deps=["k"]), kit("k", "tokens")])

    def test_port_edges(self):
        """Invariant: The port depends on faraday-text and faraday-crypto and nothing else.
        Regression: The port grows a dependency on another domain crate or on the kit.
        Owner: tool"""
        self.refused("P2", [Crate("p", "port", deps=["k"]), kit("k", "tokens")])
        self.refused("P5", [Crate("p", "port", deps=["d"]), dom("d")])
        self.clean([Crate("p", "port", deps=["faraday-text"]), dom("faraday-text", no_std=True)])

    def test_kit_levels(self):
        """Invariant: A kit crate depends on lower levels, the tokens depend on nothing and an
        edge between crates of one level is one the manifest names.
        Regression: A molecule takes an organism, or a level grows a sideways edge.
        Owner: tool"""
        self.refused("K1", [kit("m", "molecules", deps=["o"]), kit("o", "organisms")])
        self.refused("K1", [kit("a", "atoms", deps=["b"]), kit("b", "atoms")])
        self.refused("K2", [kit("t", "tokens", deps=["a"]), kit("a", "atoms")])
        self.clean([kit("m", "molecules", deps=["a"]), kit("a", "atoms")])

    def test_kit_names_no_app_type(self):
        """Invariant: No kit crate depends on the application, the runtime, an adapter or a root.
        Regression: An organism takes a feature's state type.
        Owner: tool"""
        self.refused("K3", [kit("o", "organisms", deps=["f"]), app("f", "kernel")])

    def test_kernel_and_parts(self):
        """Invariant: The kernel depends on no feature and a part on no kit crate or feature.
        Regression: The kernel names a feature's type, or a part draws with the kit.
        Owner: tool"""
        self.refused("A1", [app("k", "kernel", deps=["f"]), app("f", "feature")])
        self.refused("A2", [app("p", "part", deps=["f"]), app("f", "feature")])
        self.refused("A2", [app("p", "part", deps=["m"]), kit("m", "molecules")])
        self.clean([app("p", "part", deps=["k", "q"]), app("k", "kernel"), app("q", "part")])

    def test_feature_never_depends_on_feature(self):
        """Invariant: A feature crate never depends on another feature crate.
        Regression: One feature reaches into another's state through a direct dependency.
        Owner: tool"""
        self.refused("A5", [app("a", "feature", deps=["b"]), app("b", "feature")])
        self.refused("A5", [app("a", "feature", dev=["b"]), app("b", "feature")])
        self.clean([app("a", "feature"), app("b", "feature")])

    def test_only_composites_and_products_depend_on_features(self):
        """Invariant: Only a composite or a product depends on a feature, and only a root or a tool on a product.
        Regression: The kernel or a runtime crate names a feature, or a composite names a product.
        Owner: tool"""
        self.refused("A6", [Crate("r", "runtime", deps=["f"]), app("f", "feature")])
        self.refused("A6", [app("c", "composite", deps=["p"]), app("p", "product")])
        self.clean([app("c", "composite", deps=["f"]), app("f", "feature")])

    def test_owner_crates_are_named_by_owners_products_and_tools(self):
        """Invariant: An `owner` crate is named only by another owner, a product or a tool.
        Regression: A feature or an area composite depends on the session's crate.
        Owner: tool"""
        o = app("o", "feature", owner=True)
        self.refused("A8", [app("c", "composite", deps=["o"]), o])
        self.clean([app("c", "composite", deps=["o"], owner=True), o])

    def test_feature_kit_edges(self):
        """Invariant: A feature depends on the kit's templates and organisms only.
        Regression: A feature takes the molecules or atoms and draws by hand.
        Owner: tool"""
        self.refused("K6", [app("f", "feature", deps=["m"]), kit("m", "molecules")])
        self.clean([app("f", "feature", deps=["m"]), kit("m", "organisms")])

    def test_runtime_edges(self):
        """Invariant: The runtime depends on the kernel, the port, the domain and the kit's atoms, no feature and no presentation kernel.
        Regression: The runtime names the presentation kernel or a template.
        Owner: tool"""
        self.refused("R1", [Crate("r", "runtime", deps=["p"]), app("p", "present")])
        self.refused("R1", [Crate("r", "runtime", deps=["t"]), kit("t", "templates")])
        self.clean([Crate("r", "runtime", deps=["k", "a"]), app("k", "kernel"), kit("a", "atoms")])

    def test_application_and_adapters_do_not_meet(self):
        """Invariant: No application crate depends on an adapter or a root, and no adapter on the application or the runtime.
        Regression: A storage adapter names an app type.
        Owner: tool"""
        self.refused("P3", [app("f", "feature", deps=["a"]), Crate("a", "adapter")])
        self.refused("P3", [Crate("a", "adapter", deps=["k"]), app("k", "kernel")])
        self.refused("P3", [Crate("a", "adapter", deps=["r"]), Crate("r", "runtime")])
        self.clean([Crate("a", "adapter", deps=["b", "t"]), Crate("b", "adapter"), kit("t", "tokens")])

    def test_process_adapters(self):
        """Invariant: A disk or grant process depends on the domain only, and nothing depends on it.
        Regression: The storage adapter links the disk process instead of speaking to it over a pipe.
        Owner: tool"""
        proc = Crate("d", "adapter", process=True)
        self.refused("S2", [Crate("s", "adapter", deps=["d"]), proc])
        self.refused("S2", [Crate("d", "adapter", deps=["p"], process=True), Crate("p", "port")])

    def test_roots(self):
        """Invariant: A root never depends on another root, and a root that ships names its product, the runtime, the port and its adapters.
        Regression: The Starter's root takes the Demo's root, or a root names a feature.
        Owner: tool"""
        prod = app("p", "product")
        self.refused("S3", [Crate("a", "root", deps=["b"]), Crate("b", "root")])
        self.refused("S5", [Crate("a", "root", deps=["p", "f"]), prod, app("f", "feature")])
        self.refused("S5", [Crate("a", "root"), prod])
        self.refused("S5", [Crate("a", "root", deps=["p", "q"]), prod, app("q", "product")])
        self.clean([Crate("a", "root", deps=["p", "r"]), prod, Crate("r", "runtime")])

    def test_tools(self):
        """Invariant: Nothing that ships depends on a tool except in its dev-dependencies, and a tool depends on no root.
        Regression: A shipped crate links a test allocator.
        Owner: tool"""
        t = Crate("t", "tool")
        self.refused("T1", [dom("a", deps=["t"]), t])
        self.refused("T1", [Crate("t", "tool", deps=["r"]), Crate("r", "root", ships=False)])
        self.clean([dom("a", dev=["t"]), t])
        self.clean([Crate("r", "root", ships=False, deps=["t"]), t])

    def test_dev_edges(self):
        """Invariant: A crate's dev-dependencies are its own layer or below and test support, nothing above.
        Regression: A domain crate's test pulls in the application.
        Owner: tool"""
        self.refused("D1", [dom("a", dev=["k"]), app("k", "kernel")])
        self.clean([dom("a", dev=["b"]), dom("b")])

    def test_wording_crates(self):
        """Invariant: A wording crate depends only on faraday-text, faraday-crypto, faraday-bip and the other wording crate.
        Regression: The strings crate takes a parser, which then depends on its own wording.
        Owner: tool"""
        self.refused("§2.2", [dom("w", wording=True, deps=["x"]), dom("x")])
        self.clean([dom("w", wording=True, deps=["faraday-text"]), dom("faraday-text", no_std=True)])

    def test_boundary_crates(self):
        """Invariant: A boundary crate depends on no input parser and no crate that depends on one.
        Regression: The key store takes the registry of key forms, as it did on `main`.
        Owner: tool"""
        parser = dom("faraday-intake")
        self.refused("§2.3", [dom("k", boundary=True, deps=["faraday-intake"]), parser])
        self.refused("§2.3", [dom("k", boundary=True, deps=["m"]), dom("m", deps=["faraday-intake"]), parser])
        self.clean([dom("k", boundary=True, deps=["m"]), dom("m")])

    def test_wording_and_boundary_crates_say_so(self):
        """Invariant: The strings and guide crates say `wording` and the keys and vault crates say `boundary`, so the rules that read the keys apply to them.
        Regression: The key is dropped from a crate and its edge rules stop applying.
        Owner: tool"""
        self.refused("§2.2", [dom("faraday-strings")])
        self.refused("§2.3", [dom("faraday-keys")])
        self.clean([dom("faraday-strings", wording=True), dom("faraday-keys", boundary=True)])

    def test_cycles(self):
        """Invariant: Parts, adapters and kit levels have no dependency cycle.
        Regression: Two parts embed each other.
        Owner: tool"""
        self.refused("A2", [app("p", "part", deps=["q"]), app("q", "part", deps=["p"])])
        self.refused("S1", [Crate("a", "adapter", deps=["b"]), Crate("b", "adapter", deps=["a"])])

    def test_graphs_of_roots(self):
        """Invariant: No tool is in a shipping root's graph, no online crate in the device root's, and no product's root holds another product.
        Regression: A tool or the strip reaches the device through a crate the root names.
        Owner: tool"""
        prod, run = app("p", "product", deps=["c"]), Crate("r", "runtime")
        self.refused("T1", [Crate("a", "root", deps=["p", "r"]), prod, run, app("c", "composite", dev=[], deps=["x"]), Crate("x", "app", role="kernel", deps=["t"]), Crate("t", "tool")])
        online = app("c", "composite", online=True)
        self.refused("S8", [Crate("a", "root", offline=True, deps=["p", "r"]), prod, run, online])
        self.clean([Crate("a", "root", deps=["p", "r"]), prod, run, online])
        p2 = app("q", "product")
        self.refused("S7", [Crate("a", "root", deps=["p", "r"]), Crate("b", "root", deps=["q", "r"]), prod, p2, run, app("c", "composite", deps=["q"])])

    def test_device_composite_names_no_product_or_online_crate(self):
        """Invariant: The device composite holds no online crate, no Starter feature and no product.
        Regression: The strip is added to the device composite instead of the online one.
        Owner: tool"""
        strip = app("faraday-strip", "feature", online=True)
        self.refused("S10", [app("faraday-device", "composite", deps=["faraday-strip"]), strip])
        self.clean([app("faraday-device", "composite", deps=["f"]), app("f", "feature")])


class Sources(Base):
    def test_every_crate_inherits_the_workspace_lints(self):
        """Invariant: Every crate inherits the workspace lints but those on the unsafe list, which set their own.
        Regression: A crate opts out of `unsafe_code = "forbid"` without being on the list.
        Owner: tool"""
        self.refused("U1", [Crate("a", "domain", lints="")])
        self.clean([Crate("faraday-crypto", "domain", lints='[lints.rust]\nunsafe_code = "deny"\n', no_std=True)])
        self.refused("U2", [Crate("faraday-crypto", "domain", lints="", no_std=True)])

    def test_unsafe_list_excludes_the_application(self):
        """Invariant: No crate of the application, the kit, the port or the runtime is on the unsafe list.
        Regression: A feature is added to the list to hold an unsafe block.
        Owner: tool"""
        deny = '[lints.rust]\nunsafe_code = "deny"\n'
        self.refused("U2", [Crate("faraday-window", "app", role="feature", lints=deny)])

    def test_crate_root_denies_panics(self):
        """Invariant: The root of every port, application and runtime crate denies unwrap, expect and panic outside tests.
        Regression: A new crate is written without the attribute.
        Owner: tool"""
        a = app("a", "kernel")
        w = Workspace([a])
        self.addCleanup(w.close)
        (Path(w.root) / "app/a/src/lib.rs").write_text("pub fn f() {}\n")
        _, items = ll.run(w.meta, w.root)
        self.assertTrue([i for i in items if i[0] == "P22"])
        self.clean([a])

    def test_io_in_domain_library_code(self):
        """Invariant: A domain crate's library code names no file, network, process, environment, thread or clock path, but its tests may.
        Regression: A parser reads a file or the clock instead of taking it as an argument.
        Owner: tool"""
        bad = 'use std::fs;\npub fn f() { let _ = fs::read("x"); let _ = std::time::Instant::now(); }\n'
        self.refused("D1", [dom("a", files={"src/lib.rs": bad})])
        self.refused("D1", [dom("a", files={"src/lib.rs": "use std::time::SystemTime;\npub fn f() { SystemTime::now(); }\n"})])
        self.refused("D1", [dom("a", files={"src/lib.rs": "use std::{env, thread};\nfn f() { thread::spawn(|| {}); env::var(\"A\"); }\n"})])
        good = '#[cfg(test)]\nmod tests { use std::fs; #[test] fn t() { let _ = fs::read("x"); } }\n'
        self.clean([dom("a", files={"src/lib.rs": good})])
        self.clean([dom("a", files={"src/lib.rs": '#[cfg(test)]\nmod tests;\n', "src/tests.rs": "use std::env;\n"})])
        self.clean([dom("a", files={"src/lib.rs": '// std::fs::read\npub const S: &str = "std::net";\n'})])

    def test_no_reexport_of_the_wording(self):
        """Invariant: No crate re-exports the wording crate under another path.
        Regression: A kit crate writes `pub use faraday_strings::EN` and a module names the wording through it.
        Owner: tool"""
        w = dom("faraday-strings", wording=True)
        bad = kit("k", "organisms", deps=["faraday-strings"], files={"src/lib.rs": "pub use faraday_strings::EN;\n"})
        self.refused("V7", [w, bad])
        ok = kit("k", "organisms", deps=["faraday-strings"], files={"src/lib.rs": "use faraday_strings::EN;\n"})
        self.clean([w, ok])

    def test_kit_reexports_are_listed(self):
        """Invariant: A kit crate's `pub use` of a lower level is named in its `reexports`.
        Regression: An organism re-exports a molecule's type that its metadata does not list.
        Owner: tool"""
        atoms = kit("faraday-atoms", "atoms")
        src = {"src/lib.rs": "pub use faraday_atoms::Ui;\n"}
        self.refused("K7", [atoms, kit("o", "organisms", deps=["faraday-atoms"], files=src)])
        self.clean([atoms, kit("o", "organisms", deps=["faraday-atoms"], files=src, reexports=["faraday_atoms::Ui"])])

    def test_kit_names_only_the_ports_values(self):
        """Invariant: A kit crate names only the port's values module.
        Regression: The kit takes the port's `Event` to react to input itself.
        Owner: tool"""
        port = Crate("faraday-port", "port", values="values", no_std=True)
        k = lambda src: kit("k", "atoms", deps=["faraday-port"], files={"src/lib.rs": src})  # noqa: E731
        self.refused("P4", [port, k("use faraday_port::event::Event;\n")])
        self.refused("P4", [port, k("fn f(_: faraday_port::order::Order) {}\n")])
        self.clean([port, k("use faraday_port::values::Display;\n")])

    def test_runtime_orders_and_owner_names(self):
        """Invariant: Only the runtime names `Order::Exit`, `Order::Clean`, `Ask::Keep` and `Ask::Forget`, only an owner names `Top::Shared`, `Fx::Done` and `Effects::done`, only the vault owner `vaults::Close`, and only the session, the vault crates and the strip `session::AddKept`.
        Regression: A feature marks the process clean or ends the scope itself.
        Owner: tool"""
        port, kernel = Crate("faraday-port", "port", no_std=True), app("faraday-kernel", "kernel", deps=["faraday-port"])

        def f(src, **kw):
            return app("f", "feature", deps=["faraday-kernel", "faraday-port"], files={"src/lib.rs": src}, **kw)

        for src in (
            "use faraday_port::Order;\nfn a() { let _ = Order::Exit; }\n",
            "use faraday_port as port;\nfn a() { let _ = port::Order::Clean(true); }\n",
            "use faraday_port::Ask::{Keep as K};\nfn a() { let _ = K; }\n",
            "fn a(_: faraday_port::Exit) {}\n",
        ):
            self.refused("R6", [port, kernel, f(src)])
        self.clean([port, kernel, f("use faraday_port::Order;\nfn a() { let _ = Order::Print; }\n")])
        self.refused("R6", [port, kernel, f("use faraday_kernel::Top;\nfn a() { let _ = Top::Shared; }\n")])
        self.clean([port, kernel, f("use faraday_kernel::Top;\nfn a() { let _ = Top::Shared; }\n", owner=True)])
        # A42: a hand-placed Continue in a page fails (the type seals it; the lint names the ways round).
        self.refused("A42", [port, kernel, f("fn a() { let _ = faraday_present::FlowPress::Forward; }\n")])
        self.refused("A42", [port, kernel, f("fn a() { let _ = faraday_present::FlowPress::<u8, u8>::continue_hit(); }\n")])
        self.refused("A42", [port, kernel, f("fn a() { let _ = faraday_present::onward_button; }\n")])
        self.clean([port, kernel, f("#[cfg(test)]\nmod t { fn a() { let _ = faraday_present::onward_button; } }\n")])
        self.refused("A24", [port, kernel, f("use faraday_kernel::Fx;\nfn a() { let _ = Fx::Done; }\n")])
        self.refused("A24", [port, kernel, f("use faraday_kernel::Effects;\nfn a(e: Effects<u8, u8>) { let _ = e.done(1, 2); }\n")])
        self.refused("A24", [port, kernel, f("use faraday_kernel::Effects;\nfn a() { let _ = Effects::done; }\n")])
        self.clean([port, kernel, f("use faraday_kernel::Effects;\nfn a(e: Effects<u8, u8>) { let _ = e.done(1, 2); }\n", owner=True)])
        self.refused("A22", [port, kernel, f("use faraday_kernel::shared::vaults;\nfn a() { let _ = vaults::Close; }\n")])
        kept = "use faraday_kernel::shared::session;\nfn a(p: u8) { let _ = session::AddKept { policy: p }; }\n"
        self.refused("A22", [port, kernel, f(kept)])
        self.clean([port, kernel, app("faraday-vault-list", "feature", deps=["faraday-kernel", "faraday-port"], files={"src/lib.rs": kept})])
        loaded = "use faraday_kernel::shared::session;\nfn a(k: u8) { let _ = session::AddLoaded(k); }\n"
        self.refused("A22", [port, kernel, f(loaded)])
        self.refused("A22", [port, kernel, app("faraday-strip", "feature", deps=["faraday-kernel", "faraday-port"], files={"src/lib.rs": loaded})])
        self.clean([port, kernel, app("faraday-vault-contents", "feature", deps=["faraday-kernel", "faraday-port"], files={"src/lib.rs": loaded})])

    def test_root_builds_no_event(self):
        """Invariant: A root crate makes no `port::Event`.
        Regression: A root injects a Tick event of its own instead of the adapters' polls.
        Owner: tool"""
        port = Crate("faraday-port", "port", no_std=True)

        def r(src):
            return Crate("r", "root", ships=False, deps=["faraday-port"], files={"src/lib.rs": src})

        self.refused("S6", [port, r("use faraday_port::Event;\nfn f() -> Event { Event::Tick }\n")])
        self.clean([port, r("use faraday_port::Event;\nfn f() -> Option<Event> { None }\n")])

    def test_only_own_crate_names_update(self):
        """Invariant: Outside the kernel, only a feature's own crate names its `update`, its tests included.
        Regression: A composite calls a child's `update` directly and skips `refuses`.
        Owner: tool"""
        child = app("faraday-child", "feature")
        bad = app("c", "composite", deps=["faraday-child"], files={"src/lib.rs": "use faraday_child::update;\n"})
        self.refused("A9", [child, bad])
        test_use = app("c", "composite", deps=["faraday-child"], files={"tests/t.rs": "fn t() { faraday_child::update::step(); }\n"})
        self.refused("A9", [child, test_use])
        self.clean([child, app("c", "composite", deps=["faraday-child"], files={"src/lib.rs": "use faraday_child::Msg;\n"})])

    def test_flow_models_are_filled_once(self):
        """Invariant: A type that implements `StepFlow` implements neither `Present` nor `Page`.
        Regression: A flow writes its own `Present`, so its model is filled twice.
        Owner: tool"""
        flow = "struct S;\nimpl StepFlow for S {\n    const NAVIGATION: N = Navigation::Runner(S::go);\n    fn allow() {}\n}\n"
        self.refused("V12", [app("f", "feature", files={"src/lib.rs": flow + "impl<'a> Present for S {}\n"})])
        self.refused("V12", [app("f", "feature", files={"src/lib.rs": flow + "impl faraday_present::Page for S {}\n"})])
        self.clean([app("f", "feature", files={"src/lib.rs": flow + "impl ShowFlow for S {}\n"})])

    def test_state_fields_are_private(self):
        """Invariant: A type that implements `AtLock` outside the kernel has no `pub` field.
        Regression: A feature's `State` publishes a field so its composite reads it.
        Owner: tool"""
        bad = "pub struct State { pub keys: u8 }\nimpl AtLock for State {}\n"
        self.refused("A7", [app("f", "feature", files={"src/lib.rs": bad})])
        derived = "#[derive(AtLock)]\npub struct State(pub u8);\n"
        self.refused("A7", [app("f", "feature", files={"src/lib.rs": derived})])
        good = "#[derive(AtLock)]\npub struct State { pub(crate) keys: u8, c: u8 }\n"
        self.clean([app("f", "feature", files={"src/lib.rs": good})])

    def test_a_struct_derives_at_lock(self):
        """Invariant: A struct outside the kernel derives `AtLock`; a hand-written impl is refused unless listed, and an enum may write it.
        Regression: A state's hand-written `AtLock` forgets a new field, so a lock leaves it behind.
        Owner: tool"""
        by_hand = "pub struct State { a: u8 }\nimpl AtLock for State {}\n"
        self.refused("A11", [app("f", "feature", files={"src/lib.rs": by_hand})])
        renamed = "use faraday_kernel::AtLock as Lock;\n"
        self.refused("A11", [app("f", "feature", files={"src/lib.rs": renamed})])
        alias = "pub struct State { a: u8 }\ntype S = State;\nimpl AtLock for S {}\n"
        self.refused("A11", [app("f", "feature", files={"src/lib.rs": alias})])
        an_enum = "pub enum Step { A }\nimpl AtLock for Step {}\n"
        self.clean([app("f", "feature", files={"src/lib.rs": an_enum})])

    def test_a_lock_that_holds_nothing_is_declared(self):
        """Invariant: A hand `AtLock` that holds nothing, on a struct or an enum, a crate's own macro that writes one, and a `Holds` literal that sets nothing are refused; the kernel's declarations pass.
        Regression: An enum's hand impl said `Holds::NONE` and an empty `hide`, out of sight of the struct rule, so nothing counted it.
        Owner: tool"""
        empty = "pub enum Sheet { Shut }\nimpl AtLock for Sheet {\n    fn holds(&self) -> Holds { Holds::NONE }\n    fn hide(&mut self) {}\n    fn stick_arrived(&mut self) {}\n    fn at_lock(&mut self) { *self = Sheet::Shut; }\n}\n"
        self.refused("A11", [app("f", "feature", files={"src/lib.rs": empty})])
        by_macro = "macro_rules! lock { ($t:ty) => { impl AtLock for $t {} }; }\n"
        self.refused("A11", [app("f", "feature", files={"src/lib.rs": by_macro})])
        literal = "fn h() -> Holds { Holds { kept: false, typed: false, ..Holds::NONE } }\n"
        self.refused("A11", [app("f", "feature", files={"src/lib.rs": literal})])
        holds = "pub enum Sheet { Open(u8), Shut }\nimpl AtLock for Sheet {\n    fn holds(&self) -> Holds { Holds { typed: matches!(self, Sheet::Open(_)), ..Holds::NONE } }\n    fn hide(&mut self) {}\n    fn at_lock(&mut self) { *self = Sheet::Shut; }\n}\n"
        declared = "pub enum Sheet { Shut }\nfaraday_kernel::reset_at_lock!(Sheet => Sheet::Shut);\n"
        self.clean([app("f", "feature", files={"src/lib.rs": holds}), app("g", "feature", files={"src/lib.rs": declared})])


class Pub(Base):
    def kernel(self, listed, uses):
        src = uses + "macro_rules! public_domain { ($($t:ty),*) => {}; }\npublic_domain!(" + listed + ");\n"
        return app("faraday-kernel", "kernel", deps=["faraday-d"], files={"src/message.rs": src, "src/lib.rs": "mod message;\n"})

    def test_the_public_list_refuses_a_secret(self):
        """Invariant: A type in the kernel's `public_domain!` list that holds a secret type (directly or through a type of its crate), derives or implements a wipe, or cannot be found is refused; a type of plain data passes.
        Regression: The domain's public list grew by a type that carried a seed, so the seed was logged with every message carrying it.
        Owner: tool"""
        domain = "pub struct Name { text: String }\npub enum Kind { Secret, Sealed }\npub struct Held { seed: Secret<[u8; 64]> }\npub struct Outer { inner: Inner }\nstruct Inner(SecretText);\n#[derive(Clone, Zeroize, ZeroizeOnDrop)]\npub struct Wiped(u8);\npub struct Own(u8);\nimpl Wipe for Own {}\n"
        d = dom("faraday-d", files={"src/lib.rs": domain})
        uses = "use faraday_d::{Held, Kind, Name, Outer, Own, Wiped};\nuse faraday_d::Missing;\n"
        for bad in ("Held", "Outer", "Wiped", "Own", "Missing", "SecretText"):
            self.refused("PUB", [d, self.kernel(bad, uses)])
        self.clean([d, self.kernel("Name, Kind", uses)])


class K8(Base):
    KERNEL = app("faraday-kernel", "kernel")

    def k8(self, files, ceiling=None):
        crates = [self.KERNEL, app("f", "feature", deps=["faraday-kernel"], files=files)]
        ws = Workspace(crates)
        self.addCleanup(ws.close)
        if ceiling is not None:
            (Path(ws.root) / "tools").mkdir()
            (Path(ws.root) / ll.K8_FILE).write_text(json.dumps(ceiling))
        _, items = ll.run(ws.meta, ws.root)
        return [i for i in items if i[0] == "K8"], ll.run.notes

    def test_each_rule_refuses_its_hit(self):
        """Invariant: A screen that places panes, draws a menu page's content, builds session rows, iterates the session for rows or builds a Forward button itself is refused, and each refusal names its kind.
        Regression: Pages call the pane functions and build shared parts themselves instead of through their template.
        Owner: tool"""
        cases = {
            "a": ("page", "use faraday_templates::panes::list_detail;\n"),
            "b": ("page", "use faraday_templates::menu_page::page_span;\nfn f() { content::draw(); }\n"),
            "c": ("present", "fn f() { let _ = SessionPaneModel::empty(); }\n"),
            "d": ("present", "impl StepFlow for X {}\nfn f(view: V) { for k in view.session.keys().iter() {} }\n"),
            "e": ("present", "fn f() { let _ = B { press: FlowPress::Forward }; }\n"),
            "f": ("page", "fn f(ui: &mut Ui) { ui.clear_hits(); }\n"),
            "g": ("present", "fn f() { let _ = Dest { badge: Badge::Count(3), flows: 0 }; }\n"),
        }
        for k, (module, src) in cases.items():
            items, _ = self.k8({f"src/{module}.rs": src})
            self.assertTrue(any(f"rule {k}:" in i[2] for i in items), f"{k}: {items}")
            self.assertIn(ll.K8_KIND[k], items[0][2])

    def test_a_page_never_builds_the_session_pane(self):
        """Invariant: A model literal of the session pane, or a pane's `holding` filled with groups, outside the session owner is refused as rule c; the session owner and a `holding()` with no groups are not.
        Regression: A page builds its own session pane model beside the frame's, so the pane differs from page to page.
        Owner: tool"""
        for src in (
            "fn f() { let _ = SessionPaneModel { heading: h }; }\n",
            "fn f(p: P) { let _ = p.holding(groups); }\n",
        ):
            items, _ = self.k8({"src/present.rs": src})
            self.assertTrue(any("rule c:" in i[2] for i in items), f"{src}: {items}")
        items, _ = self.k8({"src/present.rs": "fn f(s: S) { s.check().holding(); }\nfn g(m: SessionPaneModel<'s, P>) {}\n"})
        self.assertEqual(items, [])
        crates = [self.KERNEL, app("faraday-session", "feature", deps=["faraday-kernel"], files={"src/present.rs": "fn f() { SessionPaneModel::empty(h, n, false).holding(g); }\n"})]
        ws = Workspace(crates)
        self.addCleanup(ws.close)
        _, items = ll.run(ws.meta, ws.root)
        self.assertEqual([i for i in items if i[0] == "K8"], [])

    def test_a_destination_badge_is_the_frames_alone(self):
        """Invariant: A destination badge, a `NavModel` or a `Dest` literal built in a feature is refused as rule g; the product frames and the device composite's badges module build them, and an enum named `Dest` is no literal.
        Regression: A page fills its own destination badge or navigation model beside the frame's, so a count differs from page to page.
        Owner: tool"""
        for src in (
            "fn f() { let _ = Badge::Dot; }\n",
            "fn f() { let _ = NavModel { dests: d, many: m }; }\n",
        ):
            items, _ = self.k8({"src/present.rs": src})
            self.assertTrue(any("rule g:" in i[2] for i in items), f"{src}: {items}")
        items, _ = self.k8({"src/copy.rs": "pub(crate) enum Dest { Open }\nfn f() { let _ = Dest::Open; }\n"})
        self.assertEqual(items, [])
        for name, file in (
            ("faraday-device", "src/badges.rs"),
            ("faraday-device", "src/nav.rs"),
        ):
            crates = [self.KERNEL, app(name, "feature", deps=["faraday-kernel"], files={file: "fn f() { let _ = Badge::Count(1); }\n"})]
            ws = Workspace(crates)
            self.addCleanup(ws.close)
            _, items = ll.run(ws.meta, ws.root)
            self.assertEqual([i for i in items if i[0] == "K8"], [], name)
        for name in ("faraday-device-product", "faraday-online"):
            crates = [self.KERNEL, app(name, "feature", deps=["faraday-kernel"], files={"src/present.rs": "fn f() { let _ = Badge::Count(1); }\n"})]
            ws = Workspace(crates)
            self.addCleanup(ws.close)
            _, items = ll.run(ws.meta, ws.root)
            self.assertTrue([i for i in items if i[0] == "K8"], f"{name}: a product frame builds no badge")
        crates = [self.KERNEL, app("faraday-device", "feature", deps=["faraday-kernel"], files={"src/frame.rs": "fn f() { let _ = Badge::Dot; }\n"})]
        ws = Workspace(crates)
        self.addCleanup(ws.close)
        _, items = ll.run(ws.meta, ws.root)
        self.assertTrue([i for i in items if i[0] == "K8"], "the device composite outside its badges module is refused")

    def test_clean_page_passes(self):
        """Invariant: A page that draws only through `ui.within` and a template passes.
        Regression: A rule matches a clean page.
        Owner: tool"""
        items, notes = self.k8({"src/page.rs": "fn f(ui: &mut Ui) { ui.within(); }\n"})
        self.assertEqual((items, notes), ([], []))

    def test_ratchet_rise_fails_and_fall_passes(self):
        """Invariant: A count above its ceiling fails, one at it passes, and one below it passes and says to lower the ceiling.
        Regression: A new page calls a pane function while the ceiling stands, or a fixed hit leaves the ceiling high.
        Owner: tool"""
        src = {"src/page.rs": "use faraday_templates::panes::list_detail;\n"}
        self.assertTrue(self.k8(src, {"a": 0})[0])
        self.assertEqual(self.k8(src, {"a": 1})[0], [])
        items, notes = self.k8(src, {"a": 2})
        self.assertEqual(items, [])
        self.assertTrue(any("lower it" in n for n in notes))


class V30(Base):
    KERNEL = app("faraday-kernel", "kernel")

    def v30(self, files, ceiling=None):
        crates = [self.KERNEL, app("f", "feature", deps=["faraday-kernel"], files=files)]
        ws = Workspace(crates)
        self.addCleanup(ws.close)
        if ceiling is not None:
            (Path(ws.root) / "tools").mkdir()
            (Path(ws.root) / ll.V30_FILE).write_text(json.dumps(ceiling))
        _, items = ll.run(ws.meta, ws.root)
        return [i for i in items if i[0] == "V30"], ll.run.notes

    def test_unrouted_field_ratchet(self):
        """Invariant: A field built with `KeyFn::root()` counts against the ceiling: above it fails, at it passes, below it passes and says to lower it.
        Regression: A new page leaves its keys to the root's per-page routing while the ceiling stands.
        Owner: tool"""
        src = {"src/present.rs": "fn f() { let _ = KeyFn::root(); }\n"}
        self.assertTrue(self.v30(src, {"root": 0})[0])
        self.assertEqual(self.v30(src, {"root": 1})[0], [])
        items, notes = self.v30(src, {"root": 2})
        self.assertEqual(items, [])
        self.assertTrue(any("lower it" in n for n in notes))

    def test_unrouted_passphrase_counts(self):
        """Invariant: A passphrase drawn with `pass_model(` (no route) counts against the ceiling as `KeyFn::root()` does; `pass_model_keyed(` and the wrapper's own definition do not.
        Regression: A new page drew a passphrase with the unkeyed wrapper, its keys left off the route, and the count stood still.
        Owner: tool"""
        src = {"src/present.rs": "fn pass_model() {}\nfn f() { let _ = pass_model(v, to); let _ = pass_model_keyed(v, to, k); }\n"}
        self.assertEqual(self.v30(src, {"root": 1})[0], [])
        self.assertTrue(self.v30(src, {"root": 0})[0])


class Nav(Base):
    KERNEL = app("faraday-kernel", "kernel")
    OWN = "pub struct F;\nimpl StepFlow for F { type Step = S; }\n"
    RUNNER = "pub struct G;\nimpl StepFlow for G { const NAVIGATION: Navigation<G> = Navigation::Runner(G::go); }\n"

    def nav(self, files, ceiling=None):
        crates = [self.KERNEL, app("f", "feature", deps=["faraday-kernel"], files=files)]
        ws = Workspace(crates)
        self.addCleanup(ws.close)
        if ceiling is not None:
            (Path(ws.root) / "tools").mkdir()
            (Path(ws.root) / ll.NAV_FILE).write_text(json.dumps(ceiling))
        _, items = ll.run(ws.meta, ws.root)
        return [i for i in items if i[0] == "NAV"], ll.run.notes

    def test_flow_on_own_navigation_ratchet(self):
        """Invariant: A step flow that does not name `Navigation::Runner` counts against its crate's ceiling: above it fails, at it passes, below it passes and says to lower it; a flow on the runner counts nothing.
        Regression: A new flow wrote its own Back and Open while the ceiling stood, or a flow moved to the runner and the ceiling stayed high.
        Owner: tool"""
        src = {"src/update.rs": self.OWN + self.RUNNER}
        self.assertTrue(self.nav(src, {"crates": {}})[0])
        self.assertEqual(self.nav(src, {"crates": {"f": 1}})[0], [])
        items, notes = self.nav(src, {"crates": {"f": 2}})
        self.assertEqual(items, [])
        self.assertTrue(any("lower it" in n for n in notes))

    def test_only_the_flow_body_is_read(self):
        """Invariant: `Navigation::Runner` named by another impl does not make a flow that leaves `NAVIGATION` out count as on the runner.
        Regression: The runner's name anywhere in the file hid a flow on Own.
        Owner: tool"""
        src = {"src/update.rs": self.RUNNER + self.OWN}
        self.assertEqual(self.nav(src, {"crates": {"f": 1}})[0], [])
        self.assertTrue(self.nav(src, {"crates": {"f": 0}})[0])


class Anchors(Base):
    KERNEL = app("faraday-kernel", "kernel")
    OK = (
        "pub const ANCHORS: &[Anchor] = &[Anchor { scope: \"a.Page\", n: 0 }, SCROLL];\n"
        "pub(crate) const SCROLL: Anchor = Anchor { scope: \"a.Page\", n: 1 };\n"
    )

    def anch(self, *crates):
        ws = Workspace([self.KERNEL, *crates])
        self.addCleanup(ws.close)
        _, items = ll.run(ws.meta, ws.root)
        return [i for i in items if i[0] == "ANCH"]

    def feat(self, name, lib, files=None):
        return app(name, "feature", deps=["faraday-kernel"], files={"src/lib.rs": lib, **(files or {})})

    def test_a_drawn_anchor_no_list_holds_is_refused(self):
        """Invariant: An anchor a crate draws, as a `const` or in a sheet, is in that crate's `ANCHORS`; a crate that lists all it draws passes.
        Regression: A scan, a power sheet's scroll and a seeds hold were drawn under anchors no list declared, and nothing saw them numbered twice.
        Owner: tool"""
        self.assertEqual(self.anch(self.feat("a", self.OK)), [])
        unlisted = self.OK + "const HOLD: Anchor = Anchor { scope: \"a.Hold\", n: 2 };\n"
        self.assertTrue(self.anch(self.feat("a", unlisted)))
        inline = self.OK + "fn f() -> S { S { scroll: Anchor { scope: \"a.Page\", n: 7 } } }\n"
        self.assertTrue(self.anch(self.feat("a", inline)))

    def test_a_const_in_a_module_is_found_by_its_path(self):
        """Invariant: An `ANCHORS` entry that names a `const` of another file of the crate declares that anchor; a const of that file the list leaves out is refused.
        Regression: A hold drawn in `present.rs` and listed by a bare name matched a same-named const elsewhere.
        Owner: tool"""
        files = {"src/present.rs": "pub(crate) const HOLD: Anchor = Anchor { scope: \"a.Hold\", n: 2 };\n"}
        listed = "mod present;\npub const ANCHORS: &[Anchor] = &[present::HOLD];\n"
        self.assertEqual(self.anch(self.feat("a", listed, files)), [])
        self.assertTrue(self.anch(self.feat("a", "mod present;\npub const ANCHORS: &[Anchor] = &[];\n", files)))

    def test_an_anchor_declared_twice_is_refused(self):
        """Invariant: One scope and number appears once in a crate's `ANCHORS`.
        Regression: A scroll numbered like a hold of the same scope shared its kept offset with it.
        Owner: tool"""
        twice = self.OK.replace("SCROLL]", "SCROLL, Anchor { scope: \"a.Page\", n: 1 }]")
        self.assertTrue(self.anch(self.feat("a", twice)))

    def test_one_scope_in_two_crates_is_refused(self):
        """Invariant: A scope belongs to one crate: a second crate that draws or declares it is refused, whatever its numbers.
        Regression: The vault pages and their composite drew under one scope, so one's kept scroll was the other's.
        Owner: tool"""
        other = self.OK.replace("n: 1", "n: 5")
        self.assertEqual(self.anch(self.feat("a", self.OK), self.feat("b", other.replace("a.Page", "b.Page"))), [])
        self.assertTrue(self.anch(self.feat("a", self.OK), self.feat("b", other)))

    def test_a_number_worked_out_needs_its_scope_declared(self):
        """Invariant: An anchor whose number is worked out (a scroll per round) passes when the crate's `ANCHORS` holds an entry of its scope, and is refused when it does not.
        Regression: A scroll keyed by a round or a device was drawn under a scope no list named.
        Owner: tool"""
        dyn = "fn scroll(n: u32) -> Anchor { Anchor { scope: \"a.Round\", n } }\n"
        self.assertTrue(self.anch(self.feat("a", self.OK + dyn)))
        listed = self.OK.replace("SCROLL]", "SCROLL, Anchor { scope: \"a.Round\", n: 0 }]")
        self.assertEqual(self.anch(self.feat("a", listed + dyn)), [])


class Camera(Base):
    KERNEL = app("faraday-kernel", "kernel")

    def found(self, rule, files, ceiling=None, name="f", role="composite"):
        crates = [self.KERNEL, app(name, role, deps=["faraday-kernel"], files=files)]
        ws = Workspace(crates)
        self.addCleanup(ws.close)
        if ceiling is not None:
            (Path(ws.root) / "tools").mkdir()
            (Path(ws.root) / ll.STICK_FILE).write_text(json.dumps(ceiling))
        _, items = ll.run(ws.meta, ws.root)
        return [i for i in items if i[0] == rule], ll.run.notes

    def test_a_dropped_camera_hold_is_refused(self):
        """Invariant: A route that drops a child's `Camera(..)` out is refused, alone or in an or-arm, and a `// quiet:` comment does not let it by; a route that sends it on passes.
        Regression: A composite dropped the camera's hold, so no frame of the stream reached the scan and a stick was not held back while the camera was on.
        Owner: tool"""
        dropped = "fn r(o: O) -> Route { match o {\n    // quiet: none\n    O::Camera(_) | O::Left => Route::Drop,\n    O::Other => Route::To(M::Other),\n} }\n"
        self.assertTrue(self.found("CAM", {"src/update.rs": dropped})[0])
        routed = "fn r(o: O) -> Route { match o {\n    O::Camera(on) => Route::To(M::Camera(on)),\n    // quiet: no press\n    O::Left => Route::Drop,\n} }\n"
        self.assertEqual(self.found("CAM", {"src/update.rs": routed})[0], [])

    def test_a_copy_of_stick_in_counts_against_its_ceiling(self):
        """Invariant: A statement reading `sticks.attached` and `sticks.listed.is_empty()` together counts against its crate's ceiling: above it fails, at it passes, below it passes and says to lower it; either read alone does not count.
        Regression: A screen worked out a stick in the way for itself, and drifted from `Facts::stick_in()`.
        Owner: tool"""
        copy = {"src/present.rs": "fn f(v: V) -> bool { let s = v.facts.sticks.attached || !v.facts.sticks.listed.is_empty(); s }\n"}
        self.assertTrue(self.found("STICK", copy, name="f", role="feature")[0])
        self.assertEqual(self.found("STICK", copy, {"crates": {"f": 1}}, role="feature")[0], [])
        items, notes = self.found("STICK", copy, {"crates": {"f": 2}}, role="feature")
        self.assertEqual(items, [])
        self.assertTrue(any("lower it" in n for n in notes))
        alone = {"src/present.rs": "fn f(v: V) -> bool { let a = v.facts.sticks.attached; let b = v.facts.sticks.listed.is_empty(); a || !b }\n"}
        self.assertEqual(self.found("STICK", alone, role="feature")[0], [])


class Wipe(Base):
    def wipe(self, files, ceiling=None):
        ws = Workspace([dom("faraday-x", files=files)])
        self.addCleanup(ws.close)
        if ceiling is not None:
            (Path(ws.root) / "tools").mkdir()
            (Path(ws.root) / ll.WIPE_FILE).write_text(json.dumps(ceiling))
        _, items = ll.run(ws.meta, ws.root)
        return [i for i in items if i[0] == "WIPE"], ll.run.notes

    def test_hand_wipe_ratchet(self):
        """Invariant: A hand-written `impl Drop` that zeroizes counts against its crate's ceiling: above it fails, at it passes, below it passes and says to lower it.
        Regression: A new secret type wrote its own wipe by hand, which can forget a field or the `Drop`, while its crate's count stood still.
        Owner: tool"""
        src = {"src/lib.rs": "pub struct K([u8; 32]);\nimpl<T: Zeroize> Drop for K {\n    fn drop(&mut self) { self.0.zeroize(); }\n}\n"}
        items, _ = self.wipe(src, {"faraday-x": 0})
        self.assertTrue(items)
        self.assertIn("src/lib.rs:2", items[0][1])
        self.assertTrue(self.wipe(src)[0])
        self.assertEqual(self.wipe(src, {"faraday-x": 1})[0], [])
        items, notes = self.wipe(src, {"faraday-x": 2})
        self.assertEqual(items, [])
        self.assertTrue(any("lower it" in n for n in notes))

    def test_only_a_drop_that_zeroizes_counts(self):
        """Invariant: A `Drop` that does not zeroize, a `Zeroize` impl without a `Drop`, the derive and a test module's `Drop` are not hand wipes.
        Regression: The count took every `Drop` (a file closed, a lock released) or the derive's users, so it could not fall to what is left to move.
        Owner: tool"""
        src = {"src/lib.rs": (
            "pub struct F(u8);\nimpl Drop for F { fn drop(&mut self) { close(self.0); } }\n"
            "pub struct Z(u8);\nimpl Zeroize for Z { fn zeroize(&mut self) { self.0.zeroize(); } }\n"
            "#[derive(Wipe)]\npub struct W([u8; 32]);\n"
            "#[cfg(test)]\nmod tests {\n    struct T(u8);\n    impl Drop for T { fn drop(&mut self) { self.0.zeroize(); } }\n}\n"
        )}
        self.assertEqual(self.wipe(src, {"faraday-x": 0}), ([], []))


class Intake(Base):
    def found(self, files, ceiling=None, layer="app"):
        crate = app("f", "feature", files=files) if layer == "app" else dom("f", files=files)
        ws = Workspace([crate])
        self.addCleanup(ws.close)
        if ceiling is not None:
            (Path(ws.root) / "tools").mkdir()
            (Path(ws.root) / ll.INTAKE_FILE).write_text(json.dumps(ceiling))
        _, items = ll.run(ws.meta, ws.root)
        return [i for i in items if i[0] == "INTAKE"], ll.run.notes

    def test_a_reader_named_in_an_app_crate_counts_against_its_ceiling(self):
        """Invariant: A codec or bip reader named in an app crate, by its whole path, through an imported type or module, or imported itself, counts against the crate's ceiling: above it fails, at it passes, below it passes and says to lower it.
        Regression: A feature read a codex32 header, a CompactSeedQR or a link itself, beside the intake's reading, and nothing counted it.
        Owner: tool"""
        src = {"src/lib.rs": (
            "use faraday_bip::codex32::Codex32;\nuse faraday_codec::classify::is_compact_seedqr;\nuse faraday_codec::bip21;\n"
            "fn a(t: &str) -> bool { Codex32::parse(t).is_ok() }\n"
            "fn b(t: &str) -> bool { bip21::parse(t).is_ok() }\n"
            "fn c(t: &[u8]) -> bool { faraday_codec::kef::recognize(t).is_some() }\n"
        )}
        items, _ = self.found(src, {"crates": {"f": 3}})
        self.assertEqual(len(items), 4)
        self.assertTrue(self.found(src)[0])
        self.assertEqual(self.found(src, {"crates": {"f": 4}})[0], [])
        items, notes = self.found(src, {"crates": {"f": 5}})
        self.assertEqual(items, [])
        self.assertTrue(any("lower it" in n for n in notes))

    def test_the_intake_a_writer_and_test_code_do_not_count(self):
        """Invariant: A call to faraday-intake, a codec writer (an encode), a domain crate's own reading and a test module's reading are not counted.
        Regression: The count took the intake's own callers or encoders, so it could not fall to what is left to move.
        Owner: tool"""
        src = {"src/lib.rs": (
            "fn a(t: &[u8]) -> bool { faraday_intake::compact_seedqr(t).is_some() }\n"
            "fn b(t: &[u8]) -> Vec<u8> { faraday_codec::qr::encode(t) }\n"
            "#[cfg(test)]\nmod tests {\n    fn c(t: &str) -> bool { faraday_bip::codex32::Codex32::parse(t).is_ok() }\n}\n"
        )}
        self.assertEqual(self.found(src, {"crates": {}}), ([], []))
        reader = {"src/lib.rs": "fn a(t: &str) -> bool { faraday_bip::codex32::Codex32::parse(t).is_ok() }\n"}
        self.assertEqual(self.found(reader, {"crates": {}}, layer="domain")[0], [])


class Gate(Base):
    KERNEL = app("faraday-kernel", "kernel")

    def found(self, files, ceiling=None, name="f", role="composite"):
        crates = [self.KERNEL, app(name, role, deps=["faraday-kernel"], files=files)]
        ws = Workspace(crates)
        self.addCleanup(ws.close)
        if ceiling is not None:
            (Path(ws.root) / "tools").mkdir()
            (Path(ws.root) / ll.GATE_FILE).write_text(json.dumps(ceiling))
        _, items = ll.run(ws.meta, ws.root)
        return [i for i in items if i[0] == "GATE"], ll.run.notes

    def test_a_new_stick_gate_outside_the_features_is_refused(self):
        """Invariant: A crate anywhere under `app/` (a composite, a part, the present crate, a feature) that calls `.stick_in()`, `.may_load_keys()` or `.no_stick()` counts against its ceiling: with none it is refused, at it passes, below it passes and says to lower it; a call in a test module does not count.
        Regression: The gate's lint read only `app/features/`, so a composite or a part could ask the stick for itself, or mint the proof that none is in, and nothing counted it.
        Owner: tool"""
        for role in ("composite", "part", "present", "feature"):
            for call in ("stick_in", "may_load_keys", "no_stick"):
                src = {"src/update.rs": f"fn f(v: V) -> bool {{ v.facts.{call}().is_some() }}\n"}
                self.assertTrue(self.found(src, role=role)[0], (role, call))
        two = {"src/update.rs": "fn f(v: V) -> bool { v.facts.stick_in() || v.facts.no_stick().is_none() }\n"}
        self.assertEqual(len(self.found(two)[0]), 2)
        self.assertEqual(self.found(two, {"crates": {"f": 2}})[0], [])
        items, notes = self.found(two, {"crates": {"f": 3}})
        self.assertEqual(items, [])
        self.assertTrue(any("GATE f" in n and "lower it" in n for n in notes))
        tested = {"src/update.rs": "#[cfg(test)]\nmod tests {\n    fn f(v: V) -> bool { v.facts.stick_in() }\n}\n"}
        self.assertEqual(self.found(tested)[0], [])


class Waits(Base):
    KERNEL = app("faraday-kernel", "kernel")

    def found(self, files, ceiling=None, name="f", role="feature"):
        crates = [self.KERNEL, app(name, role, deps=["faraday-kernel"], files=files)]
        ws = Workspace(crates)
        self.addCleanup(ws.close)
        if ceiling is not None:
            (Path(ws.root) / "tools").mkdir()
            (Path(ws.root) / ll.WAIT_FILE).write_text(json.dumps(ceiling))
        _, items = ll.run(ws.meta, ws.root)
        return [i for i in items if i[0] == "WAIT"], ll.run.notes

    def test_a_ticket_kept_by_hand_counts_against_the_crates_ceiling(self):
        """Invariant: A `wrapping_add(1)` counter, a `ticket` or `*_ticket` number field of type `u32`, `u64` or an `Option` of one, and an `Option<AskId>` field each count against the crate's ceiling: with none they are refused, at it they pass, below it they pass and say to lower it; a parameter, a `let`, the kernel's `Ticket`, a field of another name and code in a test module do not count.
        Regression: A feature kept its own ticket beside the kernel's `Waiting`, forgot it at a reset, and a late answer landed on the wrong screen; no ratchet counted such a ticket.
        Owner: tool"""
        hits = {
            "a counter": "fn f(s: &mut S) { s.round = s.round.wrapping_add(1); }\n",
            "a ticket field": "pub struct S { ticket: u32, }\n",
            "a named ticket field": "pub struct S { pub(crate) write_ticket: u64, }\n",
            "an optional ticket": "pub struct S { ticket: Option<u32>, }\n",
            "a variant's ticket": "enum M { Read { ticket: u32, done: bool } }\n",
            "an ask": "pub struct S { stream: Option<AskId>, }\n",
        }
        for what, src in hits.items():
            files = {"src/state.rs": src}
            self.assertEqual(len(self.found(files)[0]), 1, what)
            self.assertEqual(self.found(files, {"crates": {"f": 1}})[0], [], what)
            items, notes = self.found(files, {"crates": {"f": 2}})
            self.assertEqual(items, [], what)
            self.assertTrue(any("WAIT f" in n and "lower it" in n for n in notes), what)
        misses = {
            "a parameter": "fn f(ticket: u32) -> u32 { ticket }\n",
            "a let": "fn f() { let ticket: u32 = 0; let _ = ticket; }\n",
            "the kernel's ticket": "pub struct S { ticket: Ticket, wait: Waiting, }\n",
            "another name": "pub struct S { count: u32, stream: AskId, }\n",
            "another step": "fn f(n: u32) -> u32 { n.wrapping_add(2) }\n",
            "a test": "#[cfg(test)]\nmod tests {\n    fn f(s: &mut S) { s.n = s.n.wrapping_add(1); }\n    struct T { ticket: u32, }\n}\n",
        }
        for what, src in misses.items():
            self.assertEqual(self.found({"src/state.rs": src})[0], [], what)

    def test_the_kernels_own_waiting_is_not_counted(self):
        """Invariant: The kernel's `handle.rs`, where `Waiting` and `WaitingSet` count, is not a hand ticket; another kernel file that counts is.
        Regression: The ratchet counted the kernel's own `begin`, so the type that replaces hand tickets held a ceiling of its own.
        Owner: tool"""
        count = "fn f(s: &mut S) { s.n = s.n.wrapping_add(1); }\n"
        kernel = app("faraday-kernel", "kernel", files={"src/handle.rs": count})
        ws = Workspace([kernel])
        self.addCleanup(ws.close)
        _, items = ll.run(ws.meta, ws.root)
        self.assertEqual([i for i in items if i[0] == "WAIT"], [])
        kernel = app("faraday-kernel", "kernel", files={"src/flow.rs": count})
        ws = Workspace([kernel])
        self.addCleanup(ws.close)
        _, items = ll.run(ws.meta, ws.root)
        self.assertEqual(len([i for i in items if i[0] == "WAIT"]), 1)


class Allow(Base):
    def found(self, files, ceiling=None):
        ws = Workspace([app("f", "feature", files=files)])
        self.addCleanup(ws.close)
        if ceiling is not None:
            (Path(ws.root) / "tools").mkdir()
            (Path(ws.root) / ll.ALLOW_FILE).write_text(json.dumps(ceiling))
        _, items = ll.run(ws.meta, ws.root)
        return [i for i in items if i[0] == "ALLOW"], ll.run.notes

    def test_a_feature_says_which_presses_practice_and_busy_refuse(self):
        """Invariant: An `impl Feature` or `impl StepFlow` without its own `fn allow` counts against the crate's ceiling: with none it is refused, at it passes, below it passes and says to lower it; one with `fn allow` and one in a test module do not count.
        Regression: A new press that makes a secret in Practice was left to the feature's own `refuses`, which forgot it, and nothing counted the features that had not said.
        Owner: tool"""
        bare = {"src/update.rs": "struct F;\nimpl Feature for F {\n    fn update() {}\n}\nstruct G;\nimpl faraday_kernel::StepFlow for G {}\n"}
        self.assertEqual(len(self.found(bare)[0]), 2)
        self.assertEqual(self.found(bare, {"crates": {"f": 2}})[0], [])
        items, notes = self.found(bare, {"crates": {"f": 3}})
        self.assertEqual(items, [])
        self.assertTrue(any("ALLOW f" in n and "lower it" in n for n in notes))
        marked = {"src/update.rs": "struct F;\nimpl Feature for F {\n    fn allow(m: &Msg) -> Allow { match m { Msg::A => Allow::ALWAYS } }\n}\n"}
        self.assertEqual(self.found(marked)[0], [])
        tested = {"src/update.rs": "#[cfg(test)]\nmod tests {\n    struct F;\n    impl Feature for F {}\n}\n"}
        self.assertEqual(self.found(tested)[0], [])


class K9(Base):
    KERNEL = app("faraday-kernel", "kernel")
    # Per rule: (rule, file, a violating source, a clean source). Every shape the rule must see and
    # every renamed or wrapped form of it, each a source that fails.
    BAD = {
        "a field": ("a", "src/state.rs", "pub struct S { pass: SecretText, }\n"),
        "a phrase name": ("a", "src/state.rs", "pub struct S { phrase: SecretText, }\n"),
        "a option": ("a", "src/state.rs", "pub struct S { pass: Option<SecretText>, }\n"),
        "a boxed": ("a", "src/state.rs", "pub struct S { pass: Box<SecretText>, }\n"),
        "a array": ("a", "src/state.rs", "pub struct S { pass: [SecretText; 2], }\n"),
        "a tuple struct": ("a", "src/state.rs", "pub struct Typed(SecretText);\n"),
        "a type alias": ("a", "src/state.rs", "type P = SecretText;\npub struct S { pass: P, }\n"),
        "a use rename": ("a", "src/state.rs", "use faraday_text::SecretText as Held;\npub struct S { pass: Held, }\n"),
        "a feature shared": ("a", "src/shared/state.rs", "pub struct S { pass: SecretText, }\n"),
        "a job wrapper": ("a", "src/state.rs", "pub(crate) struct UnlockWork { pass: SecretText, }\n"),
        "a msg struct": ("a", "src/msg.rs", "pub struct S { pass: SecretText, }\n"),
        "a filter": ("a", "src/update.rs", "fn f(pass: &str) -> bool { pass.chars().all(|c| matches!(c, ' '..='~')) }\n"),
        "a filter hex": ("a", "src/update.rs", "fn f(pass: &str) { let _ = pass.chars().all(|c| matches!(c, '\\x20'..='\\x7e')); }\n"),
        "a filter range": ("a", "src/update.rs", "fn f(pass: &str) { let _ = pass.chars().all(|c| (32..=126).contains(&(c as u32))); }\n"),
        "a filter graphic": ("a", "src/update.rs", "fn f(pass: &str) { let _ = pass.chars().all(|c| c.is_ascii_graphic() || c == ' '); }\n"),
        "a filter helper": ("a", "src/update.rs", "fn printable(c: char) -> bool { matches!(c, ' '..='~') }\nfn f(pass: &str) { let _ = pass.chars().all(printable); let _ = printable(pass.chars().next().unwrap_or(' ')); }\n"),
        "a pass model": ("a", "src/present.rs", "fn f() { let _ = PassModel { view, focused: true }; }\n"),
        "a pass view": ("a", "src/present.rs", "fn f(t: &str) { let _ = PassView::revealed(t); }\n"),
        "a model use rename": ("a", "src/present.rs", "use faraday_organisms::{PassModel as Field, PassView as V};\nfn f(t: &str) { let _ = Field { view: V::revealed(t), focused: true }; }\n"),
        "a model type alias": ("a", "src/present.rs", "type F<'s, A> = faraday_organisms::PassModel<'s, A>;\nfn f() { let _ = F { view, focused: true }; }\n"),
        "a view type alias": ("a", "src/present.rs", "type V<'s> = faraday_organisms::PassView<'s>;\nfn f(t: &str) { let _ = V::revealed(t); }\n"),
        "a doc says passphrase": ("a", "src/read.rs", "pub struct Read {\n    /// A passphrase carried from an opened code.\n    pub(crate) carried: Option<SecretText>,\n}\n"),
        "a job pass name": ("a", "src/read.rs", "pub struct Read { pub(crate) job_pass: Option<SecretText>, }\n"),
        "a pass struct": ("a", "src/update.rs", "struct PassCheck { id: u32, typed: SecretText, }\n"),
        "a work in state": ("a", "src/state.rs", "pub struct Work { pass: SecretText, }\n"),
        "a work": ("a", "src/update.rs", "struct Work { passphrase: SecretText, }\n"),
        "a work variant": ("a", "src/state.rs", "struct Work { pass: SecretText }\nenum Step { Running(Work) }\n"),
        "a variant field": ("a", "src/state.rs", "enum Step { Running { pass: SecretText } }\n"),
        "a variant struct field": ("a", "src/state.rs", "enum PassStep { Typing { text: SecretText } }\n"),
        "a variant tuple": ("a", "src/state.rs", "enum Step { PassTyped(SecretText) }\n"),
        "a work tuple": ("a", "src/update.rs", "struct Work(SecretText);\npub struct State { w: Option<Work> }\n"),
        "a work alias": ("a", "src/update.rs", "type W = SecretText;\nstruct Work { pass: W }\n"),
        "a work held": ("a", "src/update.rs", "struct Work { pass: SecretText, }\npub struct State { work: Option<Work>, }\n"),
        "c way model type alias": ("c", "src/present.rs", "type W<'s, A> = faraday_organisms::ways_in::WaysInModel<'s, A>;\nfn f() { let _ = W { first, others }; }\n"),
        "c way model use rename": ("c", "src/present.rs", "use faraday_organisms::ways_in::WaysInModel as Ways;\nfn f() { let _ = Ways { first, others }; }\n"),
        "b array": ("b", "src/present.rs", "fn f() { let _ = [Form::Words, Form::Slip39]; }\n"),
        "b local enum": ("b", "src/rows.rs", "pub const OTHER: [Backup; 2] = [Backup::Slip39, Backup::Xor];\n"),
        "b tuples": ("b", "src/present.rs", "fn f() { let _ = [(Form::Words, 1), (Form::Slip39, 2)]; }\n"),
        "b nested call": ("b", "src/start.rs", "const S: [Start; 2] = [Start::Make(Form::Words), Start::Type(Form::Codex32)];\n"),
        "b rows": ("b", "src/present.rs", "fn f() { let _ = [Row { form: Form::Words }, Row { form: Form::Xor }]; }\n"),
        "b alias": ("b", "src/present.rs", "use faraday_forms::Form as F;\nfn f() { let _ = [F::Words, F::Slip39]; }\n"),
        "b glob": ("b", "src/present.rs", "use faraday_forms::Form::*;\nfn f() { let _ = [Words, Slip39]; }\n"),
        "c ways form": ("c", "src/present.rs", "fn f() { b(Press::Ways(faraday_ways_in::Press::Form(c))); }\n"),
        "c other module": ("c", "src/rows.rs", "fn f() { b(Press::OtherForms); }\n"),
        "c alias": ("c", "src/present.rs", "use faraday_ways_in::Press as WaysPress;\nfn f() { b(WaysPress::Form(c)); }\n"),
        "c bare import": ("c", "src/present.rs", "use faraday_ways_in::Press;\nfn f() { b(Press::Form(c)); }\n"),
        "g arm": ("g", "src/update.rs", "fn f(m: Own) { match m { Own::Cleared(g) => {} _ => {} } }\n"),
        "g variant": ("g", "src/msg.rs", "pub enum Own { Cleared(Gate), }\n"),
        "h escaped bullets": ("h", "src/present.rs", "fn f() { let _ = \"\\u{2022}\".repeat(8); }\n"),
        "h bullet char": ("h", "src/present.rs", "fn f() { let _ = '\u2022'; }\n"),
        "h model": ("h", "src/present.rs", "fn f() { let _ = RevealModel::new(rows, false, false, form); }\n"),
        "h model alias": ("h", "src/present.rs", "use faraday_organisms::RevealModel as Masked;\nfn f() { let _ = Masked::new(rows, false, false, form); }\n"),
        "g answer made": ("g", "src/update.rs", "fn f(r: &mut R) { if let Some(g) = r.press(()) { r.answer(faraday_kernel::reveal::Answer::cleared(g)); } }\n"),
        "g answer alias": ("g", "src/update.rs", "use faraday_kernel::reveal::Answer as Yes;\nfn f(g: Gate) { let _ = Yes::cleared(g); }\n"),
        "g answer type alias": ("g", "src/update.rs", "type Yes = faraday_kernel::reveal::Answer;\nfn f(g: Gate) { let _ = Yes::cleared(g); }\n"),
        "g answer qualified": ("g", "src/update.rs", "fn f(g: Gate) { let _ = <faraday_kernel::reveal::Answer>::cleared(g); }\n"),
        "h mask name": ("h", "src/present.rs", "fn f() -> Shown<'static> { Shown::plain(faraday_organisms::MASK) }\n"),
        "h mask own const": ("h", "src/present.rs", "const MASK: &str = HIDDEN;\nfn f() -> &'static str { MASK }\n"),
        "c type it and scan": ("c", "src/page.rs", "fn f() { b(Press::TypeIt); b(Press::Scan); }\n"),
        "c way model": ("c", "src/present.rs", "fn f() { let _ = WayModel { label, look, press }; }\n"),
        "c ways model": ("c", "src/present.rs", "fn f() { let _ = WaysInModel { first, others }; }\n"),
        "d line": ("d", "src/present.rs", "fn f() { let status = text(Role::Primary); }\n"),
        "d apart": ("d", "src/present.rs", "fn f(ui: &mut Ui) {\n    let ink = Role::Primary;\n    let x = 1;\n    ui.tag(l, ink);\n}\n"),
        "d literal": ("d", "src/present.rs", "fn f() {\n    let _ = TagModel {\n        label,\n        ink: Role::Primary,\n    };\n}\n"),
        "e method": ("e", "src/present.rs", "fn f(ui: &mut Ui) { ui.pill(0.0, 0.0, 1.0, l); }\n"),
        "e path": ("e", "src/present.rs", "fn f(ui: &mut Ui) { Ui::pill(ui, 0.0, 0.0, 1.0, l); }\n"),
        "e atom": ("e", "src/present.rs", "fn f(ui: &mut Ui) { faraday_atoms::pill::draw(&m, ui, at); }\n"),
        "f fn": ("f", "src/present.rs", "fn fp_text(fp: Fingerprint) -> Text { t }\n"),
        "f btc fn": ("f", "src/present.rs", "pub(crate) fn btc(sat: u64) -> Text { t }\n"),
        "f to_btc": ("f", "src/present.rs", "fn f(a: Amount) { let _ = a.to_btc(); }\n"),
        "f eight places": ("f", "src/present.rs", "fn f(s: u64) { let _ = format!(\"{}.{:08}\", s / 1, s % 1); }\n"),
        "n button": ("n", "src/present.rs", "fn f() { let _ = ButtonModel { label, style, offered, chosen: false, icon: None }; }\n"),
        "n row": ("n", "src/present.rs", "fn f() { let _ = RowModel { headline, supporting, trailing: None, offered, chosen: false, whole: false, chevron: false }; }\n"),
        "n path": ("n", "src/present.rs", "fn f() { let _ = faraday_organisms::RowModel { headline, supporting, trailing: None, offered, chosen: false, whole: false, chevron: false }; }\n"),
        "n spread": ("n", "src/present.rs", "fn f() { let _ = RowModel { chevron: true, ..other() }; }\n"),
        "n use rename": ("n", "src/present.rs", "use faraday_organisms::ButtonModel as Btn;\nfn f() { let _ = Btn { label, style, offered, chosen: false, icon: None }; }\n"),
        "n type alias": ("n", "src/present.rs", "type Item<'s> = RowModel<'s, Press>;\nfn f() { let _ = Item { headline, supporting, trailing: None, offered, chosen: false, whole: false, chevron: false }; }\n"),
        "m literal": ("m", "src/present.rs", "fn f() { let _ = FieldModel { keys, edit, label, text, focused, error, offered }; }\n"),
        "m path": ("m", "src/present.rs", "fn f() { let _ = faraday_organisms::FieldModel { keys, edit, label, text, focused, error, offered }; }\n"),
        "m in a block": ("m", "src/present.rs", "fn f() { b.push(Block::Field(FieldModel { keys, edit, label, text, focused, error, offered })); }\n"),
        "m use rename": ("m", "src/present.rs", "use faraday_organisms::FieldModel as Typed;\nfn f() { let _ = Typed { keys, edit, label, text, focused, error, offered }; }\n"),
        "m type alias": ("m", "src/present.rs", "type Box2<'s> = FieldModel<'s, Press>;\nfn f() { let _ = Box2 { keys, edit, label, text, focused, error, offered }; }\n"),
    }  # fmt: skip
    GOOD = {
        "f kit call": ("src/present.rs", "fn f(s: u64, k: [u8; 4]) { let _ = (btc(s), fp_text(k), faraday_organisms::btc(s)); }\n"),
        "a fn parameter": ("src/update.rs", "fn f(pass: SecretText) {}\n"),
        "a held elsewhere": ("src/state.rs", "pub struct S { pass: Held, key: SecretText }\n"),
        "a msg variant": ("src/msg.rs", "pub enum Msg { Go { pass: SecretText }, Take(SecretText) }\n"),
        "a variant no pass": ("src/update.rs", "enum Msg { Fill(SecretText) }\n"),
        "a constructor call": ("src/update.rs", "fn f() { let _ = S { pass: SecretText::new() }; }\n"),
        "a ascii elsewhere": ("src/update.rs", "fn f(s: &str) { let _ = s.chars().all(|c| matches!(c, ' '..='~')); }\n"),
        "b registry": ("src/present.rs", "fn f() { let _ = Form::ALL; let _ = a | Form::Words | Form::Xor; }\n"),
        "b one form": ("src/present.rs", "fn f() { let _ = [Form::Words, x]; }\n"),
        "b not forms": ("src/present.rs", "fn f() { let _ = [App::Words, App::Xprv]; }\n"),
        "c arm": ("src/present.rs", "fn f(p: Press) { match p { Press::Ways(faraday_ways_in::Press::Form(_)) => {} Press::TypeIt => {} _ => {} } }\n"),
        "c own press": ("src/update.rs", "fn f() { let _ = Own::TypeWords; let _ = BoardPress::Form(1); }\n"),
        "c scan alone": ("src/page.rs", "fn f() { b(Press::Scan); }\n"),
        "d neutral": ("src/present.rs", "fn f() { let status = text(Role::OnSurface); }\n"),
        "d accent press": ("src/present.rs", "fn f() { let ink = Role::Primary; let go = button(ink); }\n"),
        "e tag": ("src/present.rs", "fn f(ui: &mut Ui) { ui.tag(l); }\n"),
        "n constructors": ("src/present.rs", "fn f() { let _ = (ButtonModel::new(l, Style::Filled, o).chosen(true), RowModel::info(h, s), RowModel::pick(h, s, o), RowModel::opens(h, s, o)); }\n"),
        "n type position": ("src/present.rs", "fn f<'s>(b: ButtonModel<'s, Press>) -> RowModel<'s, Press> { g(b) }\n"),
        "m helper call": ("src/present.rs", "fn f() { let _ = faraday_present::text_field_model(&r, label, focused, offered, to, keys); }\n"),
        "m return type": ("src/present.rs", "fn f<'s>() -> FieldModel<'s, Press> { g() }\n"),
    }  # fmt: skip

    def k9(self, files, ceiling=None, name="f", extra=()):
        crates = [self.KERNEL, app(name, "feature", deps=["faraday-kernel"], files=files), *extra]
        ws = Workspace(crates)
        self.addCleanup(ws.close)
        if ceiling is not None:
            (Path(ws.root) / "tools").mkdir()
            (Path(ws.root) / ll.K9_FILE).write_text(json.dumps(ceiling))
        _, items = ll.run(ws.meta, ws.root)
        return [i for i in items if i[0] == "K9"], ll.run.notes

    def test_each_shape_is_refused(self):
        """Invariant: A screen holding a passphrase, building the kit's pass field or filtering it, listing key forms, building or filling a way in, setting accent text in a status or drawing an outlined pill is refused, whatever the names, wrappers and modules it uses.
        Regression: A rename (another name, an alias, a wrapper, a tuple, another module or enum) hides a hand-built passphrase field, key-form list, way in or tag from its rule.
        Owner: tool"""
        for label, (rule, path, bad) in self.BAD.items():
            items, _ = self.k9({path: bad})
            self.assertTrue(any(f"rule {rule}," in i[2] for i in items), f"{label}: {items}")

    def test_reexported_models_are_refused(self):
        """Invariant: A pass field or way-in model built, or the device check's answer made, under a name a crate re-exports from its root is refused like the original.
        Regression: One `pub use ... as Field` line in `lib.rs` hands a page its own passphrase field or way-in list.
        Owner: tool"""
        for rule, ty, lit in (("a", "faraday_organisms::PassModel", "Field { view, focused: true }"), ("c", "faraday_organisms::ways_in::WaysInModel", "Field { first, others }"), ("g", "faraday_kernel::reveal::Answer", "Field::cleared(g)")):
            files = {"src/lib.rs": f"pub use {ty} as Field;\n", "src/present.rs": f"use crate::Field;\nfn f() {{ let _ = {lit}; }}\n"}
            items, _ = self.k9(files)
            self.assertTrue(any(f"rule {rule}," in i[2] for i in items), f"{rule}: {items}")

    def test_each_exception_and_mend_passes(self):
        """Invariant: What a rule leaves outside (a function parameter, a message variant, a worker's `Work`, a registry list, a match arm, a press's own handling) and the mended source pass.
        Regression: A rule grows past its named exceptions and refuses the owning component's own code.
        Owner: tool"""
        for label, (path, good) in self.GOOD.items():
            self.assertEqual(self.k9({path: good})[0], [], label)

    def test_reveal_rules_leave_the_owning_crates_outside(self):
        """Invariant: The device check that answers, the vault composite that routes its gates, a part and the present crate's mapping name `Cleared`, draw bullets and build the masked model without a refusal; a feature that matches the answer through the part does too.
        Regression: Rules g and h refuse the components a feature is pointed to, or the feature that moved onto the reveal part.
        Owner: tool"""
        cleared = {"src/update.rs": self.BAD["g arm"][2], "src/present.rs": self.BAD["h escaped bullets"][2]}
        devices = app("faraday-devices", "feature", deps=["faraday-kernel"], files={"src/update.rs": self.BAD["g arm"][2], "src/answer.rs": self.BAD["g answer made"][2]})
        vaults = app("faraday-vaults", "composite", deps=["faraday-kernel"], files=cleared)
        part = app("faraday-scan-part", "part", deps=["faraday-kernel"], files=cleared)
        present = app("faraday-present", "present", deps=["faraday-kernel"], files={"src/reveal.rs": self.BAD["h model"][2]})
        moved = {"src/update.rs": "fn f(m: Own) { match m { Own::Reveal(a) => { let _ = r.answer(a); } _ => {} } }\n"}
        self.assertEqual(self.k9(moved, extra=(devices, vaults, part, present))[0], [])

    def test_a_made_answer_or_the_mask_passes_no_ceiling(self):
        """Invariant: A feature that makes its own `reveal::Answer` or names the mask is refused whatever ceiling its crate has for rules g and h.
        Regression: A feature with a ceiling for `Cleared` or for bullets opened its reveal without the device check, or drew the kit's mask by hand, within that ceiling.
        Owner: tool"""
        for label in ("g answer made", "h mask name"):
            rule, path, bad = self.BAD[label]
            items, _ = self.k9({path: bad}, ceiling={"g": {"f": 5}, "h": {"f": 5}})
            self.assertTrue(any(f"rule {rule}," in i[2] for i in items), f"{label}: {items}")

    def test_kinds_say_which_gap(self):
        """Invariant: A way in a page fills is refused as not template-owned and the other rules as a missing component.
        Regression: Every rule says "missing component" and the owner cannot tell a page that fills a part from a part that does not exist.
        Owner: tool"""
        items, _ = self.k9({"src/present.rs": self.BAD["c way model"][2]})
        self.assertIn("not template-owned", items[0][2])
        items, _ = self.k9({"src/present.rs": self.BAD["e method"][2]})
        self.assertIn("missing component", items[0][2])

    def test_owning_crates_stay_outside(self):
        """Invariant: The ways-in part builds its own way in and the pass field its own field.
        Regression: The rule refuses the component it points a screen to.
        Owner: tool"""
        ways = app("faraday-ways-in", "part", deps=["faraday-kernel"], files={"src/present.rs": self.BAD["c ways model"][2]})
        field = app("faraday-pass-field", "part", deps=["faraday-kernel"], files={"src/state.rs": self.BAD["a field"][2]})
        self.assertEqual(self.k9({"src/lib.rs": ""}, extra=(ways, field))[0], [])

    def test_ratchet_is_per_crate(self):
        """Invariant: A crate's count above its ceiling fails, one at it passes, one below it fails until the ceiling is lowered, and another crate's room does not carry over.
        Regression: A way in moves onto the part in one crate and a new one lands in another while the total stands, or a fixed hit leaves the ceiling high.
        Owner: tool"""
        src = {"src/present.rs": self.BAD["e method"][2]}
        self.assertTrue(self.k9(src, {"e": {"f": 0}})[0])
        self.assertEqual(self.k9(src, {"e": {"f": 1}})[0], [])
        self.assertTrue(self.k9(src, {"e": {"g": 1}})[0])
        items, _ = self.k9(src, {"e": {"f": 2}})
        self.assertTrue(any("lower it" in i[2] for i in items))

    def test_a_new_hand_built_button_or_row_is_over_the_ceiling(self):
        """Invariant: A crate's hand-written `ButtonModel` and `RowModel` literals are counted together against its ceiling: one more than the ceiling is refused, naming the rule, and a crate not in the file has a ceiling of none.
        Regression: A page writes one more button or row by hand beside the constructors, and the count only rises.
        Owner: tool"""
        one = {"src/present.rs": self.BAD["n button"][2]}
        two = {"src/present.rs": self.BAD["n button"][2] + self.BAD["n row"][2]}
        self.assertEqual(self.k9(one, {"n": {"f": 1}})[0], [])
        items, _ = self.k9(two, {"n": {"f": 1}})
        self.assertTrue(items and all("rule n," in i[2] and "counts only fall" in i[2] for i in items), items)
        self.assertTrue(self.k9(one, {"n": {}})[0])
        self.assertTrue(self.k9(one, {"n": {"f": 1}}, name="g")[0])
        items, _ = self.k9({"src/present.rs": "fn f() {}\n"}, {"n": {"f": 1}})
        self.assertTrue(any("lower it" in i[2] for i in items))


class D5(Base):
    PATH = 'pub fn p(a: u32) -> String { format!("m/84\'/0\'/{a}\'") }\n'
    FP = 'pub fn f(fp: u32) -> String { format!("[{fp:08x}]") }\n'
    WORDING = 'pub const EXPLORE: &str = "m/{}";\n'
    PLAIN = 'pub const BIP85: &str = "m/83696968\'";\npub fn h(b: u8) -> String { format!("{b:02x}") }\n'

    def d5(self, files, ceiling=None, name="f", layer="domain"):
        ws = Workspace([Crate(name, layer, files=files)])
        self.addCleanup(ws.close)
        if ceiling is not None:
            (Path(ws.root) / "tools").mkdir()
            (Path(ws.root) / ll.D5_FILE).write_text(json.dumps(ceiling))
        _, items = ll.run(ws.meta, ws.root)
        return [i for i in items if i[0] == "D5"]

    def test_a_path_or_fingerprint_written_by_hand_is_refused(self):
        """Invariant: A crate that writes a derivation path as `m/{…}` or a value as `{:08x}` in its library code, in a format call or a wording template, is refused over its ceiling; a fixed path, other hex and test code are not counted.
        Regression: A new `format!("m/…")` or `{fp:08x}` lands beside `faraday_bip::origin` and writes a path or fingerprint another way than the screens do.
        Owner: tool"""
        for src in (self.PATH, self.FP, self.WORDING):
            self.assertTrue(self.d5({"src/lib.rs": src}), src)
        self.assertEqual(self.d5({"src/lib.rs": self.PLAIN}), [])
        in_test = "#[cfg(test)]\nmod tests {\n    fn t() -> String { format!(\"m/{}\", 1) }\n}\n"
        self.assertEqual(self.d5({"src/lib.rs": in_test}), [])
        self.assertEqual(self.d5({"src/lib.rs": self.PATH}, layer="tool"), [])

    def test_ratchet_is_per_crate(self):
        """Invariant: A crate's count of hand-written paths and fingerprints above its ceiling fails, one at it passes, and one below it fails until the ceiling is lowered.
        Regression: A crate moves its paths onto the owner and another adds one while the total stands, or a moved site leaves the ceiling high.
        Owner: tool"""
        src = {"src/lib.rs": self.PATH + self.FP}
        self.assertEqual(len(self.d5(src, {"f": 1})), 2)
        self.assertEqual(self.d5(src, {"f": 2}), [])
        self.assertTrue(self.d5(src, {"g": 2}))
        items = self.d5(src, {"f": 3})
        self.assertTrue(any("lower it" in i[2] for i in items))


class ModuleRule(Base):
    KERNEL = app("faraday-kernel", "kernel")

    def feat(self, module, src, **kw):
        files = {f"src/{module}.rs": src}
        return [self.KERNEL, app("f", "feature", deps=["faraday-kernel"], files=files, **kw)]

    def test_update_names_neither_wording_nor_show(self):
        """Invariant: `state`, `msg` and `update` name no `Show`, `Memo`, `Worded` or `faraday_strings`.
        Regression: An update forms text through the wording, so a refusal is worded where it is made.
        Owner: tool"""
        for src in (
            "use faraday_kernel::Show;\nfn f(_: &Show) {}\n",
            "fn f(_: &faraday_kernel::Show) {}\n",
            "use faraday_kernel::*;\nfn f(_: &Show) {}\n",
            "use faraday_kernel::{Memo as M};\nfn f(_: &M) {}\n",
            "use faraday_kernel::Worded;\n",
        ):
            for module in ("state", "msg", "update"):
                self.refused("A30" if "Show" in src or "Worded" in src else "§5", self.feat(module, src))
        self.refused("A30", self.feat("update", "use faraday_strings::EN;\n"))
        self.clean(self.feat("update", "use faraday_kernel::Ctx;\nenum Msg { Show }\nfn f() { let _ = Msg::Show; }\n"))

    def test_siblings(self):
        """Invariant: Each module of a feature names only the siblings the stage table lets it: `page` not `state`, `update` or `present`; `present` not `update` or `page`; `update` not `present`.
        Regression: A page reads the feature's state, so drawing works things out.
        Owner: tool"""
        self.refused("V1", self.feat("page", "use crate::state::State;\n"))
        self.refused("V1", self.feat("page", "fn f() { let _ = super::present::go(); }\n"))
        self.refused("§5", self.feat("present", "use crate::update::step;\n"))
        self.refused("§5", self.feat("update", "use crate::{present::go, msg::Msg};\n"))
        self.refused("§5", self.feat("model", "use super::state::State;\n"))
        self.clean(self.feat("page", "use crate::model::Model;\nuse crate::msg::Msg;\n"))
        self.clean(self.feat("present", "use crate::state::State;\nuse crate::model::Model;\n"))

    def test_page_and_present_stages(self):
        """Invariant: `page` names no `View`, `Show` or wording; `present` names no `Ui` and no `Compute`; the model and present name no geometry or tokens.
        Regression: A page asks the view for a value, or `present` does costly work.
        Owner: tool"""
        self.refused("V1", self.feat("page", "use faraday_kernel::View;\nfn f(_: &View) {}\n"))
        self.refused("V1", self.feat("page", "fn f(_: &faraday_kernel::Show) {}\n"))
        self.refused("V4", self.feat("page", "use faraday_strings::EN;\n"))
        kitcrate = kit("faraday-templates", "templates")
        ui = app("f", "feature", deps=["faraday-templates"], files={"src/present.rs": "use faraday_templates::Ui;\nfn f(_: &mut Ui) {}\n"})
        self.refused("§5", [kitcrate, ui])
        self.refused("V2", self.feat("present", "use faraday_crypto::Compute;\nfn f(_: &Compute) {}\n"))
        draw = kit("faraday_draw", "atoms")
        draw.name = "faraday-draw"
        geom = app("f", "feature", deps=["faraday-draw"], files={"src/model.rs": "use faraday_draw::geom::Rect;\nstruct M(Rect);\n"})
        self.refused("V9", [draw, geom])
        self.clean(self.feat("present", "use faraday_kernel::View;\nfn f(_: &View) {}\n"))

    def test_passphrase_state_stays_in_its_part(self):
        """Invariant: A feature's `present` and `page` read the passphrase field through its read view alone.
        Regression: A page takes the field's state and shows what was typed.
        Owner: tool"""
        part = app("faraday-pass-field", "part")
        f = lambda src: app("f", "feature", deps=["faraday-pass-field"], files={"src/page.rs": src})  # noqa: E731
        self.refused("A3", [part, f("use faraday_pass_field::State;\n")])
        self.clean([part, f("use faraday_pass_field::Read;\n")])

    def test_cfg_test_items_are_not_the_modules(self):
        """Invariant: A test module inside a feature's `update` may name its `present`.
        Regression: The module rule refuses the update tests that check a rule through `present`.
        Owner: tool"""
        self.clean(self.feat("update", "#[cfg(test)]\nmod tests { use crate::present::go; }\n"))



class Aids(Base):
    KERNEL = app("faraday-kernel", "kernel")

    def ws(self, path, src, role="feature"):
        return [self.KERNEL, app("f", role, deps=["faraday-kernel"], files={path: src})]

    def test_an_aids_words_only_in_present_or_show_flow_aids(self):
        """Invariant: A Practice aid's words are used only in a `Present::aids` or a `ShowFlow::aids`, never in a page's other code nor a function of its own merely named `aids`.
        Regression: A page draws its own sample button from a private helper named `aids`, so the aid stands in the page as well as in the strip.
        Owner: tool"""
        aid = "fn aids(s: &S) -> u8 { s.use_a_sample }\n"
        self.refused("AIDS", self.ws("src/page.rs", "fn draw(s: &S) { b(s.use_a_sample) }\n"))
        self.refused("AIDS", self.ws("src/present.rs", aid))
        self.refused("AIDS", self.ws("src/present.rs", "impl Shown for P {\n" + aid + "}\n"))
        self.clean(self.ws("src/present.rs", "impl Present for P {\n" + aid + "}\n"))
        self.clean(self.ws("src/present.rs", "impl ShowFlow for P {\n" + aid + "}\n"))

    def test_a_composite_hands_no_none_in_its_hands(self):
        """Invariant: `Aids::none()` written inside an `impl … Hands` block is refused; elsewhere, as a `Present::aids` of a page with nothing to offer, it passes.
        Regression: A composite answers `Aids::none()` for a page that declares aids, so the aid never reaches the strip and nothing fails.
        Owner: tool"""
        hands = "impl<'s> Hands<'s, Press> for Body<'s> {{\n    fn aids(&self) -> Aids {{ match self {{ {arm} }} }}\n}}\n"
        self.refused("AIDS", self.ws("src/present.rs", hands.format(arm="Body::A(_) => Aids::none(),"), role="composite"))
        self.clean(self.ws("src/present.rs", hands.format(arm="Body::A(m) => A::aids(m).lifted(Press::A),"), role="composite"))
        self.clean(self.ws("src/present.rs", "impl Present for P {\n    fn aids() -> Aids { Aids::none() }\n}\n"))

    def test_the_strip_is_built_in_one_place(self):
        """Invariant: The strip is built only by faraday-online's `strip`, which a product's root calls; nothing else calls `Strip::present` or the strip's `.host(`, a composite does not call `faraday_online::strip`, and an arm of a `Hands` never hands a bare `Aids::new` or `Aids::none`.
        Regression: A product or composite builds its own strip from the aids of one level, so the pages of another level never reach it and nothing fails.
        Owner: tool"""
        build = "fn f() { let s = Strip::present(a, v, w).host(aids, lift); }\n"
        self.refused("AIDS", self.ws("src/present.rs", build, role="product"))
        self.clean([self.KERNEL, app("faraday-online", "composite", deps=["faraday-kernel"], files={"src/present.rs": build})])
        call = "fn f() { faraday_online::strip(a, b, c, v, w); }\n"
        self.refused("AIDS", self.ws("src/present.rs", call, role="composite"))
        self.clean(self.ws("src/present.rs", call, role="product"))
        hands = "impl<'s> Hands<'s, Press> for Body<'s> {{\n    fn aids(&self) -> Aids {{ {arm} }}\n}}\n"
        self.refused("AIDS", self.ws("src/present.rs", hands.format(arm="Aids::new(view)"), role="product"))
        self.refused("AIDS", self.ws("src/present.rs", hands.format(arm="Aids::none()"), role="product"))


class Domain(Base):
    KERNEL = app("faraday-kernel", "kernel")

    def found(self, files, ceiling=None, name="f", role="feature"):
        crates = [self.KERNEL, app(name, role, deps=["faraday-kernel"], files=files)]
        ws = Workspace(crates)
        self.addCleanup(ws.close)
        if ceiling is not None:
            (Path(ws.root) / "tools").mkdir()
            (Path(ws.root) / ll.DOMAIN_FILE).write_text(json.dumps(ceiling))
        _, items = ll.run(ws.meta, ws.root)
        return [i for i in items if i[0] == "DOMAIN"], ll.run.notes

    WORDS = (
        "use faraday_kernel::vaults::PutRefusal;\n"
        "fn w(s: &Strings, why: PutRefusal) -> Text {\n"
        "    match why {\n        PutRefusal::NoRoom => Text::of(s.slot_too_small),\n        _ => Text::of(s.other),\n    }\n}\n"
    )

    def test_a_feature_wording_a_domain_error_itself_counts_against_its_ceiling(self):
        """Invariant: An arm of a feature that names a variant of a domain error and says words counts against its crate's ceiling: above it fails, at it passes, below it passes and says to lower it.
        Regression: Seven features worded a vault's put refusal each in their own words, and the same refusal read differently on two screens.
        Owner: tool"""
        files = {"src/present.rs": self.WORDS}
        self.assertTrue(self.found(files)[0])
        self.assertEqual(self.found(files, {"crates": {"f": 1}})[0], [])
        items, notes = self.found(files, {"crates": {"f": 2}})
        self.assertEqual(items, [])
        self.assertTrue(any("lower it" in n for n in notes))

    def test_a_renamed_import_does_not_get_past_it(self):
        """Invariant: A domain error imported under another name (`use ... as X`) and a full path are read as the domain's type.
        Regression: The PSBT's refusal was matched as `PsbtError::` and `R::`, names a lint reading identifiers would not know.
        Owner: tool"""
        aliased = (
            "use faraday_psbt::Error as PsbtError;\n"
            "fn w(e: &PsbtError, st: &Strings) -> Text {\n"
            "    match e {\n        PsbtError::Base64 => Text::of(st.psbt_error_base64),\n        _ => Text::of(st.other),\n    }\n}\n"
        )
        self.assertTrue(self.found({"src/present.rs": aliased})[0])
        full = "fn w(e: &E, s: &Strings) -> Text {\n    match e {\n        faraday_keys::Refusal::Moving => Text::of(s.moving),\n        _ => Text::of(s.other),\n    }\n}\n"
        self.assertTrue(self.found({"src/words.rs": full})[0])

    def test_what_is_not_wording_a_domain_error_does_not_count(self):
        """Invariant: A call to the domain's one table, an arm of a feature's own enum, an arm that decides and says nothing, and a module that forms no text are not counted.
        Regression: A rule that counted every mention of a domain variant would refuse the owners that decide on a put's answer.
        Owner: tool"""
        table = "fn w(s: &Strings, why: PutRefusal) -> Text { faraday_present::vault_put::put_words(s, why, None) }\n"
        self.assertEqual(self.found({"src/present.rs": table})[0], [])
        own = "enum PutRefusal { NoRoom }\nfn w(s: &Strings, why: PutRefusal) -> Text {\n    match why { PutRefusal::NoRoom => Text::of(s.x) }\n}\n"
        self.assertEqual(self.found({"src/present.rs": own})[0], [])
        decides = "use faraday_kernel::vaults::PutRefusal;\nfn d(r: Result<(), PutRefusal>) {\n    match r {\n        Err(PutRefusal::NoVault) => state.answer = None,\n        _ => {}\n    }\n}\n"
        self.assertEqual(self.found({"src/present.rs": decides})[0], [])
        self.assertEqual(self.found({"src/update.rs": self.WORDS})[0], [])

    def test_an_arm_after_a_block_is_read_from_its_own_pattern(self):
        """Invariant: The arm of a domain variant that follows a block-bodied arm is found, and the block-bodied arm before it is not taken for its pattern.
        Regression: An arm head read back past the previous arm's block counted the neighbour's words as the domain's.
        Owner: tool"""
        src = (
            "use faraday_kernel::vaults::PutRefusal;\n"
            "fn w(s: &Strings, k: u8, why: PutRefusal) -> Text {\n    let _ = k;\n"
            "    match (k, why) {\n        (0, _) => {\n            Text::of(s.zero)\n        }\n"
            "        (_, PutRefusal::Holds) => Text::of(s.holds),\n        _ => Text::of(s.other),\n    }\n}\n"
        )
        self.assertEqual(len(self.found({"src/present.rs": src})[0]), 1)

    def test_a_time_stamps_error_and_a_files_kind_are_domain_errors(self):
        """Invariant: An arm of a feature that words a variant of the time-stamp crate's `Error` or of a stick's `faraday_files::Kind` is counted, as the other domain errors are.
        Regression: Time-stamp check worded the crate's refusal through its own match, and a stick's failure kind was the next place a page could word one itself.
        Owner: tool"""
        ots = (
            "use faraday_ots::Error;\n"
            "fn w(e: Error, s: &Strings) -> Text {\n    match e {\n        Error::BadMagic => Text::of(s.bad_magic),\n        _ => Text::of(s.other),\n    }\n}\n"
        )
        self.assertEqual(len(self.found({"src/present.rs": ots})[0]), 1)
        kind = (
            "use faraday_files::Kind;\n"
            "fn w(k: Kind, s: &Strings) -> Text {\n    match k {\n        Kind::NoRoom => Text::of(s.no_room),\n        _ => Text::of(s.other),\n    }\n}\n"
        )
        self.assertEqual(len(self.found({"src/present.rs": kind})[0]), 1)


if __name__ == "__main__":
    unittest.main()
