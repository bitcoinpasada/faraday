//! The device product run whole: the runtime over the fixture adapters on the small panel, a
//! person's touches and keys in, the page and the sheets the frame shows out.

mod add_key_entry;
mod add_randomness_menu;
mod address_field;
mod at_rest;
mod backup_copy_gone;
#[cfg(test)]
mod backup_flow_made;
mod backup_flow_make;
#[cfg(test)]
mod backup_flow_way_in;
#[cfg(test)]
mod backup_vaults_unlock;
mod banded_paint;
mod bip85;
mod boot_medium;
mod camera_holder;
mod canvas_kept;
mod card_ways;

use std::path::Path;
use std::sync::Arc;

use faraday_fixture_adapters::{Fixtures, Scripted};
use faraday_port::event::{Event, Input, Key};
use faraday_port::{Adapters, Waker};
use faraday_present::Pressed as _;
use faraday_runtime::{Phase, Runtime, Workers};

use faraday_device::PublishedPress;

use crate::{AppPress, Device, Page, Press};

mod back_up_this_key;
mod backup_board;
mod backup_copy;
mod backup_copy_scan;
mod backup_files_make;
mod backup_item_bodies;
mod backup_kef_paper;
mod backup_list_beside;
mod backup_lock_write;
mod backup_other_order;
mod backup_pictures;
mod home_search_back;
mod selftest_toast;
// Marked again so the layer lint reads it as test-only: it presses the flows' Continue.
#[cfg(test)]
mod backup_release;
mod backup_scan_waits;
mod backup_seed_files;
mod backup_sticks_read_back;
mod backup_vault_keeps;
mod backup_vault_lacks;
mod backup_vault_save;
mod backups_pair;
mod bar_marks;
mod bar_menus;
mod bar_tips;
mod boot_landing;
mod codes;
mod coins_moved;
mod floating_scan;
mod pane_scan;
mod stick_pills;
// Marked again so the layer lint reads it as test-only: it finds the container's Continue.
#[cfg(test)]
mod convert_codex32;
// Marked again so the layer lint reads it as test-only: it presses Convert's ways in.
#[cfg(test)]
mod convert_set;
// Marked again so the layer lint reads it as test-only: it presses Convert's ways in.
#[cfg(test)]
mod convert_sources;
// Marked again so the layer lint reads it as test-only: it presses Convert's Save and Check my copy.
mod codex32_sheets;
mod codex32_slot_held;
#[cfg(test)]
mod convert_seedqr;
mod core_wallet;
mod create_back_up_elsewhere;
mod create_card;
mod create_choices;
mod create_codex32;
mod create_key_elsewhere;
mod create_slot_ask;
mod create_slot_scan;
mod create_vault_first;
mod create_vault_stick;
// Marked again so the layer lint reads it as test-only: it presses the dice strip's info button.
#[cfg(test)]
mod create_dice_working;
mod decode_ways;
// Marked again so the layer lint reads it as test-only: it finds the container's Continue.
#[cfg(test)]
mod device_own;
#[cfg(test)]
mod dice_start;
mod domain_words;
mod electrum_board;
mod electrum_copy;
mod electrum_offer;
mod empty_slot;
mod empty_states;
// Marked again so the layer lint reads it as test-only: it presses Add a key's ways in.
#[cfg(test)]
mod electrum_words;
// Marked again so the layer lint reads it as test-only: it presses Convert's entry cards.
#[cfg(test)]
mod escape_in_field;
mod explore_back;
mod explore_keys;
mod explore_wheel;
mod fade_steps;
mod field_keyboard;
mod files_check_setup;
mod files_delete;
mod files_in_faraday_rows;
mod files_make_wallet;
mod files_menu_offers;
mod files_stick;
mod frame_rows;
mod gpg_make;
mod gpg_restore;
mod gpg_scan;
mod gpg_sign_time;
mod guide_beside;
mod guide_key;
// Marked again so the layer lint reads it as test-only: it finds the container's Continue.
#[cfg(test)]
mod guide_step;
mod held;
mod home_actions;
mod home_jobs;
mod home_landing;
mod home_pi_menu;
mod home_scan;
mod home_session;
mod home_sign_lead;
mod idle_locked;
mod idle_warning;
mod inbox_loader;
// Marked again so the layer lint reads them as test-only: they find the container's Continue.
#[cfg(test)]
mod dice_working;
#[cfg(test)]
mod file_details;
mod gpg_ask;
#[cfg(test)]
mod kept_lists;
mod kept_until_lock;
mod key_details;
mod key_flow_picks;
#[cfg(test)]
mod key_mix;
#[cfg(test)]
mod keyboard_hide;
#[cfg(test)]
mod keyboard_shift;
#[cfg(test)]
mod keys_as_us;
// Marked again so the layer lint reads it as test-only: it presses Add a key's ways in.
#[cfg(test)]
mod krux_contents;
mod krux_dice;
mod krux_of_a_wallet;
mod krux_reads;
// Marked again so the layer lint reads it as test-only: it presses Add a key's ways in.
#[cfg(test)]
mod krux_sheet;
mod krux_sheet_ends;
mod lightning_out;
mod lightning_pick;
mod lock_truth;
// Marked again so the layer lint reads it as test-only: it presses the Devices sheet.
#[cfg(test)]
mod making_hide;
mod messages_ways;
mod motion_cost;
mod motion_setting;
#[cfg(test)]
mod multisig_pick;
#[cfg(test)]
mod multisig_result;
mod multisig_setup;
#[cfg(test)]
mod multisig_ticks;
mod nav_badges;
mod nav_flat;
mod nav_flows;
mod nested_scroll;
mod slides;
// Marked again so the layer lint reads it as test-only: it finds New key's Continue.
#[cfg(test)]
mod new_key_result;
// Marked for the same reason.
#[cfg(test)]
mod new_key_shares;
mod new_vault;
mod new_vault_key_file;
mod no_randomness;
mod nonce_page;
mod one_text;
mod outbox_crossing;
mod pane_presses;
mod pane_shape;
mod plain_fields;
mod public_files;
mod public_pictures;
mod pull_unlock;
mod remove_keys;
#[cfg(test)]
mod restore_account;
mod restore_load_wallet;
#[cfg(test)]
mod restore_sheet;
#[cfg(test)]
mod restore_slot;
#[cfg(test)]
mod restore_vault_first;
mod restore_vault_sheets;
mod rotation_turns;
mod rows_kept;
mod scan_askers;
mod scan_button;
mod secret_sheets;
mod secret_text_forms;
#[cfg(test)]
mod secure_boot_keys;
mod secure_boot_reminder;
mod seed_by_touch;
mod seed_compare;
mod seed_forms;
mod signer_check;
mod signer_check_vault;
mod silent;
// Marked again so the layer lint reads it as test-only: it presses Add a key's Other forms.
#[cfg(test)]
mod stick_secrets;
mod viewfinder;
mod viewfinder_aim;
mod viewfinder_size;
// Marked again so the layer lint reads it as test-only: it finds the container's Continue.
#[cfg(test)]
mod spend_codes;
// Marked again so the layer lint reads it as test-only: it finds the container's Continue.
#[cfg(test)]
mod spend_backup;
mod spend_backup_vault;
// Marked again so the layer lint reads it as test-only: it finds the container's Continue.
#[cfg(test)]
mod spend_keys;
// Marked again so the layer lint reads it as test-only: it finds the container's Continue.
#[cfg(test)]
mod spend_fee_bump;
// Marked again so the layer lint reads it as test-only: it finds the container's Continue.
#[cfg(test)]
mod spend_finish;
mod spend_finish_backup;
mod spend_register;
mod spend_review;
mod step_flow_runner;
// Marked again so the layer lint reads it as test-only: it finds the container's Continue.
mod stick_file_menu;
mod stick_held_scan;
mod stick_name;
#[cfg(test)]
mod stick_over_backup;
mod stick_pictures;
mod stick_pull;
mod stick_return;
mod stick_visit_routes;
mod stick_ways_in;
mod sweep_left;
mod take_away;
mod timestamp_files;
mod tool_tiles;
mod typed_pages;
mod vault_add_answer;
#[cfg(test)]
mod vault_alone;
mod vault_copy_open;
mod vault_dice;
mod vault_field_keys;
mod vault_file_offers;
mod vault_head;
#[cfg(test)]
mod vault_loads;
mod vault_memory;
mod vault_moved_rekey;
mod vault_older;
mod vault_rekey;
mod vault_row_load;
mod vault_save_panel;
mod vault_seedqr;
mod vault_stick;
mod vaults_marks;
mod vaults_page;
mod wallet_card;
mod wallet_chart_vault_key;
mod wallet_hand_tick;
mod wallet_sheet;
// Marked again so the layer lint reads it as test-only: it presses Add a key's ways in.
#[cfg(test)]
mod ways_in_field;
mod word_list;

struct NoWake;

impl Waker for NoWake {
    fn wake(&self) {}
}

/// Where the controls drawn stand, and how far each region is scrolled.
type Stands = (Vec<(i32, i32)>, Vec<(faraday_port::values::Anchor, f32)>);

/// The device's runtime on a 480 by 640 display at 286 dpi, which is the small panel: Home is
/// the Pi's menu.
struct Run {
    runtime: Runtime<Device>,
    fixtures: Fixtures,
    /// The last frame's pixels, once the run is painted ([`Run::paint`]).
    picture: Option<Vec<u8>>,
    /// The display's width and height in pixels.
    size: (u16, u16),
}

impl Run {
    fn start() -> Run {
        Run::start_at(480, 640, 286)
    }

    fn start_at(width: u16, height: u16, dpi: u16) -> Run {
        Run::start_kit(Path::new(""), width, height, dpi)
    }

    /// Started with these cameras on the machine, listed right after the `Start` as the stick's
    /// adapter does.
    fn start_cameras(width: u16, height: u16, dpi: u16, cameras: &[&str]) -> Run {
        let mut fixtures = Fixtures::device(Path::new(""));
        fixtures.display_of(width, height, dpi);
        fixtures.camera(cameras);
        Run::start_with(fixtures, width, height)
    }

    fn start_kit(kit: &Path, width: u16, height: u16, dpi: u16) -> Run {
        let mut fixtures = Fixtures::device(kit);
        fixtures.display_of(width, height, dpi);
        Run::start_with(fixtures, width, height)
    }

    fn start_with(fixtures: Fixtures, width: u16, height: u16) -> Run {
        Run::start_on(Workers::Inline, fixtures, width, height)
    }

    fn start_on(workers: Workers, fixtures: Fixtures, width: u16, height: u16) -> Run {
        let runtime = Runtime::new(Device, Arc::new(NoWake), workers);
        let mut run = Run {
            runtime,
            fixtures,
            picture: None,
            size: (width, height),
        };
        run.runtime.leave_unpainted(true);
        run.settle();
        run
    }

    fn settle(&mut self) {
        for _ in 0..10_000 {
            let mut moved = false;
            while let Some(event) = self.fixtures.poll() {
                moved = true;
                for effect in self.runtime.event(event) {
                    self.fixtures.carry(effect);
                }
            }
            // A test that acts while a job runs leaves its answer waiting (`backup_flow_made`).
            let woken = if backup_flow_made::answers_wait() {
                Vec::new()
            } else {
                self.runtime.woken()
            };
            for effect in woken {
                moved = true;
                self.fixtures.carry(effect);
            }
            if !moved {
                break;
            }
        }
        // The frame drawn, so its hits are the ones a touch meets.
        if let Some(f) = self.runtime.frame()
            && let Some(picture) = &mut self.picture
        {
            self.fixtures.present(&f);
            picture.clear();
            picture.extend_from_slice(f.rgba);
        }
    }

    /// Has the frames from here on painted, the one on the screen first. A run paints nothing
    /// until a test that looks at the picture asks for it: a frame's controls and words are the
    /// same either way, and painting is most of a frame's cost.
    fn paint(&mut self) {
        if self.picture.is_some() {
            return;
        }
        // A change of page part way through ends here: a test of one paints before the press.
        self.picture = Some(Vec::new());
        self.runtime.leave_unpainted(false);
        self.fixtures.advance(0);
        self.settle();
    }

    /// The pixels of the last frame, of a painted run ([`Run::paint`]).
    fn last(&self) -> &[u8] {
        match self.picture.as_deref() {
            Some(picture) if !picture.is_empty() => picture,
            _ => panic!("the picture is looked at: call `Run::paint` before"),
        }
    }

    /// Scrolls the page by wheel notches until the control is drawn.
    fn scroll_to(&mut self, press: &Press) {
        self.scroll_where(|p| p == press);
    }

    /// Scrolls the page by wheel notches until a control whose press `is` is drawn. On a compact
    /// window Settings is a list of its cards, one opened alone (`docs/MENU-PAGE.md` §7): a
    /// control on a card is reached as a person reaches it, by opening the card that holds it.
    fn scroll_where(&mut self, is: impl Fn(&Press) -> bool) {
        let drawn = |run: &Run, is: &dyn Fn(&Press) -> bool| {
            run.runtime.hits().iter().any(|h| is(&h.press))
        };
        self.wheel_until(&is, 40);
        // A page left scrolled to its foot (Home after a place was opened and left) holds the
        // control above: a person scrolls back up to it.
        if !drawn(self, &is) {
            self.wheel_until(&is, -40);
        }
        let open = |part| Press::Settings(faraday_settings::Press::OpenCard(part));
        let listed = faraday_settings::CARDS
            .iter()
            .any(|&part| drawn(self, &|p| *p == open(part)));
        if drawn(self, &is) || !listed {
            return;
        }
        for part in faraday_settings::CARDS {
            // The list's Mode row opens the mode sheet, whose rows are the Mode card's controls.
            let opens = |p: &Press| {
                *p == open(part)
                    || (part == faraday_settings::Part::Mode
                        && *p == Press::Settings(faraday_settings::Press::ModeSheet))
            };
            self.wheel_until(&opens, -40);
            self.wheel_until(&opens, 40);
            if !drawn(self, &opens) {
                continue;
            }
            self.touch_drawn(&opens);
            self.wheel_until(&is, -40);
            self.wheel_until(&is, 40);
            if drawn(self, &is) {
                return;
            }
            self.input(Input::Back);
        }
    }

    /// The point `(x, y)` of a 480 by 640 screen, moved to the middle of a display no wider than
    /// 240 or no taller than 320.
    fn over_the_page(&self, x: i32, y: i32) -> faraday_port::values::Point {
        let (width, height) = (i32::from(self.size.0), i32::from(self.size.1));
        faraday_port::values::Point {
            x: if width <= 240 { width / 2 } else { x },
            y: if height <= 320 { height / 2 } else { y },
        }
    }

    /// Where the controls drawn stand, and how far each region is scrolled.
    fn stands(&self) -> Stands {
        let hits = self.runtime.hits().iter();
        let rects = hits.map(|h| (h.rect.x, h.rect.y)).collect();
        (rects, self.runtime.seen().scrolled)
    }

    /// One turn of the wheel by `dy` over the page, and the glide after it.
    fn wheel(&mut self, dy: i16) {
        // On a wide window the tile scrolls apart from the page: the wheel turns over the
        // page at the left and over the tile where the window is wide enough to hold one.
        for x in [240, 900] {
            self.input(Input::Wheel {
                at: self.over_the_page(x, 320),
                dx: 0,
                dy,
            });
        }
        // The scroll glides over the frames after it.
        for _ in 0..4 {
            self.fixtures.advance(100);
            self.settle();
        }
    }

    /// Takes the page from its top to its foot by turns of `dy`, `look` called at each stop,
    /// until it answers true or a turn moves nothing.
    fn down_the_page(&mut self, dy: i16, mut look: impl FnMut(&mut Run) -> bool) {
        self.wheel_until(&|_| false, -40);
        self.rest();
        for _ in 0..400 {
            if look(self) {
                return;
            }
            let before = self.stands();
            self.wheel(dy);
            if self.stands() == before {
                return;
            }
        }
        panic!("the page has no foot");
    }

    /// Every line of text the page draws, from its top to its foot.
    fn page_lines(&mut self) -> Vec<String> {
        let mut seen = Vec::new();
        self.down_the_page(24, |run| {
            seen.extend(run.texts());
            false
        });
        seen
    }

    /// Turns the wheel over the page, `dy` a notch, until a control whose press `is` is drawn;
    /// turned up (`dy` below 0), also until the page stops moving at its top.
    fn wheel_until(&mut self, is: &dyn Fn(&Press) -> bool, dy: i16) {
        for _ in 0..60 {
            if self.runtime.hits().iter().any(|h| is(&h.press)) {
                return;
            }
            let before = self.stands();
            self.wheel(dy);
            // A page whose controls are out of the window moves none of the hits: it has
            // stopped at its top where no region of it is scrolled any further either.
            if dy < 0 && self.stands() == before {
                return;
            }
        }
    }

    /// Waits as a person waits for a pane or a sheet that slides in to stand still, where the
    /// control they mean is not yet on the window (the slide takes 600 ms; F352 point 3).
    fn after_the_slide(&mut self) {
        for _ in 0..8 {
            if !self.runtime.seen().sliding {
                return;
            }
            self.fixtures.advance(100);
            self.settle();
        }
    }

    /// Touches the drawn control of the top layer whose press `is`, with no scrolling.
    fn touch_drawn(&mut self, is: &dyn Fn(&Press) -> bool) {
        if !self.runtime.hits().iter().any(|h| is(&h.press)) {
            self.after_the_slide();
        }
        let top = self.runtime.hits().iter().map(|h| h.layer).max();
        let Some(hit) = self
            .runtime
            .hits()
            .iter()
            .find(|h| Some(h.layer) == top && is(&h.press))
        else {
            return;
        };
        let at = faraday_port::values::Point {
            x: hit.rect.x + hit.rect.w / 2,
            y: hit.rect.y + hit.rect.h / 2,
        };
        self.fixtures.input(&[Scripted::Touch(at)]);
        self.settle();
    }

    /// Touches the control of the top layer that sends `press`, scrolled to as a person scrolls
    /// to it where it is not drawn (the small panel's pages scroll at its true size).
    fn touch(&mut self, press: &Press) {
        if !self.runtime.hits().iter().any(|h| h.press == *press) {
            self.after_the_slide();
        }
        self.scroll_to(press);
        let top = self.runtime.hits().iter().map(|h| h.layer).max();
        let hit = self
            .runtime
            .hits()
            .iter()
            .find(|h| Some(h.layer) == top && h.press == *press)
            .unwrap_or_else(|| {
                let mut kinds: Vec<_> = self
                    .runtime
                    .hits()
                    .iter()
                    .map(|h| (h.layer, h.press.kind()))
                    .collect();
                kinds.dedup();
                panic!("the control is not on the screen: {kinds:?}")
            });
        let at = faraday_port::values::Point {
            x: hit.rect.x + hit.rect.w / 2,
            y: hit.rect.y + hit.rect.h / 2,
        };
        self.fixtures.input(&[Scripted::Touch(at)]);
        self.settle();
    }

    fn input(&mut self, input: Input) {
        for effect in self.runtime.event(Event::Input(input)) {
            self.fixtures.carry(effect);
        }
        // The screen's next refresh, which draws what the input moved, as the device's loop
        // ticks after input.
        self.fixtures.advance(0);
        self.settle();
    }

    fn page(&self) -> (&'static str, u32) {
        let page = self.runtime.seen().page;
        (page.scope, page.n)
    }

    fn sheets(&self) -> usize {
        self.runtime.seen().sheets.len()
    }
}

fn settings_page() -> (&'static str, u32) {
    let a = faraday_settings::anchor(faraday_settings::Page::Settings);
    (a.scope, a.n)
}

fn set_time_page() -> (&'static str, u32) {
    let a = faraday_settings::anchor(faraday_settings::Page::SetTime);
    (a.scope, a.n)
}

/// Home's Settings tile, then the Settings page.
fn at_settings() -> Run {
    let mut run = Run::start();
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Settings),
    ))));
    assert_eq!(run.page(), settings_page());
    run
}

fn open_set_time(run: &mut Run) {
    let open = Press::Settings(faraday_settings::Press::OpenSetTime);
    run.scroll_to(&open);
    run.touch(&open);
    assert_eq!(run.page(), set_time_page());
}

/// Invariant: With a vault file in Files, Home's Vaults place opens the vault owner's list page, drawn from the vault owner's own model, and Back returns to Home.
/// Regression: The vaults' page was a `todo!()` in the frame, so opening Vaults panicked the app.
/// Owner: app
#[test]
fn the_vaults_place_draws_the_vault_list() {
    let mut run = with_the_vault((480, 640, 286));
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Vaults),
    ))));
    let a = faraday_vaults::ANCHORS[0];
    assert_eq!(run.page(), (a.scope, a.n));
    run.input(Input::Back);
    let home = faraday_home::ANCHORS[0];
    assert_eq!(run.page(), (home.scope, home.n));
}

/// Invariant: On the small panel Settings is a list of its cards: a card opens alone, Back closes it to the list, and the next Back leaves Settings; the list's Mode row opens the mode sheet instead of a card.
/// Regression: Every card stacked one under another on the panel, or Back leaving Settings with a card open so the list is never seen again.
/// Owner: app
#[test]
fn the_small_panels_settings_lists_its_cards_and_back_closes_the_open_one() {
    use faraday_settings::Part;
    let mut run = at_settings();
    let open = |part| Press::Settings(faraday_settings::Press::OpenCard(part));
    let sheet = Press::Settings(faraday_settings::Press::ModeSheet);
    let ask = Press::Settings(faraday_settings::Press::ModeAsk(
        faraday_settings::ModeAsked::Testnet,
    ));
    assert!(
        has(&run, &sheet),
        "the list's Mode row opens the mode sheet"
    );
    assert!(
        has(&run, &open(Part::Appearance)),
        "the list names the cards"
    );
    assert!(!has(&run, &ask), "no card's controls stand on the list");
    // The Mode row opens the frame's mode sheet, and Back puts it away.
    run.touch(&sheet);
    assert_eq!(run.sheets(), 1, "the mode sheet stands");
    run.after_the_slide();
    assert!(has(&run, &ask), "the sheet's rows are the modes");
    run.input(Input::Back);
    assert_eq!(run.sheets(), 0);
    run.touch(&open(Part::Appearance));
    assert!(!has(&run, &open(Part::Display)), "the card stands alone");
    run.input(Input::Back);
    assert_eq!(run.page(), settings_page());
    assert!(
        has(&run, &open(Part::Appearance)),
        "Back closes the card to the list"
    );
    run.input(Input::Back);
    assert_ne!(run.page(), settings_page());
}

/// The card's place in Settings' list, as a search result names it.
fn card_place(part: faraday_settings::Part) -> u8 {
    let at = faraday_settings::CARDS.iter().position(|&p| p == part);
    u8::try_from(at.expect("a card of Settings")).expect("a few cards")
}

/// The drawn result of the one search that names this Settings card.
fn card_result(run: &Run, part: faraday_settings::Part) -> Press {
    let at = card_place(part);
    results(run)
        .into_iter()
        .find(|p| matches!(search_of(p), Some(faraday_present::SearchPress::Setting(n)) if n == at))
        .expect("the card is among the results")
}

/// Invariant: On the small panel the top app bar names the card opened from Settings' list, and names Settings again once Back closes the card.
/// Regression: The bar kept saying Settings over an open card, so a person could not tell which card stood on the page.
/// Owner: app
#[test]
fn the_small_panels_bar_names_settings_open_card() {
    use faraday_settings::Part;
    let mut run = at_settings();
    run.watch_text();
    let bar = |run: &Run| faraday_app_test::ink_topmost_text(run.runtime.seen().ink);
    assert_eq!(
        bar(&run).as_deref(),
        Some(faraday_strings::EN.compact_settings)
    );
    run.touch(&Press::Settings(faraday_settings::Press::OpenCard(
        Part::Display,
    )));
    run.rest();
    assert_eq!(
        bar(&run).as_deref(),
        Some(faraday_strings::EN.settings_display)
    );
    run.input(Input::Back);
    run.rest();
    assert_eq!(
        bar(&run).as_deref(),
        Some(faraday_strings::EN.compact_settings)
    );
}

/// Invariant: On the small panel a Settings card the one search found opens alone when its result is pressed, the bar naming it, and the search no longer covers it.
/// Regression: A result naming a Settings card opened Settings at its list, or at the results again, with no card open.
/// Owner: app
#[test]
fn the_small_panels_search_result_opens_the_card_it_names() {
    use faraday_settings::Part;
    let mut run = at_settings();
    run.watch_text();
    let field = search_field(&run);
    run.touch(&field);
    type_words(&mut run, faraday_strings::EN.settings_display);
    let result = card_result(&run, Part::Display);
    run.touch(&result);
    run.rest();
    assert_eq!(run.page(), settings_page());
    assert!(
        !has(
            &run,
            &Press::Settings(faraday_settings::Press::OpenCard(Part::Mode))
        ),
        "the list is not drawn: a card stands alone"
    );
    assert!(
        results(&run).is_empty(),
        "the typed search no longer covers the card with its results"
    );
    assert!(
        run.runtime
            .hits()
            .iter()
            .any(|h| matches!(h.press, Press::Settings(faraday_settings::Press::Choose(_)))),
        "a control of the open Display card is drawn"
    );
    assert_eq!(
        faraday_app_test::ink_topmost_text(run.runtime.seen().ink).as_deref(),
        Some(faraday_strings::EN.settings_display)
    );
}

/// Invariant: On a wide window a Settings card the one search found, which stands below the tile's fold, is scrolled to when its result is pressed, and its first control takes the keyboard focus; the cards stay as they were, none opened alone.
/// Regression: A result naming a Settings card opened Settings with the card out of sight and the focus nowhere, so the found card was not found.
/// Owner: app
#[test]
fn a_wide_windows_search_result_brings_its_card_into_view_and_focuses_it() {
    use faraday_settings::Part;
    let part = Part::About;
    let title = faraday_strings::EN.settings_about;
    let mut run = Run::start_at(1600, 700, 160);
    run.touch(&settings_row());
    run.watch_text();
    let heading = |run: &Run| faraday_app_test::ink_text_rect(run.runtime.seen().ink, title);
    assert!(
        heading(&run).is_none_or(|(_, y, _, h)| y + h > 700),
        "the card stands below the fold before the search: {:?}",
        heading(&run)
    );
    let field = search_field(&run);
    run.touch(&field);
    type_words(&mut run, title);
    let result = card_result(&run, part);
    run.touch(&result);
    for _ in 0..30 {
        run.rest();
    }
    let (_, y, _, h) = heading(&run).expect("the found card's heading is drawn");
    assert!(y >= 0 && y + h <= 700, "the heading is in view: {y}");
    let focused = run.runtime.focused().expect("a control has the focus");
    let hit = run
        .runtime
        .hits()
        .iter()
        .find(|hit| hit.press == *focused)
        .expect("the focused control is drawn");
    assert!(
        matches!(focused, Press::Settings(_)) && hit.rect.y >= y,
        "the card's first control is focused: {:?}",
        hit.rect
    );
}

/// Invariant: A found card is brought into view once: after the person scrolls the tile away, typing in the one search and erasing it leaves the tile where the person put it.
/// Regression: The runtime forgot the ask on a frame drawn without it (the results cover the cards), so the same ask drawn again glided back to the card and took the focus.
/// Owner: app
#[test]
fn a_found_card_is_not_brought_again_after_the_person_scrolled_away() {
    use faraday_settings::Part;
    let title = faraday_strings::EN.settings_about;
    let mut run = Run::start_at(1600, 700, 160);
    run.touch(&settings_row());
    run.watch_text();
    let field = search_field(&run);
    run.touch(&field);
    type_words(&mut run, title);
    let result = card_result(&run, Part::About);
    run.touch(&result);
    for _ in 0..30 {
        run.rest();
    }
    let heading = |run: &Run| faraday_app_test::ink_text_rect(run.runtime.seen().ink, title);
    assert!(heading(&run).is_some(), "the card was brought into view");
    run.wheel_until(&|_| false, -40);
    for _ in 0..10 {
        run.rest();
    }
    assert!(
        heading(&run).is_none_or(|(_, y, _, h)| y + h > 700),
        "the person scrolled the card out of view: {:?}",
        heading(&run)
    );
    run.input(Input::Key(Key::Char('x')));
    run.input(Input::Key(Key::Backspace));
    for _ in 0..30 {
        run.rest();
    }
    assert!(
        heading(&run).is_none_or(|(_, y, _, h)| y + h > 700),
        "the tile stays where the person put it: {:?}",
        heading(&run)
    );
}

/// Invariant: With the Power sheet up over Set the time, Back puts the sheet away and the page stays; the next Back goes to Settings.
/// Regression: Back goes to the settings owner at once and leaves the Power sheet up over Settings, or the keys typed with a sheet up go into Set the time's fields.
/// Owner: app
#[test]
fn back_on_set_the_time_puts_a_sheet_away_first() {
    let mut run = at_settings();
    open_set_time(&mut run);
    run.touch(&Press::App(AppPress::More));
    run.touch(&Press::App(AppPress::Power));
    assert_eq!(run.sheets(), 1);
    run.input(Input::Back);
    assert_eq!(run.sheets(), 0);
    assert_eq!(run.page(), set_time_page());
    run.input(Input::Back);
    assert_eq!(run.page(), settings_page());
}

/// Invariant: With the zone list open on Set the time, Tab moves the focus ring, which Enter then presses.
/// Regression: The root takes every Tab on Set the time and the settings owner ignores it with the list open, so Tab moves nothing and the list cannot be reached by keyboard.
/// Owner: app
#[test]
fn tab_with_the_zone_list_open_moves_the_focus() {
    let list = Press::Settings(faraday_settings::Press::ZoneList(true));
    let mut run = at_settings();
    open_set_time(&mut run);
    run.scroll_to(&list);
    run.touch(&list);
    assert!(!run.runtime.hits().iter().any(|h| h.press == list));
    run.input(Input::Key(faraday_port::event::Key::Tab));
    run.input(Input::Key(faraday_port::event::Key::Enter));
    assert!(run.runtime.hits().iter().any(|h| h.press == list));
}

/// Invariant: Settings opened again after leaving Set the time by the bar is Settings, not Set the time with what was typed.
/// Regression: The frame shows Settings while the settings owner keeps Set the time, so the page drawn is the owner's and not the one the navigation names.
/// Owner: app
#[test]
fn settings_opens_on_settings_after_set_the_time_was_left_by_the_bar() {
    let mut run = at_settings();
    open_set_time(&mut run);
    run.touch(&Press::App(AppPress::Open(Page::Device(
        faraday_device::Page::Home,
    ))));
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Settings),
    ))));
    assert_eq!(run.page(), settings_page());
}

/// Invariant: A mode change's Lock and use runs the lock to its end: the vaults owner answers the runtime's Close, the carry is kept and the process ends with the lock.
/// Regression: The lock waits for the vaults owner's answer to its Close and never reaches its keep, so the process does not end.
/// Owner: app
#[test]
fn a_mode_change_lock_finishes() {
    let mut run = at_settings();
    run.touch(&Press::Settings(faraday_settings::Press::ModeAsk(
        faraday_settings::ModeAsked::Testnet,
    )));
    assert_eq!(run.sheets(), 1);
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Power(
        faraday_power::Press::Lock,
    ))));
    assert_eq!(run.runtime.phase(), Phase::Ended);
    assert!(run.fixtures.kept().is_some());
}

/// Invariant: The mode a mode change's Lock and use keeps is the mode the next process starts in: the device root reads it from what the lock kept, and with nothing kept starts in its first mode.
/// Regression: The root starts every process in its first mode, so the change to Testnet is lost at the lock that was asked for it.
/// Owner: app
#[test]
fn a_mode_change_lock_starts_the_next_process_in_that_mode() {
    use faraday_kernel::Carried;
    use faraday_port::storage::Carry;
    use faraday_runtime::Root as _;

    use crate::root::MODES;
    let mut run = at_settings();
    run.touch(&Press::Settings(faraday_settings::Press::ModeAsk(
        faraday_settings::ModeAsked::Testnet,
    )));
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Power(
        faraday_power::Press::Lock,
    ))));
    let kept = run.fixtures.kept().expect("the lock kept the carry");
    let again = |files: &faraday_port::storage::Files| -> faraday_port::storage::Files {
        files
            .iter()
            .map(|(name, bytes)| {
                (
                    name.clone(),
                    faraday_port::bytes::Bytes::new(bytes.expose().clone()),
                )
            })
            .collect()
    };
    let carry = Carry {
        inbox: again(&kept.inbox),
        outbox: again(&kept.outbox),
        kept: again(&kept.kept),
    };
    let view = faraday_app_test::TestView::device();
    let facts = &view.ctx().view.facts;
    let mode = Device.mode(&mut Carried::from_carry(carry, false).0, facts);
    assert_eq!(mode.network, faraday_bip::keys::Network::Testnet);
    assert!(Device.mode(&mut Carried::empty(), facts) == MODES[0]);
}

/// Invariant: An offline device with nothing held powers itself off once the idle power-off time has passed without input.
/// Regression: The idle timers never run in the product, or the device stays on for good.
/// Owner: app
/// Holds: main `state.rs:2655-2671` (`idle_tick`, the power-off branch).
#[test]
fn an_idle_empty_device_powers_off() {
    let mut run = Run::start();
    run.fixtures.advance(1_000);
    run.settle();
    assert!(!run.fixtures.ended());
    run.fixtures.advance(61 * 60_000);
    run.settle();
    assert!(run.fixtures.ended());
}

fn has(run: &Run, press: &Press) -> bool {
    run.runtime.hits().iter().any(|h| h.press == *press)
}

/// Power off, reached as a person reaches it: through the power button's menu where the bar has
/// the button, else through the ⋮ menu (the small panel's last row).
fn press_power_off(run: &mut Run) {
    let (button, power) = (Press::App(AppPress::PowerMenu), Press::App(AppPress::Power));
    if has(run, &button) {
        run.touch(&button);
    } else if !has(run, &power) {
        run.touch(&Press::App(AppPress::More));
    }
    run.rest();
    run.touch(&power);
    run.rest();
}

/// Presses a step flow's Cancel where it stands: on the bar, or on the compact layouts the ⋮'s
/// first row, the menu opened for it (DESIGN §4.1).
fn press_cancel(run: &mut Run, is: impl Fn(&Press) -> bool) {
    if !run.runtime.hits().iter().any(|h| is(&h.press)) {
        run.touch(&Press::App(AppPress::More));
        run.rest();
    }
    run.touch_where(is);
}

