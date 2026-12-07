//! Writes the test kit's sticks.
//!
//! ```text
//! faraday-testkit-sticks [--network NAME] OUT_DIR
//! ```
//!
//! On testnet unless `--network` names another network (`mainnet`, `testnet`, `signet`,
//! `regtest`); an unknown name is refused with exit code 2 and nothing is written.

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut asked = None;
    if let Some(i) = args.iter().position(|a| a == "--network") {
        let Some(name) = args.get(i + 1).cloned() else {
            eprintln!("faraday-testkit-sticks: --network takes a network's name");
            return ExitCode::from(2);
        };
        args.drain(i..=i + 1);
        asked = Some(name);
    }
    let network = match faraday_testkit_sticks::network(asked.as_deref()) {
        Ok(network) => network,
        Err(e) => {
            eprintln!("faraday-testkit-sticks: {e}");
            return ExitCode::from(2);
        }
    };
    let [out] = args.as_slice() else {
        eprintln!("usage: faraday-testkit-sticks [--network NAME] OUT_DIR");
        return ExitCode::from(2);
    };
    match faraday_testkit_sticks::write(Path::new(out), network) {
        Ok(()) => {
            println!(
                "wrote {} on {network:?}",
                Path::new(out)
                    .join(faraday_testkit_sticks::TEST_STICK)
                    .display()
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("faraday-testkit-sticks: {e}");
            ExitCode::FAILURE
        }
    }
}
