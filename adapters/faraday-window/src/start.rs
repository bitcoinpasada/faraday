//! The window's `Start` (02 P17): the first event this adapter hands the runtime, once. The window
//! states what Faraday Demo's adapters carry; the carry itself stays in the runtime (02 §4.2).

use faraday_port::event::{Abilities, Machine, SecureBootAtStart, Start, Time};
use faraday_port::values::{Display, Medium};

/// What Faraday Demo's adapters carry: the window's clipboard, camera and `MovesWindow`, the
/// desktop adapter's print, files and opens. No sticks are named, no input held back.
pub fn abilities(no_camera: bool) -> Abilities {
    Abilities {
        clipboard: true,
        print: true,
        host_files: true,
        opens: true,
        camera: !no_camera,
        names_sticks: false,
        holds_back_input: false,
        restart_computer: false,
        moves_window: true,
        system: false,
        lock_ends_process: false,
    }
}

/// The start the window gives for the display it shows at `time`.
pub fn start(display: Display, time: Time, no_camera: bool) -> Start {
    let cores = std::thread::available_parallelism()
        .ok()
        .and_then(|n| u16::try_from(n.get()).ok())
        .unwrap_or(1);
    Start {
        display,
        medium: Medium::Desktop,
        abilities: abilities(no_camera),
        machine: Machine {
            maker: None,
            product: None,
            family: None,
            chassis: None,
            hypervisor: false,
            screen: None,
            secure_boot: SecureBootAtStart::Unknown,
            memory_total_mib: None,
            cores,
        },
        time,
        carried: None,
        settings: None,
        scheme: None,
        root_read_only: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use faraday_port::values::Preview;

    /// Invariant: the Start the window builds says the Demo's abilities, opens no carry and no
    /// settings, and takes the camera away with `--no-camera`.
    /// Regression: nothing sent a Start, so the runtime stayed in Starting and never drew a frame.
    /// Owner: faraday-window.
    #[test]
    fn the_start_states_the_demos_abilities() {
        let display = crate::view::display((800, 600), 1.0, None, Some(Preview { chosen: None }));
        let time = Time {
            now_ms: 0,
            unix_secs: 1,
        };
        let s = start(display, time, true);
        assert_eq!(s.medium, Medium::Desktop);
        assert!(s.abilities.clipboard && s.abilities.moves_window && !s.abilities.camera);
        assert!(s.carried.is_none() && s.settings.is_none());
        assert!(start(display, time, false).abilities.camera);
    }
}
