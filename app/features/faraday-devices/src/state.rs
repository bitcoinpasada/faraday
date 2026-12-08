use faraday_kernel::{AtLock, Gate};
use faraday_text::Text;

use crate::check::DeviceCheck;
use crate::inputs::Inputs;

/// The device check and the held-back inputs. A lock wipes the held devices' codes, places and
/// what they typed; the counts carry.
#[derive(AtLock)]
pub struct State {
    #[lock(public)]
    check: DeviceCheck,
    /// The devices held back; their codes are secret.
    #[lock(kept)]
    inputs: Inputs,
    /// The Devices sheet is up.
    #[lock(public)]
    devices_up: bool,
    /// The New input sheet is up.
    #[lock(public)]
    input_up: bool,
    /// The press that waits for the check: one slot, a second replaces the first.
    #[lock(public)]
    waiting: Option<Gate>,
    /// The pointer whose targets the adapter's arrow aims at.
    #[lock(public)]
    aimed: Option<u32>,
    /// The sheet's target block was wholly on show and held the room the count assumed, as it
    /// last answered (`Msg::Room`); `true` until it answers. The block chooses its own lines in
    /// the frame it draws, so this moves nothing on the sheet.
    #[lock(public)]
    room_fits: bool,
    /// The last frame drew a target of the device whose sheet shows.
    #[lock(public)]
    target_drawn: bool,
    /// The device the New input sheet shows: the two layout answers above are its own, and go
    /// back to none told when it shows another.
    #[lock(public)]
    sheet_for: Option<u32>,
    /// Devices whose draw is on its way.
    #[lock(public)]
    asked: Vec<u32>,
    /// What was plugged in at a power-on, and when it was told: a notice that stays until its
    /// × or `BOOT_LIST_MS` has passed.
    #[lock(public)]
    boot: Option<(Vec<Text>, u64)>,
    /// The pointer whose Enter line shows, and when the line was drawn or a trusted key last
    /// came: Enter lets it in only [`crate::ENTER_QUIET_MS`] after.
    #[lock(public)]
    enter_since: Option<(u32, u64)>,
    /// The New input sheet is the top sheet of the frame's stack, as the product last told
    /// (`Msg::OnTop`): the Enter line's wait runs only while it is.
    #[lock(public)]
    on_top: bool,
}

impl State {
    pub(crate) fn new(check: DeviceCheck, inputs: Inputs) -> State {
        State {
            check,
            inputs,
            devices_up: false,
            input_up: false,
            waiting: None,
            aimed: None,
            room_fits: true,
            target_drawn: false,
            sheet_for: None,
            asked: Vec::new(),
            boot: None,
            enter_since: None,
            on_top: false,
        }
    }

    /// The device check.
    #[must_use]
    pub fn check(&self) -> &DeviceCheck {
        &self.check
    }

    pub(crate) fn check_mut(&mut self) -> &mut DeviceCheck {
        &mut self.check
    }

    /// The input devices area.
    #[must_use]
    pub fn inputs(&self) -> &Inputs {
        &self.inputs
    }

    pub(crate) fn inputs_mut(&mut self) -> &mut Inputs {
        &mut self.inputs
    }

    /// The Devices sheet is up.
    #[must_use]
    pub fn devices_up(&self) -> bool {
        self.devices_up
    }

    pub(crate) fn set_devices_up(&mut self, on: bool) {
        self.devices_up = on;
    }

    /// The New input sheet is up.
    #[must_use]
    pub fn input_up(&self) -> bool {
        self.input_up
    }

    pub(crate) fn set_input_up(&mut self, on: bool) {
        self.input_up = on;
    }

    /// The press that waits for the check.
    #[must_use]
    pub fn waiting(&self) -> Option<Gate> {
        self.waiting
    }

    pub(crate) fn wait(&mut self, gate: Option<Gate>) {
        self.waiting = gate;
    }

    pub(crate) fn aimed(&self) -> Option<u32> {
        self.aimed
    }

    pub(crate) fn aim(&mut self, id: Option<u32>) {
        self.aimed = id;
    }

    /// The room the sheet has for its target holds the room the count assumed.
    #[must_use]
    pub fn room_fits(&self) -> bool {
        self.room_fits
    }

    pub(crate) fn set_room_fits(&mut self, on: bool) {
        self.room_fits = on;
    }

    /// The last frame drew a target of the device whose sheet shows.
    #[must_use]
    pub fn target_drawn(&self) -> bool {
        self.target_drawn
    }

    pub(crate) fn set_target_drawn(&mut self, on: bool) {
        self.target_drawn = on;
    }

    /// The New input sheet shows device `id` (or none): where that is another device than it
    /// showed, the layout answers were another's and go back to none told (no target drawn)
    /// until its own come.
    pub(crate) fn sheet_shows(&mut self, id: Option<u32>) {
        if self.sheet_for != id {
            self.sheet_for = id;
            self.room_fits = true;
            self.target_drawn = false;
        }
    }

    /// Whether a draw for device `id` is on its way.
    pub(crate) fn is_asked(&self, id: u32) -> bool {
        self.asked.contains(&id)
    }

    /// What was plugged in at a power-on, while its notice stays.
    #[must_use]
    pub fn boot(&self) -> Option<&[Text]> {
        self.boot.as_ref().map(|(names, _)| names.as_slice())
    }

    /// Keeps the list told at `now_ms`; `None` drops it.
    pub(crate) fn set_boot(&mut self, boot: Option<(Vec<Text>, u64)>) {
        self.boot = boot;
    }

    /// When the list kept was told.
    pub(crate) fn boot_since(&self) -> Option<u64> {
        self.boot.as_ref().map(|(_, since)| *since)
    }

    pub(crate) fn ask(&mut self, id: u32, on: bool) {
        self.asked.retain(|a| *a != id);
        if on {
            self.asked.push(id);
        }
    }

    /// Whether the New input sheet is the top sheet, as the product last told.
    #[must_use]
    pub fn on_top(&self) -> bool {
        self.on_top
    }

    pub(crate) fn set_on_top(&mut self, on: bool) {
        self.on_top = on;
    }

    /// The Enter line of the device whose sheet shows was drawn at `now` with the sheet on top: its
    /// wait starts, unless it is already that device's; with no Enter line, or another sheet over
    /// it, it ends.
    pub(crate) fn enter_drawn(&mut self, now: u64) {
        let id = (self.on_top && self.inputs.enter_lets_in())
            .then(|| self.inputs.shown().map(|d| d.id))
            .flatten();
        self.enter_since = match id {
            Some(id) if self.enter_since.is_some_and(|(at, _)| at == id) => self.enter_since,
            Some(id) => Some((id, now)),
            None => None,
        };
    }

    /// A trusted key came at `now` while the Enter line showed, the key before it (whoever took
    /// it) at `prev_key`: whether the line had shown on top and the keyboard been quiet
    /// [`crate::ENTER_QUIET_MS`] since both; the wait starts again. `None` with no line.
    pub(crate) fn enter_key(&mut self, now: u64, prev_key: u64) -> Option<(u32, bool)> {
        let id = self.inputs.shown().map(|d| d.id)?;
        if !self.inputs.enter_lets_in() {
            return None;
        }
        match self.enter_since.as_mut() {
            Some((at, since)) if *at == id => {
                let quiet = now.saturating_sub((*since).max(prev_key)) >= crate::ENTER_QUIET_MS;
                *since = now;
                Some((id, quiet))
            }
            _ => None,
        }
    }
}
