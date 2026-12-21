use faraday_kernel::{AtLock, Carried, Ctx, Feature};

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
    pub(crate) transfer: faraday_transfer::State,
    #[lock(kept)]
    pub(crate) scan: faraday_scan::State,
    /// The question before a received secret is saved as a plain file (F129).
    #[lock(kept)]
    pub(crate) secrets: faraday_secrets::State,
    #[lock(kept)]
    pub(crate) make: faraday_make_stick::State,
}

/// The state as started and what each child asked at its start.
pub(crate) struct Started {
    /// The state.
    pub(crate) state: State,
    /// Home's.
    pub(crate) home: faraday_kernel::Effects<faraday_starter_home::Msg, faraday_starter_home::Out>,
    /// Install's.
    pub(crate) install: faraday_kernel::Effects<faraday_install::Msg, faraday_install::Out>,
    /// Start's: the BitLocker read asked.
    pub(crate) start:
        faraday_kernel::Effects<faraday_starter_start::Msg, faraday_starter_start::Out>,
    /// Make a stick's: the finder asked.
    pub(crate) make: faraday_kernel::Effects<faraday_make_stick::Msg, faraday_make_stick::Out>,
}

impl State {
    /// Every built child started from what the last build carried; what a child's start asks
    /// (Home's BitLocker read, Install's page where `--uninstall` was given) is returned beside
    /// it.
    pub(crate) fn start(carried: &mut Carried, cx: &Ctx<'_>) -> Started {
        let (home, home_fx) = <faraday_starter_home::StarterHome as Feature>::start(carried, cx);
        let (install, install_fx) = <faraday_install::Install as Feature>::start(carried, cx);
        let (start, start_fx) =
            <faraday_starter_start::StarterStart as Feature>::start(carried, cx);
        let (make, make_fx) = <faraday_make_stick::MakeStick as Feature>::start(carried, cx);
        let state = State {
            home,
            install,
            appearance: <faraday_starter_appearance::StarterAppearance as Feature>::start(
                carried, cx,
            )
            .0,
            start,
            templates: <faraday_print_templates::PrintTemplates as Feature>::start(carried, cx).0,
            guide: <faraday_starter_guide::StarterGuide as Feature>::start(carried, cx).0,
            transfer: <faraday_transfer::Transfer as Feature>::start(carried, cx).0,
            scan: <faraday_scan::Scan as Feature>::start(carried, cx).0,
            secrets: faraday_secrets::State::new(),
            make,
        };
        Started {
            state,
            home: home_fx,
            install: install_fx,
            start: start_fx,
            make: make_fx,
        }
    }

    /// Whether a stick or a card is being written: the window's close waits for it.
    #[must_use]
    pub fn writing(&self) -> bool {
        faraday_kernel::StepFlow::running(self.make.inner())
    }
}