fn settings_row() -> Press {
    Press::App(AppPress::Open(Page::Settings(
        faraday_settings::Page::Settings,
    )))
}

/// Invariant: On a phone-size window, where the navigation bar is drawn, Settings is reached from Home through the top bar's menu, and the menu is gone once the page shows.
/// Regression: Nothing but the small panel's Home reaches Settings, so the mode change, Set the time and the rest are out of reach on a phone.
/// Owner: app
#[test]
fn settings_is_reached_from_the_menu_on_a_phone() {
    let mut run = Run::start_at(540, 1200, 210);
    assert!(!has(&run, &settings_row()));
    run.touch(&Press::App(AppPress::More));
    assert_eq!(run.sheets(), 1);
    run.touch(&settings_row());
    assert_eq!(run.page(), settings_page());
    assert_eq!(run.sheets(), 0);
}

/// Invariant: Back with the menu open puts the menu away and leaves the page.
/// Regression: Back goes to the page before while the menu stays up, or leaves the menu over the page it was opened on.
/// Owner: app
#[test]
fn back_puts_only_the_menu_away() {
    let mut run = Run::start_at(540, 1200, 210);
    run.touch(&Press::App(AppPress::More));
    run.input(Input::Back);
    assert_eq!(run.sheets(), 0);
    run.touch(&Press::App(AppPress::More));
    run.touch(&settings_row());
    run.touch(&Press::App(AppPress::More));
    run.input(Input::Back);
    assert_eq!(run.sheets(), 0);
    assert_eq!(run.page(), settings_page());
}

/// Invariant: On the small panel off Home the bar has no power button, and the menu's last row is Power off, which puts the menu away and shows the Power sheet.
/// Regression: The power button stays on the small panel's bar, or the menu's press leaves the menu up under the Power sheet.
/// Owner: app
#[test]
fn the_small_panels_menu_ends_with_power_off() {
    let mut run = at_settings();
    let power = Press::App(AppPress::Power);
    assert!(!has(&run, &power));
    run.touch(&Press::App(AppPress::More));
    run.after_the_slide();
    assert!(has(&run, &power));
    assert!(!has(&run, &settings_row()));
    run.touch(&power);
    assert_eq!(run.sheets(), 1);
}

fn vaults_list_page() -> (&'static str, u32) {
    let a = faraday_vaults::ANCHORS[0];
    (a.scope, a.n)
}

/// Make a new vault, which Vaults opens by itself with no vault file to list.
fn at_create() -> Run {
    let mut run = Run::start();
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Vaults),
    ))));
    run
}

/// Invariant: Characters typed on a vault page reach the vault owner: a character typed on the vault list's Create form changes what is drawn.
/// Regression: Typed keys reached no vault page, so no passphrase or field of a vault page could be typed on the device.
/// Owner: app
#[test]
fn typed_characters_reach_the_vault_pages() {
    let mut run = at_create();
    // The form's name field is under the kinds of vault on the small panel: down to it.
    for _ in 0..10 {
        run.input(Input::Wheel {
            at: faraday_port::values::Point { x: 240, y: 320 },
            dx: 0,
            dy: 40,
        });
    }
    run.rest();
    run.paint();
    let before = run.last().to_vec();
    run.input(Input::Key(faraday_port::event::Key::Char('a')));
    assert_ne!(run.last(), before);
}

/// The test vault: the test kit's (the test seed `bacon` repeated, an entry with a one-time code
/// secret and a note), sealed under its test passphrase at the test cost. Files does not read a
/// stick yet, so the product is started with the file already in the session, as a lock leaves
/// the Outbox.
fn with_the_vault(run_at: (u16, u16, u16)) -> Run {
    with_a_vault(faraday_testkit::test_vault().unwrap_or_default(), run_at)
}

/// The product with `file` in the session as `test.kdbx`, as [`with_the_vault`] starts it.
fn with_a_vault(file: Vec<u8>, run_at: (u16, u16, u16)) -> Run {
    with_a_vault_given(file, run_at, None)
}

/// [`with_a_vault`], the session's randomness given from the start where `random` is some: a
/// vault changed is sealed at a lock with no question.
fn with_a_vault_given(file: Vec<u8>, run_at: (u16, u16, u16), random: Option<[u8; 32]>) -> Run {
    with_vaults_given(vec![("test.kdbx", file)], run_at, random)
}

/// [`with_a_vault_given`] with each of `files` in the session under its name.
fn with_vaults_given(
    files: Vec<(&str, Vec<u8>)>,
    run_at: (u16, u16, u16),
    random: Option<[u8; 32]>,
) -> Run {
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(run_at.0, run_at.1, run_at.2);
    if let Some(random) = random {
        fixtures.randomness(random);
    }
    fixtures.carrying(faraday_port::storage::Carry {
        inbox: Vec::new(),
        outbox: files
            .into_iter()
            .map(|(name, file)| {
                (
                    faraday_text::Text::of(name),
                    faraday_port::bytes::Bytes::new(file),
                )
            })
            .collect(),
        kept: Vec::new(),
    });
    Run::start_with(fixtures, run_at.0, run_at.1)
}

impl Run {
    /// Whether the top layer draws a control whose press `is`.
    fn draws_where(&self, is: impl Fn(&Press) -> bool) -> bool {
        let hits = self.runtime.hits();
        let top = hits.iter().map(|h| h.layer).max();
        hits.iter().any(|h| Some(h.layer) == top && is(&h.press))
    }

    /// Touches the control of the top layer whose press `is`, scrolled to as [`Run::touch`] does.
    fn touch_where(&mut self, is: impl Fn(&Press) -> bool) {
        if !self.runtime.hits().iter().any(|h| is(&h.press)) {
            self.after_the_slide();
        }
        self.scroll_where(&is);
        let top = self.runtime.hits().iter().map(|h| h.layer).max();
        let hit = self
            .runtime
            .hits()
            .iter()
            .find(|h| Some(h.layer) == top && is(&h.press))
            .unwrap_or_else(|| {
                let kinds: Vec<_> = self.runtime.hits().iter().map(|h| h.press.kind()).collect();
                panic!("the control is not on the screen: {kinds:?}")
            });
        let at = faraday_port::values::Point {
            x: hit.rect.x + hit.rect.w / 2,
            y: hit.rect.y + hit.rect.h / 2,
        };
        self.fixtures.input(&[Scripted::Touch(at)]);
        self.settle();
    }

    fn typed(&mut self, text: &str) {
        self.fixtures
            .input(&[Scripted::Text(faraday_text::Text::of(text))]);
        self.settle();
    }
}

/// The product on the small panel with the test vault in the session, at the vault list.
fn at_vaults() -> Run {
    at_vaults_at((480, 640, 286))
}

fn at_vaults_at(size: (u16, u16, u16)) -> Run {
    let mut run = with_the_vault(size);
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Vaults),
    ))));
    run
}

fn open_the_vault(run: &mut Run) {
    run.touch_where(|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::List(
                faraday_vault_list::Press::Open(_)
            ))
        )
    });
}

/// Invariant: A vault in the session's files is opened from the vault list and unlocked by the passphrase typed on Unlock, which shows its contents.
/// Regression: No stick held a sealed vault in a test, so the product's unlock was never driven and a broken route from Files to Unlock to the contents went unseen.
/// Owner: app
#[test]
fn a_typed_passphrase_on_unlock_opens_the_vault() {
    let mut run = at_vaults();
    open_the_vault(&mut run);
    let unlock = faraday_vaults::ANCHORS[1];
    assert_eq!(run.page(), (unlock.scope, unlock.n));
    run.typed("test vault");
    run.touch_where(|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    let contents = faraday_vaults::ANCHORS[2];
    assert_eq!(run.page(), (contents.scope, contents.n));
}

type Contents = faraday_vault_contents::Press;

/// Invariant: On a vault's item the top app bar's way back lands on the vault, and from the vault on the list of vaults: Back, Escape and the mouse's back go there one page at a time, and from the list, the destination's top page, Back leaves for Home.
/// Regression: The vault pages draw their own Back buttons and the bar none, so Back and Escape skip every vault page and leave the vault area from an item at once.
/// Owner: app
#[test]
fn back_on_a_vault_item_lands_on_the_vault_then_the_list() {
    let item_back = contents(|c| matches!(c, Contents::ItemBack));
    let mut run = at_the_keys_page();
    let page = |anchor: faraday_port::values::Anchor| (anchor.scope, anchor.n);
    let contents_page = page(faraday_vaults::ANCHORS[2]);
    assert!(
        run.draws_where(&item_back),
        "the bar's way back is the item's"
    );
    run.input(Input::Key(faraday_port::event::Key::Escape));
    assert_eq!(run.page(), contents_page);
    assert!(run.draws_where(contents(|c| matches!(c, Contents::Item(_)))));
    assert!(!run.draws_where(&item_back));
    run.input(Input::Back);
    assert_eq!(run.page(), vaults_list_page());
    run.input(Input::Back);
    assert_eq!(run.page(), page(faraday_home::ANCHORS[0]));
}

fn contents(is: impl Fn(&Contents) -> bool) -> impl Fn(&Press) -> bool {
    move |p| matches!(p, Press::Vaults(faraday_vaults::Press::Contents(c)) if is(c))
}

/// The test vault unlocked, its Load sheet declined and its key's page open: the words are
/// behind their eye.
fn at_the_keys_page() -> Run {
    let mut run = at_vaults();
    open_the_vault(&mut run);
    run.typed("test vault");
    run.touch_where(|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
    run.touch_where(contents(|c| matches!(c, Contents::Kind(_))));
    run.touch_where(contents(|c| matches!(c, Contents::Item(_))));
    run
}

fn gpg(press: faraday_gpg::Press) -> Press {
    Press::Vaults(faraday_vaults::Press::Gpg(press))
}

/// Whether the Secret out sheet is drawn: its Cancel is a control of the top layer.
fn secret_sheet_up(run: &Run) -> bool {
    run.draws_where(|p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Secrets(_)))
        )
    })
}

/// The GPG test vault's key page, from the vault list: the vault opened, unlocked where it asks,
/// its Load sheet declined and its key shown.
fn on_the_gpg_keys_page(run: &mut Run) {
    open_the_vault(run);
    let unlock = |p: &Press| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    };
    if run.draws_where(unlock) {
        run.typed(faraday_testkit::VAULT_PASSPHRASE);
        run.touch_where(unlock);
    }
    run.touch_drawn(&contents(|c| matches!(c, Contents::LoadNotNow)));
    run.touch_where(contents(|c| matches!(c, Contents::Kind(4))));
    run.touch_where(contents(|c| matches!(c, Contents::Item(_))));
}

/// Invariant: A GPG key's kept revocation, exported on its page in a vault, is offered on the Secret out sheet; Escape over the sheet is its Cancel and the key's page stays; leaving the key's page for another page by the navigation while the sheet is up (the mouse's Forward: the sheet covers the bar, the sidebar and Home) takes the sheet off the screen, nothing of the certificate is kept as an image, and the sheet is up again when the page is shown again (A13: kept until a lock).
/// Regression: The product closed the Secret out sheet only when a device page was left, so the revocation certificate offered on a vault page stayed on its sheet over the next page until a lock; or the runtime or the product dropped the vault owner's offer and the certificate never reached the sheet; or leaving the page wiped the certificate on the sheet, so the person exported it again.
/// Owner: app
#[test]
fn a_gpg_revocation_goes_to_the_secret_sheet_and_is_kept_with_its_page() {
    let file = faraday_testkit::gpg_vault().unwrap_or_default();
    // A phone-size window: its bar's menu reaches Settings, which the small panel's does not.
    let mut run = with_a_vault(file, (540, 1200, 210));
    run.touch(&Press::App(AppPress::Open(Page::Vaults(
        faraday_vaults::Page::Vaults,
    ))));
    on_the_gpg_keys_page(&mut run);
    let keys_page = run.page();
    // Export the kept revocation: the sheet comes up; Escape is its Cancel and the page stays.
    run.touch(&gpg(faraday_gpg::Press::ExportRevocation));
    assert!(
        secret_sheet_up(&run),
        "the kept revocation is on the Secret out sheet"
    );
    run.input(Input::Key(Key::Escape));
    assert!(!secret_sheet_up(&run));
    assert_eq!(run.page(), keys_page);
    // Settings opened from the bar's menu and left by Back: Forward would reopen it.
    run.touch(&Press::App(AppPress::More));
    run.touch(&settings_row());
    assert_eq!(run.page(), settings_page());
    run.input(Input::Back);
    on_the_gpg_keys_page(&mut run);
    assert_eq!(run.page(), keys_page);
    // Exported again: the sheet comes up, and the mouse's Forward leaves the key's page.
    run.touch(&gpg(faraday_gpg::Press::ExportRevocation));
    assert!(secret_sheet_up(&run));
    run.input(Input::Forward);
    run.rest();
    assert_eq!(run.page(), settings_page());
    assert!(!secret_sheet_up(&run), "the sheet left with its page");
    assert!(run.runtime.seen().kept.iter().all(|k| !k.secret));
    // Back on the vault pages: the sheet is up again with them.
    run.input(Input::Back);
    run.rest();
    assert!(secret_sheet_up(&run), "the sheet is up again with its page");
}

/// Invariant: An open vault's contents page scrolls by the wheel, so the last of a long list is brought into view.
/// Regression: The contents page drew its blocks in no scrolling region, so the wheel moved nothing and the rows below the first screenful were out of reach.
/// Owner: app
#[test]
fn the_wheel_brings_the_last_wallet_of_a_long_list_into_view() {
    // The Wallets kind lists the test vault's eleven wallets.
    const WALLETS: usize = 11;
    let mut run = at_vaults();
    open_the_vault(&mut run);
    run.typed("test vault");
    run.touch_where(|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
    run.touch_where(contents(|c| matches!(c, Contents::Kind(1))));
    let mut seen = std::collections::BTreeSet::new();
    let mut note = |run: &Run| {
        for h in run.runtime.hits() {
            if let Press::Vaults(faraday_vaults::Press::Contents(Contents::Item(i))) = &h.press {
                seen.insert(*i);
            }
        }
        seen.len()
    };
    assert!(
        note(&run) < WALLETS,
        "the list fits the room: nothing to scroll"
    );
    for _ in 0..120 {
        run.input(Input::Wheel {
            at: faraday_port::values::Point { x: 240, y: 320 },
            dx: 0,
            dy: 40,
        });
        for _ in 0..4 {
            run.fixtures.advance(100);
            run.settle();
        }
        note(&run);
    }
    assert_eq!(
        note(&run),
        WALLETS,
        "the wheel never reached the last wallet"
    );
}

/// Wheels the page to its end, counting each distinct control `is` accepts on the way; the count named
/// before the first notch and after the last.
fn wheeled_through(run: &mut Run, is: impl Fn(&Press) -> bool) -> (usize, usize) {
    wheeled_at(run, faraday_port::values::Point { x: 240, y: 320 }, is)
}

/// [`wheeled_through`] with the wheel over `at`.
fn wheeled_at(
    run: &mut Run,
    at: faraday_port::values::Point,
    is: impl Fn(&Press) -> bool,
) -> (usize, usize) {
    let mut seen: Vec<Press> = Vec::new();
    let mut note = |run: &Run| {
        for h in run.runtime.hits() {
            if is(&h.press) && !seen.contains(&h.press) {
                seen.push(h.press.clone());
            }
        }
        seen.len()
    };
    let before = note(run);
    for _ in 0..120 {
        run.input(Input::Wheel { at, dx: 0, dy: 40 });
        for _ in 0..4 {
            run.fixtures.advance(100);
            run.settle();
        }
        note(run);
    }
    (before, note(run))
}

/// Invariant: The vault list scrolls by the wheel, so the last of a long list of vault files is brought into view.
/// Regression: The vault list drew its blocks in no scrolling region, so the wheel moved nothing and the files below the first screenful were out of reach.
/// Owner: app
#[test]
fn the_wheel_brings_the_last_vault_file_of_a_long_list_into_view() {
    const FILES: usize = 14;
    // Each its own vault: copies of one are one row.
    let file = |i| faraday_testkit::vault_of_codes(i + 1).unwrap_or_default();
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(480, 640, 286);
    fixtures.carrying(faraday_port::storage::Carry {
        inbox: Vec::new(),
        outbox: (0..FILES)
            .map(|i| {
                (
                    faraday_text::Text::of(&format!("vault{i:02}.kdbx")),
                    faraday_port::bytes::Bytes::new(file(i)),
                )
            })
            .collect(),
        kept: Vec::new(),
    });
    let mut run = Run::start_with(fixtures, 1024, 600);
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Vaults),
    ))));
    let (before, after) = wheeled_through(&mut run, |p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::List(
                faraday_vault_list::Press::Open(_)
            ))
        )
    });
    assert!(before < FILES, "the list fits the room: nothing to scroll");
    assert_eq!(after, FILES, "the wheel never reached the last vault file");
}

/// Invariant: The codes page scrolls by the wheel, so the last of a long list of one-time codes is brought into view.
/// Regression: The codes page drew its blocks in no scrolling region, so the wheel moved nothing and the entries below the first screenful were out of reach.
/// Owner: app
#[test]
fn the_wheel_brings_the_last_code_of_a_long_list_into_view() {
    const CODES: usize = 14;
    let file = faraday_testkit::vault_of_codes(CODES).unwrap_or_default();
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(480, 640, 286);
    fixtures.carrying(faraday_port::storage::Carry {
        inbox: Vec::new(),
        outbox: vec![(
            faraday_text::Text::of("codes.kdbx"),
            faraday_port::bytes::Bytes::new(file),
        )],
        kept: Vec::new(),
    });
    let mut run = Run::start_with(fixtures, 480, 640);
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Vaults),
    ))));
    open_the_vault(&mut run);
    run.typed("test vault");
    run.touch_where(|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    run.touch_where(contents(|c| matches!(c, Contents::Kind(2))));
    run.touch_where(contents(|c| matches!(c, Contents::OpenCodes)));
    // The device check is understood, and the clock the codes need is checked on Set the time.
    run.touch_where(|p| p.kind() == "faraday-devices.Understood");
    let zone_list = Press::Settings(faraday_settings::Press::ZoneList(true));
    run.scroll_to(&zone_list);
    run.touch(&zone_list);
    run.touch_where(|p| matches!(p, Press::Settings(faraday_settings::Press::Zone(_))));
    run.touch(&Press::Settings(faraday_settings::Press::Keep));
    run.input(Input::Back);
    open_the_vault(&mut run);
    run.touch_where(contents(|c| matches!(c, Contents::Kind(2))));
    run.touch_where(contents(|c| matches!(c, Contents::OpenCodes)));
    let codes = faraday_vaults::ANCHORS[3];
    assert_eq!(run.page(), (codes.scope, codes.n));
    let (before, after) = wheeled_through(&mut run, |p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Totp(faraday_totp::Press::Row(_)))
        )
    });
    assert!(before < CODES, "the list fits the room: nothing to scroll");
    assert_eq!(after, CODES, "the wheel never reached the last code");
}

/// Invariant: Set the time's list of zones scrolls by the wheel, so the last zone and Back are brought into view.
/// Regression: Set the time drew its blocks in no scrolling region, so the wheel moved nothing and the zones below the first screenful were out of reach.
/// Owner: app
#[test]
fn the_wheel_brings_the_last_zone_of_set_the_time_into_view() {
    let list = Press::Settings(faraday_settings::Press::ZoneList(true));
    let mut run = at_settings();
    open_set_time(&mut run);
    run.scroll_to(&list);
    run.touch(&list);
    let (before, after) = wheeled_through(&mut run, |p| {
        matches!(p, Press::Settings(faraday_settings::Press::Zone(_)))
    });
    let zones = faraday_strings::zones::ZONES.len();
    assert!(before < zones, "the list fits the room: nothing to scroll");
    assert_eq!(after, zones, "the wheel never reached the last zone");
}

/// The picture once a scrollbar a scroll brought up has faded.
fn still(run: &mut Run) -> Vec<u8> {
    for _ in 0..15 {
        run.fixtures.advance(100);
        run.settle();
    }
    run.paint();
    run.last().to_vec()
}

/// The bytes of the picture's rows down to the foot of the words' eye: the words and their
/// Show, above the controls a pointer that rests on the page tints.
fn words_rows(run: &Run) -> usize {
    let is = contents(|c| matches!(c, Contents::Eye(faraday_vault_contents::Secret::Words)));
    let foot = run
        .runtime
        .hits()
        .iter()
        .find(|h| is(&h.press))
        .map(|h| h.rect.y + h.rect.h)
        .expect("the words' eye is drawn");
    480 * 4 * usize::try_from(foot).expect("on the screen")
}

fn eye(run: &mut Run) {
    run.touch_where(contents(|c| {
        matches!(c, Contents::Eye(faraday_vault_contents::Secret::Words))
    }));
}

/// The picture the person sees once the page has settled.
fn picture(run: &mut Run) -> Vec<u8> {
    for _ in 0..5 {
        run.fixtures.advance(100);
        run.settle();
    }
    run.paint();
    run.last().to_vec()
}

/// The Devices sheet's I understand, which lets the first secret of the session show.
fn understood(run: &mut Run) {
    run.touch_where(|p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Devices(
                faraday_devices::Press::Understood
            )))
        )
    });
}

/// Leaves the vault pages by the bottom bar's Home.
fn home(run: &mut Run) {
    run.touch_where(|p| matches!(p, Press::App(AppPress::Open(Page::Device(_)))));
}

/// Leaves the vault pages by Home and opens the vault again to the key's page.
fn away_and_back(run: &mut Run) {
    home(run);
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Vaults),
    ))));
    open_the_vault(run);
    run.touch_where(contents(|c| matches!(c, Contents::Kind(_))));
    run.touch_where(contents(|c| matches!(c, Contents::Item(_))));
}

/// A PiKVM: a keyboard on USB that is a capture device's other side.
fn pikvm() -> faraday_port::devices::UsbDevice {
    faraday_port::devices::UsbDevice {
        port: faraday_text::Text::of("1-2"),
        vendor: 0x1d6b,
        product: 0x0104,
        manufacturer: faraday_text::Text::new(),
        name: faraday_text::Text::of("PiKVM"),
        interfaces: vec![faraday_port::devices::Interface {
            class: 3,
            subclass: 0,
            protocol: 1,
        }],
    }
}

/// A monitor and a PiKVM on the device check, as the adapters' watch tells them: a secret waits
/// for the check at every press.
fn held_capture(run: &mut Run) {
    let mut edid = [0u8; 128];
    edid[..8].copy_from_slice(&[0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0]);
    edid[57] = 0xfc;
    for (i, b) in b"Monitor".iter().enumerate() {
        edid[59 + i] = *b;
    }
    run.fixtures.input(&[
        Scripted::Screen(Some(faraday_port::devices::Edid(edid))),
        Scripted::Usb(vec![pikvm()]),
    ]);
    run.settle();
}

/// Invariant: With a vault's words on show, a capture device that the adapters' watch sees arrive (a PiKVM plugged in) takes them off the screen.
/// Regression: The watch told the device check nothing, or the check's hide never reached the vault owner, so the words stayed on a screen that could be captured.
/// Owner: app
#[test]
fn a_capture_device_plugged_in_takes_a_shown_vault_secret_off_the_screen() {
    let mut run = at_the_keys_page();
    let masked = still(&mut run);
    let rows = words_rows(&run);
    eye(&mut run);
    understood(&mut run);
    assert_eq!(run.sheets(), 0);
    assert_ne!(picture(&mut run), masked);
    run.fixtures.input(&[Scripted::Usb(vec![pikvm()])]);
    run.settle();
    while run.sheets() > 0 {
        run.input(Input::Back);
    }
    // The rows of the words and their eye are the masked page's: the controls under them, which
    // the pointer still resting on the page tints, are left out.
    assert_eq!(still(&mut run)[..rows], masked[..rows]);
}

/// Invariant: An eye on a vault page asks the device check and shows the secret only once the check clears: the Devices sheet comes up and I understand changes the picture to the words.
/// Regression: The vault owner's reveal went nowhere, so no eye of a vault ever showed on the device, or showed with no check.
/// Owner: app
#[test]
fn an_eye_shows_its_secret_only_after_the_device_check_clears() {
    let mut run = at_the_keys_page();
    let masked = still(&mut run);
    let rows = words_rows(&run);
    eye(&mut run);
    assert_eq!(run.sheets(), 1);
    // Put away without the check: nothing shows.
    run.touch_where(|p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Devices(
                faraday_devices::Press::Cancel
            )))
        )
    });
    // The rows of the words and their eye, above where the notice of the put-away sheet is
    // drawn.
    assert_eq!(still(&mut run)[..rows], masked[..rows]);
    eye(&mut run);
    understood(&mut run);
    assert_eq!(run.sheets(), 0);
    assert_ne!(picture(&mut run), masked);
}

/// Invariant: After a clearance, a capture device that arrives takes the shown words off, and the eye on the key's page when the person is back brings the Devices sheet up instead of showing them.
/// Regression: The vault owner remembered a clearance, so the words showed again with a capture device held and no check.
/// Owner: app
#[test]
fn an_eye_asks_again_after_a_clearance_once_a_capture_device_is_held() {
    let mut run = at_the_keys_page();
    eye(&mut run);
    understood(&mut run);
    held_capture(&mut run);
    while run.sheets() > 0 {
        run.input(Input::Back);
    }
    away_and_back(&mut run);
    eye(&mut run);
    assert_eq!(run.sheets(), 1);
}

/// Sends a device fact to the runtime as the adapter does.
fn device_fact(run: &mut Run, fact: faraday_port::event::DevicesFact) {
    for effect in run.runtime.event(Event::Devices(fact)) {
        run.fixtures.carry(effect);
    }
    run.settle();
}

fn a_pointer(id: u32) -> faraday_port::event::DevicesFact {
    faraday_port::event::DevicesFact::NewInput {
        id: faraday_port::devices::InputId(id),
        name: faraday_text::Text::of("Mouse"),
        keyboard: false,
        pointer: true,
        touch: false,
    }
}

/// Invariant: With the session's first-eye reminder already spent, a device look that failed (`Unread`) takes the shown words off and holds the next eye behind the Devices sheet, whose I understand is not drawn until a good look of that source.
/// Regression: The root dropped `Unread` or the check ignored it, so a secret showed with a capture device the adapter could not see.
/// Owner: app
#[test]
fn an_unread_look_holds_an_eye_until_the_source_reads_again() {
    use faraday_port::event::Watched;
    let mut run = at_the_keys_page();
    let masked = still(&mut run);
    let rows = words_rows(&run);
    // The reminder of the first eye is spent: the next eye shows with no fact at all.
    eye(&mut run);
    understood(&mut run);
    assert_eq!(run.sheets(), 0);
    let shown = picture(&mut run);
    assert_ne!(shown, masked);
    run.fixtures.input(&[Scripted::Unread(Watched::Usb)]);
    run.settle();
    while run.sheets() > 0 {
        run.input(Input::Back);
    }
    // The words went off the screen and the eye is back at Show: the rows of the words and
    // their eye are the masked page's (the pointer still resting on the page tints a control
    // under them).
    assert_eq!(still(&mut run)[..rows], masked[..rows]);
    eye(&mut run);
    assert_eq!(run.sheets(), 1);
    // The sheet has no I understand while the look is unread.
    assert!(!run.draws_where(|p| matches!(
        p,
        Press::App(AppPress::Device(faraday_device::Press::Devices(
            faraday_devices::Press::Understood
        )))
    )));
    // The source reads again: the eye that waited goes on at I understand.
    run.fixtures.input(&[Scripted::Usb(Vec::new())]);
    run.settle();
    understood(&mut run);
    assert_eq!(run.sheets(), 0);
    assert_ne!(picture(&mut run), masked);
}

/// Invariant: A new pointer that is pressed shows the New input sheet, and the sheet goes when the device is unplugged.
/// Regression: The device product's root held back a held device's facts, so a pointer plugged in after start never showed its sheet.
/// Owner: app
#[test]
fn a_new_pointer_pressed_shows_the_sheet_until_it_is_unplugged() {
    use faraday_port::devices::InputId;
    use faraday_port::event::DevicesFact as F;
    let mut run = Run::start();
    device_fact(&mut run, a_pointer(7));
    assert_eq!(run.sheets(), 0);
    device_fact(
        &mut run,
        F::Tapped {
            id: InputId(7),
            at: faraday_port::values::Point { x: 10, y: 10 },
        },
    );
    assert_eq!(run.sheets(), 1);
    device_fact(&mut run, F::Gone { id: InputId(7) });
    assert_eq!(run.sheets(), 0);
}

/// Invariant: A new pointer that is used, and a new keyboard that is typed on, each show the New input sheet.
/// Regression: The device product's root held back a held device's use and typing, so the sheet never came.
/// Owner: app
#[test]
fn a_used_pointer_and_a_typed_keyboard_show_the_sheet() {
    use faraday_port::devices::InputId;
    use faraday_port::event::DevicesFact as F;
    let mut run = Run::start();
    device_fact(&mut run, a_pointer(7));
    device_fact(&mut run, F::Used { id: InputId(7) });
    assert_eq!(run.sheets(), 1);
    device_fact(&mut run, F::Gone { id: InputId(7) });
    assert_eq!(run.sheets(), 0);
    device_fact(
        &mut run,
        F::NewInput {
            id: InputId(8),
            name: faraday_text::Text::of("Keys"),
            keyboard: true,
            pointer: false,
            touch: false,
        },
    );
    device_fact(
        &mut run,
        F::Typed {
            id: InputId(8),
            ch: 'a',
        },
    );
    assert_eq!(run.sheets(), 1);
}

/// Invariant: When no trusted pointer is left, the New input sheet of a held pointer changes from the code to the targets.
/// Regression: The trust fact never reached the device check, so the sheet of a held pointer stayed the one for a code.
/// Owner: app
#[test]
fn the_trust_fact_changes_the_sheet_of_a_held_pointer() {
    use faraday_port::devices::InputId;
    use faraday_port::event::DevicesFact as F;
    let mut run = Run::start();
    device_fact(
        &mut run,
        F::Trust {
            pointer: true,
            keyboard: true,
        },
    );
    device_fact(&mut run, a_pointer(7));
    device_fact(&mut run, F::Used { id: InputId(7) });
    assert_eq!(run.sheets(), 1);
    let trusted = picture(&mut run);
    device_fact(
        &mut run,
        F::Trust {
            pointer: false,
            keyboard: false,
        },
    );
    assert_ne!(picture(&mut run), trusted);
}

type KeysPress = faraday_keys_area::Press;

impl Run {
    /// Lets the frames after the last input draw.
    /// Half a second passes, a frame each tenth of it, so what glides (a page brought above the
    /// keyboard) gets there.
    fn rest(&mut self) {
        for _ in 0..5 {
            self.fixtures.advance(100);
            self.settle();
        }
    }
}

impl Run {
    /// Turns the ink record on, so `texts` can read what a frame drew.
    #[expect(
        clippy::disallowed_methods,
        reason = "the product test reads the text the page drew"
    )]
    fn watch_text(&mut self) {
        self.runtime.record_ink(true);
        self.rest();
    }

    /// The lines of text the last frame drew.
    fn texts(&self) -> Vec<String> {
        faraday_app_test::ink_texts(self.runtime.seen().ink)
    }
}

fn keys_press(is: impl Fn(&KeysPress) -> bool) -> impl Fn(&Press) -> bool {
    move |p| matches!(p, Press::App(AppPress::Device(faraday_device::Press::Keys(k))) if is(k))
}

/// The keys-area page a Tools tile opens, reached from Home's Tools place.
fn open_keys_page(run: &mut Run, tool: faraday_kernel::Tool) {
    let home = Press::App(AppPress::Open(Page::Device(faraday_device::Page::Home)));
    if has(run, &home) {
        run.touch(&home);
    }
    go_to(
        run,
        faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
        faraday_home::Place::Tools,
    );
    let tile = Press::App(AppPress::Device(faraday_device::Press::Tools(
        faraday_tools_area::Press::Catalog(tool),
    )));
    run.scroll_to(&tile);
    // On a wide window a tile just come into view may stand under the window's edge: one more
    // turn brings it in.
    if run
        .runtime
        .hits()
        .iter()
        .any(|h| session_press(&h.press).is_some())
    {
        run.input(Input::Wheel {
            at: faraday_port::values::Point { x: 900, y: 320 },
            dx: 0,
            dy: 40,
        });
        for _ in 0..4 {
            run.fixtures.advance(100);
            run.settle();
        }
    }
    run.touch(&tile);
    run.rest();
}

/// 12 words whose key is published by no standard and no sample.
const ORDINARY: &str =
    "leader kingdom glass bitter cart office mammal goose muscle enlist again crucial";

/// A second ordinary key's words, for a session of two keys that brings up no caution.
const ORDINARY_TOO: &str =
    "tornado ability loud town excuse youth turn twist dynamic fatal law enough";

/// BIP-39's second test vector: published, but no sample of Faraday's.
const PUBLISHED: &str =
    "legal winner thank year wave sausage worth useful legal winner thank yellow";

/// Whether the Published words caution is drawn: its Remove is on the screen.
fn caution_up(run: &Run) -> bool {
    run.draws_where(published(PublishedPress::Remove))
}

fn published(press: PublishedPress) -> impl Fn(&Press) -> bool {
    move |p| {
        *p == Press::App(AppPress::Device(faraday_device::Press::Published(
            press.clone(),
        )))
    }
}

/// The device started and `words` typed in on Add key, and its Add pressed.
fn with_typed(words: &str) -> Run {
    with_typed_at((480, 640, 286), words)
}

/// The page of the device app by its destination where one is drawn, else by Home's place.
fn go_to(run: &mut Run, page: faraday_device::Page, place: faraday_home::Place) {
    // Already there: the boot stick's list opens Files at the start.
    let there = faraday_device::anchor(page);
    if run.page() == (there.scope, there.n) {
        return;
    }
    let open = Press::App(AppPress::Open(Page::Device(page)));
    if has(run, &open) {
        run.touch(&open);
    } else {
        run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
            faraday_home::Press::Place(place),
        ))));
    }
}

fn with_typed_at(size: (u16, u16, u16), words: &str) -> Run {
    key_typed_on(Run::start_at(size.0, size.1, size.2), words)
}

