//! In Faraday Demo, a copy a written backup holds that Delete files then deletes is no longer
//! counted as written, as on the device (BACKUP-FLOW §9, "A stick's first copy deleted"). The
//! flow's writes are not built yet, so the written backup comes from the carry.

use std::sync::Arc;

use faraday_fixture_adapters::Fixtures;
use faraday_present::Pressed as _;
use faraday_runtime::{Runtime, Workers};

use super::{NoWake, Run};
use crate::{Demo, DemoOptions, Press};

/// Invariant: In Faraday Demo, a file a written backup holds, deleted from its stick by Delete files, takes the backup off Done with a note; Cancel on the sheet deletes nothing and says nothing.
/// Regression: Zeroing's Deleted reached no backup flow, so a backup read Done after the file it wrote was gone.
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away; the test reads the text drawn"
)]
fn deleting_a_copy_takes_the_backup_off_done_in_the_demo() {
    struct Kit(std::path::PathBuf);
    impl Drop for Kit {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let kit =
        Kit(std::env::temp_dir().join(format!("demo-product-copy-gone-{}", std::process::id())));
    std::fs::create_dir_all(kit.0.join("stick")).expect("the kit folder");
    std::fs::write(kit.0.join("stick").join("copy.asc"), b"a copy").expect("the copy");
    let (name, body) =
        faraday_backup_flow::test_support::kept_secure_boot_done_on("stick", &["copy.asc"]);
    let mut fixtures = Fixtures::demo(&kit.0);
    fixtures.display_of(1024, 600, 170);
    fixtures.carrying(faraday_port::storage::Carry {
        inbox: Vec::new(),
        outbox: Vec::new(),
        kept: vec![(name, body)],
    });
    let demo = Demo::new(DemoOptions {
        text: None,
        transfer: false,
    });
    let mut run = Run {
        runtime: Runtime::new(demo, Arc::new(NoWake), Workers::Inline),
        fixtures,
        last: Vec::new(),
    };
    run.settle();
    run.runtime.record_ink(true);
    let rest = |run: &mut Run| {
        for _ in 0..5 {
            run.fixtures.advance(100);
            run.settle();
        }
    };
    let noted = |run: &Run| {
        faraday_app_test::ink_texts(run.runtime.seen().ink)
            .iter()
            .any(|t| t.contains(faraday_strings::EN.backup_flow_first_gone_toast))
    };
    let delete = |run: &mut Run, last: &str| {
        run.touch(&Press::App(faraday_online::Press::Open(
            faraday_online::Page::Device(faraday_device::Page::FILES),
        )));
        rest(run);
        run.touch_where(&|p| p.kind() == "faraday-stick-visit.DeleteFiles");
        rest(run);
        run.touch_where(&|p| p.kind() == "faraday-zeroing.Pick");
        run.touch_where(&|p| p.kind() == last);
        rest(run);
    };

    delete(&mut run, "faraday-zeroing.Cancel");
    assert!(!noted(&run), "Cancel deletes nothing");

    delete(&mut run, "faraday-zeroing.Go");
    assert!(
        noted(&run),
        "the backup is told: {:?}",
        faraday_app_test::ink_texts(run.runtime.seen().ink)
    );
}
