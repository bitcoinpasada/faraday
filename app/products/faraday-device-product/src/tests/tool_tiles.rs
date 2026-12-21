//! The Tools tiles `main`'s catalogue opens from Tools: each is found by its name and, pressed, opens
//! what `main` opens, on the device product.

use faraday_kernel::Tool;
use faraday_port::event::{Input, Key};
use faraday_strings::EN;

use super::home_scan::seed_sheet;
use super::viewfinder::sheet_up;
use super::{AppPress, Press, Run, has, open_keys_page};

/// A press of the device app's pages.
fn device(is: impl Fn(&faraday_device::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| matches!(p, Press::App(AppPress::Device(d)) if is(d))
}

/// Whether `run` draws what `tool`'s tile opens.
fn opened(run: &Run, tool: Tool) -> bool {
    use faraday_device::Press as D;
    match tool {
        Tool::RestoreSlip39 | Tool::Codex32 | Tool::SeedXor => run.draws_where(device(|d| {
            matches!(d, D::Keys(faraday_keys_area::Press::AddKey(_)))
        })),
        Tool::SeedQr | Tool::Scan => sheet_up(run),
        Tool::MakeCodex32 => run.draws_where(device(|d| {
            matches!(d, D::Keys(faraday_keys_area::Press::CodexShares(_)))
        })),
        Tool::MakeSeedXor => run.draws_where(device(|d| {
            matches!(d, D::Keys(faraday_keys_area::Press::Convert(_)))
        })),
        Tool::Sweep => run.draws_where(seed_sheet(|s| *s == faraday_seeds::Press::SweepField)),
        Tool::SingleKey | Tool::Multisig | Tool::TaprootMultisig | Tool::Musig2 => {
            run.draws_where(device(|d| {
                matches!(d, D::Wallets(faraday_wallets_area::Press::Create(_)))
            }))
        }
        // With no vault open the tile asks first (tests/gpg_ask.rs).
        Tool::GpgKey => run.draws_where(device(|d| matches!(d, D::GpgAsk(_)))),
        Tool::Codes | Tool::Diceware | Tool::KeepassExport => {
            run.draws_where(|p| matches!(p, Press::Vaults(_)))
        }
        other => panic!("{other:?} is not one of the tiles this opens"),
    }
}

/// Invariant: Each of the Tools tiles that opens Add a key's forms, New key's worksheet, Convert on Seed XOR, the Sweep sheet, Make a new wallet on a kind, the vault pages, the GPG flow and the scan is found by its name in Find a tool, and pressed opens its page or sheet and leaves Tools.
/// Regression: These tiles were hidden when Tools had no route for them, so none of main's tools beyond the first thirty could be found or opened (main's catalogue has fifty-five).
/// Owner: app
#[test]
fn every_wired_tile_is_found_and_opens_what_main_opens() {
    let tools = [
        Tool::RestoreSlip39,
        Tool::Codex32,
        Tool::SeedXor,
        Tool::SeedQr,
        Tool::MakeCodex32,
        Tool::MakeSeedXor,
        Tool::Sweep,
        Tool::SingleKey,
        Tool::Multisig,
        Tool::TaprootMultisig,
        Tool::Musig2,
        Tool::Codes,
        Tool::Diceware,
        Tool::GpgKey,
        Tool::KeepassExport,
        Tool::Scan,
    ];
    for tool in tools {
        // Found by its name in the one search, on the small panel's Tools.
        let mut run = Run::start();
        run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
            faraday_home::Press::Place(faraday_home::Place::Tools),
        ))));
        let name = faraday_tools_area::tile(&EN, tool).name;
        for c in name.chars() {
            run.input(Input::Key(Key::Char(c)));
        }
        run.rest();
        let found = Press::App(AppPress::Device(faraday_device::Press::Tools(
            faraday_tools_area::Press::Session(faraday_present::SessionPress::Search(
                faraday_present::SearchPress::Tool(tool),
            )),
        )));
        run.scroll_to(&found);
        assert!(has(&run, &found), "{tool:?} is listed by its name");
        // Pressed from its tile, on a wide window with a camera.
        let mut run = Run::start_cameras(1280, 800, 96, &["Camera"]);
        open_keys_page(&mut run, tool);
        assert!(opened(&run, tool), "{tool:?} opens what main opens");
    }
}