/// `words` typed in on Add key of a run, and its Add pressed.
fn key_typed_on(mut run: Run, words: &str) -> Run {
    go_to(
        &mut run,
        faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
        faraday_home::Place::Tools,
    );
    let tile = Press::App(AppPress::Device(faraday_device::Press::Tools(
        faraday_tools_area::Press::Catalog(faraday_kernel::Tool::AddKey),
    )));
    run.scroll_to(&tile);
    run.touch(&tile);
    run.rest();
    for c in words.chars() {
        run.input(Input::Key(faraday_port::event::Key::Char(c)));
    }
    run.rest();
    run.touch_where(|p| p.kind() == "faraday-add-key.Add");
    run.rest();
    run
}

/// A key no one has published, in the session.
fn with_the_key_loaded() -> Run {
    with_typed(ORDINARY)
}

/// The test vault unlocked and everything its Load sheet offers loaded into the session: its key
/// is one of Faraday's public samples.
fn with_the_vault_loaded() -> Run {
    with_the_vault_loaded_at((480, 640, 286))
}

fn with_the_vault_loaded_at(size: (u16, u16, u16)) -> Run {
    let mut run = at_vaults_at(size);
    open_the_vault(&mut run);
    run.typed("test vault");
    run.touch_where(|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    for n in 0..64 {
        if run.draws_where(contents(|c| matches!(c, Contents::LoadTick(i) if *i == n))) {
            run.touch_where(contents(|c| matches!(c, Contents::LoadTick(i) if *i == n)));
        }
    }
    run.touch_where(contents(|c| matches!(c, Contents::LoadTicked)));
    run.after_the_slide();
    run
}

/// Invariant: A sample key that comes in on Mainnet opens the Published words caution with Remove alone, over the page that was open, and Remove takes the key away so the caution does not come again; the sample came in by Load from a vault.
/// Regression: Nothing drew the caution on next, so a published sample was held on Mainnet with no warning and no way to drop it.
/// Owner: app
#[test]
fn a_sample_key_from_a_vault_opens_the_caution_with_remove_alone() {
    let mut run = with_the_vault_loaded();
    assert!(caution_up(&run));
    assert!(!run.draws_where(published(PublishedPress::Keep)));
    assert!(!run.draws_where(published(PublishedPress::Hold)));
    run.touch_where(published(PublishedPress::Remove));
    assert!(!caution_up(&run));
}

/// Invariant: A sample key typed in as words opens the Published words caution with Remove alone, and only Remove ends it.
/// Regression: The caution came only for one way a key comes in, or drew a Keep for a sample.
/// Owner: app
#[test]
fn a_sample_key_typed_in_opens_the_caution_with_remove_alone() {
    let mut run = with_typed(&faraday_testkit::test_words("bacon"));
    assert!(caution_up(&run));
    assert!(!run.draws_where(published(PublishedPress::Keep)));
    run.touch_where(published(PublishedPress::Remove));
    assert!(!caution_up(&run));
}

/// Invariant: Remove on the Published words caution takes the "Key added" note of the key just removed away with it.
/// Regression: The note stayed up after Remove, naming a key that was gone (`main` cleared it).
/// Owner: app
#[test]
fn remove_on_the_caution_takes_the_key_added_note_away() {
    let mut run = with_typed(&faraday_testkit::test_words("bacon"));
    assert!(caution_up(&run));
    assert!(run.runtime.note_shown());
    run.touch_where(published(PublishedPress::Remove));
    assert!(!caution_up(&run));
    assert!(!run.runtime.note_shown());
}

/// Invariant: A published key that is no sample opens the caution with Keep for testing and Remove; Keep ends it for good.
/// Regression: Keep did not reach the session, so the caution came again at once.
/// Owner: app
#[test]
fn a_published_key_is_kept_for_testing_and_the_caution_does_not_return() {
    let mut run = with_typed(PUBLISHED);
    assert!(caution_up(&run));
    assert!(run.draws_where(published(PublishedPress::Keep)));
    run.touch_where(published(PublishedPress::Keep));
    assert!(!caution_up(&run));
    run.rest();
    assert!(!caution_up(&run));
}

/// Invariant: A key that is published nowhere opens no caution.
/// Regression: The caution came for any key that came in.
/// Owner: app
#[test]
fn an_ordinary_key_opens_no_caution() {
    let run = with_the_key_loaded();
    assert!(!caution_up(&run));
}

/// Invariant: A digit typed on Child keys' Index card reaches its index, so the page draws what was typed.
/// Regression: The product routed no key to the device app's pages, so the index of Child keys could not be typed on the device.
/// Owner: app
#[test]
fn a_digit_typed_on_child_keys_reaches_its_index() {
    use faraday_bip85::Press as P;
    use faraday_present::FlowPress;
    let mut run = with_the_key_loaded();
    open_keys_page(&mut run, faraday_kernel::Tool::Bip85);
    // The only loaded key is the key: the flow opens on Application.
    run.touch_where(keys_press(|k| {
        matches!(k, KeysPress::Bip85(FlowPress::Own(P::App(0))))
    }));
    run.touch_where(keys_press(|k| {
        matches!(k, KeysPress::Bip85(FlowPress::Forward(_)))
    }));
    run.rest();
    run.watch_text();
    run.rest();
    assert!(!run.texts().iter().any(|t| t == "77"), "{:?}", run.texts());
    // Twice, for a text no key of the on-screen keyboard draws.
    run.input(Input::Key(Key::Char('7')));
    run.input(Input::Key(Key::Char('7')));
    run.rest();
    assert!(
        run.texts().iter().any(|t| t == "77"),
        "the index is drawn: {:?}",
        run.texts()
    );
}

/// Invariant: A character typed on Vanity's Characters card reaches its field, and Tab there still moves the focus ring.
/// Regression: The product routed no key to the device app's pages, so Characters could not be typed; a route that took Tab too would leave the ring on Vanity unmoved.
/// Owner: app
#[test]
fn a_character_typed_on_vanity_reaches_its_field_and_tab_moves_the_ring() {
    use faraday_present::FlowPress;
    use faraday_vanity::Press as P;
    let mut run = with_the_key_loaded();
    open_keys_page(&mut run, faraday_kernel::Tool::Vanity);
    let tab = Input::Key(faraday_port::event::Key::Tab);
    run.paint();
    let before = run.last().to_vec();
    run.input(tab);
    assert_ne!(run.last(), before, "Tab moves the focus ring");
    run.touch_where(keys_press(|k| {
        matches!(k, KeysPress::Vanity(FlowPress::Own(P::Key(_))))
    }));
    run.touch_where(keys_press(|k| {
        matches!(k, KeysPress::Vanity(FlowPress::Own(P::Dial(_))))
    }));
    run.touch_where(keys_press(|k| {
        matches!(k, KeysPress::Vanity(FlowPress::Own(P::Script(2))))
    }));
    run.rest();
    run.paint();
    let before = run.last().to_vec();
    run.input(Input::Key(faraday_port::event::Key::Char('q')));
    run.rest();
    assert_ne!(run.last(), before);
}

/// Invariant: A press on Vanity's Characters field puts the caret between the two characters nearest where it landed, so the next character typed goes in there.
/// Regression: A press on a field only gave it the typing and the caret stayed where it was, so a character went in at the end, not where the person pressed (TEXT-CURSOR).
/// Owner: app
#[test]
fn a_press_on_vanitys_characters_puts_the_caret_where_it_landed() {
    use faraday_present::FlowPress;
    use faraday_vanity::Press as P;
    let mut run = with_the_key_loaded();
    open_keys_page(&mut run, faraday_kernel::Tool::Vanity);
    run.touch_where(keys_press(|k| {
        matches!(k, KeysPress::Vanity(FlowPress::Own(P::Key(_))))
    }));
    run.touch_where(keys_press(|k| {
        matches!(k, KeysPress::Vanity(FlowPress::Own(P::Dial(_))))
    }));
    run.touch_where(keys_press(|k| {
        matches!(k, KeysPress::Vanity(FlowPress::Own(P::Script(2))))
    }));
    run.watch_text();
    for c in ['x', 'y'] {
        run.input(Input::Key(faraday_port::event::Key::Char(c)));
    }
    run.rest();
    let (x, y, w, h) = faraday_app_test::ink_text_rect(run.runtime.seen().ink, "bc1qxy")
        .unwrap_or_else(|| panic!("the field draws bc1qxy: {:?}", run.texts()));
    // Between x and y: five sixths of the way along six characters.
    let at = faraday_port::values::Point {
        x: x + w * 5 / 6,
        y: y + h / 2,
    };
    run.fixtures.input(&[Scripted::Touch(at)]);
    run.settle();
    run.input(Input::Key(faraday_port::event::Key::Char('z')));
    run.rest();
    assert!(
        run.texts().iter().any(|t| t == "bc1qxzy"),
        "{:?}",
        run.texts()
    );
}

/// Whether a character typed on the tool's page, found by typing in the Tools catalog's search, changes what it draws.
fn typing_changes(tool: faraday_kernel::Tool, find: &str) -> bool {
    let mut run = Run::start();
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Tools),
    ))));
    // The search lists the tool.
    for c in find.chars() {
        run.input(Input::Key(faraday_port::event::Key::Char(c)));
    }
    run.rest();
    let tile = Press::App(AppPress::Device(faraday_device::Press::Tools(
        faraday_tools_area::Press::Session(faraday_present::SessionPress::Search(
            faraday_present::SearchPress::Tool(tool),
        )),
    )));
    run.scroll_to(&tile);
    run.touch(&tile);
    run.rest();
    run.paint();
    let before = run.last().to_vec();
    run.input(Input::Key(faraday_port::event::Key::Char('7')));
    run.rest();
    run.last() != before
}

/// Invariant: A character typed in the Tools catalog's search lists the tool as a result, and one typed on Addresses' Check field, a calculator's field and Core wallet's passphrase reaches that field and the page draws it.
/// Regression: The device routed no key to the wallets and tools areas, so these fields and Find a tool could not be typed in on the device.
/// Owner: app
#[test]
fn typed_characters_reach_the_wallets_and_tools_fields() {
    use faraday_kernel::Tool;
    assert!(typing_changes(Tool::CheckAddress, "check address"));
    assert!(typing_changes(Tool::ReadCoreWallet, "core wallet"));
    assert!(typing_changes(Tool::Hashes, "hashes"));
    assert!(typing_changes(Tool::Units, "units"));
}

/// Invariant: A character typed on Explore, with its path box pressed, reaches the path and the page draws it.
/// Regression: Explore's two fields needed the focus, which the area did not hold, so a typed key reached neither and the path could not be typed on the device.
/// Owner: app
#[test]
fn a_character_typed_on_explore_reaches_its_path() {
    let mut run = with_the_key_loaded();
    open_keys_page(&mut run, faraday_kernel::Tool::Explore);
    run.touch_where(|p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::Addresses(faraday_addresses::Press::Explore(
                    faraday_addresses::ExplorePress::PathBox(_)
                ))
            )))
        )
    });
    run.rest();
    run.paint();
    let before = run.last().to_vec();
    run.input(Input::Key(faraday_port::event::Key::Char('7')));
    run.rest();
    assert_ne!(run.last(), before);
}

/// Invariant: Explore's address row opens the QR sheet over the page, and Back puts the sheet away and leaves Explore as it was.
/// Regression: The row's press went nowhere, as no composite routed a code to the scan's QR sheet, or the sheet came up with no way out but its Done.
/// Owner: app
#[test]
fn explore_s_address_opens_its_code_and_back_puts_it_away() {
    // A tall panel, so the reading is in view under the path.
    let mut run = with_typed_at((540, 1200, 210), ORDINARY);
    open_keys_page(&mut run, faraday_kernel::Tool::Explore);
    // The first preset's path, which reads the key's first receive address.
    run.touch(&Press::App(AppPress::Device(
        faraday_device::Press::Wallets(faraday_wallets_area::Press::Addresses(
            faraday_addresses::Press::Explore(faraday_addresses::ExplorePress::Preset(0)),
        )),
    )));
    run.rest();
    let code = Press::App(AppPress::Device(faraday_device::Press::Wallets(
        faraday_wallets_area::Press::Addresses(faraday_addresses::Press::Explore(
            faraday_addresses::ExplorePress::Code(faraday_kernel::CodeOf::Address),
        )),
    )));
    run.scroll_to(&code);
    let page = run.page();
    assert_eq!(run.sheets(), 0);
    run.touch(&code);
    assert_eq!(run.sheets(), 1);
    run.input(Input::Back);
    assert_eq!(run.sheets(), 0);
    assert_eq!(run.page(), page);
}

/// Invariant: A note a feature sends reaches the screen, stays for `TOAST_SHOW_MS` and then goes: the QR sheet's PNG press says the picture waits for the stick, and the line is drawn, then gone once its time has passed.
/// Regression: The product passed no note to the frame, so no note ever showed; the runtime kept the last note up for good.
/// Owner: app
#[test]
fn a_note_is_drawn_and_goes_when_its_time_is_over() {
    // A wallet made from the loaded key offers its descriptor as a picture for the stick.
    let mut run = making_a_wallet_with_a_key();
    run.watch_text();
    // Keys' Continue opens Check, which lists the descriptor.
    let forward = create_flow(faraday_present::FlowPress::continue_hit());
    run.scroll_to(&forward);
    run.touch(&forward);
    run.rest();
    let descriptor = create_press(faraday_create::Press::Descriptor);
    run.scroll_to(&descriptor);
    run.touch(&descriptor);
    run.rest();
    // The note of the key added is on show first; the picture's note waits its turn behind it.
    run.fixtures.advance(4_000 + 1);
    run.settle();
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Scan(
        faraday_scan::Press::QrPng,
    ))));
    run.rest();
    let waits = |run: &Run| run.texts().iter().any(|t| t.contains(" waits "));
    assert!(waits(&run), "the note is drawn: {:?}", run.texts());
    // `TOAST_SHOW_MS`: a product names no tokens crate.
    run.fixtures.advance(4_000 + 1);
    run.settle();
    run.rest();
    assert!(!waits(&run), "the note is gone: {:?}", run.texts());
}

/// Invariant: A digit typed on New key's dice step changes what the page draws, once Enter has moved the flow to that step.
/// Regression: The keys area sent no typed key to New key, so dice could be rolled only by touch on the device.
/// Owner: app
#[test]
fn a_digit_typed_on_new_keys_dice_step_changes_what_is_drawn() {
    use faraday_key_making::{Press as M, Way};
    use faraday_keygen::Press as P;
    use faraday_present::FlowPress;
    let mut run = with_the_key_loaded();
    open_keys_page(&mut run, faraday_kernel::Tool::NewKey);
    run.touch_where(keys_press(|k| {
        matches!(k, KeysPress::KeyGen(FlowPress::Own(P::Start(0))))
    }));
    run.rest();
    run.touch_where(keys_press(|k| {
        matches!(
            k,
            KeysPress::KeyGen(FlowPress::Own(P::Making(M::Words(12))))
        )
    }));
    let dice = Way::DiceHashed.index();
    run.touch_where(keys_press(
        |k| matches!(k, KeysPress::KeyGen(FlowPress::Own(P::Making(M::Way(w)))) if *w == dice),
    ));
    run.rest();
    // Choosing the way moved on to the entries.
    run.paint();
    let before = run.last().to_vec();
    run.rest();
    assert_eq!(run.last(), before, "the page is still at rest");
    run.input(Input::Key(faraday_port::event::Key::Char('3')));
    run.rest();
    assert_ne!(run.last(), before);
}

/// Invariant: Cancel in New key with entries typed asks first, and the sheet is titled with New key's own question and names what the cancel loses in keygen's own words.
/// Regression: The sheet fell back to a generic question or line, or named a loss matched by its sentence, so the person was not told what the entries were.
/// Owner: app
#[test]
fn cancel_in_new_key_with_entries_typed_names_the_loss() {
    use faraday_key_making::{Press as M, Way};
    use faraday_keygen::Press as P;
    use faraday_present::FlowPress;
    let mut run = with_the_key_loaded();
    run.watch_text();
    open_keys_page(&mut run, faraday_kernel::Tool::NewKey);
    run.touch_where(keys_press(|k| {
        matches!(k, KeysPress::KeyGen(FlowPress::Own(P::Start(0))))
    }));
    run.rest();
    run.touch_where(keys_press(|k| {
        matches!(
            k,
            KeysPress::KeyGen(FlowPress::Own(P::Making(M::Words(12))))
        )
    }));
    let dice = Way::DiceHashed.index();
    run.touch_where(keys_press(
        |k| matches!(k, KeysPress::KeyGen(FlowPress::Own(P::Making(M::Way(w)))) if *w == dice),
    ));
    run.rest();
    run.input(Input::Key(faraday_port::event::Key::Char('3')));
    run.rest();
    press_cancel(
        &mut run,
        keys_press(|k| matches!(k, KeysPress::KeyGen(FlowPress::Cancel))),
    );
    run.rest();
    let drawn = run.texts().join(" ");
    assert!(drawn.contains("Discard this key?"), "{drawn}");
    assert!(
        drawn.contains("Cancelling loses the entries typed for this key."),
        "{drawn}"
    );
}

/// Invariant: A person with a touch screen alone reaches New key's Entries step by choosing a way, enters flips by their pads, makes the words with the card's own Next and reaches Lock in.
/// Regression: No card drew a Next control and a way chosen did not move on, so the Entries step and everything after it was reached only by typing Enter.
/// Owner: app
#[test]
fn new_key_is_walked_to_lock_in_by_presses_alone() {
    let mut run = with_the_key_loaded();
    new_key_locked_in(&mut run);
}

/// New key walked to its Lock in by presses alone, on twelve words of mixed coin flips: the key
/// it makes is in the session, waiting for its backup.
fn new_key_locked_in(run: &mut Run) {
    use faraday_key_making::{Press as M, Way};
    use faraday_keygen::Press as P;
    use faraday_present::FlowPress;
    open_keys_page(run, faraday_kernel::Tool::NewKey);
    run.touch_where(keys_press(|k| {
        matches!(k, KeysPress::KeyGen(FlowPress::Own(P::Start(0))))
    }));
    run.rest();
    run.touch_where(keys_press(|k| {
        matches!(
            k,
            KeysPress::KeyGen(FlowPress::Own(P::Making(M::Words(12))))
        )
    }));
    run.rest();
    let coins = Way::Coins.index();
    run.touch_where(keys_press(
        |k| matches!(k, KeysPress::KeyGen(FlowPress::Own(P::Making(M::Way(w)))) if *w == coins),
    ));
    run.rest();
    let on_card = |p: FlowPress<faraday_keygen::Step, P>| {
        Press::App(AppPress::Device(faraday_device::Press::Keys(
            KeysPress::KeyGen(p),
        )))
    };
    // Mixed flips: all tails make a published sample, which the Published words caution stops.
    let flip = |heads: bool| on_card(FlowPress::Own(P::Making(M::Flip(heads))));
    run.scroll_to(&flip(false));
    for i in 0..128u32 {
        run.touch(&flip(i.wrapping_mul(2_654_435_761) >> 31 == 1));
    }
    run.rest();
    let next = on_card(FlowPress::continue_hit());
    run.scroll_to(&next);
    run.touch(&next);
    run.rest();
    let lock = on_card(FlowPress::Own(P::Lock));
    run.scroll_to(&lock);
    run.touch(&lock);
    run.rest();
}

/// Vanity on the loaded key, its search on the account dial for `bc1q` and one character begun.
fn vanity_searched(c: char) -> Run {
    vanity_searched_on(with_the_key_loaded(), c)
}

/// `vanity_searched` on a run that already holds a key.
fn vanity_searched_on(mut run: Run, c: char) -> Run {
    use faraday_present::FlowPress;
    use faraday_vanity::Press as P;
    open_keys_page(&mut run, faraday_kernel::Tool::Vanity);
    run.touch_where(keys_press(|k| {
        matches!(k, KeysPress::Vanity(FlowPress::Own(P::Key(_))))
    }));
    run.touch_where(keys_press(|k| {
        matches!(k, KeysPress::Vanity(FlowPress::Own(P::Dial(1))))
    }));
    run.touch_where(keys_press(|k| {
        matches!(k, KeysPress::Vanity(FlowPress::Own(P::Script(2))))
    }));
    run.rest();
    run.input(Input::Key(faraday_port::event::Key::Char(c)));
    run.input(Input::Key(faraday_port::event::Key::Enter));
    run.rest();
    run
}

/// Invariant: On the session as the device runs it, a search over a loaded key that waits for no backup runs as the session's job, finds an address, and Use adds the wallet and ends the flow.
/// Regression: The feature named only keys waiting for their backup, so on the real session a search over an ordinary loaded key never began, which the test session's fake hid.
/// Owner: app
#[test]
fn a_search_over_a_loaded_key_finds_and_use_adds_its_wallet() {
    use faraday_present::FlowPress;
    use faraday_vanity::Press as P;
    let use_find = keys_press(|k| matches!(k, KeysPress::Vanity(FlowPress::Own(P::Use))));
    let mut run = vanity_searched('q');
    assert!(run.draws_where(&use_find), "the search found an address");
    run.touch_where(&use_find);
    run.rest();
    assert!(!run.draws_where(&use_find), "Use ended the flow");
}

fn vanity_press(p: faraday_vanity::Press) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Keys(
        KeysPress::Vanity(faraday_present::FlowPress::Own(p)),
    )))
}

/// Vanity opened from Tools on its Key step: a search begun before is kept (A13), so the person
/// cancels it to begin another, from the ⋮ menu where Cancel is not on the bar.
fn open_vanity_afresh(run: &mut Run) {
    use faraday_vanity::Press as P;
    open_keys_page(run, faraday_kernel::Tool::Vanity);
    let cancel = Press::App(AppPress::Device(faraday_device::Press::Keys(
        KeysPress::Vanity(faraday_present::FlowPress::Cancel),
    )));
    if !has(run, &vanity_press(P::Dial(0)))
        && !run.runtime.hits().iter().any(|h| {
            matches!(
                &h.press,
                Press::App(AppPress::Device(faraday_device::Press::Keys(
                    KeysPress::Vanity(faraday_present::FlowPress::Own(P::Key(_)))
                )))
            )
        })
    {
        // On the small panel the flow's Cancel is in the ⋮ menu.
        if !has(run, &cancel) {
            run.touch(&Press::App(AppPress::More));
            run.rest();
        }
        run.touch(&cancel);
        run.rest();
        let sure = Press::App(AppPress::Device(faraday_device::Press::Keys(
            KeysPress::Vanity(faraday_present::FlowPress::CancelSure),
        )));
        if has(run, &sure) {
            run.touch(&sure);
            run.rest();
        }
        open_keys_page(run, faraday_kernel::Tool::Vanity);
    }
}

/// A search for `bc1qq` on the passphrase dial over the `n`th key the Key card lists, begun from
/// Tools and run to its find; the card's own buttons are scrolled to.
fn vanity_finds_on_passphrase(run: &mut Run, n: usize) {
    use faraday_vanity::Press as P;
    open_vanity_afresh(run);
    let keys: Vec<Press> = run
        .runtime
        .hits()
        .iter()
        .filter(|h| {
            matches!(
                &h.press,
                Press::App(AppPress::Device(faraday_device::Press::Keys(
                    KeysPress::Vanity(faraday_present::FlowPress::Own(P::Key(_)))
                )))
            )
        })
        .map(|h| h.press.clone())
        .collect();
    run.touch(&keys[n]);
    run.touch(&vanity_press(P::Dial(0)));
    run.touch(&vanity_press(P::Script(2)));
    run.rest();
    run.input(Input::Key(faraday_port::event::Key::Char('q')));
    run.input(Input::Key(faraday_port::event::Key::Enter));
    run.rest();
    run.scroll_to(&vanity_press(P::Use));
}

/// Invariant: On the session as the device runs it, a passphrase-dial find over a key is added as a key of its own held for its backup, the wallet is named after the loaded key and the new key is listed on the Key card; a find over the key held for its backup draws no address, and one over a key not held draws it.
/// Regression: The feature's add of a found key read the session's handles through a test fake that named held keys only, so the real handle of a key just made, the hold and the wallet's name were never run.
/// Owner: app
#[test]
fn a_passphrase_dial_find_is_added_as_a_held_key_with_its_wallet() {
    use faraday_vanity::Press as P;
    let backup = faraday_strings::EN.glance_back_up_before;
    // The typed key has no label of its own: it is named by its fingerprint.
    let loaded = "bf459b98";
    let own_label =
        faraday_text::Text::fill(faraday_strings::EN.vanity_vanity_passphrase, &[loaded]);
    let own_label = own_label.as_str();
    let mut run = with_the_key_loaded();
    run.watch_text();

    vanity_finds_on_passphrase(&mut run, 0);
    let card = run.texts();
    // The found address is drawn whole, in groups of four: its first line starts "bc1q q".
    assert!(
        card.iter().any(|t| t.starts_with("bc1q q")),
        "a key not held for its backup shows its find's address: {card:?}"
    );
    run.touch(&vanity_press(P::Use));
    run.rest();
    assert_eq!(run.page().0, "device.Tools", "Use ended the flow");
    open_wallets(&mut run);
    assert!(
        run.texts()
            .iter()
            .any(|t| t.starts_with(&format!("{loaded} · bc1qq"))),
        "the wallet is named after the loaded key: {:?}",
        run.texts()
    );

    // The key the suffix made has a passphrase of its own and waits for its backup.
    vanity_finds_on_passphrase(&mut run, 1);
    let card = run.texts();
    assert!(
        card.iter().any(|t| t.as_str() == backup),
        "the key held for its backup says so: {card:?}"
    );
    assert!(
        !card.iter().any(|t| t.starts_with("bc1q q")),
        "the key held for its backup shows no address: {card:?}"
    );
    run.touch(&vanity_press(P::Use));
    run.rest();
    open_vanity_afresh(&mut run);
    let listed = run.texts();
    // The label wraps on the small panel: its first line names the key it was made from.
    let from_own = format!("{own_label} · ");
    assert!(
        listed.iter().any(|t| t.starts_with(&from_own)),
        "a find over a key with a passphrase of its own is a key too: {listed:?}"
    );
}

/// The Wallets page, from Home.
fn open_wallets(run: &mut Run) {
    run.touch(&Press::App(AppPress::Open(Page::Device(
        faraday_device::Page::Home,
    ))));
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Wallets),
    ))));
}

/// Invariant: The Guide row of the Pi's Home opens the guide as a sheet the frame draws, and Back puts it away.
/// Regression: The frame's Guide sheet arm was a `todo!()`, so opening the guide panicked and ended the session on the device.
/// Owner: app
#[test]
fn the_guide_row_opens_a_sheet_that_draws() {
    let mut run = Run::start();
    let guide = Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Guide,
    )));
    run.scroll_to(&guide);
    run.touch(&guide);
    assert_eq!(run.sheets(), 1);
    run.input(Input::Back);
    assert_eq!(run.sheets(), 0);
}

/// Invariant: With the self-test failed and the frame on its page, the screen draws the check that failed and the one way out, which powers off.
/// Regression: The failed self-test page was a `todo!()` in the device product, so the page drew nothing and panicked instead of naming the failed check.
/// Owner: app
#[test]
fn the_failed_self_test_page_draws_its_check_and_exit() {
    use faraday_app_test::{TestView, hits_of};
    use faraday_kernel::{Carried, Clock, Facts, Feature, SelfTest, Sticks, SystemFacts, View};

    use crate::{App, Body};
    let view = TestView::device();
    let cx = view.ctx();
    let (mut app, _) = <App as Feature>::start(&mut Carried::empty(), &cx);
    let (settings, _) = <faraday_settings::Settings as Feature>::start(&mut Carried::empty(), &cx);
    let _ = app.parts().1.nav_mut().open(Page::SelfTestFailed);
    let now = &cx.view;
    let failed = Facts {
        display: now.facts.display,
        medium: now.facts.medium,
        abilities: now.facts.abilities,
        machine: now.facts.machine.clone(),
        root_read_only: None,
        sticks: Sticks {
            attached: false,
            listed: Vec::new(),
            boot_medium: None,
            problems: Vec::new(),
        },
        cameras: Vec::new(),
        downloads: None,
        entropy_source: None,
        selftest: SelfTest::Failed("aes"),
        clean: true,
        holds: now.facts.holds,
        held_files: faraday_kernel::shared::HeldFiles::none(),
        backups: faraday_kernel::shared::Backups::none(),
        lost_by_move: faraday_kernel::Losses::NONE,
        flow_shown: false,
        hiding: false,
        system: SystemFacts {
            computer: None,
            disks: Vec::new(),
            no_writer: false,
            installed: None,
            dev_image: None,
            images_wanted: Vec::new(),
            concerns: Vec::new(),
            other_encryption: None,
            boot_entry: None,
        },
    };
    let view_failed = View {
        session: now.session,
        vaults: now.vaults,
        settings: now.settings,
        facts: &failed,
        mode: now.mode,
        clock: Clock {
            now_ms: now.clock.now_ms,
            unix_secs: now.clock.unix_secs,
            offset_secs: now.clock.offset_secs,
            set: now.clock.set,
            last_input_ms: now.clock.last_input_ms,
            prev_key_ms: now.clock.prev_key_ms,
        }
        .into(),
        running: now.running,
        started: now.started,
    };
    faraday_app_test::with_show(|show| {
        let screen = crate::present::screen(&app, &settings, None, &view_failed, show);
        let Some(screen) = screen else {
            panic!("the failed page presented nothing");
        };
        assert!(matches!(screen.body, Body::SelfTestFailed(_)));
        let hits = hits_of((480, 640), |ui| faraday_present::draw(&screen, ui));
        let off = Press::App(AppPress::Device(faraday_device::Press::Power(
            faraday_power::Press::PowerOff,
        )));
        assert!(hits.iter().any(|h| h.press == off));
    });
}

/// Invariant: While the self-test has failed, the window shows the failed page alone: the one drawn control is Power off, no key moves the page behind it or types into it, and pressing the control powers the device off.
/// Regression: The product presents the navigation's page and its bar, and routes keys to it, whatever the self-test said, so a failed device still offers every page and every key load.
/// Owner: app
#[test]
fn a_failed_self_test_leaves_only_power_off() {
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(480, 640, 286);
    fixtures.root_writable();
    let mut run = Run::start_with(fixtures, 480, 640);
    let failed = faraday_power::ANCHORS[0];
    assert_eq!(run.page(), (failed.scope, failed.n));
    assert_eq!(run.sheets(), 0);
    let off = Press::App(AppPress::Device(faraday_device::Press::Power(
        faraday_power::Press::PowerOff,
    )));
    let hits = |run: &Run| {
        run.runtime
            .hits()
            .iter()
            .map(|h| h.press.clone())
            .collect::<Vec<_>>()
    };
    assert!(!hits(&run).is_empty() && hits(&run).iter().all(|p| *p == off));
    for input in [
        Input::Back,
        Input::Forward,
        Input::Key(faraday_port::event::Key::Escape),
        Input::Key(faraday_port::event::Key::Char('a')),
        Input::Key(faraday_port::event::Key::Enter),
    ] {
        run.input(input);
        assert_eq!(run.page(), (failed.scope, failed.n));
        assert_eq!(run.sheets(), 0);
        assert!(hits(&run).iter().all(|p| *p == off));
    }
    run.touch(&off);
    assert_eq!(run.runtime.phase(), Phase::Ended);
}

/// A press on Make a new wallet's own controls.
fn create_press(press: faraday_create::Press) -> Press {
    use faraday_present::FlowPress;
    Press::App(AppPress::Device(faraday_device::Press::Wallets(
        faraday_wallets_area::Press::Create(FlowPress::Own(press)),
    )))
}

fn create_flow(
    press: faraday_present::FlowPress<faraday_create::Step, faraday_create::Press>,
) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Wallets(
        faraday_wallets_area::Press::Create(press),
    )))
}

/// Make a new wallet begun with a key the session holds put in its first slot: the creation is
/// under way and nothing has backed it up. (The fixtures give the device no randomness yet, so
/// the key is not drawn on the card.)
fn making_a_wallet_with_a_key() -> Run {
    making_a_wallet_on(with_the_key_loaded())
}

/// `making_a_wallet_with_a_key` on a run that already holds a key.
fn making_a_wallet_on(mut run: Run) -> Run {
    use faraday_create::{NewKind, Press as C};
    let home = Press::App(AppPress::Open(Page::Device(faraday_device::Page::Home)));
    if has(&run, &home) {
        run.touch(&home);
        run.rest();
    }
    let make = Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    )));
    run.wheel_until(&|p| *p == make, -40);
    if has(&run, &make) {
        run.touch(&make);
    } else {
        // Home leads with the backup to finish, which opens Wallets: its own button.
        run.touch_where(|p| p.kind() == "faraday-home.FinishBackup");
        run.rest();
        run.touch_where(|p| p.kind() == "faraday-wallets.Make");
    }
    for press in [
        C::Vault(faraday_present::vault_first::VaultPress::No),
        C::Kind(NewKind::NativeSegwit.index()),
        C::Backup(faraday_forms::Form::Words.code()),
    ] {
        run.rest();
        let press = create_press(press);
        run.scroll_to(&press);
        run.touch(&press);
    }
    run.rest();
    run.touch_where(|p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::Create(faraday_present::FlowPress::Own(
                    faraday_create::Press::SlotHere(0, _)
                ))
            )))
        )
    });
    run
}

/// Whether the person is still in Make a new wallet: its Back is the bar's way back.
fn in_make_a_wallet(run: &mut Run) -> bool {
    has(run, &create_flow(faraday_present::FlowPress::Back))
}

/// Make a new wallet opened by Home's tile, with its kind and backup chosen, the making standing
/// on the first slot, 12 words chosen and four rolls typed on the keyboard.
fn a_key_on_the_card_with_rolls_typed() -> Run {
    use faraday_create::{NewKind, Press as C};
    use faraday_key_making::Press as M;
    let mut run = Run::start();
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    ))));
    for press in [
        C::Vault(faraday_present::vault_first::VaultPress::No),
        C::Kind(NewKind::NativeSegwit.index()),
        C::Backup(faraday_forms::Form::Words.code()),
        C::Making(M::Words(12)),
    ] {
        run.rest();
        let press = create_press(press);
        run.scroll_to(&press);
        run.touch(&press);
    }
    run.rest();
    run.typed("1234");
    run
}

