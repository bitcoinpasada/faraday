use faraday_kernel::{AtLock, Carried, Ctx, Feature};

/// Whether a child is built: its `start`, `update`, `notice`, `refuses` and `carry` are no
/// longer stubs. A child that is not built is held nowhere, told nothing and answers nothing, so
/// no message or notice of its reaches a `todo!()`; the work that builds a child adds its state
/// and sets its line to `true` (09 §4.6).
pub(crate) mod built {
    /// Make a Faraday stick (the make-stick flow).
    pub(crate) const MAKE: bool = false;
    /// Start this computer from the stick.
    pub(crate) const START: bool = true;
    /// The Starter's own Transfer instance (06-roots §3.2).
    pub(crate) const TRANSFER: bool = false;
}

#[derive(AtLock)]
/// The area's state: each built child's. The Starter's Transfer and Guide are its own instances
/// of the features (06-roots §3.2), not a desktop Faraday held under its bar.
pub struct State {
    #[lock(kept)]
    pub(crate) home: faraday_starter_home::State,
    #[lock(kept)]
    pub(crate) install: faraday_install::State,
    #[lock(kept)]
    pub(crate) appearance: faraday_starter_appearance::State,
    #[lock(kept)]
    pub(crate) start: faraday_starter_start::State,
    #[lock(kept)]
    pub(crate) templates: faraday_print_templates::State,
    #[lock(kept)]
    pub(crate) guide: faraday_starter_guide::State,
    #[lock(kept)]
    pub(crate) scan: faraday_scan::State,
}

impl State {
    /// Every built child started from what the last build carried; what a child's start asks
    /// (Home's BitLocker read, Install's page where `--uninstall` was given) is returned beside
    /// it.
    pub(crate) fn start(
        carried: &mut Carried,
        cx: &Ctx<'_>,
    ) -> (
        State,
        faraday_kernel::Effects<faraday_starter_home::Msg, faraday_starter_home::Out>,
        faraday_kernel::Effects<faraday_install::Msg, faraday_install::Out>,
    ) {
        let (home, home_fx) = <faraday_starter_home::StarterHome as Feature>::start(carried, cx);
        let (install, install_fx) = <faraday_install::Install as Feature>::start(carried, cx);
        let state = State {
            home,
            install,
            appearance: <faraday_starter_appearance::StarterAppearance as Feature>::start(
                carried, cx,
            )
            .0,
            start: <faraday_starter_start::StarterStart as Feature>::start(carried, cx).0,
            templates: <faraday_print_templates::PrintTemplates as Feature>::start(carried, cx).0,
            guide: <faraday_starter_guide::StarterGuide as Feature>::start(carried, cx).0,
            scan: <faraday_scan::Scan as Feature>::start(carried, cx).0,
        };
        (state, home_fx, install_fx)
    }
}
