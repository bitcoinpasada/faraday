//! The device app's root: the command line, the stick and storage adapters, and the loop of
//! 02 §1 (09 §7).

#[cfg(test)]
mod inittab;
#[cfg(test)]
mod journey;
mod options;

use std::process::ExitCode;
use std::sync::{Arc, Condvar, Mutex, PoisonError};

use faraday_device_product::Device;
use faraday_port::{Adapters, Effect, Frame, Text, Waker};
use faraday_runtime::{Phase, Root, Runtime, Workers};
use faraday_stick_adapter::{DeviceAdapters, Stick};
use faraday_storage::Storage;

/// Wakes the loop: the runtime's workers and every adapter thread hold it.
struct Gate {
    woken: Mutex<bool>,
    cv: Condvar,
}

impl Gate {
    fn new() -> Self {
        Gate {
            woken: Mutex::new(false),
            cv: Condvar::new(),
        }
    }

    /// Waits until something woke the loop, then clears the wake.
    fn wait(&self) {
        let mut woken = self.woken.lock().unwrap_or_else(PoisonError::into_inner);
        while !*woken {
            woken = self.cv.wait(woken).unwrap_or_else(PoisonError::into_inner);
        }
        *woken = false;
    }
}

impl Waker for Gate {
    fn wake(&self) {
        *self.woken.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.cv.notify_one();
    }
}

fn main() -> ExitCode {
    let options = options::parse();
    let gate = Arc::new(Gate::new());
    let waker: Arc<dyn Waker> = Arc::clone(&gate) as Arc<dyn Waker>;
    let adapters = match adapters(options, &waker) {
        Ok(adapters) => adapters,
        Err(why) => {
            eprintln!("faraday: {why}");
            return ExitCode::FAILURE;
        }
    };
    let mut rt = Runtime::new(product(), waker, Workers::Threads);
    run(&mut rt, adapters, &gate)
}

/// The device product value: it takes no options (06 §2).
fn product() -> Device {
    Device
}

/// The stick adapter and the storage adapter behind one value, both woken by the loop's waker.
fn adapters(options: options::Options, waker: &Arc<dyn Waker>) -> Result<DeviceAdapters, String> {
    let stick = Stick::open(options.stick, Arc::clone(waker))
        .map_err(|failure| format!("the stick adapter did not open: {failure:?}"))?;
    let storage = Storage::disk_process(Text::of(&options.fifo), Text::of(&options.ram_dir))
        .map_err(|failure| format!("the storage adapter did not open: {failure:?}"))?;
    Ok(DeviceAdapters::new(stick, storage, Arc::clone(waker)))
}

/// What the loop asks of its adapters besides carrying effects: the panel and the process's end.
trait Ends: Adapters {
    fn present(&mut self, frame: &Frame);
    fn ended(&mut self) -> Option<u8>;
}

impl Ends for DeviceAdapters {
    fn present(&mut self, frame: &Frame) {
        self.stick().present(frame);
    }

    fn ended(&mut self) -> Option<u8> {
        self.stick().ended()
    }
}

/// What one handling of the runtime gave: its effects to the adapters in the order made (P18),
/// the frame to the panel, and whether the process is over. Once the process is over (the panic
/// chord was held, 06 §1) nothing is carried: the status is returned first.
fn settle<R: Root, A: Ends>(
    rt: &mut Runtime<R>,
    adapters: &mut A,
    effects: Vec<Effect>,
) -> Option<u8> {
    if let Some(status) = adapters.ended() {
        return Some(status);
    }
    for effect in effects {
        adapters.carry(effect);
    }
    if let Some(frame) = rt.frame() {
        adapters.present(&frame);
    }
    adapters.ended()
}

/// The loop, shared in form by each root and by a journey (06 §8): events from the adapters, the
/// runtime's answer to each, the frame to the panel, and the process's end with the status the
/// adapter says. A lock ends it with the status the stick's startup reads (§2.1).
fn run<R: Root>(rt: &mut Runtime<R>, mut adapters: DeviceAdapters, gate: &Gate) -> ExitCode {
    loop {
        while let Some(event) = adapters.poll() {
            let effects = rt.event(event);
            if let Some(status) = settle(rt, &mut adapters, effects) {
                return ExitCode::from(status);
            }
        }
        let effects = rt.woken();
        if let Some(status) = settle(rt, &mut adapters, effects) {
            return ExitCode::from(status);
        }
        if rt.phase() == Phase::Ended {
            return ExitCode::SUCCESS;
        }
        gate.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use faraday_port::{Event, Exit, Order};

    struct Ended {
        status: Option<u8>,
        carried: usize,
    }

    impl Adapters for Ended {
        fn carry(&mut self, _effect: Effect) {
            self.carried += 1;
        }

        fn poll(&mut self) -> Option<Event> {
            None
        }
    }

    impl Ends for Ended {
        fn present(&mut self, _frame: &Frame) {}

        fn ended(&mut self) -> Option<u8> {
            self.status
        }
    }

    struct NoWake;

    impl Waker for NoWake {
        fn wake(&self) {}
    }

    /// Invariant: once the process is over (the panic chord was held), the root carries none of the runtime's pending effects and exits with the status.
    /// Regression: after the chord the root still sent a finished job's storage asks to the disk process before exiting.
    /// Owner: root
    #[test]
    fn nothing_is_carried_once_the_process_is_over() {
        let mut rt = Runtime::new(Device, Arc::new(NoWake), Workers::Inline);
        let mut adapters = Ended {
            status: Some(0),
            carried: 0,
        };
        let pending = vec![Effect::Order(Order::Exit(Exit::Lock))];
        assert_eq!(settle(&mut rt, &mut adapters, pending), Some(0));
        assert_eq!(adapters.carried, 0);
    }
}