/// Invariant: The idle lock holds off while a new wallet's key is kept nowhere: the idle time passes with the flow still up, no warning sheet and the device on; once the creation is cancelled the idle warning comes before the lock.
/// Regression: The idle lock never holds off for Make a new wallet, so a key that exists nowhere else is wiped by an idle lock before it is backed up.
/// Owner: app
/// Holds: main `in_progress.rs:1130` (`lock_held_on`), F58.
#[test]
fn the_idle_lock_holds_off_while_a_new_wallets_key_is_kept_nowhere() {
    let mut run = making_a_wallet_with_a_key();
    assert!(in_make_a_wallet(&mut run));
    run.fixtures.advance(1_000);
    run.settle();
    run.fixtures.advance(45 * 60_000);
    run.settle();
    assert!(in_make_a_wallet(&mut run), "the flow and its key stay");
    assert_eq!(run.sheets(), 0, "no warning or Locked sheet came up");
    assert!(!run.fixtures.ended());

    // The creation is cancelled: nothing holds the lock off any longer.
    let cancel = create_flow(faraday_present::FlowPress::Cancel);
    press_cancel(&mut run, |p| *p == cancel);
    run.touch(&create_flow(faraday_present::FlowPress::CancelSure));
    assert!(!in_make_a_wallet(&mut run));
    run.fixtures.advance(1_000);
    run.settle();
    run.fixtures.advance(26 * 60_000);
    run.settle();
    assert_eq!(run.sheets(), 1, "the idle warning came up");
}

/// The product on the small panel with the test wallet's unsigned spend waiting for the stick,
/// as a lock leaves a file of the Outbox.
fn with_a_psbt_waiting() -> Run {
    let kit = faraday_testkit::kits().remove(1);
    let psbt = faraday_testkit::unsigned(&kit).unwrap_or_default();
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(480, 640, 286);
    fixtures.carrying(faraday_port::storage::Carry {
        inbox: Vec::new(),
        outbox: vec![(
            faraday_text::Text::of("spend.psbt"),
            faraday_port::bytes::Bytes::new(psbt),
        )],
        kept: Vec::new(),
    });
    Run::start_with(fixtures, 1024, 600)
}

fn files_press(is: impl Fn(&faraday_files_area::FilesPress) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Files(
                faraday_files_area::Press::Files(f)
            ))) if is(f)
        )
    }
}

/// Invariant: Home's Files place opens the Files page, which lists a file waiting for the stick; a press on its row opens its menu, and the menu's Decode leaves Files for the Decode page.
/// Regression: The device composite dropped every message of the Files area while its switch was off, so a file's row did nothing and no offer reached the feature that takes the file.
/// Owner: app
#[test]
fn a_press_on_a_files_row_opens_its_offer() {
    let mut run = with_a_psbt_waiting();
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Files),
    ))));
    let files = faraday_device::anchor(faraday_device::Page::FILES);
    assert_eq!(run.page(), (files.scope, files.n));
    run.watch_text();
    run.touch_where(files_press(|f| {
        matches!(f, faraday_files_area::FilesPress::Menu(_))
    }));
    run.touch_where(files_press(|f| {
        matches!(
            f,
            faraday_files_area::FilesPress::Offer(faraday_files_area::Offer::Decode(_))
        )
    }));
    for _ in 0..5 {
        run.rest();
    }
    let decode = faraday_device::anchor(faraday_device::Page::Signing(
        faraday_signing_area::Page::Decode,
    ));
    assert_eq!(run.page(), (decode.scope, decode.n));
    // The page took the file: its transaction is taken apart, named by the file.
    let texts = run.texts();
    for want in ["spend.psbt", faraday_strings::EN.decode_card_transaction] {
        assert!(
            texts.iter().any(|t| t.contains(want)),
            "Decode does not show {want:?}: {texts:?}"
        );
    }
}

/// A stick in a folder of its own holding the test wallet's unsigned spend, taken away with the guard.
struct Kit(std::path::PathBuf);

#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away"
)]
impl Kit {
    fn with_a_psbt() -> Kit {
        let dir = std::env::temp_dir().join(format!("device-product-files-{}", std::process::id()));
        let stick = dir.join("stick");
        std::fs::create_dir_all(&stick).expect("the kit folder");
        let kit = faraday_testkit::kits().remove(1);
        let psbt = faraday_testkit::unsigned(&kit).expect("the unsigned spend");
        std::fs::write(stick.join("spend.psbt"), psbt).expect("the file");
        Kit(dir)
    }

    /// One stick, named `stick`, holding the test vault as `test.kdbx`.
    fn with_the_vault_on_a_stick() -> Kit {
        let dir = std::env::temp_dir().join(format!("device-product-kept-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("stick")).expect("the kit folder");
        std::fs::write(
            dir.join("stick").join("test.kdbx"),
            faraday_testkit::test_vault().unwrap_or_default(),
        )
        .expect("the vault file");
        Kit(dir)
    }

    /// One empty stick, named `stick`.
    fn with_an_empty_stick() -> Kit {
        Kit::with_empty_sticks(&["stick"])
    }

    /// Empty sticks of these names.
    fn with_empty_sticks(names: &[&str]) -> Kit {
        let dir =
            std::env::temp_dir().join(format!("device-product-in-the-way-{}", std::process::id()));
        for name in names {
            std::fs::create_dir_all(dir.join(name)).expect("the kit folder");
        }
        Kit(dir)
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away"
)]
impl Drop for Kit {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Invariant: A stick put in shows the visit on Files, the file on it is copied into the Inbox by Copy, and once the stick is out the file's row offers Decode, which opens the Decode page.
/// Regression: The Files page drew no stick visit, so a stick in showed nothing of its files and nothing could be brought in from it.
/// Owner: app
#[test]
fn a_file_brought_in_from_the_stick_is_offered_to_decode() {
    let kit = Kit::with_a_psbt();
    let mut run = Run::start_kit(&kit.0, 480, 640, 286);
    run.watch_text();
    run.touch(&Press::App(AppPress::Open(Page::Device(
        faraday_device::Page::FILES,
    ))));
    run.rest();
    assert!(
        run.texts()
            .iter()
            .any(|t| t == faraday_strings::EN.visit_in_faraday),
        "the visit's In Faraday is not drawn: {:?}",
        run.texts()
    );
    run.touch_where(files_press_visit(|p| {
        matches!(p, faraday_stick_visit::Press::Copy(_))
    }));
    run.rest();
    run.fixtures.input(&[Scripted::Stick(
        faraday_port::storage::StickId(faraday_text::Text::of("stick")),
        false,
    )]);
    run.rest();
    run.touch_where(files_press(|f| {
        matches!(f, faraday_files_area::FilesPress::Menu(_))
    }));
    run.touch_where(files_press(|f| {
        matches!(
            f,
            faraday_files_area::FilesPress::Offer(faraday_files_area::Offer::Decode(_))
        )
    }));
    run.rest();
    let decode = faraday_device::anchor(faraday_device::Page::Signing(
        faraday_signing_area::Page::Decode,
    ));
    assert_eq!(run.page(), (decode.scope, decode.n));
    // The page took the file: its transaction is taken apart, named by the file.
    let texts = run.texts();
    for want in ["spend.psbt", faraday_strings::EN.decode_card_transaction] {
        assert!(
            texts.iter().any(|t| t.contains(want)),
            "Decode does not show {want:?}: {texts:?}"
        );
    }
}

fn files_press_visit(is: impl Fn(&faraday_stick_visit::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Files(
                faraday_files_area::Press::StickVisit(v)
            ))) if is(v)
        )
    }
}

/// Invariant: A single-key wallet is made by presses alone: from Home, Make a new wallet through Kind, Backup form and Keys, each Continue shown on its card, to Check, whose Continue, It matches, marks the wallet checked and leaves Check open, and whose Continue then, Back up now, ends the creation and hands the wallet on to Back up.
/// Regression: Keys and Check never offered Continue, so a new wallet could not be finished by touch or click.
/// Owner: app
#[test]
fn a_new_single_key_wallet_is_finished_by_presses_alone() {
    use faraday_present::FlowPress;
    let mut run = making_a_wallet_with_a_key();
    // Keys: the slot is filled, so Continue is offered.
    let forward = create_flow(FlowPress::continue_hit());
    run.scroll_to(&forward);
    run.touch(&forward);
    run.rest();
    // Check is open: its Back is the bar's.
    assert!(in_make_a_wallet(&mut run), "Keys' Continue opens Check");
    // Check: It matches marks the wallet checked and Check stays open.
    run.scroll_to(&forward);
    run.touch(&forward);
    run.rest();
    assert!(in_make_a_wallet(&mut run), "It matches leaves Check open");
    // Back up now: Back up begins.
    run.scroll_to(&forward);
    run.touch(&forward);
    run.rest();
    assert!(
        !in_make_a_wallet(&mut run),
        "Check's Back up now ends Make a new wallet"
    );
}

/// Whether the drawn hit is one of Your choices' rows in Make a new wallet.
fn is_create_row(p: &Press) -> bool {
    matches!(
        p,
        Press::App(AppPress::Device(faraday_device::Press::Wallets(
            faraday_wallets_area::Press::Create(faraday_present::FlowPress::Open(_))
        )))
    )
}

/// Make a new wallet opened from Home by its tile, on a window of `size`.
fn make_a_wallet_opened_at(size: (u16, u16, u16)) -> Run {
    let mut run = Run::start_at(size.0, size.1, size.2);
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    ))));
    run.rest();
    run
}

/// Invariant: On a medium window (one column, the rail) Make a new wallet draws no Your choices rows on its page: the bar draws a button labelled Your choices, its press opens the sheet, a row of the sheet opens its step and shuts it, and Escape shuts it too.
/// Regression: Your choices drawn under the card or as a pane on a window that is not the wide layout, or the bar's button left an icon without its name there, or the sheet not shutting by a row or Escape.
/// Owner: app
#[test]
fn a_medium_window_reaches_your_choices_by_the_labelled_button_and_sheet() {
    use faraday_present::FlowPress;
    let open = create_flow(FlowPress::ChoicesOpen);
    let mut run = make_a_wallet_opened_at((683, 768, 96));
    run.watch_text();
    assert!(
        !run.runtime.hits().iter().any(|h| is_create_row(&h.press)),
        "no Your choices row on the page"
    );
    assert!(shows(&run, "Your choices"), "the bar names the button");
    run.touch(&open);
    run.rest();
    assert!(
        run.runtime.hits().iter().any(|h| is_create_row(&h.press)),
        "the sheet lists the rows"
    );
    run.input(Input::Key(faraday_port::event::Key::Escape));
    run.rest();
    assert!(
        !run.runtime.hits().iter().any(|h| is_create_row(&h.press)),
        "Escape shuts the sheet"
    );
    run.touch(&open);
    run.rest();
    let row = run
        .runtime
        .hits()
        .iter()
        .find(|h| is_create_row(&h.press))
        .expect("a row in the sheet")
        .press
        .clone();
    run.touch(&row);
    run.rest();
    assert!(
        !run.runtime.hits().iter().any(|h| is_create_row(&h.press)),
        "a row opens its step and shuts the sheet"
    );
    assert!(has(&run, &open), "the button is back on the bar");
}

/// Invariant: On the small panel the bar's Your choices is an icon: the button is a hit and no text of the bar names it while the sheet is shut.
/// Regression: The labelled button drawn on the small panel, where the bar has no room for it.
/// Owner: app
#[test]
fn the_small_panel_keeps_your_choices_an_icon() {
    let mut run = make_a_wallet_opened_at((480, 640, 286));
    run.watch_text();
    assert!(has(
        &run,
        &create_flow(faraday_present::FlowPress::ChoicesOpen)
    ));
    assert!(!shows(&run, "Your choices"), "the icon has no label");
}

/// A press of Back up's flow, as the container draws it.
fn back_up(
    press: faraday_present::FlowPress<faraday_backup::Step, faraday_backup::Press>,
) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Wallets(
        faraday_wallets_area::Press::Backup(press),
    )))
}

/// Back up's Continue, as the flow's container draws it.
fn back_up_continue() -> Press {
    back_up(faraday_present::FlowPress::continue_hit())
}

/// Make a key as shares' Continue, as the flow's container draws it.
fn create_continue() -> Press {
    create_flow(faraday_present::FlowPress::continue_hit())
}

/// Make a backup plan, the quick paper backup's row a new wallet's Back up opens on: the board.
fn make_a_backup_plan(run: &mut Run) {
    run.touch(&back_up(faraday_present::FlowPress::Own(
        faraday_backup::Press::Quick(faraday_backup::QuickPress::Plan),
    )));
    run.rest();
}

/// Whether the drawn hit is one of Your choices' rows in Back up.
fn is_back_up_row(p: &Press) -> bool {
    matches!(
        p,
        Press::App(AppPress::Device(faraday_device::Press::Wallets(
            faraday_wallets_area::Press::Backup(faraday_present::FlowPress::Open(_))
        )))
    )
}

/// A new wallet made by presses to Back up's plan, on the wide window.
fn at_back_ups_plan() -> Run {
    back_ups_plan_at((1366, 768, 96))
}

/// A new wallet made by presses to Back up's plan, on a window of `size` (width, height, dpi).
fn back_ups_plan_at(size: (u16, u16, u16)) -> Run {
    back_ups_plan_on(Run::start_at(size.0, size.1, size.2))
}

/// A new wallet made by presses on `run`, as the product was started, to Back up's plan.
fn back_ups_plan_on(run: Run) -> Run {
    use faraday_present::FlowPress;
    let mut run = making_a_wallet_on(key_typed_on(run, ORDINARY));
    let forward = create_flow(FlowPress::continue_hit());
    // Keys' Make the wallet, Check's It matches, then its Back up now.
    for _ in 0..3 {
        run.scroll_to(&forward);
        run.touch(&forward);
        run.rest();
    }
    // The text of the frames the board opens in is kept, for a test that reads it.
    run.watch_text();
    make_a_backup_plan(&mut run);
    assert!(
        has(&run, &back_up(FlowPress::ChoicesOpen)),
        "Back up's plan is open"
    );
    run
}

/// Invariant: On the wide window Back up's plan runs full width with no Your choices pane; the bar's Your choices button opens the sheet of its rows, Escape closes it, and the board's press still lands.
/// Regression: A full-width step drawn with the pane beside it, or with no way to Your choices, or a board press lost under the sheet.
/// Owner: app
#[test]
fn back_ups_plan_runs_full_width_and_reaches_your_choices_by_the_button() {
    use faraday_present::FlowPress;
    let mut run = at_back_ups_plan();
    assert!(
        !run.runtime.hits().iter().any(|h| is_back_up_row(&h.press)),
        "the plan draws no Your choices pane"
    );
    let board = |run: &Run| -> Vec<Press> {
        run.runtime
            .hits()
            .iter()
            .filter(|h| {
                matches!(
                    &h.press,
                    Press::App(AppPress::Device(faraday_device::Press::Wallets(
                        faraday_wallets_area::Press::Backup(FlowPress::Own(
                            faraday_backup::Press::Board(_)
                        ))
                    )))
                )
            })
            .map(|h| h.press.clone())
            .collect()
    };
    let before = board(&run);
    assert!(!before.is_empty(), "the board's presses are drawn");
    run.touch(&back_up(FlowPress::ChoicesOpen));
    run.rest();
    assert!(
        run.runtime.hits().iter().any(|h| is_back_up_row(&h.press)),
        "the sheet lists the rows"
    );
    assert!(
        !has(&run, &back_up(FlowPress::ChoicesOpen)),
        "the button gives way to the sheet"
    );
    run.input(Input::Key(faraday_port::event::Key::Escape));
    run.rest();
    assert!(
        !run.runtime.hits().iter().any(|h| is_back_up_row(&h.press)),
        "Escape closes the sheet"
    );
    assert!(has(&run, &back_up(FlowPress::ChoicesOpen)));
    // The board's last press is still a drawn hit after the sheet was opened and shut (touching
    // a control that is not on the screen fails the test).
    run.touch(before.last().expect("a board press"));
    run.rest();
}

/// Invariant: Continuing from Back up's plan to its checklist brings Your choices' rows back as drawn presses, and a row's press opens its step.
/// Regression: The checklist left without the pane (the full-width mode kept), so its items could not be reached.
/// Owner: app
#[test]
fn the_checklist_after_the_plan_draws_your_choices_again() {
    use faraday_present::FlowPress;
    let mut run = at_back_ups_plan();
    let forward = back_up(FlowPress::continue_hit());
    run.scroll_to(&forward);
    run.touch(&forward);
    run.rest();
    assert!(
        run.runtime.hits().iter().any(|h| is_back_up_row(&h.press)),
        "the rows stand beside the checklist"
    );
    assert!(!has(&run, &back_up(FlowPress::ChoicesOpen)));
    run.touch_where(is_back_up_row);
    run.rest();
    assert!(
        has(&run, &back_up(FlowPress::Back)),
        "a row opened its step"
    );
}

/// The Continue of the Krux code flow, as the container draws it.
fn krux_continue() -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Keys(
        KeysPress::Krux(faraday_present::FlowPress::continue_hit()),
    )))
}

/// Presses the Krux code flow's Continue, scrolled to first.
fn press_krux_continue(run: &mut Run) {
    let next = krux_continue();
    run.scroll_to(&next);
    run.touch(&next);
    run.rest();
}

/// Invariant: A Continue the step refuses is drawn, and pressing it fills the foot with the reason, the step staying.
/// Regression: A refused Continue was dropped before the flow saw it, so nothing said why.
/// Owner: app
#[test]
fn a_refused_continue_says_why_and_stays() {
    let mut run = with_the_key_loaded();
    open_keys_page(&mut run, faraday_kernel::Tool::KruxCode);
    press_krux_continue(&mut run);
    // Contents with no text: Continue is refused.
    run.watch_text();
    let reason = faraday_strings::EN.kef_refuse_empty;
    assert!(
        !run.texts().iter().any(|t| t == reason),
        "no reason is drawn before the press"
    );
    press_krux_continue(&mut run);
    assert!(
        run.texts().iter().any(|t| t == reason),
        "the reason {reason:?} is drawn after it: {:?}",
        run.texts()
    );
    assert!(has(&run, &krux_continue()), "the step stays on Contents");
}

/// Invariant: Silent payments is finished by presses alone: a key, then Continue on Address and on the scan key, then Done on Check.
/// Regression: Silent payments declared no Continue, so its last step could not be reached or ended.
/// Owner: app
#[test]
fn silent_payments_is_finished_by_presses_alone() {
    let mut run = with_the_key_loaded();
    open_keys_page(&mut run, faraday_kernel::Tool::Silent);
    let silent = |f| {
        Press::App(AppPress::Device(faraday_device::Press::Wallets(
            faraday_wallets_area::Press::Silent(f),
        )))
    };
    let back = silent(faraday_present::FlowPress::Back);
    assert!(has(&run, &back), "Silent payments is open");
    // The key's row is the one own press of the step.
    run.touch_where(|p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::Silent(faraday_present::FlowPress::Own(_))
            )))
        )
    });
    run.rest();
    let next = silent(faraday_present::FlowPress::continue_hit());
    for _ in 0..2 {
        run.scroll_to(&next);
        run.touch(&next);
        run.rest();
    }
    // Check: the step's Continue reads Done and ends the flow.
    run.scroll_to(&next);
    run.touch(&next);
    run.rest();
    assert!(!has(&run, &back), "Done ends Silent payments");
}

/// Invariant: A step of one choice draws no Continue: Child keys' Key step goes on by the key's own press.
/// Regression: The Key step drew a Continue beside the one key to pick, a second way to the same move.
/// Owner: app
#[test]
fn a_one_choice_step_draws_no_continue() {
    use faraday_present::FlowPress;
    // Two keys: with one, the flow opens past the Key step on it.
    let mut run = key_typed_on(with_the_key_loaded(), ORDINARY_TOO);
    open_keys_page(&mut run, faraday_kernel::Tool::Bip85);
    let forward = Press::App(AppPress::Device(faraday_device::Press::Keys(
        KeysPress::Bip85(FlowPress::continue_hit()),
    )));
    assert!(
        run.runtime.hits().iter().any(|h| matches!(
            &h.press,
            Press::App(AppPress::Device(faraday_device::Press::Keys(
                KeysPress::Bip85(FlowPress::Own(faraday_bip85::Press::Pick(_)))
            )))
        )),
        "the key is drawn to pick"
    );
    assert!(
        !has(&run, &forward),
        "no Continue stands beside the one choice"
    );
}

/// Opens `page` from the navigation on a short wide window and wheels over the right-hand pane, counting the
/// distinct tool rows `is` accepts before and after.
fn wheeled_over_the_tile(
    page: faraday_device::Page,
    is: impl Fn(&Press) -> bool,
) -> (usize, usize) {
    let mut run = Run::start_at(1366, 400, 160);
    run.touch(&Press::App(AppPress::Open(Page::Device(page))));
    wheeled_at(
        &mut run,
        faraday_port::values::Point { x: 1000, y: 250 },
        is,
    )
}

/// Invariant: On the wide layout the Check page's right-hand pane scrolls by the wheel, so the checks below the first screenful are brought into view.
/// Regression: The pane's tile had no scroll anchor, so a page taller than the window was cut off and the wheel moved nothing.
/// Owner: app
#[test]
fn the_wheel_scrolls_the_check_pane_on_the_wide_layout() {
    let (before, after) = wheeled_over_the_tile(faraday_device::Page::CHECK, |p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Checks(
                faraday_checks_area::Press::Check(_)
            )))
        )
    });
    assert!(
        after > before,
        "the wheel brought no further check into view"
    );
}

/// Invariant: On the wide layout the Tools page's right-hand pane scrolls by the wheel, so the tools below the first screenful are brought into view.
/// Regression: The pane's tile had no scroll anchor, so a page taller than the window was cut off and the wheel moved nothing.
/// Owner: app
#[test]
fn the_wheel_scrolls_the_tools_pane_on_the_wide_layout() {
    let (before, after) = wheeled_over_the_tile(faraday_device::Page::TOOLS, |p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Tools(
                faraday_tools_area::Press::Catalog(_)
            )))
        )
    });
    assert!(
        after > before,
        "the wheel brought no further tool into view"
    );
}

type SignPress =
    faraday_present::FlowPress<faraday_messages::SignStep, faraday_messages::SignPress>;

fn sign_press(is: impl Fn(&SignPress) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(p, Press::App(AppPress::Device(faraday_device::Press::Signing(
            faraday_signing_area::Press::Messages(faraday_messages::Press::Sign(s))
        ))) if is(s))
    }
}

impl Run {
    /// Scrolls until a control whose press `is` is drawn, then touches it.
    fn bring_where(&mut self, is: impl Fn(&Press) -> bool) {
        for i in 0..120 {
            if self.runtime.hits().iter().any(|h| is(&h.press)) {
                break;
            }
            // Down the page first, then back up where the control was above.
            self.input(Input::Wheel {
                at: self.over_the_page(240, 200),
                dx: 0,
                dy: if i < 60 { 40 } else { -40 },
            });
            for _ in 0..4 {
                self.fixtures.advance(100);
                self.settle();
            }
        }
        self.touch_where(is);
    }

    /// A tool's tile on Tools, touched.
    fn open_tool(&mut self, tool: faraday_kernel::Tool) {
        self.touch(&Press::App(AppPress::Open(Page::Device(
            faraday_device::Page::Home,
        ))));
        self.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
            faraday_home::Press::Place(faraday_home::Place::Tools),
        ))));
        let tile = Press::App(AppPress::Device(faraday_device::Press::Tools(
            faraday_tools_area::Press::Catalog(tool),
        )));
        self.scroll_to(&tile);
        self.touch(&tile);
        self.rest();
    }
}

/// The lines drawn after the first line `from` matches, up to the first line `until` matches: a
/// long value wraps over lines on the small panel, so they are one value.
fn joined(lines: &[String], from: impl Fn(&str) -> bool, until: impl Fn(&str) -> bool) -> String {
    lines
        .iter()
        .skip_while(|t| !from(t))
        .skip(1)
        .take_while(|t| !until(t))
        .map(String::as_str)
        .collect()
}

fn lightning_press(
    is: impl Fn(&faraday_present::PressOf<faraday_lightning::LightningFlow>) -> bool,
) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(p, Press::App(AppPress::Device(faraday_device::Press::Tools(
            faraday_tools_area::Press::Lightning(faraday_lightning::Press::Lightning(l))
        ))) if is(l))
    }
}

/// What a page of the Tools, Checks or Signing areas had typed into it, left by Home's rail
/// entry and returned to by Back: whether `secret` is drawn before, on the page shown while away,
/// and once the page is shown again.
fn drawn_after_leaving_and_back(run: &mut Run, secret: &str) -> (bool, bool, bool) {
    let drawn = |run: &Run| run.texts().iter().any(|t| t.contains(secret));
    let before = drawn(run);
    let away;
    // With a field focused the keyboard takes the panel's foot and the navigation is not drawn:
    // Back and Forward leave and return. A flow's Back goes back a step first, so Back is
    // pressed until the page itself is another.
    let home = Press::App(AppPress::Open(Page::Device(faraday_device::Page::Home)));
    if run.runtime.hits().iter().any(|h| h.press == home) {
        run.touch(&home);
        run.rest();
        away = drawn(run);
        run.input(Input::Back);
    } else {
        let page = run.page();
        for _ in 0..8 {
            run.input(Input::Back);
            run.rest();
            if run.page() != page {
                break;
            }
        }
        assert_ne!(run.page(), page, "Back leaves the page");
        away = drawn(run);
        run.input(Input::Forward);
    }
    run.rest();
    (before, away, drawn(run))
}

/// Invariant: A person signs a message with a loaded key's wallet on the device: Tools' Sign a message opens its page, the wallet's receive address, the typed text and a format are carried to Sign, and the signature that is drawn verifies for that address and that text alone.
/// Regression: The signing area's messages arm was switched off and dropped every message, so Sign a message opened no page and no signature was ever made on the device.
/// Owner: app
#[test]
fn a_message_is_signed_with_a_wallets_address_and_the_signature_verifies() {
    use faraday_messages::SignPress as S;
    use faraday_present::FlowPress as F;
    // A wallet over the loaded key, made by Vanity's Use at an account of the key itself: its
    // key waits for no backup, so Sign a message is offered for it.
    let mut run = vanity_searched('q');
    run.watch_text();
    run.touch(&vanity_press(faraday_vanity::Press::Use));
    run.rest();
    run.open_tool(faraday_kernel::Tool::SignMessage);
    assert_eq!(run.page().0, "device.Signing", "the tile opened the page");
    // The Address card's receive address 0 is the value under its own label; the label and the
    // line that follows the value are read from the strings, not written here.
    let label = faraday_text::Text::fill(faraday_strings::EN.message_receive_address, &["0"]);
    let address = joined(
        &run.texts(),
        |t| t == label.as_str(),
        |t| t == faraday_strings::EN.messages_previous_address,
    );
    assert!(
        address.starts_with("bc1q"),
        "the card shows the address: {address}"
    );
    run.bring_where(sign_press(|s| matches!(s, F::Forward(_))));
    run.rest();
    for c in "hello".chars() {
        run.input(Input::Key(faraday_port::event::Key::Char(c)));
    }
    run.rest();
    run.bring_where(sign_press(|s| matches!(s, F::Forward(_))));
    run.rest();
    run.bring_where(sign_press(|s| matches!(s, F::Own(S::Format(_)))));
    run.rest();
    run.bring_where(sign_press(|s| matches!(s, F::Own(S::Sign))));
    run.rest();
    let signature = joined(
        &run.texts(),
        |t| t == "hello",
        |t| t == faraday_strings::EN.message_sign_the_message,
    );
    let signature = signature
        .strip_prefix(faraday_strings::EN.app_signature)
        .unwrap_or(&signature);
    assert!(
        !signature.is_empty(),
        "the Signature card draws a signature"
    );
    let address = address
        .parse::<faraday_psbt::bitcoin::Address<_>>()
        .expect("the card's address parses")
        .assume_checked();
    assert!(
        faraday_psbt::message::verify(&address, "hello", signature).is_ok(),
        "the signature verifies for the address and the text"
    );
    assert!(
        faraday_psbt::message::verify(&address, "hello!", signature).is_err(),
        "it verifies for no other text"
    );
}

/// Whether `p` is a press on a row of the session pane, as Home, Tools or Check carries it.
fn session_press(p: &Press) -> Option<&faraday_present::SessionPress> {
    use faraday_device::Press as D;
    match p {
        Press::App(AppPress::Device(
            D::Home(faraday_home::Press::Session(s))
            | D::Tools(faraday_tools_area::Press::Session(s))
            | D::Checks(faraday_checks_area::Press::Session(s))
            | D::Wallets(faraday_wallets_area::Press::Wallets(faraday_wallets::Press::Session(s))),
        ))
        | Press::Settings(faraday_settings::Press::Session(s)) => Some(s),
        _ => None,
    }
}

/// Invariant: With a key loaded, Home, Tools, Check, Wallets and Settings each show them as rows of the session pane, on a wide window; a key's row opens its details in the page's second pane on Home, Tools, Check and Wallets, the page staying, and a second press closes them; a wallet's row opens the wallet's page; Settings opens no details; Wallets' pane leaves the wallets to its own tile.
/// Regression: A page that declares the session pane is drawn with no model filled by the frame, so the pane is missing or reads Nothing loaded while the session holds a key; or a key's row opens nothing, opens its details on another page, or leaves them open after a second press.
/// Owner: app
#[test]
fn home_tools_and_check_show_the_session_in_its_pane() {
    // The phone's compact layout draws no pane (04 §12.4: the small panel's box is not built).
    for size in [(1366, 768, 96)] {
        // A key typed in, and a wallet over it made by Vanity's Use, so the pane holds both.
        let mut run = vanity_searched_on(with_typed_at(size, ORDINARY), 'q');
        run.touch(&vanity_press(faraday_vanity::Press::Use));
        run.rest();
        let wallet_page = {
            let a = faraday_device::anchor(faraday_device::Page::Wallets(
                faraday_wallets_area::Page::Wallets,
            ));
            (a.scope, a.n)
        };
        for page in 0..5 {
            let to_page = |run: &mut Run| {
                match page {
                    0 => home(run),
                    1 => go_to(
                        run,
                        faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
                        faraday_home::Place::Tools,
                    ),
                    2 => go_to(
                        run,
                        faraday_device::Page::Checks(faraday_checks_area::Page::Check),
                        faraday_home::Place::Check,
                    ),
                    3 => go_to(
                        run,
                        faraday_device::Page::Wallets(faraday_wallets_area::Page::WalletsStart),
                        faraday_home::Place::Wallets,
                    ),
                    _ => run.touch(&settings_row()),
                }
                run.rest();
            };
            to_page(&mut run);
            let before = run.page();
            let rows = |run: &Run, want: fn(&faraday_present::SessionPress) -> bool| {
                run.runtime
                    .hits()
                    .iter()
                    .find(|h| session_press(&h.press).is_some_and(want))
                    .map(|h| h.press.clone())
            };
            let offers = |run: &Run| {
                rows(run, |s| matches!(s, faraday_present::SessionPress::Use(..))).is_some()
            };
            let key = rows(&run, |s| matches!(s, faraday_present::SessionPress::Key(_)))
                .unwrap_or_else(|| panic!("{size:?}: page {page}: no key row"));
            let wallet = rows(&run, |s| {
                matches!(s, faraday_present::SessionPress::Wallet(_))
            });
            assert!(
                !offers(&run),
                "{size:?}: page {page}: details before a press"
            );
            run.touch(&key);
            run.rest();
            assert_eq!(run.page(), before, "{size:?}: page {page}");
            assert_eq!(run.sheets(), 0, "{size:?}: page {page}");
            assert_eq!(
                offers(&run),
                page < 4,
                "{size:?}: page {page}: the key's details"
            );
            run.touch(&key);
            run.rest();
            assert!(
                !offers(&run),
                "{size:?}: page {page}: a second press closes them"
            );
            if page == 3 {
                assert!(
                    wallet.is_none(),
                    "{size:?}: Wallets' pane lists the wallets"
                );
            } else {
                let wallet =
                    wallet.unwrap_or_else(|| panic!("{size:?}: page {page}: no wallet row"));
                run.touch(&wallet);
                run.rest();
                assert_eq!(run.page(), wallet_page, "{size:?}: page {page}");
            }
        }
    }
}

/// Invariant: Back over a key's open details closes them and keeps the page, and an offer of the details opens its tool's page.
/// Regression: Back leaves the page with the details open behind it, or the details' Convert a seed opens nothing.
/// Owner: app
#[test]
fn back_closes_a_keys_details_and_an_offer_opens_its_tool() {
    let mut run = vanity_searched_on(with_typed_at((1366, 768, 96), ORDINARY), 'q');
    go_to(
        &mut run,
        faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
        faraday_home::Place::Tools,
    );
    run.rest();
    let tools = run.page();
    let find = |run: &Run, want: fn(&faraday_present::SessionPress) -> bool| {
        run.runtime
            .hits()
            .iter()
            .find(|h| session_press(&h.press).is_some_and(want))
            .map(|h| h.press.clone())
    };
    let key =
        find(&run, |s| matches!(s, faraday_present::SessionPress::Key(_))).expect("a key row");
    run.touch(&key);
    run.rest();
    run.input(Input::Back);
    assert_eq!(run.page(), tools, "Back closes the details first");
    assert!(
        find(&run, |s| matches!(
            s,
            faraday_present::SessionPress::Use(..)
        ))
        .is_none()
    );
    run.touch(&key);
    run.rest();
    let convert = find(&run, |s| {
        matches!(
            s,
            faraday_present::SessionPress::Use(faraday_kernel::Tool::Convert, _)
        )
    })
    .expect("Convert a seed among the details");
    run.touch(&convert);
    run.rest();
    let a = faraday_device::anchor(faraday_device::Page::Keys(faraday_keys_area::Page::Convert));
    assert_eq!(run.page(), (a.scope, a.n));
}

/// The test vault unlocked with one record added by the contents page's own Add, so it holds a
/// change a seal would write.
fn with_a_vault_change() -> Run {
    changing_the_vault(at_vaults())
}

