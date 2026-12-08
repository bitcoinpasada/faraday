//! The marks on a stick pill the app asks for (DESKTOP-HOST §3): a pulse that runs three times and
//! holds, or, while a step waits for the stick to be pulled, a flash. Drawing reads the time since
//! the ask began and works out nothing else.

use faraday_tokens::dims::{
    HOST_FLASH_MS, HOST_MARK_LAYER, HOST_PULSE_LAYER, HOST_PULSE_MS, HOST_PULSES,
};

/// What the app asks of a stick pill.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mark {
    /// Nothing: the pill is plain.
    #[default]
    No,
    /// The app asks for this stick: it pulses, then holds the steady highlight.
    Asked,
    /// A step waits for this stick to be pulled: it flashes for as long as the step waits.
    Flash,
}

/// How a marked pill is drawn at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Marked {
    /// The primary layer over the pill, 0 to 1.
    pub(super) layer: f32,
    /// The outline's strength, 0 to 1.
    pub(super) edge: f32,
    /// The mark's own motion runs: another frame is wanted.
    pub(super) moving: bool,
}

/// The mark at `elapsed_ms` after the ask began; `reduce` (Reduce motion, which fades off is) holds
/// the steady highlight.
pub(super) fn marked(mark: Mark, elapsed_ms: u64, reduce: bool) -> Option<Marked> {
    match mark {
        Mark::No => None,
        Mark::Asked => {
            let span = HOST_PULSES * HOST_PULSE_MS;
            if reduce || elapsed_ms >= span {
                return Some(Marked {
                    layer: HOST_MARK_LAYER,
                    edge: 1.0,
                    moving: false,
                });
            }
            // A pulse rises from the steady highlight to its height and falls back.
            let t = (elapsed_ms % HOST_PULSE_MS) as f32 / HOST_PULSE_MS as f32;
            let up = 1.0 - (2.0 * t - 1.0).abs();
            Some(Marked {
                layer: HOST_MARK_LAYER + (HOST_PULSE_LAYER - HOST_MARK_LAYER) * up,
                edge: 1.0,
                moving: true,
            })
        }
        Mark::Flash => {
            if reduce {
                return Some(Marked {
                    layer: HOST_MARK_LAYER,
                    edge: 1.0,
                    moving: false,
                });
            }
            // Marked at the start, out at the half, marked again at the end.
            let t = (elapsed_ms % HOST_FLASH_MS) as f32 / HOST_FLASH_MS as f32;
            let on = 0.5 + 0.5 * (std::f32::consts::TAU * t).cos();
            Some(Marked {
                layer: HOST_MARK_LAYER * on,
                edge: on,
                moving: true,
            })
        }
    }
}