/// [`with_a_vault_change`] of a `run` that stands at the vaults list, its answers come or still on
/// their way.
fn changing_the_vault(mut run: Run) -> Run {
    open_the_vault(&mut run);
    run.typed("test vault");
    run.touch_where(|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    run.watch_text();
    backup_flow_made::until(&mut run, "the vault is unlocked", |run| {
        run.draws_where(contents(|c| {
            matches!(c, Contents::LoadNotNow | Contents::Kind(2))
        }))
    });
    if run.draws_where(contents(|c| matches!(c, Contents::LoadNotNow))) {
        run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
    }
    run.rest();
    run.touch_where(contents(|c| matches!(c, Contents::Kind(2))));
    run.rest();
    run.touch_where(contents(|c| matches!(c, Contents::Add)));
    run.rest();
    run.touch_where(contents(|c| matches!(c, Contents::FormFocus(0))));
    run.typed("a note");
    run.rest();
    let save = Press::Vaults(faraday_vaults::Press::Contents(Contents::FormSave));
    run.scroll_to(&save);
    run.touch(&save);
    run.rest();
    run.touch(&Press::App(AppPress::Open(Page::Device(
        faraday_device::Page::Home,
    ))));
    run
}

/// The Lock sheet a mode change asks, reached by Home's Settings and its Testnet row: the device
/// draws no other press that asks a Lock, and the sheet is the plain Lock sheet's loss lines.
fn lock_sheet(run: &mut Run) -> Vec<String> {
    run.touch(&Press::App(AppPress::Open(Page::Device(
        faraday_device::Page::Home,
    ))));
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Settings),
    ))));
    let ask = Press::Settings(faraday_settings::Press::ModeAsk(
        faraday_settings::ModeAsked::Testnet,
    ));
    run.scroll_to(&ask);
    run.touch(&ask);
    run.rest();
    assert_eq!(run.sheets(), 1);
    run.texts()
}

/// Invariant: With a new wallet's key kept nowhere and an open vault whose changes the seals cannot write for want of randomness, the Lock sheet names each loss once: the key in its feature's words, and the vault's changes by the line that waits for randomness.
/// Regression: The sheet named only one of the two, or named a vault's changes a second time beside its own line, so the person was told too little or the same loss twice.
/// Owner: app
#[test]
fn the_lock_sheet_names_a_key_kept_nowhere_and_a_vault_the_seals_cannot_write() {
    let mut run = making_a_wallet_on(key_typed_on(with_a_vault_change(), ORDINARY));
    assert!(in_make_a_wallet(&mut run));
    let lines = lock_sheet(&mut run);
    let drawn = lines.join(" | ");
    let count = |what: &str| lines.iter().filter(|l| l.contains(what)).count();
    assert_eq!(count("Lock loses a key kept nowhere"), 1, "{drawn}");
    assert_eq!(count("Waiting for randomness"), 1, "{drawn}");
    assert_eq!(count("a vault with changes"), 0, "{drawn}");
}

// The key route (04 §12.6.7): a typed key reaches the focused field through one route from the
// root, and the on-screen keyboard types through the same route.

type SeedOwn = faraday_seed_checks::Press;

/// Check a seed's Type the words, a way of the ways-in organism.
fn types_the_words(p: &SeedOwn) -> bool {
    *p == SeedOwn::Ways(faraday_ways_in::Press::Form(
        faraday_forms::Form::Words.code(),
    ))
}

fn seed_press(is: impl Fn(&SeedOwn) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(p, Press::App(AppPress::Device(faraday_device::Press::Checks(
            faraday_checks_area::Press::SeedChecks(faraday_present::FlowPress::Own(s))
        ))) if is(s))
    }
}

/// Check a seed's Continue, drawn by the flow container ("Words" on the words step, "Use this
/// passphrase" on the passphrase card).
fn seed_continue() -> impl Fn(&Press) -> bool {
    |p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Checks(
                faraday_checks_area::Press::SeedChecks(faraday_present::FlowPress::Forward(_))
            )))
        )
    }
}

fn tools_tile(run: &mut Run, tool: faraday_kernel::Tool) {
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Tools),
    ))));
    let tile = Press::App(AppPress::Device(faraday_device::Press::Tools(
        faraday_tools_area::Press::Catalog(tool),
    )));
    run.scroll_to(&tile);
    run.touch(&tile);
    run.rest();
}

fn keys_of(run: &mut Run, text: &str) {
    for c in text.chars() {
        run.input(Input::Key(faraday_port::event::Key::Char(c)));
    }
    run.rest();
}

/// Check a seed's Type way, on the small panel.
fn at_seed_type() -> Run {
    let mut run = Run::start();
    run.watch_text();
    to_seed_type(&mut run);
    run
}

/// Opens Check a seed's Type way from wherever the run stands.
fn to_seed_type(run: &mut Run) {
    let home = Press::App(AppPress::Open(Page::Device(faraday_device::Page::Home)));
    if has(run, &home) {
        run.touch(&home);
    }
    go_to(
        run,
        faraday_device::Page::Checks(faraday_checks_area::Page::Check),
        faraday_home::Place::Check,
    );
    let tile = Press::App(AppPress::Device(faraday_device::Press::Checks(
        faraday_checks_area::Press::Check(faraday_kernel::Tool::SeedCheck),
    )));
    run.scroll_to(&tile);
    run.touch(&tile);
    run.rest();
    run.bring_where(seed_press(types_the_words));
    run.rest();
}

/// Check a seed's passphrase card, the words typed, the first box focused.
fn at_seed_pass() -> Run {
    at_seed_pass_on(Run::start())
}

/// The same, on the window `run` stands in.
fn at_seed_pass_on(mut run: Run) -> Run {
    run.watch_text();
    to_seed_type(&mut run);
    for w in SEED_WORDS.split(' ') {
        keys_of(&mut run, w);
        run.input(Input::Key(faraday_port::event::Key::Enter));
    }
    run.rest();
    run.bring_where(seed_continue());
    run.rest();
    run.bring_where(seed_press(|p| matches!(p, SeedOwn::AddPass)));
    run.rest();
    run.bring_where(seed_press(|p| {
        matches!(
            p,
            SeedOwn::Pass(faraday_pass_field::Press::Box(
                faraday_pass_field::Which::First
            ))
        )
    }));
    run.rest();
    run
}

/// A key of the on-screen keyboard typing into Check a seed's `field`.
fn seed_osk(field: faraday_seed_checks::Field) -> impl Fn(&Press) -> bool {
    seed_press(
        move |p| matches!(p, SeedOwn::Key(f, t) if *f == field && t.by == faraday_port::event::KeyBy::Screen),
    )
}

fn key(run: &mut Run, key: faraday_port::event::Key) {
    run.input(Input::Key(key));
    run.rest();
}

/// The drawn text that is exactly `t`.
fn shows(run: &Run, t: &str) -> bool {
    run.texts().iter().any(|x| x == t)
}

const SEED_WORDS: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

/// Invariant: On Check my seed the words, the passphrase and the path are typed with the keyboard: each box takes the keys, and Enter takes the words.
/// Regression: The Checks area routed no key, so a seed's words, passphrase and path could not be typed.
/// Owner: app
#[test]
fn check_a_seed_takes_its_words_passphrase_and_path_typed() {
    let mut run = at_seed_type();
    for w in SEED_WORDS.split(' ') {
        keys_of(&mut run, w);
        run.input(Input::Key(faraday_port::event::Key::Enter));
    }
    run.rest();
    assert!(
        run.texts().iter().any(|t| t == "abandon"),
        "the words are drawn: {:?}",
        run.texts()
    );
    run.bring_where(seed_continue());
    run.rest();
    run.bring_where(seed_press(|p| matches!(p, SeedOwn::AddPass)));
    run.rest();
    keys_of(&mut run, "hunter2");
    run.bring_where(seed_press(|p| {
        matches!(p, SeedOwn::Pass(faraday_pass_field::Press::Eye))
    }));
    run.rest();
    assert!(
        run.texts().iter().any(|t| t.contains("hunter2")),
        "the passphrase typed is drawn"
    );
    run.bring_where(seed_press(|p| {
        matches!(
            p,
            SeedOwn::Pass(faraday_pass_field::Press::Box(
                faraday_pass_field::Which::Again
            ))
        )
    }));
    keys_of(&mut run, "hunter2");
    run.bring_where(seed_continue());
    run.rest();
    run.bring_where(seed_press(|p| matches!(p, SeedOwn::Other)));
    run.rest();
    run.bring_where(seed_press(|p| matches!(p, SeedOwn::PathField)));
    keys_of(&mut run, "84h");
    assert!(
        run.texts().iter().any(|t| t.contains("84h")),
        "the path typed is drawn"
    );
}

/// Invariant: A key typed on Lightning node key's words goes where the caret is (Home moves it), and its passphrase takes typing too.
/// Regression: Arrows, Home and End never reached a field, and the node key's passphrase took no key.
/// Owner: app
#[test]
fn lightning_node_key_takes_the_caret_and_the_passphrase() {
    let mut run = Run::start();
    run.watch_text();
    tools_tile(&mut run, faraday_kernel::Tool::LightningNode);
    run.bring_where(lightning_press(|p| {
        matches!(
            p,
            faraday_present::FlowPress::Own(faraday_lightning::LightningPress::Pick(
                faraday_lightning::NodeSource::CoreLightning
            ))
        )
    }));
    run.rest();
    keys_of(&mut run, "ab");
    run.input(Input::Key(faraday_port::event::Key::Home));
    keys_of(&mut run, "c");
    assert!(run.texts().iter().any(|t| t == "cab"), "{:?}", run.texts());
    for press in [
        faraday_pass_field::Press::Eye,
        faraday_pass_field::Press::Box(faraday_pass_field::Which::First),
    ] {
        run.bring_where(lightning_press(move |p| {
            matches!(
                p,
                faraday_present::FlowPress::Own(faraday_lightning::LightningPress::Pass(q))
                    if *q == press
            )
        }));
        run.rest();
    }
    keys_of(&mut run, "pw12");
    assert!(
        run.texts().iter().any(|t| t.contains("pw12")),
        "{:?}",
        run.texts()
    );
}

/// Invariant: On the device, one press of Show on the Lightning node key's card and I understand on the Devices sheet it brings up put the private key on screen.
/// Regression: The Devices sheet coming up hid the page and dropped Show's ask, so after I understand the key stayed masked and Show had to be pressed a second time.
/// Owner: app
#[test]
fn lightning_node_keys_show_opens_after_one_press_and_i_understand() {
    let masked = |run: &Run| run.texts().iter().any(|t| *t == "\u{2022}".repeat(8));
    let mut run = Run::start();
    run.watch_text();
    tools_tile(&mut run, faraday_kernel::Tool::LightningNode);
    run.bring_where(lightning_press(|p| {
        matches!(
            p,
            faraday_present::FlowPress::Own(faraday_lightning::LightningPress::Pick(
                faraday_lightning::NodeSource::CoreLightning
            ))
        )
    }));
    run.rest();
    keys_of(
        &mut run,
        "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong",
    );
    run.bring_where(lightning_press(|p| {
        matches!(p, faraday_present::FlowPress::Forward(_))
    }));
    run.rest();
    assert!(masked(&run), "{:?}", run.texts());
    run.bring_where(lightning_press(|p| {
        matches!(
            p,
            faraday_present::FlowPress::Own(faraday_lightning::LightningPress::Show)
        )
    }));
    run.rest();
    assert_eq!(run.sheets(), 1);
    understood(&mut run);
    run.rest();
    assert_eq!(run.sheets(), 0);
    // The node card is still drawn, its private key open: its label, Hide and no mask.
    let s = &faraday_strings::EN;
    let drawn = |t: &str| run.texts().iter().any(|d| d == t);
    assert!(
        drawn(s.lightning_private_key) && drawn(s.lightning_hide) && !drawn(s.lightning_show),
        "{:?}",
        run.texts()
    );
    assert!(!masked(&run), "{:?}", run.texts());
}

/// Invariant: On the Pi's panel the keyboard rising under Check a seed's words brings the words up into the page's view above it, and a scroll the person makes after is not undone.
/// Regression: The keyboard rose over a field below the length chips and the page stayed where it was, so the words typed were never seen; or the page was pulled back to the field at every frame.
/// Owner: app
#[test]
fn the_keyboard_brings_the_field_it_types_into_above_it() {
    use faraday_seed_checks::Field;
    let words = seed_press(|p| matches!(p, SeedOwn::WordsField));
    let field = |run: &Run| {
        run.runtime
            .hits()
            .iter()
            .find(|h| words(&h.press))
            .map(|h| h.rect)
    };
    let mut run = at_seed_type();
    let top = run
        .runtime
        .hits()
        .iter()
        .filter(|h| seed_osk(Field::Words)(&h.press))
        .map(|h| h.rect.y)
        .min()
        .expect("the keyboard is up");
    let shown = field(&run).expect("the words are brought into view");
    assert!(
        shown.y + shown.h <= top,
        "{shown:?} is above the keyboard at {top}"
    );
    // The person scrolls back up to the length chips: the page stays there.
    for _ in 0..10 {
        run.input(Input::Wheel {
            at: faraday_port::values::Point { x: 240, y: 200 },
            dx: 0,
            dy: -40,
        });
    }
    run.rest();
    run.rest();
    assert!(
        field(&run).is_none_or(|r| r.y > shown.y),
        "the page went back to the words"
    );
}

/// Invariant: With a typed field focused the on-screen keyboard is drawn on the small panel, its keys type into that field alone, and Shift gives capitals until pressed again.
/// Regression: The product declared no keyboard, so nothing was typed without a hardware keyboard, and Shift pressed nothing.
/// Owner: app
#[test]
fn the_on_screen_keyboard_types_into_the_focused_field() {
    use faraday_port::event::{Key, KeyBy};
    use faraday_seed_checks::Field;
    let typed = |c: char| {
        seed_press(
            move |p| matches!(p, SeedOwn::Key(Field::Words, t) if t.by == KeyBy::Screen && t.key == Key::Char(c)),
        )
    };
    let mut run = at_seed_type();
    assert!(
        run.draws_where(typed('a')),
        "the keyboard is up for the words"
    );
    // The word cell holds the two letters typed, which no key's label is.
    run.touch_where(typed('a'));
    run.touch_where(typed('b'));
    run.rest();
    assert!(shows(&run, "ab"), "{:?}", run.texts());

    let mut run = Run::start();
    run.watch_text();
    tools_tile(&mut run, faraday_kernel::Tool::LightningNode);
    run.bring_where(lightning_press(|p| {
        matches!(
            p,
            faraday_present::FlowPress::Own(faraday_lightning::LightningPress::Pick(
                faraday_lightning::NodeSource::CoreLightning
            ))
        )
    }));
    run.rest();
    let key = |c: char| {
        lightning_press(move |p| {
            matches!(p, faraday_present::FlowPress::Own(faraday_lightning::LightningPress::WordsKey(t))
                if t.by == KeyBy::Screen && t.key == Key::Char(c))
        })
    };
    assert!(run.draws_where(key('q')) && !run.draws_where(key('Q')));
    run.touch(&Press::App(AppPress::Shift));
    assert!(
        run.draws_where(key('Q')) && !run.draws_where(key('q')),
        "Shift gives capitals"
    );
    // The node's words are kept in small letters: the two keys typed are in the field. The
    // capital was the one letter Shift made.
    run.touch_where(key('Q'));
    run.touch_where(key('w'));
    run.rest();
    assert!(shows(&run, "qw"), "{:?}", run.texts());
}

/// Invariant: On Check my seed's words typed on the drawn keyboard, a key that leads to no word of the list is dimmed and sends no press, and a key that continues a word is drawn live.
/// Regression: Every key of the words keyboard was drawn live whatever was typed, so a word on no list was typed out letter by letter.
/// Owner: app
#[test]
fn the_drawn_keyboard_dims_the_keys_that_lead_to_no_word() {
    use faraday_port::event::{Key, KeyBy};
    use faraday_seed_checks::Field;
    let typed = |c: char| {
        seed_press(
            move |p| matches!(p, SeedOwn::Key(Field::Words, t) if t.by == KeyBy::Screen && t.key == Key::Char(c)),
        )
    };
    let mut run = at_seed_type();
    assert!(
        run.draws_where(typed('a')),
        "every key is live before a word"
    );
    run.touch_where(typed('z'));
    run.touch_where(typed('o'));
    run.rest();
    assert!(
        run.draws_where(typed('o')) && run.draws_where(typed('n')),
        "zoo and zone"
    );
    // A dimmed key is drawn with no press: there is nothing a touch on it sends.
    assert!(!run.draws_where(typed('a')), "no word is zoa");
}

/// Invariant: On Add a key's words form the word grid is drawn and twelve words typed on the drawn keyboard add the key.
/// Regression: Add a key drew no word grid at all, so the words form could only be typed into with a hardware keyboard that went nowhere.
/// Owner: app
#[test]
fn add_a_key_types_its_words_on_the_drawn_keyboard() {
    use faraday_port::event::{Key, KeyBy};
    let mut run = Run::start();
    run.watch_text();
    go_to(
        &mut run,
        faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
        faraday_home::Place::Tools,
    );
    let tile = Press::App(AppPress::Device(faraday_device::Press::Tools(
        faraday_tools_area::Press::Catalog(faraday_kernel::Tool::AddKey),
    )));
    run.scroll_to(&tile);
    run.touch(&tile);
    run.rest();
    // A press on a cell of the grid puts the caret there and the drawn keyboard rises.
    run.touch_where(|p| p.kind() == "faraday-add-key.Field");
    run.rest();
    let osk = |c: char| {
        keys_press(move |k| {
            matches!(k, faraday_keys_area::Press::AddKey(faraday_add_key::Press::Words(t))
                if t.by == KeyBy::Screen && t.key == Key::Char(c))
        })
    };
    assert!(
        shows(&run, "24 words"),
        "the grid's counts are drawn: {:?}",
        run.texts()
    );
    for c in PUBLISHED.chars().filter(|c| *c != ' ') {
        run.touch_where(osk(c));
    }
    run.rest();
    run.touch_where(|p| p.kind() == "faraday-add-key.Add");
    run.after_the_slide();
    assert!(
        caution_up(&run),
        "the key typed on the drawn keyboard was added"
    );
}

/// Invariant: A sheet over a page with a focused field takes the keys: the on-screen keyboard goes down, a key typed reaches no field under the sheet, and once the sheet is put away typing goes on in the same field.
/// Regression: The key route sent a typed key, and the keyboard's keys, to the field under the ⋮ menu, so typing changed a frosted field.
/// Owner: app
#[test]
fn a_sheet_over_a_typed_field_takes_the_keys() {
    use faraday_port::event::Key;
    use faraday_seed_checks::Field;
    let mut run = at_seed_type();
    keys_of(&mut run, "ab");
    assert!(
        run.draws_where(seed_osk(Field::Words)),
        "the keyboard is up"
    );
    run.touch(&Press::App(AppPress::More));
    run.rest();
    assert_eq!(run.sheets(), 1, "the menu is up");
    assert!(
        !run.draws_where(seed_osk(Field::Words)) && !has(&run, &Press::App(AppPress::Shift)),
        "the keyboard went down under a sheet with no field"
    );
    key(&mut run, Key::Char('x'));
    run.input(Input::Back);
    run.rest();
    assert_eq!(run.sheets(), 0, "the menu is put away");
    keys_of(&mut run, "a");
    assert!(
        shows(&run, "aba") && !run.texts().iter().any(|t| t.contains("abx")),
        "{:?}",
        run.texts()
    );
}

/// Invariant: The idle warning takes the next key typed and puts itself away; the key reaches no field under it.
/// Regression: The key route sent the key to the words under the warning, which stayed up.
/// Owner: app
#[test]
fn the_idle_warning_takes_the_next_key_over_a_typed_field() {
    use faraday_port::event::Key;
    // A vault open, nothing loaded from it: the session holds something, so the idle lock warns.
    let mut run = at_vaults();
    open_the_vault(&mut run);
    run.typed("test vault");
    run.touch_where(|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
    run.watch_text();
    to_seed_type(&mut run);
    keys_of(&mut run, "ab");
    for _ in 0..90 {
        if run.sheets() == 1 {
            break;
        }
        run.fixtures.advance(60_000);
        run.settle();
    }
    assert_eq!(run.sheets(), 1, "the idle warning came up");
    key(&mut run, Key::Char('c'));
    assert_eq!(run.sheets(), 0, "the warning took the key and went");
    assert!(
        shows(&run, "ab") && !shows(&run, "abc"),
        "{:?}",
        run.texts()
    );
}

/// Invariant: The on-screen keyboard is the focused field's kind and stands at the panel's foot: the words keyboard is lower than the passphrase one, and the page has the room the keyboard leaves.
/// Regression: The keyboard's room was the passphrase keyboard's whatever kind it drew, so a words keyboard stood two rows above the foot over a bare band.
/// Owner: app
#[test]
fn the_keyboard_takes_the_room_of_its_kind() {
    use faraday_seed_checks::Field;
    // The top of the keyboard's keys and how far its lowest key stands from the foot, against a
    // key's own height.
    let keys = |run: &Run, field: Field| {
        let is = seed_osk(field);
        let hits: Vec<_> = run.runtime.hits().iter().filter(|h| is(&h.press)).collect();
        assert!(!hits.is_empty(), "the keyboard is up");
        let top = hits.iter().map(|h| h.rect.y).min().unwrap_or(0);
        let low = hits.iter().max_by_key(|h| h.rect.y + h.rect.h).unwrap();
        (top, 640 - (low.rect.y + low.rect.h), low.rect.h)
    };
    let run = at_seed_type();
    let (words_top, words_gap, row) = keys(&run, Field::Words);
    assert!(words_gap < row, "the words keyboard stands at the foot");
    let run = at_seed_pass();
    let (pass_top, pass_gap, row) = keys(&run, Field::Pass);
    assert!(pass_gap < row, "the passphrase keyboard stands at the foot");
    assert!(
        pass_top < words_top,
        "the passphrase keyboard is taller, so the page has less room"
    );
}

/// Invariant: Tab finishes a word whose letters can be only one, and otherwise moves the focus ring; on the passphrase pair the keys follow the ring to the repeat box.
/// Regression: Tab never reached a routed field, so a word was not finished, and the repeat box the ring moved to took no key (they went on into the first).
/// Owner: app
#[test]
fn tab_finishes_a_word_and_the_keys_follow_the_ring() {
    use faraday_port::event::Key;
    let mut run = at_seed_type();
    keys_of(&mut run, "aban");
    key(&mut run, Key::Tab);
    keys_of(&mut run, "ab");
    assert!(
        shows(&run, "abandon") && shows(&run, "ab") && !shows(&run, "abanab"),
        "{:?}",
        run.texts()
    );

    // The pair: the first box, then Tab past its eye to the repeat box, the same typed in each.
    let mut run = at_seed_pass();
    keys_of(&mut run, "pw 12");
    key(&mut run, Key::Tab);
    key(&mut run, Key::Tab);
    keys_of(&mut run, "pw 12");
    // Typed on a hardware keyboard, the passphrase is shown once before it is used.
    run.bring_where(seed_press(|p| {
        matches!(p, SeedOwn::Pass(faraday_pass_field::Press::Eye))
    }));
    run.rest();
    run.bring_where(seed_continue());
    run.rest();
    // The account card's last choice is under its paths on the small panel.
    run.scroll_where(seed_press(|p| matches!(p, SeedOwn::Other)));
    assert!(
        run.draws_where(seed_press(|p| matches!(p, SeedOwn::Other))),
        "the two boxes match, so the passphrase is used and the account card is open"
    );
}

/// Invariant: The on-screen keyboard types into the field the focus ring is on, as the real keyboard does: on the passphrase pair Tab to the repeat box and its keys fill the repeat box, the first unchanged; on Lightning node key Tab to the passphrase and its keys fill the passphrase, the words unchanged.
/// Regression: The on-screen keyboard was filled from the field the page drew focused, so after Tab its keys went into the first box (or the words) while the real keyboard's went to the box the ring was on.
/// Owner: app
#[test]
fn the_on_screen_keyboard_follows_the_ring() {
    use faraday_port::event::{Key, KeyBy};
    use faraday_seed_checks::Field;
    let pass = |c: char| {
        seed_press(
            move |p| matches!(p, SeedOwn::Key(Field::Pass, t) if t.by == KeyBy::Screen && t.key == Key::Char(c)),
        )
    };
    // The pair: "pw" typed in the first box, Tab past its eye to the repeat box, the same typed
    // there on the drawn keys.
    let mut run = at_seed_pass();
    keys_of(&mut run, "pw");
    key(&mut run, Key::Tab);
    key(&mut run, Key::Tab);
    run.touch_where(pass('p'));
    run.touch_where(pass('w'));
    run.rest();
    run.bring_where(seed_press(|p| {
        matches!(p, SeedOwn::Pass(faraday_pass_field::Press::Eye))
    }));
    run.rest();
    assert!(
        shows(&run, "pw") && !run.texts().iter().any(|t| t.contains("pwpw")),
        "the first box is unchanged: {:?}",
        run.texts()
    );
    run.bring_where(seed_continue());
    run.rest();
    // The account card's last choice is under its paths on the small panel.
    run.scroll_where(seed_press(|p| matches!(p, SeedOwn::Other)));
    assert!(
        run.draws_where(seed_press(|p| matches!(p, SeedOwn::Other))),
        "the repeat box took the keys, the two match and the account card is open"
    );

    // Lightning node key: the words typed, then Tab until the ring is on the passphrase, whose
    // keyboard is the one drawn.
    let mut run = Run::start();
    run.watch_text();
    tools_tile(&mut run, faraday_kernel::Tool::LightningNode);
    run.bring_where(lightning_press(|p| {
        matches!(
            p,
            faraday_present::FlowPress::Own(faraday_lightning::LightningPress::Pick(
                faraday_lightning::NodeSource::CoreLightning
            ))
        )
    }));
    run.rest();
    keys_of(&mut run, "ab");
    let pass = |c: char| {
        lightning_press(move |p| {
            matches!(p, faraday_present::FlowPress::Own(faraday_lightning::LightningPress::PassKey(t))
                if t.by == KeyBy::Screen && t.key == Key::Char(c))
        })
    };
    // The passphrase box stands under the words and the pick: scrolled to, as a person does,
    // before the ring is moved to it.
    run.scroll_where(lightning_press(|p| {
        matches!(
            p,
            faraday_present::FlowPress::Own(faraday_lightning::LightningPress::Pass(
                faraday_pass_field::Press::Box(_)
            ))
        )
    }));
    for _ in 0..4 {
        if run.draws_where(pass('p')) {
            break;
        }
        key(&mut run, Key::Tab);
    }
    run.touch_where(pass('p'));
    run.touch_where(pass('w'));
    run.rest();
    assert!(
        shows(&run, "ab") && !run.texts().iter().any(|t| t.contains("pw")),
        "the words are unchanged and the passphrase is withheld: {:?}",
        run.texts()
    );
    run.touch_where(lightning_press(|p| {
        matches!(
            p,
            faraday_present::FlowPress::Own(faraday_lightning::LightningPress::Pass(
                faraday_pass_field::Press::Eye
            ))
        )
    }));
    run.rest();
    assert!(
        shows(&run, "pw"),
        "the passphrase took the keys: {:?}",
        run.texts()
    );
}

/// Invariant: Where the field the focus ring is on is moved out of view, the real keyboard and the on-screen one type into the same field, the one drawn focused, and the keyboard drawn is that field's.
/// Regression: With the ring's box scrolled out of view the on-screen keyboard still typed into it while the real keyboard typed into the box drawn focused.
/// Owner: app
#[test]
fn both_keyboards_type_into_one_field_when_the_ring_s_is_out_of_view() {
    use faraday_pass_field::{Press as Pass, Which};
    use faraday_port::event::{Key, KeyBy};
    use faraday_seed_checks::Field;
    let first = seed_press(|p| matches!(p, SeedOwn::Pass(Pass::Box(Which::First))));
    let again = seed_press(|p| matches!(p, SeedOwn::Pass(Pass::Box(Which::Again))));
    let eye = seed_press(|p| matches!(p, SeedOwn::Pass(Pass::Eye)));
    // A short window, so the pair, the Continue pinned under it and the keyboard do not fit and
    // the page scrolls: "ab" in the first box and "pw" in the repeat (each its own text, so which
    // box took a key shows), the repeat box drawn focused, then Shift+Tab past the eye puts the
    // ring on the first. The wheel turns over the first box as first drawn: on the page, above
    // the pinned Continue and the keyboard.
    let mut run = at_seed_pass_on(Run::start_at(640, 400, 286));
    keys_of(&mut run, "ab");
    let at = {
        let r = run
            .runtime
            .hits()
            .iter()
            .find(|h| first(&h.press))
            .map(|h| h.rect)
            .expect("the first box is drawn");
        faraday_port::values::Point {
            x: r.x + r.w / 2,
            y: r.y + r.h / 2,
        }
    };
    let wheel = |run: &mut Run, dy: i16| {
        run.input(Input::Wheel { at, dx: 0, dy });
        for _ in 0..4 {
            run.fixtures.advance(100);
            run.settle();
        }
    };
    for _ in 0..30 {
        if run.draws_where(&again) {
            break;
        }
        wheel(&mut run, 40);
    }
    run.touch_where(&again);
    run.rest();
    keys_of(&mut run, "pw");
    key(&mut run, Key::BackTab);
    key(&mut run, Key::BackTab);
    // The page moved until the first box, the ring's, has no hit.
    for _ in 0..30 {
        if !run.draws_where(&first) {
            break;
        }
        wheel(&mut run, 40);
    }
    assert!(!run.draws_where(&first), "the first box is out of view");
    assert!(
        run.draws_where(seed_osk(Field::Pass)),
        "the keyboard drawn is the passphrase's"
    );
    key(&mut run, Key::Char('x'));
    run.touch_where(seed_press(
        |p| matches!(p, SeedOwn::Key(Field::Pass, t) if t.by == KeyBy::Screen && t.key == Key::Char('y')),
    ));
    run.rest();
    // Back up to the boxes, and the passphrase shown.
    for _ in 0..30 {
        if run.draws_where(&first) && run.draws_where(&eye) {
            break;
        }
        wheel(&mut run, -40);
    }
    run.touch_where(&eye);
    run.rest();
    assert!(
        shows(&run, "ab"),
        "the first box, the ring's out of view, took no key: {:?}",
        run.texts()
    );
    // Down to the repeat box, which the short window shows only once the first has gone up.
    for _ in 0..30 {
        if shows(&run, "pwxy") {
            break;
        }
        wheel(&mut run, 40);
    }
    assert!(
        shows(&run, "pwxy"),
        "both keys went into the repeat box, the one drawn focused, after its \"pw\": {:?}",
        run.texts()
    );
}

/// Invariant: With the focus ring on a button, Space and Enter press it and type nothing into the field drawn focused.
/// Regression: Space and Enter went into the passphrase drawn focused instead of pressing the button the ring was on.
/// Owner: app
#[test]
fn a_focused_button_takes_space_and_enter() {
    use faraday_port::event::Key;
    let mut run = at_seed_pass();
    keys_of(&mut run, "pw");
    // Tab from the box drawn focused puts the ring on its eye, a button: Space presses it, so the
    // passphrase is shown, and no space is typed into it.
    key(&mut run, Key::Tab);
    key(&mut run, Key::Char(' '));
    assert!(shows(&run, "pw"), "{:?}", run.texts());
    key(&mut run, Key::Enter);
    assert!(
        !shows(&run, "pw") && !run.texts().iter().any(|t| t.contains("pw")),
        "Enter on the eye hides it again: {:?}",
        run.texts()
    );
}

/// Opens Home's place: its tile on the small panel, the navigation bar's entry on a wide window.
fn at_place(run: &mut Run, place: Option<faraday_home::Place>) -> Press {
    use faraday_home::Place;
    let Some(place) = place else {
        return Press::App(AppPress::Open(Page::Device(faraday_device::Page::Home)));
    };
    let tile = Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(place),
    )));
    let nav = |page| Press::App(AppPress::Open(page));
    let way = match place {
        Place::Tools => nav(Page::Device(faraday_device::Page::Tools(
            faraday_tools_area::Page::Catalog,
        ))),
        Place::Check => nav(Page::Device(faraday_device::Page::Checks(
            faraday_checks_area::Page::Check,
        ))),
        Place::Wallets => nav(Page::Device(faraday_device::Page::Wallets(
            faraday_wallets_area::Page::WalletsStart,
        ))),
        Place::Settings => settings_row(),
        Place::Files | Place::Vaults | Place::Backups => tile.clone(),
    };
    let press = if has(run, &way) { way.clone() } else { tile };
    run.scroll_to(&press);
    run.touch(&press);
    way
}

/// Every press the top layer draws on the open page, the page scrolled to its end.
fn drawn_presses(run: &mut Run) -> Vec<Press> {
    let mut all: Vec<Press> = Vec::new();
    for _ in 0..40 {
        let top = run.runtime.hits().iter().map(|h| h.layer).max();
        let before = all.len();
        for h in run.runtime.hits().iter().filter(|h| Some(h.layer) == top) {
            if !all.contains(&h.press) {
                all.push(h.press.clone());
            }
        }
        run.input(Input::Wheel {
            at: faraday_port::values::Point { x: 240, y: 320 },
            dx: 0,
            dy: 40,
        });
        for _ in 0..4 {
            run.fixtures.advance(100);
            run.settle();
        }
        if all.len() == before && !all.is_empty() {
            break;
        }
    }
    all
}

/// What a person sees of the run: the page, the sheets, the controls the top layer draws and the
/// words drawn, never raw pixels (the hover tint changes them for any press).
#[derive(PartialEq)]
struct Seen {
    page: (&'static str, u32),
    sheets: usize,
    layer: Option<u8>,
    hits: Vec<Press>,
    texts: Vec<String>,
}

fn seen_of(run: &Run) -> Seen {
    let hits = run.runtime.hits();
    let layer = hits.iter().map(|h| h.layer).max();
    Seen {
        page: run.page(),
        sheets: run.sheets(),
        layer,
        hits: hits
            .iter()
            .filter(|h| Some(h.layer) == layer)
            .map(|h| h.press.clone())
            .collect(),
        texts: run.texts(),
    }
}

/// Scrolls down, then up, until the control is drawn.
fn reach(run: &mut Run, press: &Press) -> bool {
    for dy in [40, -40] {
        for _ in 0..60 {
            if has(run, press) {
                return true;
            }
            run.input(Input::Wheel {
                at: faraday_port::values::Point { x: 240, y: 320 },
                dx: 0,
                dy,
            });
            for _ in 0..2 {
                run.fixtures.advance(100);
                run.settle();
            }
        }
    }
    false
}

/// Brings the control the page drew into reach. A press that changed a value (a toggle) is no
/// longer the one drawn, so the page is opened afresh; a control still not drawn fails the walk.
fn reach_again(
    run: &mut Run,
    size: (u16, u16, u16),
    place: Option<faraday_home::Place>,
    press: &Press,
) {
    if reach(run, press) {
        return;
    }
    *run = run_at_place(size.0, size.1, size.2, place).0;
    assert!(
        reach(run, press),
        "{size:?} {place:?}: a drawn control cannot be reached again: {}",
        press.kind()
    );
}

/// A run at the place, its text watched.
fn run_at_place(w: u16, h: u16, dpi: u16, place: Option<faraday_home::Place>) -> (Run, Press) {
    let mut run = Run::start_at(w, h, dpi);
    run.watch_text();
    let here = at_place(&mut run, place);
    run.rest();
    (run, here)
}

/// Back to the page the press was made on, with nothing open over it: Back, or a new run.
fn back_on(
    run: &mut Run,
    size: (u16, u16, u16),
    place: Option<faraday_home::Place>,
    page: (&'static str, u32),
) {
    for _ in 0..3 {
        if run.page() == page && run.sheets() == 0 {
            return;
        }
        run.input(Input::Back);
        run.rest();
    }
    if run.page() != page || run.sheets() != 0 {
        *run = run_at_place(size.0, size.1, size.2, place).0;
    }
}

/// The picture with the pointer parked where nothing is hit, settled: the hover tint is not in it.
fn parked_picture(run: &mut Run) -> Vec<u8> {
    // A touch where nothing is hit takes the focus and the pressed tint off the last control.
    let hits = run.runtime.hits();
    let at = (0..40)
        .flat_map(|i| (0..40).map(move |j| (i * 37 + 3, j * 19 + 3)))
        .map(|(x, y)| faraday_port::values::Point { x, y })
        .find(|p| {
            hits.iter().all(|h| {
                p.x < h.rect.x
                    || p.x >= h.rect.x + h.rect.w
                    || p.y < h.rect.y
                    || p.y >= h.rect.y + h.rect.h
            })
        });
    if let Some(at) = at {
        run.fixtures.input(&[Scripted::Touch(at)]);
        run.settle();
    }
    run.input(Input::Hover(None));
    picture(run)
}

/// A press of a Settings choice (an option, or the mode asked for).
fn is_choice(press: &Press) -> bool {
    matches!(
        press,
        Press::Settings(faraday_settings::Press::ModeAsk(_) | faraday_settings::Press::Choose(_))
    )
}

/// Whether the option is the one a first start has selected, so pressing it changes nothing.
fn selected_at_first_start(press: &Press) -> bool {
    use faraday_kernel::settings::Choice as C;
    let d = faraday_kernel::settings::Settings::default();
    match press {
        // The device product starts in Mainnet.
        Press::Settings(faraday_settings::Press::ModeAsk(m)) => {
            *m == faraday_settings::ModeAsked::Mainnet
        }
        Press::Settings(faraday_settings::Press::Choose(c)) => match *c {
            C::IdleLock(v) => v == d.idle_lock_min,
            C::IdleOff(v) => v == d.idle_off_min,
            C::QrFrame(v) => v == d.qr_frame_ms,
            C::Zone(v) => Some(v) == d.zone_min,
            C::Appearance(a) => a == d.appearance,
            C::Scale(v) => v == d.scale_pct,
            C::Rotation(o) => o == d.rotation,
            C::SealAmounts(v) => v == d.seal_amounts,
            C::NonceHistory(v) => v == d.nonce_history,
        },
        _ => false,
    }
}

fn walk_menu_page(size: (u16, u16, u16), place: Option<faraday_home::Place>) {
    walk_menu_page_part(size, place, 0, 1);
}

/// The walk over every `of`-th drawn press from the `part`-th, so a long walk runs in parts side by
/// side: each press starts again from the page (a choice from a fresh run), so the parts hold what
/// the whole walk holds.
fn walk_menu_page_part(
    size: (u16, u16, u16),
    place: Option<faraday_home::Place>,
    part: usize,
    of: usize,
) {
    let (mut run, here) = run_at_place(size.0, size.1, size.2, place);
    let page = run.page();
    let presses = drawn_presses(&mut run);
    assert!(!presses.is_empty(), "{size:?} {place:?}: nothing drawn");
    for press in presses.into_iter().skip(part).step_by(of) {
        // The navigation entry of the page already open has nowhere to go.
        if press == here {
            continue;
        }
        // A choice changes the settings the run keeps, so each one starts from a fresh run
        // at the first-start values, which is what `selected_at_first_start` reads.
        let choice = is_choice(&press);
        if choice {
            run = run_at_place(size.0, size.1, size.2, place).0;
        }
        back_on(&mut run, size, place, page);
        reach_again(&mut run, size, place, &press);
        run.rest();
        let before = seen_of(&run);
        let parked_before = parked_picture(&mut run);
        run.touch(&press);
        run.rest();
        let after = seen_of(&run);
        let parked_after = parked_picture(&mut run);
        // Exempt: an option already selected (nothing to change); the self-test run again
        // (it shows the result it showed); the one search's field (it takes the typing and
        // shows only its caret). Every other press changes what is seen or, for a choice,
        // the pixels with the pointer parked where nothing is hit (the hover tint is gone).
        let exempt = selected_at_first_start(&press)
            || matches!(press, Press::Settings(faraday_settings::Press::SelfTest))
            || is_search_focus(&press);
        let changed = before != after || (choice && parked_before != parked_after);
        assert!(
            changed || exempt,
            "{size:?} {place:?}: pressing {} changed nothing",
            press.kind()
        );
        // A press that opened a sheet or a menu: each of its controls does something too. One that
        // expanded the page in place (Other forms): each control it revealed does something too.
        let opened = after.layer != before.layer || after.sheets != before.sheets;
        // (Not a settings card, whose choices show what they picked, nor the search field's keyboard, nor the guide beside the page.)
        let revealed = after.page == before.page
            && !opened
            && !press.kind().starts_with("faraday-settings")
            && !is_search_focus(&press)
            && !press.kind().starts_with("faraday-guide-sheet")
            && after.hits.iter().any(|h| !before.hits.contains(h));
        if !opened && !revealed {
            continue;
        }
        for inside in after
            .hits
            .iter()
            .filter(|p| **p != press && (opened || !before.hits.contains(p)))
        {
            if choice {
                run = run_at_place(size.0, size.1, size.2, place).0;
            }
            back_on(&mut run, size, place, page);
            reach_again(&mut run, size, place, &press);
            run.touch(&press);
            run.rest();
            let open = seen_of(&run);
            assert!(
                open.hits.contains(inside),
                "{size:?} {place:?}: what {} opened is not drawn again",
                press.kind()
            );
            run.touch(inside);
            run.rest();
            assert!(
                open != seen_of(&run)
                    || is_sweep_sheet(inside)
                    || rests_on_word_list_open(press.clone(), inside),
                "{size:?} {place:?}: pressing {} in what {} opened changed nothing",
                inside.kind(),
                press.kind()
            );
        }
    }
}

/// Invariant: Every tile, button and way the Home page draws, and every control of the sheet, menu or expanded list one of them opens, changes what a person sees when pressed (a page, a sheet or menu, a step or a drawn value), at the small panel.
/// Regression: A tile whose feature was not built was drawn and its press did nothing (Sign a transaction, Spend from a backup, Check a backup's SeedQR), and a walk that compared pixels passed it, since the hover tint changes them.
/// Owner: app
#[test]
fn menu_page_presses_do_something_small_home() {
    walk_menu_page((480, 640, 286), None);
}

/// Invariant: Every tile, button and way the Tools page draws, and every control of the sheet, menu or expanded list one of them opens, changes what a person sees when pressed (a page, a sheet or menu, a step or a drawn value), at the small panel.
/// Regression: A tile whose feature was not built was drawn and its press did nothing (Sign a transaction, Spend from a backup, Check a backup's SeedQR), and a walk that compared pixels passed it, since the hover tint changes them.
/// Owner: app
#[test]
fn menu_page_presses_do_something_small_tools() {
    walk_menu_page((480, 640, 286), Some(faraday_home::Place::Tools));
}

/// Invariant: Every tile, button and way the Check page draws, and every control of the sheet, menu or expanded list one of them opens, changes what a person sees when pressed (a page, a sheet or menu, a step or a drawn value), at the small panel.
/// Regression: A tile whose feature was not built was drawn and its press did nothing (Sign a transaction, Spend from a backup, Check a backup's SeedQR), and a walk that compared pixels passed it, since the hover tint changes them.
/// Owner: app
#[test]
fn menu_page_presses_do_something_small_check() {
    walk_menu_page((480, 640, 286), Some(faraday_home::Place::Check));
}

/// Invariant: Every tile, button and way the Wallets start page draws, and every control of the sheet, menu or expanded list one of them opens, changes what a person sees when pressed (a page, a sheet or menu, a step or a drawn value), at the small panel.
/// Regression: A tile whose feature was not built was drawn and its press did nothing (Sign a transaction, Spend from a backup, Check a backup's SeedQR), and a walk that compared pixels passed it, since the hover tint changes them.
/// Owner: app
#[test]
fn menu_page_presses_do_something_small_wallets() {
    walk_menu_page((480, 640, 286), Some(faraday_home::Place::Wallets));
}

/// Invariant: Every tile, button and way the Settings page draws, and every control of the sheet, menu or expanded list one of them opens, changes what a person sees when pressed (a page, a sheet or menu, a step or a drawn value), at the small panel.
/// Regression: A tile whose feature was not built was drawn and its press did nothing (Sign a transaction, Spend from a backup, Check a backup's SeedQR), and a walk that compared pixels passed it, since the hover tint changes them.
/// Owner: app
#[test]
fn menu_page_presses_do_something_small_settings() {
    walk_menu_page((480, 640, 286), Some(faraday_home::Place::Settings));
}

/// Invariant: Every tile, button and way the Home page draws, and every control of the sheet, menu or expanded list one of them opens, changes what a person sees when pressed (a page, a sheet or menu, a step or a drawn value), at the laptop window.
/// Regression: A tile whose feature was not built was drawn and its press did nothing (Sign a transaction, Spend from a backup, Check a backup's SeedQR), and a walk that compared pixels passed it, since the hover tint changes them.
/// Owner: app
#[test]
fn menu_page_presses_do_something_wide_home() {
    walk_menu_page((1366, 768, 96), None);
}

/// Invariant: Every tile, button and way the Tools page draws, and every control of the sheet, menu or expanded list one of them opens, changes what a person sees when pressed (a page, a sheet or menu, a step or a drawn value), at the laptop window.
/// Regression: A tile whose feature was not built was drawn and its press did nothing (Sign a transaction, Spend from a backup, Check a backup's SeedQR), and a walk that compared pixels passed it, since the hover tint changes them.
/// Owner: app
#[test]
fn menu_page_presses_do_something_wide_tools() {
    walk_menu_page((1366, 768, 96), Some(faraday_home::Place::Tools));
}

/// Invariant: Every tile, button and way the Check page draws, and every control of the sheet, menu or expanded list one of them opens, changes what a person sees when pressed (a page, a sheet or menu, a step or a drawn value), at the laptop window.
/// Regression: A tile whose feature was not built was drawn and its press did nothing (Sign a transaction, Spend from a backup, Check a backup's SeedQR), and a walk that compared pixels passed it, since the hover tint changes them.
/// Owner: app
#[test]
fn menu_page_presses_do_something_wide_check() {
    walk_menu_page((1366, 768, 96), Some(faraday_home::Place::Check));
}

/// Invariant: Every tile, button and way the Wallets start page draws, and every control of the sheet, menu or expanded list one of them opens, changes what a person sees when pressed (a page, a sheet or menu, a step or a drawn value), at the laptop window.
/// Regression: A tile whose feature was not built was drawn and its press did nothing (Sign a transaction, Spend from a backup, Check a backup's SeedQR), and a walk that compared pixels passed it, since the hover tint changes them.
/// Owner: app
#[test]
fn menu_page_presses_do_something_wide_wallets() {
    walk_menu_page((1366, 768, 96), Some(faraday_home::Place::Wallets));
}

/// Invariant: Every tile, button and way the Settings page draws (the first of four parts of its drawn presses), and every control of the sheet, menu or expanded list one of them opens, changes what a person sees when pressed (a page, a sheet or menu, a step or a drawn value), at the laptop window.
/// Regression: A tile whose feature was not built was drawn and its press did nothing (Sign a transaction, Spend from a backup, Check a backup's SeedQR), and a walk that compared pixels passed it, since the hover tint changes them.
/// Owner: app
#[test]
fn menu_page_presses_do_something_wide_settings_part_1() {
    walk_menu_page_part((1366, 768, 96), Some(faraday_home::Place::Settings), 0, 4);
}

/// Invariant: Every tile, button and way the Settings page draws (the second of four parts of its drawn presses), and every control of the sheet, menu or expanded list one of them opens, changes what a person sees when pressed (a page, a sheet or menu, a step or a drawn value), at the laptop window.
/// Regression: A tile whose feature was not built was drawn and its press did nothing (Sign a transaction, Spend from a backup, Check a backup's SeedQR), and a walk that compared pixels passed it, since the hover tint changes them.
/// Owner: app
#[test]
fn menu_page_presses_do_something_wide_settings_part_2() {
    walk_menu_page_part((1366, 768, 96), Some(faraday_home::Place::Settings), 1, 4);
}

/// Invariant: Every tile, button and way the Settings page draws (the third of four parts of its drawn presses), and every control of the sheet, menu or expanded list one of them opens, changes what a person sees when pressed (a page, a sheet or menu, a step or a drawn value), at the laptop window.
/// Regression: A tile whose feature was not built was drawn and its press did nothing (Sign a transaction, Spend from a backup, Check a backup's SeedQR), and a walk that compared pixels passed it, since the hover tint changes them.
/// Owner: app
#[test]
fn menu_page_presses_do_something_wide_settings_part_3() {
    walk_menu_page_part((1366, 768, 96), Some(faraday_home::Place::Settings), 2, 4);
}

/// Invariant: Every tile, button and way the Settings page draws (the fourth of four parts of its drawn presses), and every control of the sheet, menu or expanded list one of them opens, changes what a person sees when pressed (a page, a sheet or menu, a step or a drawn value), at the laptop window.
/// Regression: A tile whose feature was not built was drawn and its press did nothing (Sign a transaction, Spend from a backup, Check a backup's SeedQR), and a walk that compared pixels passed it, since the hover tint changes them.
/// Owner: app
#[test]
fn menu_page_presses_do_something_wide_settings_part_4() {
    walk_menu_page_part((1366, 768, 96), Some(faraday_home::Place::Settings), 3, 4);
}

/// A control that does nothing on what a tile opens with nothing typed: the Sweep sheet's field
/// takes the keys and shows only its caret, as the one search's does, and its Use waits for a key;
/// the codex32 worksheet opens with its choices made, so a press of one chooses what is chosen.
fn is_sweep_sheet(press: &Press) -> bool {
    press.kind().starts_with("faraday-seeds.Sweep")
        || press.kind().starts_with("faraday-codex-shares.")
}

/// A control of the word-list sheet that does nothing as a tile opens it: the sheet opens on the
/// list its tile names, so that list's own tab is the one already chosen, and the search field
/// takes the typing and shows only its caret. The other three tabs, a row, Back and the press
/// beside the sheet are not exempt.
fn rests_on_word_list_open(tile: Press, inside: &Press) -> bool {
    use faraday_kernel::Tool as T;
    let Press::App(AppPress::Device(faraday_device::Press::WordList(p))) = inside else {
        return false;
    };
    let Press::App(AppPress::Device(faraday_device::Press::Tools(
        faraday_tools_area::Press::Catalog(tool),
    ))) = tile
    else {
        return false;
    };
    match p {
        faraday_word_list::Press::Focus => true,
        faraday_word_list::Press::List(k) => {
            let named = match tool {
                T::Bip39Words => 0,
                T::EffLarge => 1,
                T::EffShort1 => 2,
                T::EffShort2 => 3,
                _ => return false,
            };
            *k == named
        }
        _ => false,
    }
}

/// Whether a press is the one search's field pressed, wherever it is drawn: the bar, or a page's row
/// on the small panel.
fn is_search_focus(press: &Press) -> bool {
    use faraday_present::{SearchPress, SessionPress};
    match press {
        Press::Settings(faraday_settings::Press::Session(SessionPress::Search(
            SearchPress::Focus,
        ))) => true,
        Press::App(AppPress::Device(p)) => matches!(
            faraday_device::Msg::from(p.clone()),
            faraday_device::Msg::Find(SearchPress::Focus)
        ),
        _ => false,
    }
}

/// Invariant: Sign a transaction opens the Spend page from Tools, and Spend from a backup opens its own page from Tools and from the wide Home.
/// Regression: The Sign a transaction tile and Home's Spend from a backup opened a page whose drawing was a `todo!()`, and Spend from a backup opened the wrong page.
/// Owner: app
#[test]
fn sign_a_transaction_and_spend_from_a_backup_each_open_their_page() {
    let tab = faraday_device::anchor(faraday_device::Page::Wallets(
        faraday_wallets_area::Page::SpendBackup,
    ));
    let mut run = Run::start_at(1280, 800, 96);
    let way = home_press(faraday_home::Press::SpendBackup);
    run.scroll_to(&way);
    run.touch(&way);
    assert_eq!(run.page(), (tab.scope, tab.n));
    let mut run = Run::start();
    let _ = at_place(&mut run, Some(faraday_home::Place::Tools));
    let sign = Press::App(AppPress::Device(faraday_device::Press::Tools(
        faraday_tools_area::Press::Catalog(faraday_kernel::Tool::Sign),
    )));
    run.scroll_to(&sign);
    run.touch(&sign);
    assert_eq!(run.page(), ("device.Signing", 0));
    let mut run = Run::start();
    let _ = at_place(&mut run, Some(faraday_home::Place::Tools));
    let spend_backup = Press::App(AppPress::Device(faraday_device::Press::Tools(
        faraday_tools_area::Press::Catalog(faraday_kernel::Tool::SpendBackup),
    )));
    run.scroll_to(&spend_backup);
    run.touch(&spend_backup);
    assert_eq!(run.page(), (tab.scope, tab.n));
}

fn home_press(press: faraday_home::Press) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Home(press)))
}

/// Invariant: On the wide Home every control of Home's own stands in the menu pane, below the top bar, which holds the search alone; nothing else of Home (no lead, wallet card or first-run tile) is drawn there.
/// Regression: The wide Home's first actions stay in the top bar beside the search, or its menu pane goes on drawing the lead, the wallet cards or the first-run tiles the session pane already lists.
/// Owner: app
#[test]
fn the_wide_homes_menu_pane_holds_the_first_actions_and_the_bar_none() {
    let run = Run::start_at(1280, 800, 96);
    assert_eq!(run.page().0, "home.Home");
    let home: Vec<_> = run
        .runtime
        .hits()
        .iter()
        .filter(|h| {
            matches!(
                &h.press,
                Press::App(AppPress::Device(faraday_device::Press::Home(p)))
                    if !matches!(p, faraday_home::Press::Session(_))
            )
        })
        .collect();
    // The pills are drawn (Make a new wallet, Restore and Tips are wired) ...
    for press in [
        faraday_home::Press::Make,
        faraday_home::Press::Restore,
        faraday_home::Press::Tips,
    ] {
        assert!(home.iter().any(|h| h.press == home_press(press.clone())));
    }
    // ... and only they, below the bar the search stands in.
    let bar = run
        .runtime
        .hits()
        .iter()
        .find(|h| {
            h.press
                == Press::App(AppPress::Device(faraday_device::Press::Find(
                    faraday_present::SearchPress::Focus,
                )))
        })
        .map(|h| h.rect.y + h.rect.h)
        .expect("the search is drawn in the bar");
    assert!(
        home.iter().all(|h| h.rect.y >= bar),
        "a Home control in the top bar"
    );
    assert!(home.len() <= 4, "more than the four first actions");
}

/// Invariant: Home's first-action pills draw their words only: no icon glyph is drawn inside any of them.
/// Regression: A first action drew a leading icon, so the three pills read as buttons of another family than the bar's own words.
/// Owner: app
#[test]
fn the_first_action_pills_draw_no_icon() {
    let mut run = Run::start_at(1280, 800, 96);
    run.watch_text();
    let ink = run.runtime.seen().ink.expect("the ink is recorded");
    let mut pills = 0;
    for press in [faraday_home::Press::Make, faraday_home::Press::Restore] {
        let want = home_press(press);
        let hit = run
            .runtime
            .hits()
            .iter()
            .find(|h| h.press == want)
            .expect("the pill is drawn");
        pills += 1;
        let (words, icons) =
            faraday_app_test::ink_in(Some(ink), (hit.rect.x, hit.rect.y, hit.rect.w, hit.rect.h));
        assert!(!words.is_empty(), "the pill draws its words");
        assert_eq!(icons, 0, "the pill draws an icon");
    }
    assert_eq!(pills, 2);
}

/// Invariant: The small panel's Home still leads with Make a new wallet while nothing is loaded.
/// Regression: Blanking the wide Home's page pane also blanks the Pi's Home, which has no top bar.
/// Owner: app
#[test]
fn the_small_home_still_leads_with_make_a_wallet() {
    let run = Run::start();
    assert!(has(&run, &home_press(faraday_home::Press::Make)));
}

/// The press of the one search a drawn hit makes, wherever it is drawn (the bar, or a page's row
/// or results).
fn search_of(press: &Press) -> Option<faraday_present::SearchPress> {
    use faraday_present::SessionPress;
    match press {
        Press::Settings(faraday_settings::Press::Session(SessionPress::Search(p))) => {
            Some(p.clone())
        }
        Press::App(AppPress::Device(p)) => match faraday_device::Msg::from(p.clone()) {
            faraday_device::Msg::Find(p) => Some(p),
            _ => None,
        },
        _ => None,
    }
}

/// The presses of the results drawn now, in the order drawn.
fn results(run: &Run) -> Vec<Press> {
    use faraday_present::SearchPress as S;
    let mut seen: Vec<Press> = Vec::new();
    for h in run.runtime.hits() {
        if matches!(
            search_of(&h.press),
            Some(S::Tool(_) | S::Setting(_) | S::Word(_))
        ) && !seen.contains(&h.press)
        {
            seen.push(h.press.clone());
        }
    }
    seen
}

/// The drawn press of the one search's field.
fn search_field(run: &Run) -> Press {
    run.runtime
        .hits()
        .iter()
        .map(|h| h.press.clone())
        .find(|p| matches!(search_of(p), Some(faraday_present::SearchPress::Focus)))
        .expect("the search field is drawn")
}

fn type_words(run: &mut Run, words: &str) {
    for c in words.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.rest();
}

fn open_tools(run: &mut Run) {
    run.touch(&Press::App(AppPress::Open(Page::Device(
        faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
    ))));
}

/// Invariant: Words typed in the bar's search on Tools list the tools whose names match, then Settings' cards, then the glossary's words, in one tile; the same words stay when the page changes, and clearing the field empties the tile.
/// Regression: Each page keeps a search of its own (Tools lists tools only, Home glossary words only, Settings filters its cards), or the results come in another order, or the words are lost on a change of page.
/// Owner: app
#[test]
fn the_one_search_lists_tools_then_settings_then_guide_words() {
    use faraday_present::SearchPress as S;
    let mut run = Run::start_at(1280, 800, 96);
    open_tools(&mut run);
    let field = search_field(&run);
    run.touch(&field);
    // "lock" is in two tools, in Settings' Lock and power card and in two guide words.
    type_words(&mut run, "lock");
    let kinds: Vec<u8> = results(&run)
        .iter()
        .filter_map(|p| match search_of(p) {
            Some(S::Tool(_)) => Some(0),
            Some(S::Setting(_)) => Some(1),
            Some(S::Word(_)) => Some(2),
            _ => None,
        })
        .collect();
    assert!(kinds.contains(&0) && kinds.contains(&1) && kinds.contains(&2));
    assert!(
        kinds.windows(2).all(|w| w[0] <= w[1]),
        "tools, then cards, then words: {kinds:?}"
    );
    // The words stay on Settings: the one state.
    run.touch(&settings_row());
    assert!(!results(&run).is_empty());
    // Clearing the field empties the results.
    let clear = run
        .runtime
        .hits()
        .iter()
        .map(|h| h.press.clone())
        .find(|p| matches!(search_of(p), Some(S::Clear)))
        .expect("the field's x is drawn");
    run.touch(&clear);
    assert!(results(&run).is_empty());
}

/// Invariant: Typing on a menu page reaches the one search before its field was pressed, as typing on Home always did.
/// Regression: The keys go only to the focused field, so the first letters typed on Home or Tools are lost.
/// Owner: app
#[test]
fn typing_before_pressing_the_field_reaches_the_search() {
    let mut run = Run::start_at(1280, 800, 96);
    type_words(&mut run, "lock");
    assert!(!results(&run).is_empty());
}

/// Invariant: A press on the words typed in the one search puts the caret between the two characters nearest where it landed, so the next character typed goes in there, and Left moves it as in any field.
/// Regression: The search held its words without a caret, so a character always went in at the end and Backspace took the last, wherever the person pressed or moved (TEXT-CURSOR).
/// Owner: app
#[test]
fn a_press_on_the_search_words_puts_the_caret_where_it_landed() {
    let mut run = Run::start_at(1280, 800, 96);
    run.watch_text();
    type_words(&mut run, "qwzv");
    run.rest();
    let (x, y, w, h) = faraday_app_test::ink_text_rect(run.runtime.seen().ink, "qwzv")
        .unwrap_or_else(|| panic!("the field draws qwzv: {:?}", run.texts()));
    // Between q and w: one quarter of the way along four characters.
    let at = faraday_port::values::Point {
        x: x + w / 4,
        y: y + h / 2,
    };
    run.fixtures.input(&[Scripted::Touch(at)]);
    run.settle();
    run.input(Input::Key(faraday_port::event::Key::Char('x')));
    run.rest();
    assert!(
        run.texts().iter().any(|t| t == "qxwzv"),
        "{:?}",
        run.texts()
    );
    run.input(Input::Key(faraday_port::event::Key::Left));
    run.input(Input::Key(faraday_port::event::Key::Backspace));
    run.rest();
    assert!(run.texts().iter().any(|t| t == "xwzv"), "{:?}", run.texts());
}

/// Invariant: Pressing a result opens what it names: the tool's page, Settings, the guide at the word (the pane where the window holds one, else the sheet).
/// Regression: A result is drawn but its press is answered by the page, which answers none.
/// Owner: app
#[test]
fn pressing_a_result_opens_what_it_names() {
    use faraday_present::SearchPress as S;
    for want in [0u8, 1, 2] {
        let mut run = Run::start_at(1280, 800, 96);
        open_tools(&mut run);
        let before = run.page();
        type_words(&mut run, "lock");
        let result = results(&run)
            .into_iter()
            .find(|p| match search_of(p) {
                Some(S::Tool(_)) => want == 0,
                Some(S::Setting(_)) => want == 1,
                Some(S::Word(_)) => want == 2,
                _ => false,
            })
            .expect("a result of the kind");
        run.touch(&result);
        match want {
            0 => assert_ne!(run.page(), before, "the tool's page opens"),
            1 => assert_eq!(run.page().0, "settings.Settings"),
            _ => {
                // On this window the guide's place is the pane, so no sheet stands over the page.
                run.after_the_slide();
                let pane = run.runtime.hits().iter().any(|h| {
                    matches!(
                        &h.press,
                        Press::App(AppPress::Device(faraday_device::Press::Guide(
                            faraday_guide_sheet::Press::Close
                        )))
                    )
                });
                assert!(pane || run.sheets() == 1, "the guide opens");
            }
        }
    }
}

/// Invariant: On the small panel the page's own row is the search: typed there it lists the same results.
/// Regression: The search works in the bar only, so the Pi's Tools has no way to search.
/// Owner: app
#[test]
fn the_search_works_on_the_small_panel() {
    let mut run = Run::start();
    let _ = at_place(&mut run, Some(faraday_home::Place::Tools));
    let field = search_field(&run);
    run.touch(&field);
    type_words(&mut run, "lock");
    assert!(!results(&run).is_empty());
}

fn codex_press(p: faraday_codex_shares::Press) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Keys(
        KeysPress::CodexShares(p),
    )))
}

/// Presses the codex32 worksheet's control `p`, scrolled to if need be.
fn sheet_step(run: &mut Run, p: faraday_codex_shares::Press) {
    let press = codex_press(p);
    run.scroll_to(&press);
    run.touch(&press);
    run.rest();
}

/// A typed set's entry on a run of `size`: New key, Make codex32 shares, a name, the typed way
/// and the strings of two shares typed in, so the checksum worksheet of the last one is drawn
/// whole.
fn at_codex_entry(size: (u16, u16, u16)) -> Run {
    use faraday_codex_shares::Press as Sheet;
    use faraday_keygen::Press as P;
    use faraday_present::FlowPress;
    let mut run = key_typed_on(Run::start_at(size.0, size.1, size.2), ORDINARY);
    open_keys_page(&mut run, faraday_kernel::Tool::NewKey);
    run.touch_where(keys_press(|k| {
        matches!(k, KeysPress::KeyGen(FlowPress::Own(P::Start(i)))
            if *i == faraday_keygen::Start::Make(faraday_forms::Form::Codex32).index())
    }));
    run.rest();
    sheet_step(&mut run, Sheet::Next);
    for c in "name".chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    sheet_step(&mut run, Sheet::Next);
    sheet_step(&mut run, Sheet::Way(1));
    sheet_step(&mut run, Sheet::Next);
    for c in "320zyxwvutsrqpnmlkjhgfedcaacdefghjklmnpqrstuvwxyz023".chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.rest();
    run
}

/// The worksheet's boxes the frame draws a press for.
fn given_boxes(run: &Run) -> Vec<u8> {
    use faraday_codex_shares::{Cell, Press as Sheet};
    let mut boxes: Vec<u8> = run
        .runtime
        .hits()
        .iter()
        .filter_map(|h| match &h.press {
            Press::App(AppPress::Device(faraday_device::Press::Keys(KeysPress::CodexShares(
                Sheet::Cell(Cell::Sum { j, i, .. }),
            )))) => Some(*j * 32 + *i),
            _ => None,
        })
        .collect();
    boxes.sort_unstable();
    boxes
}

/// Where the worksheet's pressable cells stand along the window, left to right.
fn sheet_xs(run: &Run) -> Vec<i32> {
    use faraday_codex_shares::{Cell, Press as Sheet};
    let mut xs: Vec<i32> = run
        .runtime
        .hits()
        .iter()
        .filter(|h| {
            matches!(
                &h.press,
                Press::App(AppPress::Device(faraday_device::Press::Keys(
                    KeysPress::CodexShares(Sheet::Cell(Cell::Sum { .. }))
                )))
            )
        })
        .map(|h| h.rect.x)
        .collect();
    xs.sort_unstable();
    xs
}

fn given_box(b: u8) -> impl Fn(&Press) -> bool {
    use faraday_codex_shares::{Cell, Press as Sheet};
    move |p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Keys(
                KeysPress::CodexShares(Sheet::Cell(Cell::Sum { j, i, .. }))
            ))) if *j * 32 + *i == b
        )
    }
}

/// A finger dragged along the sheet, left or right, from a box in view to the window's edge on
/// the way it goes (`width` wide).
fn drag_sheet(run: &mut Run, left: bool, width: i32) {
    use faraday_port::event::TouchPhase;
    let boxes = given_boxes(run);
    let from_box =
        *if left { boxes.last() } else { boxes.first() }.expect("a box of the sheet is drawn");
    let from = run
        .runtime
        .hits()
        .iter()
        .find(|h| given_box(from_box)(&h.press))
        .map(|h| faraday_port::values::Point {
            x: h.rect.x + h.rect.w / 2,
            y: h.rect.y + h.rect.h / 2,
        })
        .expect("the box has a hit");
    let to = if left { 4 } else { width - 4 };
    run.input(Input::Touch {
        at: from,
        phase: TouchPhase::Down,
    });
    for step in 1..=8 {
        run.input(Input::Touch {
            at: faraday_port::values::Point {
                x: from.x + (to - from.x) * step / 8,
                y: from.y,
            },
            phase: TouchPhase::Move,
        });
    }
    run.input(Input::Touch {
        at: faraday_port::values::Point { x: to, y: from.y },
        phase: TouchPhase::Up,
    });
    run.rest();
}

fn cell_close() -> impl Fn(&Press) -> bool {
    |p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Keys(
                KeysPress::CodexShares(faraday_codex_shares::Press::CellClose)
            )))
        )
    }
}

/// Invariant: A person drags the codex32 worksheet sideways by a finger, to its end and back to its start, and the cells that were out of view are drawn and pressed.
/// Regression: The worksheet's across offset is a constant, so the part of a sheet wider than its view is out of reach for good.
/// Owner: app
#[test]
fn a_wide_worksheet_is_reached_by_dragging() {
    for size in [(1366, 768, 96), (480, 640, 286)] {
        let width = i32::from(size.0);
        let mut run = at_codex_entry(size);
        if given_boxes(&run).is_empty() {
            // The small panel's page holds the worksheet below the fold.
            continue;
        }
        let first = sheet_xs(&run);
        let ids = given_boxes(&run);
        for _ in 0..6 {
            drag_sheet(&mut run, true, width);
        }
        let end = given_boxes(&run);
        assert!(
            end.first() > ids.first(),
            "dragged left, cells at the view's left edge are out of view: {ids:?} then {end:?}"
        );
        let reached = *end.last().unwrap_or(&0);
        run.touch_where(given_box(reached));
        assert!(
            run.draws_where(cell_close()),
            "a press on the cell opens its working"
        );
        run.touch_where(cell_close());
        for _ in 0..6 {
            drag_sheet(&mut run, false, width);
        }
        assert_eq!(
            sheet_xs(&run),
            first,
            "dragged back, the start is drawn again"
        );
    }
}

/// Invariant: On the small panel, where the codex32 sheet's worksheet (the Checksum tile's) is below the done cards, the wheel scrolls the sheet's body until the worksheet's cells are drawn, and a press on one opens its working.
/// Regression: The sheet's body is drawn with no scrolled region over the page, so the wheel finds none on the sheet's layer and the worksheet stays out of reach.
/// Owner: app
#[test]
fn the_small_panels_codex32_sheet_scrolls_to_its_worksheet() {
    let mut run = at_codex_entry((480, 640, 286));
    // The worksheet is the Checksum tile's (`docs/CODEX32.md` §6.4.7).
    sheet_step(&mut run, faraday_codex_shares::Press::Panel(1));
    assert!(
        given_boxes(&run).is_empty(),
        "the worksheet starts below the strings"
    );
    let at = faraday_port::values::Point { x: 240, y: 320 };
    for _ in 0..40 {
        if !given_boxes(&run).is_empty() {
            break;
        }
        run.input(Input::Wheel { at, dx: 0, dy: 120 });
        run.rest();
    }
    let reached = *given_boxes(&run)
        .first()
        .expect("the wheel brings the worksheet's cells into view");
    run.touch_where(given_box(reached));
    assert!(
        run.draws_where(cell_close()),
        "a press on the cell opens its working"
    );
}

/// Invariant: The wheel across and Left and Right pan the codex32 worksheet where it is wider than its view and draw the bar along its foot, which fades.
/// Regression: Only the wheel's vertical part and the arrow keys Up and Down reach a region, and the bar along the foot is never drawn.
/// Owner: app
#[test]
fn the_wheel_across_and_the_arrow_keys_pan_the_worksheet_and_draw_its_bar() {
    let mut run = at_codex_entry((1366, 768, 96));
    let on_sheet = given_boxes(&run)
        .last()
        .and_then(|b| {
            run.runtime
                .hits()
                .iter()
                .find(|h| given_box(*b)(&h.press))
                .map(|h| faraday_port::values::Point {
                    x: h.rect.x + h.rect.w / 2,
                    y: h.rect.y + h.rect.h / 2,
                })
        })
        .expect("a cell is drawn");
    let start = sheet_xs(&run);
    run.paint();
    let rest = run.last().to_vec();
    run.input(Input::Wheel {
        at: on_sheet,
        dx: 96,
        dy: 0,
    });
    assert_ne!(
        rest,
        run.last(),
        "the wheel across moves the sheet and shows its bar"
    );
    assert_ne!(start, sheet_xs(&run), "the cells moved left");
    let right = sheet_xs(&run);
    run.input(Input::Key(Key::Left));
    let left = sheet_xs(&run);
    assert_ne!(right, left, "Left pans it back");
    run.input(Input::Key(Key::Right));
    assert_ne!(left, sheet_xs(&run), "Right pans it on");
}

/// The appearance a person's choices start from: the first start's.
fn first_appearance() -> faraday_kernel::settings::Appearance {
    faraday_kernel::settings::Appearance {
        theme: faraday_kernel::settings::ThemeId(0),
        dark: false,
        contrast: faraday_kernel::settings::Contrast::Standard,
        text: faraday_kernel::settings::TextSize::Standard,
        motion: faraday_kernel::settings::Motion::On,
    }
}

fn chose_appearance(run: &mut Run, a: faraday_kernel::settings::Appearance) {
    let press = Press::Settings(faraday_settings::Press::Choose(
        faraday_kernel::settings::Choice::Appearance(a),
    ));
    run.scroll_to(&press);
    run.touch(&press);
}

/// The appearance of the first start with the text size `text`.
fn with_text(text: faraday_kernel::settings::TextSize) -> faraday_kernel::settings::Appearance {
    faraday_kernel::settings::Appearance {
        text,
        ..first_appearance()
    }
}

/// The height in pixels of Settings' Text size label as the last frame drew it, once the change
/// has drawn through: the page wheeled on until the label is drawn and the row's Standard is
/// drawn whole (48 pixels tall or more) under it.
fn text_size_label_h(run: &mut Run) -> i32 {
    let standard = Press::Settings(faraday_settings::Press::Choose(
        faraday_kernel::settings::Choice::Appearance(with_text(
            faraday_kernel::settings::TextSize::Standard,
        )),
    ));
    let label = faraday_strings::EN.settings_text_size;
    run.watch_text();
    after_a_turn(run);
    // On a compact window the row is on the Display card, opened as a person opens it.
    run.scroll_to(&standard);
    for _ in 0..60 {
        let whole = run
            .runtime
            .hits()
            .iter()
            .any(|h| h.press == standard && h.rect.h >= 48);
        if let (true, Some(at)) = (whole, drawn_at(run, label)) {
            return at.3;
        }
        run.input(Input::Wheel {
            at: faraday_port::values::Point { x: 240, y: 320 },
            dx: 0,
            dy: 40,
        });
        after_a_turn(run);
    }
    panic!("{label} is not drawn: {:?}", run.texts())
}

/// Invariant: Large chosen on Settings draws Settings' own labels taller than Standard, and Larger taller still.
/// Regression: The frame lays out at Standard whatever the Text size setting holds, so the choice changes nothing a person sees.
/// Owner: app
#[test]
fn the_text_size_chosen_on_settings_sizes_its_labels() {
    use faraday_kernel::settings::TextSize;
    let mut run = at_settings();
    let mut heights = Vec::new();
    for text in [TextSize::Standard, TextSize::Large, TextSize::Larger] {
        chose_appearance(&mut run, with_text(text));
        heights.push(text_size_label_h(&mut run));
    }
    assert!(
        heights[0] < heights[1] && heights[1] < heights[2],
        "Standard, Large and Larger: {heights:?}"
    );
}

/// Invariant: Larger chosen on Settings is Larger again after a lock: the next start, from what the lock kept, draws Settings' labels at Larger.
/// Regression: The carry drops the text size, so each lock puts the text back to Standard and a person who needs it larger chooses it again at every unlock.
/// Owner: app
#[test]
fn larger_is_kept_across_a_lock() {
    use faraday_kernel::settings::TextSize;
    let mut run = at_settings();
    let standard = text_size_label_h(&mut run);
    chose_appearance(&mut run, with_text(TextSize::Larger));
    let larger = text_size_label_h(&mut run);
    assert!(standard < larger, "{standard} and {larger}");
    // With nothing held the small panel offers no plain Lock; a change of mode locks. Back closes
    // the Display card, the card that holds the mode is opened, and it is wheeled up whole.
    let testnet = Press::Settings(faraday_settings::Press::ModeAsk(
        faraday_settings::ModeAsked::Testnet,
    ));
    run.input(Input::Back);
    run.scroll_to(&testnet);
    for _ in 0..60 {
        if run
            .runtime
            .hits()
            .iter()
            .any(|h| h.press == testnet && h.rect.h >= 40)
        {
            break;
        }
        run.input(Input::Wheel {
            at: faraday_port::values::Point { x: 240, y: 320 },
            dx: 0,
            dy: -40,
        });
        after_a_turn(&mut run);
    }
    run.touch(&testnet);
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Power(
        faraday_power::Press::Lock,
    ))));
    let kept = run.fixtures.kept().expect("the lock kept the carry");
    let again = |files: &faraday_port::storage::Files| -> faraday_port::storage::Files {
        files
            .iter()
            .map(|(name, bytes)| {
                (
                    name.clone(),
                    faraday_port::bytes::Bytes::new(bytes.expose().clone()),
                )
            })
            .collect()
    };
    let carry = faraday_port::storage::Carry {
        inbox: again(&kept.inbox),
        outbox: again(&kept.outbox),
        kept: again(&kept.kept),
    };
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(480, 640, 286);
    fixtures.carrying(carry);
    let mut next = Run::start_with(fixtures, 480, 640);
    next.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Settings),
    ))));
    assert_eq!(next.page(), settings_page());
    assert_eq!(text_size_label_h(&mut next), larger);
}

/// How many pixels of `rgba` are `color` in `theme`.
fn pixels_of(
    rgba: &[u8],
    color: faraday_organisms::Role,
    theme: faraday_templates::Theme,
) -> usize {
    let c = theme.role(color);
    rgba.chunks_exact(4)
        .filter(|p| p[0] == c.r && p[1] == c.g && p[2] == c.b)
        .count()
}

/// The frame once the clock has moved on 800 ms, a frame each tenth of a second: past the longest
/// change of page (600 ms).
fn after_a_turn(run: &mut Run) -> Vec<u8> {
    for _ in 0..8 {
        run.fixtures.advance(100);
        run.settle();
    }
    run.paint();
    run.last().to_vec()
}

/// Invariant: Choosing Dark and a theme other than the first in Settings draws the next frames in that scheme: the page's surface colour is the scheme's own.
/// Regression: Every frame was drawn in the default theme, so the choice was saved and never seen.
/// Owner: app
#[test]
fn the_chosen_theme_and_mode_colour_the_page() {
    use faraday_organisms::Role;
    use faraday_templates::Theme;
    let mut run = at_settings();
    let first = Theme::default();
    let before = picture(&mut run);
    assert!(pixels_of(&before, Role::Surface, first) > before.len() / 40);
    let mut a = first_appearance();
    a.dark = true;
    chose_appearance(&mut run, a);
    a.theme = faraday_kernel::settings::ThemeId(1);
    chose_appearance(&mut run, a);
    let chosen = Theme::from_row(6 + 3).expect("a row of the table");
    assert_ne!(chosen.role(Role::Surface), first.role(Role::Surface));
    let after = picture(&mut run);
    assert!(pixels_of(&after, Role::Surface, chosen) > after.len() / 40);
    assert_eq!(pixels_of(&after, Role::Surface, first), 0);
}

/// Invariant: Choosing High contrast in Settings draws the next frames in the High scheme: the text is its on-surface colour, not the Standard one.
/// Regression: Every frame was drawn in the default theme, so a contrast chosen was saved and never seen.
/// Owner: app
#[test]
fn the_chosen_contrast_colours_the_text() {
    use faraday_organisms::Role;
    use faraday_templates::Theme;
    let mut run = at_settings();
    let standard = Theme::default();
    let high = Theme::from_row(2).expect("a row of the table");
    assert_ne!(high.role(Role::OnSurface), standard.role(Role::OnSurface));
    let before = picture(&mut run);
    assert!(pixels_of(&before, Role::OnSurface, standard) > 0);
    let mut a = first_appearance();
    a.contrast = faraday_kernel::settings::Contrast::High;
    chose_appearance(&mut run, a);
    let after = picture(&mut run);
    assert!(pixels_of(&after, Role::OnSurface, high) > 0);
    assert_eq!(pixels_of(&after, Role::OnSurface, standard), 0);
}

/// Invariant: A scheme chosen in Settings holds on the other pages: Home, after Back, is drawn in it.
/// Regression: The scheme reached only the page it was chosen on, or Home showed pixels kept from before the choice.
/// Owner: app
#[test]
fn the_chosen_scheme_holds_on_home() {
    use faraday_organisms::Role;
    use faraday_templates::Theme;
    let mut run = at_settings();
    let light = Theme::default();
    let dark = Theme::from_row(3).expect("a row of the table");
    assert_ne!(dark.role(Role::Surface), light.role(Role::Surface));
    let mut a = first_appearance();
    a.dark = true;
    chose_appearance(&mut run, a);
    // On a compact window the first Back closes the open card (`docs/MENU-PAGE.md` §7), the
    // second goes back to Home.
    run.input(Input::Back);
    run.input(Input::Back);
    let home = faraday_home::ANCHORS[0];
    assert_eq!(run.page(), (home.scope, home.n));
    let after = picture(&mut run);
    assert!(pixels_of(&after, Role::Surface, dark) > after.len() / 40);
    assert_eq!(pixels_of(&after, Role::Surface, light), 0);
}

/// Child keys on its result: the key typed in (the flow opens on it), the first app picked,
/// Forward on the Index card with its index as it stands.
fn at_child_key_result(size: (u16, u16, u16)) -> Run {
    let mut run = with_typed_at(size, ORDINARY);
    open_keys_page(&mut run, faraday_kernel::Tool::Bip85);
    // The only loaded key is the key: the flow opens on Application.
    at_child_value(&mut run, 0);
    run
}

/// Child keys, on Application, at the Value card of the application at `app`.
fn at_child_value(run: &mut Run, app: u8) {
    use faraday_bip85::Press as P;
    use faraday_present::FlowPress;
    run.touch_where(keys_press(
        |k| matches!(k, KeysPress::Bip85(FlowPress::Own(P::App(a))) if *a == app),
    ));
    for _ in 0..2 {
        let forward = keys_press(|k| matches!(k, KeysPress::Bip85(FlowPress::Forward(_))));
        if run.draws_where(&forward) {
            run.touch_where(forward);
            run.rest();
        }
    }
}

fn krux_continue_hit(p: &Press) -> bool {
    *p == krux_continue()
}

fn krux_type_it(p: &Press) -> bool {
    keys_press(|k| {
        matches!(
            k,
            KeysPress::Krux(faraday_present::FlowPress::Own(
                faraday_krux::Press::Source(_)
            ))
        )
    })(p)
}

/// Where the last frame drew the line of text `text`, in pixels: (x, y, w, h).
fn drawn_at(run: &Run, text: &str) -> Option<(i32, i32, i32, i32)> {
    faraday_app_test::ink_text_at(run.runtime.seen().ink, text).map(|r| (r.x, r.y, r.w, r.h))
}

/// Presses Continue on the Krux code flow's Contents step with no text typed and checks where its
/// reason is drawn: below the card's content, on the screen, over no control; and gone after the
/// next press.
fn a_refused_press_stands_at_the_cards_foot(size: (u16, u16, u16)) {
    let mut run = with_typed_at((480, 640, 286), ORDINARY);
    open_keys_page(&mut run, faraday_kernel::Tool::KruxCode);
    // Read has nothing to read: Continue goes on to Contents.
    press_krux_continue(&mut run);
    if size != (480, 640, 286) {
        // The same step on another panel: the display changes under it, and the page is turned
        // until Continue is drawn.
        let display = faraday_port::values::Display {
            width: size.0,
            height: size.1,
            dpi: size.2,
            orientation: faraday_port::values::Orientation::Portrait,
            rotation_offered: None,
            external: false,
            preview: None,
        };
        for effect in run.runtime.event(Event::Display(display)) {
            run.fixtures.carry(effect);
        }
        run.rest();
        let middle = faraday_port::values::Point {
            x: i32::from(size.0 / 2),
            y: i32::from(size.1 / 2),
        };
        for _ in 0..30 {
            if run.draws_where(krux_continue_hit) {
                break;
            }
            run.input(Input::Wheel {
                at: middle,
                dx: 0,
                dy: 40,
            });
            run.rest();
        }
    }
    let reason = faraday_strings::EN.kef_refuse_empty;
    run.watch_text();
    assert!(drawn_at(&run, reason).is_none(), "nothing before the press");
    assert!(run.draws_where(krux_continue_hit), "Continue is drawn");
    // The card's column, as Type it spans it.
    let span = run
        .runtime
        .hits()
        .iter()
        .find(|h| krux_type_it(&h.press))
        .map(|h| (h.rect.x, h.rect.x + h.rect.w))
        .expect("Type it's place");
    run.touch_where(krux_continue_hit);
    run.rest();
    // On a panel too short for the whole card its foot is under the fold: the person turns the
    // page down to it, as to Back and Cancel.
    for _ in 0..30 {
        if drawn_at(&run, reason).is_some() {
            break;
        }
        run.input(Input::Wheel {
            at: faraday_port::values::Point {
                x: i32::from(size.0 / 2),
                y: i32::from(size.1 / 2),
            },
            dx: 0,
            dy: 40,
        });
        run.rest();
    }
    // Where Type it stands now, if the turn of the page left it in view.
    let reference_now = run
        .runtime
        .hits()
        .iter()
        .find(|h| krux_type_it(&h.press))
        .map(|h| (h.rect.y, h.rect.h));
    let (_, y, _, h) =
        drawn_at(&run, reason).unwrap_or_else(|| panic!("the reason is drawn: {:?}", run.texts()));
    if let Some((top, tall)) = reference_now {
        assert!(
            y >= top + tall,
            "below the card's content: {y} {top} {tall}"
        );
    }
    assert!(y + h <= i32::from(size.1), "on the screen: {y} {h}");
    // In the step's own foot, drawn by the step flow's template: across the card's column, as
    // wide as Type it, which shares the column's width there; and above the forward action pinned
    // at the panel's foot where one is, not on the page area's band (the screen template's
    // fallback, which stands over the pin bar).
    let (x, y, w, h) = drawn_at(&run, reason).expect("the reason is still drawn");
    let (left, right) = span;
    assert!(
        x >= left && x + w <= right,
        "across the card: {x} {w} {left} {right}"
    );
    let pinned = run
        .runtime
        .hits()
        .iter()
        .filter(|hit| {
            keys_press(|k| matches!(k, KeysPress::Bip85(faraday_present::FlowPress::Forward(_))))(
                &hit.press,
            )
        })
        .map(|hit| hit.rect.y)
        .min();
    if let Some(top) = pinned {
        assert!(
            y + h <= top,
            "above the pinned forward action: {y} {h} {top}"
        );
    }
    let covers = run.runtime.hits().iter().any(|hit| {
        let r = hit.rect;
        x < r.x + r.w && r.x < x + w && y < r.y + r.h && r.y < y + h
    });
    assert!(!covers, "it covers no control: {x} {y} {w} {h}");
    // The next press of any control takes it away: the page turned back up to Type it where the
    // panel is short.
    let show = krux_type_it;
    for _ in 0..30 {
        if run.draws_where(show) {
            break;
        }
        run.input(Input::Wheel {
            at: faraday_port::values::Point {
                x: i32::from(size.0 / 2),
                y: i32::from(size.1 / 2),
            },
            dx: 0,
            dy: -40,
        });
        run.rest();
    }
    run.touch_where(show);
    run.rest();
    assert!(
        drawn_at(&run, reason).is_none(),
        "gone after the next press"
    );
}

/// Invariant: A press the step refuses (Continue on Contents with no text) draws its reason at the foot of the step's card, below its content and over no control, until the next press.
/// Regression: The refusal went out as a note the frame never shows, so the press did nothing a person could see; or the line stayed after the next press.
/// Owner: app
#[test]
fn a_refused_press_on_a_step_says_why_at_the_cards_foot_until_the_next_press() {
    a_refused_press_stands_at_the_cards_foot((480, 640, 286));
}

/// Invariant: On the 240 by 320 panel the refused press's reason stands in the card's foot inside the page area, on the screen and over no control, the navigation bar's included, once the page is turned down to the foot.
/// Regression: A foot laid out for the larger panel put the reason under the navigation bar or off the screen on the small one.
/// Owner: app
#[test]
fn a_refused_press_on_the_small_panel_says_why_inside_the_page() {
    a_refused_press_stands_at_the_cards_foot((240, 320, 160));
}

/// The receive address 0 of the wallet Sign a message offers, read from its Address card: the
/// value under its own label (the label and the line that follows the value are read from the
/// strings, not written here).
fn receive_address(run: &mut Run) -> String {
    run.open_tool(faraday_kernel::Tool::SignMessage);
    assert_eq!(run.page().0, "device.Signing", "the tile opened the page");
    let label = faraday_text::Text::fill(faraday_strings::EN.message_receive_address, &["0"]);
    let address = joined(
        &run.texts(),
        |t| t == label.as_str(),
        |t| t == faraday_strings::EN.messages_previous_address,
    );
    assert!(
        address.starts_with("bc1q"),
        "the card shows the address: {address}"
    );
    address
}

/// The product with a single-sig wallet in the session (Add key typed words, Vanity's Use) and a
/// PSBT spending from that wallet waiting in the Inbox as `spend.psbt`. The wallet's account is
/// the search's find, so a first run reads its address and the PSBT is made for it.
fn with_a_wallet_and_its_psbt_in_the_inbox() -> Run {
    with_a_wallet_and_its_psbt_in_the_inbox_seen_by(&[]).0
}

/// [`with_a_wallet_and_its_psbt_in_the_inbox`] with cameras attached, and the PSBT's bytes.
fn with_a_wallet_and_its_psbt_in_the_inbox_seen_by(cameras: &[&str]) -> (Run, Vec<u8>) {
    with_a_wallet_its_psbt_and(cameras, Vec::new())
}

/// [`with_a_wallet_and_its_psbt_in_the_inbox_seen_by`] with `files` in the Inbox after the PSBT.
fn with_a_wallet_its_psbt_and(cameras: &[&str], files: Vec<(&str, Vec<u8>)>) -> (Run, Vec<u8>) {
    with_a_wallet_its_psbt_on(Path::new(""), cameras, files)
}

/// [`with_a_wallet_its_psbt_and`] on a kit, its sticks pulled before the key is typed.
fn with_a_wallet_its_psbt_on(
    kit: &Path,
    cameras: &[&str],
    files: Vec<(&str, Vec<u8>)>,
) -> (Run, Vec<u8>) {
    let mut first = vanity_searched('q');
    first.watch_text();
    first.touch(&vanity_press(faraday_vanity::Press::Use));
    first.rest();
    let address = receive_address(&mut first);
    let psbt = faraday_testkit::unsigned_for_address(ORDINARY, &address)
        .expect("the spend is made")
        .expect("an account of the key makes the address");
    let mut fixtures = Fixtures::device(kit);
    if cameras.is_empty() {
        fixtures.display_of(480, 640, 286);
    } else {
        // A camera is offered by the sidebar's Scan, which the small panel has not.
        fixtures.display_of(1920, 1080, 160);
        fixtures.camera(cameras);
    }
    let bytes = psbt.clone();
    let inbox = core::iter::once(("spend.psbt", psbt))
        .chain(files)
        .map(|(name, file)| {
            let bytes = faraday_port::bytes::Bytes::new(file);
            (faraday_text::Text::of(name), bytes)
        })
        .collect();
    fixtures.carrying(faraday_port::storage::Carry {
        inbox,
        outbox: Vec::new(),
        kept: Vec::new(),
    });
    let mut run = Run::start_with(fixtures, 1024, 600);
    if !kit.as_os_str().is_empty() {
        stick_visit_routes::plug(&mut run, false);
    }
    let mut run = vanity_searched_on(key_typed_on(run, ORDINARY), 'q');
    run.watch_text();
    run.touch(&vanity_press(faraday_vanity::Press::Use));
    run.rest();
    (run, bytes)
}

type SpendPress = faraday_present::FlowPress<faraday_spend::Step, faraday_spend::Press>;

fn spend_press(is: impl Fn(&SpendPress) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(p, Press::App(AppPress::Device(faraday_device::Press::Signing(
            faraday_signing_area::Press::Spend(s)
        ))) if is(s))
    }
}

/// Invariant: A PSBT in the Inbox for a wallet the device holds is signed end to end by touch: Home's Sign opens Spend on the file, its review is gone through to Sign, and the signed PSBT left in the Outbox carries a signature of the wallet's key that is valid for the transaction.
/// Regression: Home's Sign press dropped the file's handle and Spend had no way in for a PSBT, so no transaction was ever signed on the device.
/// Owner: app
#[test]
fn a_psbt_is_signed_from_homes_sign_and_the_signature_verifies() {
    use faraday_present::FlowPress as F;
    let mut run = with_a_wallet_and_its_psbt_in_the_inbox();
    run.touch(&Press::App(AppPress::Open(Page::Device(
        faraday_device::Page::Home,
    ))));
    run.touch_where(|p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Home(
                faraday_home::Press::Sign(_)
            )))
        )
    });
    run.rest();
    let spend = faraday_device::anchor(faraday_device::Page::Signing(
        faraday_signing_area::Page::Spend,
    ));
    assert_eq!(run.page(), (spend.scope, spend.n), "Sign opened Spend");
    let sign = spend_press(|s| matches!(s, F::Own(faraday_spend::Press::SignHere)));
    let forward = spend_press(|s| matches!(s, F::Forward(_)));
    for _ in 0..30 {
        if run.draws_where(&sign) {
            break;
        }
        run.bring_where(&forward);
        run.rest();
    }
    run.bring_where(&sign);
    run.rest();
    // The lock keeps the Outbox: the signed PSBT is read back from what it kept.
    run.touch(&Press::App(AppPress::More));
    run.touch(&Press::App(AppPress::Lock));
    let sealing = |p: &Press| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Power(
                faraday_power::Press::Lock | faraday_power::Press::LockWithoutSealing
            )))
        )
    };
    if run.draws_where(sealing) {
        run.touch_where(sealing);
    }
    let kept = run.fixtures.kept().expect("the lock kept the Outbox");
    let signed = kept
        .outbox
        .iter()
        .filter_map(|(_, bytes)| faraday_testkit::read_psbt(bytes.expose()))
        .find(|p| !p.inputs[0].partial_sigs.is_empty())
        .expect("the Outbox holds a signed PSBT");
    let input = &signed.inputs[0];
    let secp = faraday_psbt::bitcoin::secp256k1::Secp256k1::verification_only();
    let mut cache = faraday_psbt::bitcoin::sighash::SighashCache::new(&signed.unsigned_tx);
    let (message, _) = signed
        .sighash_ecdsa(0, &mut cache)
        .expect("the input's sighash");
    for (key, sig) in &input.partial_sigs {
        assert!(
            input.bip32_derivation.contains_key(&key.inner),
            "the signing key is the wallet's"
        );
        assert!(
            secp.verify_ecdsa(&message, &sig.signature, &key.inner)
                .is_ok(),
            "the signature is valid for the transaction"
        );
    }
}

/// Invariant: A PSBT in the Inbox is signed from Files too: its row's Sign offer opens Spend on the file, whose flow is drawn and goes on.
/// Regression: The Files area offered a PSBT only Decode and Check a signer, so Files reached no Spend.
/// Owner: app
#[test]
fn a_psbt_in_files_offers_sign_and_opens_spend() {
    let mut run = with_a_wallet_and_its_psbt_in_the_inbox();
    run.touch(&Press::App(AppPress::Open(Page::Device(
        faraday_device::Page::Home,
    ))));
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Files),
    ))));
    run.touch_where(files_press(|f| {
        matches!(f, faraday_files_area::FilesPress::Menu(_))
    }));
    run.touch_where(files_press(|f| {
        matches!(
            f,
            faraday_files_area::FilesPress::Offer(faraday_files_area::Offer::Sign(_))
        )
    }));
    for _ in 0..5 {
        run.rest();
    }
    let spend = faraday_device::anchor(faraday_device::Page::Signing(
        faraday_signing_area::Page::Spend,
    ));
    assert_eq!(run.page(), (spend.scope, spend.n), "Sign opened Spend");
    // The flow of the file is drawn: its Continue is brought into view and goes on a step.
    run.bring_where(spend_press(|s| {
        matches!(s, faraday_present::FlowPress::Forward(_))
    }));
    run.rest();
    assert_eq!(run.page(), (spend.scope, spend.n), "Spend stays open");
}

/// Invariant: While a vault is being made, which no step flow does, the device app's frame carries the line that says so along the window's foot; a step flow's own job gives the frame no line.
/// Regression: The vault list drew its own busy block in its page and the frame drew none, so the line moved with the page or was doubled by a flow's.
/// Owner: app
#[test]
fn the_frame_carries_the_line_of_a_vault_being_made() {
    use faraday_app_test::TestView;
    use faraday_kernel::{Carried, Feature, JobKind};

    use crate::App;
    let busy = |view: TestView| {
        let cx = view.ctx();
        let (app, _) = <App as Feature>::start(&mut Carried::empty(), &cx);
        view.showing(|v, show| {
            crate::present::frame_model(
                &app,
                None,
                (None, None),
                false,
                (0, None, false, false),
                v,
                show,
            )
            .busy
            .map(|b| b.line().as_str().to_string())
        })
    };
    let making = TestView::device().with_running(faraday_vault_list::MAKE);
    assert_eq!(
        busy(making).as_deref(),
        Some(faraday_strings::EN.working_vault_make)
    );
    let signing = TestView::device().with_running(JobKind("session.sign"));
    assert!(busy(signing).is_none());
}

/// Invariant: A page below its destination's top page carries the top app bar's way back named after the page behind it ("Back to Tools" on a tool opened from Tools), and Home carries none.
/// Regression: The bar's way back stays `None`, so a tool's page has no chevron and no words for where Back goes, or it names the page shown and not the one behind.
/// Owner: app
#[test]
fn a_tools_page_names_its_way_back_after_tools() {
    use faraday_app_test::TestView;
    use faraday_kernel::{Carried, Feature};

    use crate::App;
    let view = TestView::device();
    let cx = view.ctx();
    let (mut app, _) = <App as Feature>::start(&mut Carried::empty(), &cx);
    let words = |app: &crate::DeviceApp| {
        view.showing(|v, show| {
            crate::present::frame_model(
                app,
                None,
                (None, None),
                false,
                (0, None, false, false),
                v,
                show,
            )
            .top
            .back
            .map(|b| b.phrase.as_str().to_string())
        })
    };
    assert_eq!(words(&app), None, "Home has no way back");
    for page in [
        faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
        faraday_device::Page::Keys(faraday_keys_area::Page::Bip85),
    ] {
        let _ = <App as Feature>::update(&mut app, crate::Msg::Open(Page::Device(page)), &cx);
    }
    assert_eq!(words(&app).as_deref(), Some("Back to Tools"));
}

/// Where the first tile of Tools' or Check's menu stands, from the left of the window: further
/// right beside This session than under its card.
fn first_tile_x(run: &Run) -> i32 {
    run.runtime
        .hits()
        .iter()
        .filter(|h| {
            matches!(
                h.press,
                Press::App(AppPress::Device(
                    faraday_device::Press::Tools(faraday_tools_area::Press::Catalog(_))
                        | faraday_device::Press::Checks(faraday_checks_area::Press::Check(_))
                ))
            )
        })
        .map(|h| h.rect.x)
        .min()
        .expect("a tile of the menu is drawn")
}

/// Invariant: On a wide window where Check's tile once fit under This session's card, Check and Tools both stand their tile beside the card at the pair's place, every time and whichever page was shown before.
/// Regression: Check's page standing under This session's card on a large monitor while Tools stood beside it, so the card stood at a different place on each page.
/// Owner: app
#[test]
fn tools_and_check_stand_beside_the_card_at_one_place() {
    let check = Press::App(AppPress::Open(Page::Device(faraday_device::Page::Checks(
        faraday_checks_area::Page::Check,
    ))));
    let mut run = Run::start_at(1600, 1100, 160);
    run.touch(&check);
    run.rest();
    let first = first_tile_x(&run);
    assert!(first > 400, "Check's tile stands under the card at {first}");
    for _ in 0..2 {
        home(&mut run);
        open_tools(&mut run);
        run.rest();
        assert_eq!(first_tile_x(&run), first, "Tools");
        run.touch(&check);
        run.rest();
        assert_eq!(first_tile_x(&run), first, "Check");
    }
}

/// Invariant: A flow begun from a search result ends on the page the search was on: Sign begun from Home's search is left by its first step's Back onto Home, on the phone-size window and the wide layout alike, and nothing of it is left behind Home.
/// Regression: A flow's end lands on another page than the one it was begun from (main's Sign from a Home search landed on Wallets start), or the flow's page stays on the way back.
/// Owner: app
#[test]
fn a_flow_begun_from_a_search_ends_on_the_page_it_was_begun_from() {
    // The Pi's Home draws no search row, so the phone-size window stands for the small one.
    for (w, h, dpi) in [(1080, 2400, 420), (1280, 800, 96)] {
        let mut run = Run::start_at(w, h, dpi);
        for c in "sign".chars() {
            run.input(Input::Key(Key::Char(c)));
        }
        run.rest();
        run.touch_where(|p| {
            matches!(
                p,
                Press::App(AppPress::Device(faraday_device::Press::Home(
                    faraday_home::Press::Session(faraday_present::SessionPress::Search(
                        faraday_present::SearchPress::Tool(faraday_kernel::Tool::Sign)
                    ))
                )))
            )
        });
        assert_eq!(run.page().0, "device.Signing", "{w}");
        run.input(Input::Back);
        assert_eq!(
            run.page().0,
            "home.Home",
            "the flow's Back lands where it was begun: {w}"
        );
        run.input(Input::Back);
        assert_eq!(
            run.page().0,
            "home.Home",
            "nothing of the flow is behind Home: {w}"
        );
    }
}

/// A letter key of the on-screen keyboard drawn for Check a seed's words, as its press and character.
fn words_letter(run: &Run) -> Option<(Press, char)> {
    run.runtime.hits().iter().find_map(|h| {
        let faraday_port::event::Key::Char(c) = (match &h.press {
            Press::App(AppPress::Device(faraday_device::Press::Checks(
                faraday_checks_area::Press::SeedChecks(faraday_present::FlowPress::Own(
                    SeedOwn::Key(faraday_seed_checks::Field::Words, t),
                )),
            ))) if t.by == faraday_port::event::KeyBy::Screen => t.key,
            _ => return None,
        }) else {
            return None;
        };
        c.is_alphabetic().then(|| (h.press.clone(), c))
    })
}

/// Invariant: On a wide window the bar's keyboard button brings the on-screen keyboard up over the page, its keys type into the focused field, a second press puts it away, and leaving the page puts it away.
/// Regression: No product put a keyboard button on the wide bar, or the button's state was not kept, or it outlived its page, so a wide window with no physical keyboard could not type or could not get the keyboard out of the way.
/// Owner: app
#[test]
fn the_wide_keyboard_button_brings_the_keyboard_up_and_puts_it_away() {
    let button = Press::App(AppPress::Keyboard);
    let mut run = Run::start_at(1600, 1100, 160);
    run.watch_text();
    to_seed_type(&mut run);
    assert!(
        words_letter(&run).is_none(),
        "no keyboard before the button"
    );
    run.touch(&button);
    run.rest();
    let (key, c) = words_letter(&run).expect("the keyboard is up");
    run.touch(&key);
    run.rest();
    assert!(shows(&run, &c.to_string()), "{:?}", run.texts());
    run.touch(&button);
    run.rest();
    assert!(words_letter(&run).is_none(), "a second press puts it away");
    run.touch(&button);
    run.rest();
    assert!(words_letter(&run).is_some());
    run.touch(&Press::App(AppPress::Open(Page::Device(
        faraday_device::Page::Home,
    ))));
    run.rest();
    to_seed_type(&mut run);
    assert!(words_letter(&run).is_none(), "leaving the page put it away");
}

/// Invariant: The small panel's keyboard rises by itself, and neither its bar nor its ⋮ menu presses the wide window's keyboard button: theirs shows or hides it.
/// Regression: The wide window's keyboard tool leaked onto the small panel's bar.
/// Owner: app
#[test]
fn the_small_panel_never_presses_the_wide_keyboard_button() {
    let mut run = at_seed_type();
    assert!(words_letter(&run).is_some(), "the keyboard rises by itself");
    assert!(!has(&run, &Press::App(AppPress::Keyboard)));
    run.touch(&Press::App(AppPress::More));
    run.rest();
    assert_eq!(run.sheets(), 1, "the menu is up");
    assert!(
        !has(&run, &Press::App(AppPress::Keyboard)),
        "not in the menu"
    );
}

/// A run at `size` with the text size Larger chosen on Settings by drawn presses, the ink record
/// on and Settings drawn.
fn at_larger(size: (u16, u16, u16)) -> Run {
    let mut run = Run::start_at(size.0, size.1, size.2);
    run.watch_text();
    if has(&run, &settings_row()) {
        run.touch(&settings_row());
    } else {
        run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
            faraday_home::Press::Place(faraday_home::Place::Settings),
        ))));
    }
    chose_appearance(
        &mut run,
        with_text(faraday_kernel::settings::TextSize::Larger),
    );
    run.rest();
    run
}

/// Puts what `run` shows through test 5's two checks: no text cut at its right edge and no two
/// lines over each other. `under` is the frame a sheet came up over.
fn note_larger_faults(
    run: &Run,
    screen: &str,
    under: Option<&faraday_app_test::Ink>,
    faults: &mut Vec<String>,
) {
    let ink = run.runtime.seen().ink;
    for text in faraday_app_test::ink_cut_texts(ink) {
        faults.push(format!("{screen}: {text:?} is cut off"));
    }
    for (a, b) in faraday_app_test::ink_overlapping_texts(ink, under) {
        faults.push(format!("{screen}: {a:?} is over {b:?}"));
    }
}

/// Back, or the sidebar's Home, until Home is drawn.
fn to_home(run: &mut Run) {
    let home = Press::App(AppPress::Open(Page::Device(faraday_device::Page::Home)));
    for _ in 0..6 {
        if run.page() == (faraday_home::ANCHORS[0].scope, faraday_home::ANCHORS[0].n) {
            break;
        }
        if has(run, &home) {
            run.touch(&home);
        } else {
            run.input(Input::Back);
        }
        run.rest();
    }
    assert_eq!(
        run.page(),
        (faraday_home::ANCHORS[0].scope, faraday_home::ANCHORS[0].n),
        "Home is reached"
    );
}

/// Every screen test 5 lists, walked by drawn presses at Larger on a window of `size`: the faults
/// each draws.
fn larger_screen_faults(size: (u16, u16, u16)) -> Vec<String> {
    use faraday_key_making::Press as M;
    use faraday_keygen::Press as P;
    use faraday_present::FlowPress;
    let mut faults = Vec::new();
    let wide = size.0 > 480;
    let mut run = at_larger(size);
    note_larger_faults(&run, "Settings' open card", None, &mut faults);
    // Off Home the small panel's bar has the ⋮ menu, whose last row is Power; the wide bar has
    // Power itself.
    let under = |run: &Run| run.runtime.seen().ink.cloned();
    let before = under(&run);
    press_power_off(&mut run);
    assert_eq!(run.sheets(), 1, "the Power sheet is up");
    note_larger_faults(&run, "Power sheet", before.as_ref(), &mut faults);
    run.input(Input::Back);
    run.rest();

    run.input(Input::Back);
    run.rest();
    if run.page() == settings_page() {
        note_larger_faults(&run, "Settings", None, &mut faults);
    }

    to_home(&mut run);
    note_larger_faults(&run, "Home", None, &mut faults);

    // The compact Home has a Guide row; the wide window reaches a guide page through the one
    // search, as a person does.
    if wide {
        use faraday_present::SearchPress as S;
        open_tools(&mut run);
        type_words(&mut run, "lock");
        let word = results(&run)
            .into_iter()
            .find(|p| matches!(search_of(p), Some(S::Word(_))))
            .expect("a guide word is among the results");
        let before = under(&run);
        run.touch(&word);
        run.rest();
        // A window too narrow for the pane holds the guide as the strip at the foot, which the
        // person opens whole.
        let expand = |p: &Press| {
            matches!(
                p,
                Press::App(AppPress::Device(faraday_device::Press::Guide(
                    faraday_guide_sheet::Press::Expand
                )))
            )
        };
        if run.draws_where(expand) {
            run.touch_where(expand);
            run.rest();
        }
        assert_eq!(run.sheets(), 1, "the guide is up");
        note_larger_faults(&run, "Learn page", before.as_ref(), &mut faults);
    } else {
        let guide = Press::App(AppPress::Device(faraday_device::Press::Home(
            faraday_home::Press::Guide,
        )));
        let before = under(&run);
        run.scroll_to(&guide);
        run.touch(&guide);
        run.rest();
        assert_eq!(run.sheets(), 1, "the guide is up");
        note_larger_faults(&run, "Learn page", before.as_ref(), &mut faults);
    }
    run.input(Input::Back);
    run.rest();
    // The search keeps its words across pages and would filter Tools' tiles.
    if let Some(clear) = run
        .runtime
        .hits()
        .iter()
        .map(|h| h.press.clone())
        .find(|p| matches!(search_of(p), Some(faraday_present::SearchPress::Clear)))
    {
        run.touch(&clear);
    }
    to_home(&mut run);

    open_keys_page(&mut run, faraday_kernel::Tool::NewKey);
    run.rest();
    note_larger_faults(&run, "New key's first step", None, &mut faults);
    run.touch_where(keys_press(|k| {
        matches!(k, KeysPress::KeyGen(FlowPress::Own(P::Start(0))))
    }));
    run.rest();
    note_larger_faults(&run, "New key's length step", None, &mut faults);
    run.touch_where(keys_press(|k| {
        matches!(
            k,
            KeysPress::KeyGen(FlowPress::Own(P::Making(M::Words(12))))
        )
    }));
    run.rest();
    note_larger_faults(&run, "New key's way step", None, &mut faults);
    to_home(&mut run);

    to_seed_type(&mut run);
    note_larger_faults(&run, "Word entry", None, &mut faults);
    faults
}

/// Invariant: At Larger on the small panel, Home, Settings, New key's first steps, word entry, the Power sheet and the guide draw no text cut at its right edge and no two lines of text over each other.
/// Regression: A label, a row or a step's text is laid out at Standard's width, so at Larger it runs off its clip or lands on the line beside it.
/// Owner: app
#[test]
fn nothing_is_cut_or_overlapped_at_larger_on_the_small_panel() {
    let faults = larger_screen_faults((240, 320, 143));
    assert!(faults.is_empty(), "{faults:#?}");
}

/// Invariant: At Larger on a 1280 by 800 window, Home, Settings, New key's first steps, word entry, the Power sheet and the guide draw no text cut at its right edge and no two lines of text over each other.
/// Regression: A label, a row or a step's text is laid out at Standard's width, so at Larger it runs off its clip or lands on the line beside it.
/// Owner: app
#[test]
fn nothing_is_cut_or_overlapped_at_larger_on_the_wide_window() {
    let faults = larger_screen_faults((1280, 800, 160));
    assert!(faults.is_empty(), "{faults:#?}");
}

/// Invariant: At Larger on 240 by 320, every letter key of word entry's keyboard is drawn whole (none cut by the screen's edge or foot), and a press on it types its letter.
/// Regression: At Larger the keyboard's rows grow past the foot of the screen or a key falls outside its width, so a letter cannot be pressed.
/// Owner: app
#[test]
fn word_entrys_keys_are_all_on_the_screen_at_larger_and_type() {
    use faraday_port::event::{Key, KeyBy};
    use faraday_seed_checks::Field;
    let mut run = at_larger((240, 320, 143));
    to_home(&mut run);
    to_seed_type(&mut run);
    // The frame stores each hit cut to its clip, so a key past the screen's edge or foot comes
    // out smaller than the others: none reaches the screen's edge, and each is as tall as its row and as wide as the
    // widest of its row to within the two pixels its width is shared out in.
    let keys: Vec<_> = run
        .runtime
        .hits()
        .iter()
        .filter_map(|h| match &h.press {
            Press::App(AppPress::Device(faraday_device::Press::Checks(
                faraday_checks_area::Press::SeedChecks(faraday_present::FlowPress::Own(
                    SeedOwn::Key(Field::Words, t),
                )),
            ))) if t.by == KeyBy::Screen
                && matches!(t.key, Key::Char(c) if c.is_ascii_lowercase()) =>
            {
                Some(h.rect)
            }
            _ => None,
        })
        .collect();
    assert!(
        keys.len() >= 26,
        "every letter key is drawn: {}",
        keys.len()
    );
    for k in &keys {
        // A key cut by the screen ends on its edge: the keyboard keeps a margin inside it.
        assert!(
            k.x > 0 && k.y > 0 && k.x + k.w < 240 && k.y + k.h < 320,
            "a key reaches the edge of the screen at {k:?}"
        );
        let row: Vec<_> = keys.iter().filter(|o| o.y == k.y).collect();
        assert!(
            row.iter().all(|o| o.h == k.h),
            "a key is cut short in the row at {k:?}"
        );
        let widest = row.iter().map(|o| o.w).max().unwrap_or(0);
        assert!(k.w + 2 >= widest, "a key is cut narrow in the row at {k:?}");
    }
    for c in 'a'..='z' {
        // One letter at a time: a second one would dim the keys that continue no word.
        let typed = c.to_string();
        run.touch_where(seed_press(
            move |p| matches!(p, SeedOwn::Key(Field::Words, t) if t.by == KeyBy::Screen && t.key == Key::Char(c)),
        ));
        run.rest();
        assert!(shows(&run, &typed), "{c}: {:?}", run.texts());
        run.input(Input::Key(Key::Backspace));
        run.rest();
    }
}

/// Invariant: A drag across the words typed in the one search selects from where it began to where it is, and the next character typed replaces what it went over.
/// Regression: A drag on a field only panned the page, so nothing was selected and a character typed went in at the caret beside what the person meant to replace (TEXT-CURSOR).
/// Owner: app
#[test]
fn a_drag_across_the_search_words_selects_them() {
    use faraday_port::event::TouchPhase;
    let mut run = Run::start_at(1280, 800, 96);
    run.watch_text();
    type_words(&mut run, "abcdef");
    run.rest();
    let (x, y, w, h) = faraday_app_test::ink_text_rect(run.runtime.seen().ink, "abcdef")
        .unwrap_or_else(|| panic!("the field draws abcdef: {:?}", run.texts()));
    // From between a and b to between d and e: one sixth to four sixths along six characters.
    let point = |sixths: i32| faraday_port::values::Point {
        x: x + w * sixths / 6,
        y: y + h / 2,
    };
    run.input(Input::Touch {
        at: point(1),
        phase: TouchPhase::Down,
    });
    for step in 1..=6 {
        run.input(Input::Touch {
            at: faraday_port::values::Point {
                x: point(1).x + (point(4).x - point(1).x) * step / 6,
                y: point(1).y,
            },
            phase: TouchPhase::Move,
        });
    }
    run.input(Input::Touch {
        at: point(4),
        phase: TouchPhase::Up,
    });
    run.rest();
    run.input(Input::Key(faraday_port::event::Key::Char('x')));
    run.rest();
    assert!(run.texts().iter().any(|t| t == "axef"), "{:?}", run.texts());
}

/// Invariant: On a wide window the keyboard the bar's button brought up stands over the page's foot, and the field typing goes to, low on the page, is brought above it with the keyboard's clear to spare; a scroll the person makes after is not undone.
/// Regression: The follow took the region's view, which on the wide window runs under the keyboard, so a field low on the page stayed hidden under it.
/// Owner: app
#[test]
fn the_wide_keyboard_keeps_the_field_it_types_into_above_it() {
    let path = seed_press(|p| matches!(p, SeedOwn::PathField));
    let field = |run: &Run| {
        run.runtime
            .hits()
            .iter()
            .find(|h| path(&h.press))
            .map(|h| h.rect)
    };
    // 160 dpi: a unit is a pixel, so the 16-unit clear is 16 pixels.
    let clear = 16;
    let mut run = Run::start_at(1600, 700, 160);
    run.watch_text();
    to_seed_type(&mut run);
    for w in SEED_WORDS.split(' ') {
        keys_of(&mut run, w);
        run.input(Input::Key(faraday_port::event::Key::Enter));
    }
    run.rest();
    run.bring_where(seed_continue());
    run.rest();
    run.bring_where(seed_press(|p| matches!(p, SeedOwn::AddPass)));
    run.rest();
    keys_of(&mut run, "hunter2");
    run.bring_where(seed_press(|p| {
        matches!(p, SeedOwn::Pass(faraday_pass_field::Press::Eye))
    }));
    run.rest();
    run.bring_where(seed_press(|p| {
        matches!(
            p,
            SeedOwn::Pass(faraday_pass_field::Press::Box(
                faraday_pass_field::Which::Again
            ))
        )
    }));
    keys_of(&mut run, "hunter2");
    run.bring_where(seed_continue());
    run.rest();
    run.bring_where(seed_press(|p| matches!(p, SeedOwn::Other)));
    run.rest();
    run.bring_where(&path);
    let low = field(&run).expect("the path field is drawn");
    run.touch(&Press::App(AppPress::Keyboard));
    for _ in 0..30 {
        run.rest();
    }
    let top = run
        .runtime
        .hits()
        .iter()
        .filter(|h| words_letter_press(&h.press).is_some())
        .map(|h| h.rect.y)
        .min()
        .expect("the keyboard is up");
    assert!(
        low.y + low.h > top,
        "{low:?} stood under the keyboard at {top}"
    );
    let shown = field(&run).expect("the path field is drawn");
    assert!(
        shown.y + shown.h + clear <= top,
        "{shown:?} is above the keyboard at {top}"
    );
    for _ in 0..10 {
        run.input(Input::Wheel {
            at: run.over_the_page(800, 300),
            dx: 0,
            dy: -40,
        });
    }
    for _ in 0..30 {
        run.rest();
    }
    assert!(
        field(&run).is_none_or(|r| r.y > shown.y),
        "the page went back to the field"
    );
}

fn words_letter_press(p: &Press) -> Option<()> {
    matches!(
        p,
        Press::App(AppPress::Device(faraday_device::Press::Checks(
            faraday_checks_area::Press::SeedChecks(faraday_present::FlowPress::Own(SeedOwn::Key(
                _,
                _
            ))),
        )))
    )
    .then_some(())
}

/// The adapter tells what was plugged in at start: one device, named `Gadget`.
fn boot_told(run: &mut Run) {
    run.fixtures
        .input(&[Scripted::BootUsb(vec![faraday_text::Text::of("Gadget")])]);
    run.settle();
    run.rest();
}

/// The list of what was plugged in at start is drawn.
fn boot_list_drawn(run: &Run) -> bool {
    run.texts().iter().any(|t| t.contains("Gadget"))
}

/// The Power sheet up over Settings, the list of what was plugged in at start told over it.
fn boot_list_over_a_sheet() -> Run {
    let mut run = at_settings();
    run.watch_text();
    run.touch(&Press::App(AppPress::More));
    run.touch(&Press::App(AppPress::Power));
    assert_eq!(run.sheets(), 1);
    boot_told(&mut run);
    assert!(
        boot_list_drawn(&run),
        "the list is drawn: {:?}",
        run.texts()
    );
    run
}

/// Invariant: After a power-on, the list of what was plugged in at start is drawn over the page and stays until 10 s have passed, then goes.
/// Regression: The list was a 4 s note, or never shown on the device, or never went.
/// Owner: app
#[test]
fn the_start_up_list_is_drawn_and_goes_after_ten_seconds() {
    let mut run = Run::start();
    run.watch_text();
    boot_told(&mut run);
    assert!(
        boot_list_drawn(&run),
        "the list is drawn: {:?}",
        run.texts()
    );
    // A note's time passes: the list stays.
    run.fixtures.advance(9_000);
    run.settle();
    run.rest();
    assert!(boot_list_drawn(&run), "the list stays: {:?}", run.texts());
    run.fixtures.advance(1_000);
    run.settle();
    run.rest();
    assert!(
        !boot_list_drawn(&run),
        "the list is gone: {:?}",
        run.texts()
    );
}

/// Invariant: Escape over a sheet takes the list of what was plugged in at start away first and leaves the sheet; a second Escape closes the sheet.
/// Regression: Escape closed the sheet under the list, and the list stayed up over the page.
/// Owner: app
#[test]
fn escape_takes_the_start_up_list_before_the_sheet() {
    let mut run = boot_list_over_a_sheet();
    run.input(Input::Key(Key::Escape));
    run.rest();
    assert!(
        !boot_list_drawn(&run),
        "the list is gone: {:?}",
        run.texts()
    );
    assert_eq!(run.sheets(), 1);
    run.input(Input::Key(Key::Escape));
    assert_eq!(run.sheets(), 0);
}

/// Invariant: Back over a sheet takes the list of what was plugged in at start away first and leaves the sheet, as Escape does.
/// Regression: Back and Escape did different things over the list.
/// Owner: app
#[test]
fn back_takes_the_start_up_list_before_the_sheet() {
    let mut run = boot_list_over_a_sheet();
    run.input(Input::Back);
    run.rest();
    assert!(
        !boot_list_drawn(&run),
        "the list is gone: {:?}",
        run.texts()
    );
    assert_eq!(run.sheets(), 1);
}

/// Invariant: The × of the list of what was plugged in at start takes it away and leaves the sheet under it.
/// Regression: The list had no × a person could press.
/// Owner: app
#[test]
fn the_start_up_lists_x_takes_it_away() {
    let mut run = boot_list_over_a_sheet();
    run.touch(&Press::App(AppPress::Device(
        faraday_device::Press::Devices(faraday_devices::Press::CloseBootList),
    )));
    run.rest();
    assert!(
        !boot_list_drawn(&run),
        "the list is gone: {:?}",
        run.texts()
    );
    assert_eq!(run.sheets(), 1);
}

/// Invariant: Started after a lock, the device shows nothing for the list of what was plugged in at start, though the adapter tells it again.
/// Regression: The list came back after every lock.
/// Owner: app
#[test]
fn after_a_lock_the_start_up_list_is_not_shown() {
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(480, 640, 286);
    fixtures.carrying(faraday_port::storage::Carry {
        inbox: Vec::new(),
        outbox: Vec::new(),
        kept: Vec::new(),
    });
    let mut run = Run::start_with(fixtures, 480, 640);
    run.watch_text();
    boot_told(&mut run);
    assert!(
        !boot_list_drawn(&run),
        "the list is drawn: {:?}",
        run.texts()
    );
}

/// "Remove the stick to keep working" is drawn.
fn in_the_way_drawn(run: &Run) -> bool {
    let line = faraday_text::Text::fill(
        faraday_strings::EN.notices_remove_medium,
        &[faraday_strings::EN.medium_stick_inline],
    );
    run.texts().iter().any(|t| t == line.as_str())
}

/// Invariant: With a key in the session, a stick put in brings the Lock sheet and no warning; once the sheet is cancelled, "Remove the stick to keep working" is drawn, and it goes as soon as the stick is pulled.
/// Regression: Nothing told the person why keys and secrets waited while a stick was in, or the warning stayed after the stick was out.
/// Owner: app
#[test]
fn remove_the_stick_shows_while_a_stick_is_in_the_way() {
    let kit = Kit::with_an_empty_stick();
    let stick = faraday_port::storage::StickId(faraday_text::Text::of("stick"));
    let mut run = Run::start_kit(&kit.0, 480, 640, 286);
    run.fixtures.input(&[Scripted::Stick(stick.clone(), false)]);
    run.settle();
    let mut run = key_typed_on(run, ORDINARY);
    run.watch_text();
    assert!(!in_the_way_drawn(&run), "no stick: {:?}", run.texts());
    run.fixtures.input(&[Scripted::Stick(stick.clone(), true)]);
    run.settle();
    run.rest();
    assert_eq!(run.sheets(), 1);
    assert!(
        !in_the_way_drawn(&run),
        "the Lock sheet is up: {:?}",
        run.texts()
    );
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Power(
        faraday_power::Press::Away,
    ))));
    run.rest();
    assert_eq!(run.sheets(), 0);
    assert!(
        in_the_way_drawn(&run),
        "the warning is drawn: {:?}",
        run.texts()
    );
    run.fixtures.input(&[Scripted::Stick(stick, false)]);
    run.settle();
    run.rest();
    assert!(
        !in_the_way_drawn(&run),
        "the stick is out: {:?}",
        run.texts()
    );
}

/// Lightning node key's passphrase on the small panel, its eye open or shut, with `typed` typed
/// in it by the hardware keys.
fn at_lightning_passphrase(eye: bool, typed: &str) -> Run {
    let mut run = Run::start();
    run.watch_text();
    tools_tile(&mut run, faraday_kernel::Tool::LightningNode);
    run.bring_where(lightning_press(|p| {
        matches!(
            p,
            faraday_present::FlowPress::Own(faraday_lightning::LightningPress::Pick(
                faraday_lightning::NodeSource::CoreLightning
            ))
        )
    }));
    run.rest();
    let mut presses = vec![faraday_pass_field::Press::Box(
        faraday_pass_field::Which::First,
    )];
    if eye {
        presses.insert(0, faraday_pass_field::Press::Eye);
    }
    for press in presses {
        run.bring_where(lightning_press(move |p| {
            matches!(
                p,
                faraday_present::FlowPress::Own(faraday_lightning::LightningPress::Pass(q))
                    if *q == press
            )
        }));
        run.rest();
    }
    keys_of(&mut run, typed);
    run
}

/// Where the last frame drew `shown`, `of` parts of the way along its `parts` characters, in the
/// middle of its line.
fn along(run: &Run, shown: &str, of: i32, parts: i32) -> faraday_port::values::Point {
    let (x, y, w, h) = faraday_app_test::ink_text_rect(run.runtime.seen().ink, shown)
        .unwrap_or_else(|| panic!("the field draws {shown}: {:?}", run.texts()));
    faraday_port::values::Point {
        x: x + w * of / parts,
        y: y + h / 2,
    }
}

fn press_at(run: &mut Run, at: faraday_port::values::Point) {
    run.fixtures.input(&[Scripted::Touch(at)]);
    run.settle();
}

/// Invariant: A press on a passphrase puts its caret between the two characters nearest where it landed, its characters shown or behind their dots, and the next character typed goes in there.
/// Regression: A press on the passphrase field only gave it the typing, so a character went in at the end, not where the person pressed (TEXT-CURSOR).
/// Owner: app
#[test]
fn a_press_on_a_passphrase_puts_the_caret_where_it_landed_shown_or_masked() {
    let mut run = at_lightning_passphrase(true, "pw12");
    let at = along(&run, "pw12", 2, 4);
    press_at(&mut run, at);
    keys_of(&mut run, "x");
    assert!(shows(&run, "pwx12"), "{:?}", run.texts());

    let mut run = at_lightning_passphrase(false, "pw12");
    let at = along(&run, "\u{2022}\u{2022}\u{2022}\u{2022}", 2, 4);
    press_at(&mut run, at);
    keys_of(&mut run, "x");
    run.bring_where(lightning_press(|p| {
        matches!(
            p,
            faraday_present::FlowPress::Own(faraday_lightning::LightningPress::Pass(
                faraday_pass_field::Press::Eye
            ))
        )
    }));
    run.rest();
    assert!(shows(&run, "pwx12"), "{:?}", run.texts());
}

/// Invariant: A drag across a passphrase's characters selects what it went over and a double press selects all of it; the next character typed replaces what is selected.
/// Regression: A drag or a double press on the passphrase field selected nothing, so a character went in beside what the person meant to replace.
/// Owner: app
#[test]
fn a_drag_or_a_double_press_on_a_passphrase_selects_and_a_character_replaces_it() {
    use faraday_port::event::TouchPhase;
    let mut run = at_lightning_passphrase(true, "pw12");
    let (from, to) = (along(&run, "pw12", 1, 4), along(&run, "pw12", 3, 4));
    run.input(Input::Touch {
        at: from,
        phase: TouchPhase::Down,
    });
    for step in 1..=6 {
        run.input(Input::Touch {
            at: faraday_port::values::Point {
                x: from.x + (to.x - from.x) * step / 6,
                y: from.y,
            },
            phase: TouchPhase::Move,
        });
    }
    run.input(Input::Touch {
        at: to,
        phase: TouchPhase::Up,
    });
    run.rest();
    keys_of(&mut run, "z");
    assert!(shows(&run, "pz2"), "{:?}", run.texts());

    let at = along(&run, "pz2", 1, 3);
    press_at(&mut run, at);
    press_at(&mut run, at);
    keys_of(&mut run, "q7");
    assert!(shows(&run, "q7"), "{:?}", run.texts());
}

/// Invariant: Left, Home and End move a passphrase's caret, and a character, Delete and Backspace change it there.
/// Regression: The passphrase field only appended and took off its last character: Left, Home, End and Delete did nothing.
/// Owner: app
#[test]
fn the_caret_keys_edit_a_passphrase_where_the_caret_is() {
    use faraday_port::event::Key;
    let mut run = at_lightning_passphrase(true, "pw12");
    key(&mut run, Key::Left);
    key(&mut run, Key::Left);
    keys_of(&mut run, "x");
    assert!(shows(&run, "pwx12"), "{:?}", run.texts());
    key(&mut run, Key::Home);
    key(&mut run, Key::Delete);
    assert!(shows(&run, "wx12"), "{:?}", run.texts());
    key(&mut run, Key::End);
    key(&mut run, Key::Backspace);
    assert!(shows(&run, "wx1"), "{:?}", run.texts());
}

/// Invariant: On Unlock, whose passphrase has no key route of its own, a press among its dots puts the caret there and the character typed goes in there, so the passphrase mended in the middle opens the vault.
/// Regression: A press on a passphrase with no key route placed nothing, so a letter missed in the middle went in at the end and the vault stayed shut.
/// Owner: app
#[test]
fn a_passphrase_mended_in_the_middle_on_unlock_opens_the_vault() {
    let mut run = at_vaults();
    run.watch_text();
    open_the_vault(&mut run);
    run.typed("test vaut");
    run.rest();
    let at = along(&run, &"\u{2022}".repeat(9), 8, 9);
    press_at(&mut run, at);
    run.typed("l");
    run.touch_where(|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    let contents = faraday_vaults::ANCHORS[2];
    assert_eq!(run.page(), (contents.scope, contents.n));
}

/// Invariant: On Unlock a character typed at a caret placed after a character of more than one byte goes in between the characters either side, and one taken off there takes that character whole, so the passphrase mended so opens the vault.
/// Regression: A splice that counted the caret in bytes cut a character of more than one byte in two, so the passphrase was mangled (or the app stopped) and the vault stayed shut.
/// Owner: app
#[test]
fn a_passphrase_mended_after_a_wide_character_on_unlock_opens_the_vault() {
    let mut run = at_vaults();
    run.watch_text();
    open_the_vault(&mut run);
    run.typed("\u{e9}test vaut");
    run.rest();
    let at = along(&run, &"\u{2022}".repeat(10), 9, 10);
    press_at(&mut run, at);
    run.typed("l");
    run.rest();
    let at = along(&run, &"\u{2022}".repeat(11), 1, 11);
    press_at(&mut run, at);
    key(&mut run, faraday_port::event::Key::Backspace);
    run.touch_where(|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    let contents = faraday_vaults::ANCHORS[2];
    assert_eq!(run.page(), (contents.scope, contents.n));
}

/// Invariant: On the Pi's panel a press on a passphrase places its caret and a key of the drawn keyboard types there.
/// Regression: The drawn keyboard's key went in at the passphrase's end wherever the person had pressed.
/// Owner: app
#[test]
fn a_drawn_key_types_at_the_caret_placed_in_a_passphrase_on_the_pi() {
    let mut run = at_lightning_passphrase(true, "pw12");
    let at = along(&run, "pw12", 2, 4);
    press_at(&mut run, at);
    run.rest();
    run.touch_where(lightning_press(|p| {
        matches!(
            p,
            faraday_present::FlowPress::Own(faraday_lightning::LightningPress::PassKey(t))
                if t.by == faraday_port::event::KeyBy::Screen
                    && t.key == faraday_port::event::Key::Char('x')
        )
    }));
    run.rest();
    assert!(shows(&run, "pwx12"), "{:?}", run.texts());
}

/// The session press a drawn hit of Home's page makes, where it is one (a row of the compact box).
fn home_session(press: &Press) -> Option<&faraday_present::SessionPress> {
    match press {
        Press::App(AppPress::Device(faraday_device::Press::Home(
            faraday_home::Press::Session(s),
        ))) => Some(s),
        _ => None,
    }
}

/// Back on Home, from wherever the run stands.
fn on_home(run: &mut Run) {
    run.touch(&Press::App(AppPress::Open(Page::Device(
        faraday_device::Page::Home,
    ))));
}

/// Invariant: The Pi's Home with a key loaded draws the box of what is loaded, and pressing its loose key's Make a wallet opens Make a new wallet; with nothing loaded no box is drawn and the lead opens Make a new wallet.
/// Regression: The compact box left unfilled (nothing drew the keys on the small panel), or its Make a wallet pressing nothing, or the box drawn empty over a bare session.
/// Owner: app
#[test]
fn the_pis_home_draws_the_box_for_a_loaded_key_and_its_make_a_wallet_opens_the_flow() {
    use faraday_present::SessionPress as S;
    let bare = Run::start();
    let box_row = |p: &Press| home_session(p).is_some_and(|s| !matches!(s, S::Search(_)));
    assert!(!bare.draws_where(box_row), "a box over nothing");
    let mut bare = bare;
    bare.touch(&home_press(faraday_home::Press::Make));
    assert!(
        in_make_a_wallet(&mut bare),
        "the lead opens Make a new wallet"
    );

    let mut run = with_the_key_loaded();
    on_home(&mut run);
    assert!(run.draws_where(|p| matches!(home_session(p), Some(S::AllKeys))));
    run.touch_where(|p| matches!(home_session(p), Some(S::MakeWallet(_))));
    assert!(
        in_make_a_wallet(&mut run),
        "the key's Make a wallet opens the flow"
    );
}

/// Invariant: The Pi's Home ends in Power off, which opens the Power sheet, and Lock stands beside it only while something is held, which locks at once when only a key is held.
/// Regression: Lock drawn with nothing to lock, Lock or Power off pressing nothing, or the foot left to the bar's menu that Home has none of.
/// Owner: app
#[test]
fn the_pis_home_foot_has_power_off_and_lock_only_while_something_is_held() {
    let lock = home_press(faraday_home::Press::Lock);
    let power = home_press(faraday_home::Press::PowerOff);
    let mut empty = Run::start();
    empty.scroll_to(&power);
    assert!(!has(&empty, &lock), "Lock with nothing held");
    empty.touch(&power);
    assert!(empty.sheets() > 0, "Power off opens its sheet");

    let mut held = with_the_key_loaded();
    on_home(&mut held);
    held.scroll_to(&lock);
    assert!(has(&held, &lock), "Lock while a key is held");
    held.touch(&lock);
    // A held key alone is not asked about: Lock locks at once and Home is left.
    assert_ne!(held.page().0, "home.Home", "Lock locks");
}

/// Invariant: The Pi's Backups tile stands once a wallet is known and not before, and opens the backups list.
/// Regression: Backups drawn with no wallet, or its tile pressing nothing.
/// Owner: app
#[test]
fn the_pis_backups_tile_stands_with_a_wallet_and_opens_the_backups_list() {
    let backups = home_press(faraday_home::Press::Place(faraday_home::Place::Backups));
    assert!(!has(&Run::start(), &backups), "Backups before any wallet");
    let mut run = with_a_wallet_and_its_psbt_in_the_inbox();
    on_home(&mut run);
    run.touch(&backups);
    let list = faraday_device::anchor(faraday_device::Page::Wallets(
        faraday_wallets_area::Page::Backups,
    ));
    assert_eq!(run.page(), (list.scope, list.n));
}

/// Invariant: Vaults on the Pi's Home says how many vault files are locked, and Home's tile still opens the vault list.
/// Regression: The Vaults tile saying nothing of a locked vault file in the Inbox.
/// Owner: app
#[test]
fn the_pis_vaults_tile_counts_a_locked_vault_file() {
    let file = faraday_testkit::test_vault().unwrap_or_default();
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(480, 640, 286);
    fixtures.carrying(faraday_port::storage::Carry {
        inbox: vec![(
            faraday_text::Text::of("vault.kdbx"),
            faraday_port::bytes::Bytes::new(file),
        )],
        outbox: Vec::new(),
        kept: Vec::new(),
    });
    let mut run = Run::start_with(fixtures, 480, 640);
    run.watch_text();
    run.rest();
    assert!(
        run.texts().iter().any(|t| t == "1 locked"),
        "Vaults' row reads how many are locked: {:?}",
        run.texts()
    );
}

/// Invariant: The mainnet device draws no mode pill in Home's head: it stands only off mainnet.
/// Regression: The pill drawn always, so Mainnet reads as a mode that is not the usual one.
/// Owner: app
#[test]
fn the_pis_head_has_no_mode_pill_on_mainnet() {
    let pill = Press::App(AppPress::ModeMenu);
    assert!(!has(&Run::start(), &pill));
}

/// Invariant: The phone's Home with nothing loaded stacks the first actions under its search, each opening its flow; with a key loaded they are gone and the box of what is loaded stands in their place.
/// Regression: The phone's Home taking the wide Home's blank page, or its first actions drawn over a loaded session.
/// Owner: app
#[test]
fn the_phones_home_stacks_the_first_actions_and_gives_way_to_the_box() {
    use faraday_present::SessionPress as S;
    let phone = || Run::start_at(1080, 2400, 420);
    let make = home_press(faraday_home::Press::Make);
    let restore = home_press(faraday_home::Press::Restore);
    let bare = phone();
    assert!(has(&bare, &make) && has(&bare, &restore));
    let home = bare.page();
    let mut restoring = phone();
    restoring.touch(&restore);
    assert_ne!(restoring.page(), home, "Restore opens its flow");
    let mut making = phone();
    making.touch(&make);
    assert!(
        in_make_a_wallet(&mut making),
        "Make a new wallet opens its flow"
    );

    let mut loaded = Run::start_at(1080, 2400, 420);
    loaded = key_typed_on(loaded, ORDINARY);
    on_home(&mut loaded);
    assert!(!has(&loaded, &make), "first actions over a loaded key");
    assert!(loaded.draws_where(|p| matches!(home_session(p), Some(S::AllKeys))));
}
