use faraday_kernel::{
    Allow, CancelOffer, Carried, Ctx, Ending, FactsChanged, FlowFx, FlowMsg, Navigation, Notice,
    Onward, Public, StepFlow, Steps, View,
};
use faraday_paper::build::{Fit, compare};
use faraday_port::Text;
use faraday_port::event::Key;
use faraday_port::system::{
    CheckBootFile, Disk, FindImages, ListBootFiles, Mode, ReadVersion, WriteOrder, WriteStick,
};
use faraday_text_field::{Msg as FieldMsg, Rules, State as Field};

use crate::boot_check::Judged;
use crate::found::{self, Image};
use crate::pick::{self, Making, NameRefused, Refused};
use crate::state::{
    Boot, Chosen, DiskKey, Dropped, Ended, NAME_CAP, Progress, Read, Seen, Stage, Unread, Versions,
    Write,
};
use crate::{MakeStick, Out, Own, Press};

/// The flow's steps, in order (STARTER §3.2).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Step {
    /// Which stick? (Which card?), under the Image list.
    Disk,
    /// What to write?
    What,
    /// Confirm, with the Name.
    Confirm,
    /// Writing.
    Writing,
    /// Written, or Not written.
    Done,
}

const STEPS: [Step; 5] = [
    Step::Disk,
    Step::What,
    Step::Confirm,
    Step::Writing,
    Step::Done,
];

/// What a card of Make's page says: its line and whether what it needs is there.
pub struct Card {
    /// The state line: the stick attached or the Pi image found.
    pub line: Text,
    /// A stick is attached, or the Pi image is found.
    pub ready: bool,
    /// The stick's boot partition against the release, once it is read and judged (§10.4).
    pub boot: Option<faraday_port::system::BootCheck>,
    /// Check this stick is offered (Windows).
    pub check: bool,
    /// Why Check this stick did not judge the stick attached.
    pub failure: Option<faraday_port::system::Reason>,
}

/// The value an answered step shows in Your choices.
#[derive(Public)]
pub enum Answer {
    /// The disk chosen: its maker and model, or its device.
    Disk(Text),
    /// What is written, for a stick or a card.
    Write(Making, Write),
    /// The write ended: written or not.
    Written(bool),
}

/// Why a step or a press is refused.
#[derive(Public, PartialEq, Eq)]
pub enum Refusal {
    /// Nothing on this computer can write a stick from here.
    NoWriter,
    /// No image to write for what is being made.
    NoImage(Making),
    /// No disk chosen yet, or the one pressed is not listed.
    NoDisk(Making),
    /// The disk is in use or smaller than the image.
    Disk(Refused),
    /// Keep data over a stick that already holds this build.
    SameBuild,
    /// A new stick from an image that is a boot partition alone.
    BootOnly,
    /// One I signed with no file taken that the check passed.
    NoBootFile,
    /// The boot file taken is being checked.
    Checking,
    /// Keep data is ticked on a stick whose version is being read: Continue waits for it.
    Reading,
    /// The Name cannot be written.
    Name(NameRefused),
    /// The disk is no longer the one confirmed: removed, or changed.
    NotConfirmed(Making),
    /// A write is under way.
    Writing,
}

pub(crate) type Fx = FlowFx<MakeStick>;

impl MakeStick {
    /// Where the runner's Back and a row of Your choices put the flow (`Navigation::Runner`):
    /// at the step, with what the person chose kept.
    fn go(&mut self, s: Step) {
        self.at = s;
        self.naming = false;
    }

    /// The images listed, the one the person gave first.
    pub(crate) fn listed(&self) -> Vec<Image<'_>> {
        found::offered(&self.images.findings, self.seen.given.as_ref(), self.making)
    }

    /// The disk chosen, as the adapter lists it now, if it is still the one chosen.
    pub(crate) fn chosen_disk(&self) -> Option<&Disk> {
        let c = self.disk.as_ref()?;
        self.seen.disks.iter().find(|d| c.is(d))
    }

    /// Whether *Replace Faraday, keep data* is offered: on a Faraday stick, never a Pi card
    /// (STARTER §3.2, §3.3).
    pub(crate) fn keep_offered(&self) -> bool {
        self.making == Making::Stick && self.chosen_disk().is_some_and(|d| d.faraday.is_some())
    }

    /// How writing the image chosen under Keep data stands against what the stick holds (F2,
    /// F5): the same build is refused, a newer stick is warned about.
    pub(crate) fn keep_fit(&self) -> Option<Fit> {
        let disk = self.chosen_disk()?;
        let held = disk.faraday.as_ref()?;
        let list = self.listed();
        let image = found::chosen(&list, self.image.as_deref())?;
        let build = image.build()?;
        let target = held
            .release
            .as_ref()
            .and_then(|r| faraday_paper::build::build_id(r.as_str()));
        match compare(target, build) {
            // The same build string over a boot partition that is not the release's is written
            // (F244): Keep data puts the release's back.
            Fit::Same
                if image.boot_sha256().is_some()
                    && held.boot_sha256.as_deref() != image.boot_sha256() =>
            {
                Some(Fit::Fits)
            }
            fit => Some(fit),
        }
    }

    /// Keep data is ticked on a stick whose version is not read yet (Windows reads it through the
    /// elevated copy): Continue waits for it.
    pub(crate) fn keep_unread(&self) -> bool {
        self.write == Write::Keep
            && self
                .chosen_disk()
                .and_then(|d| d.faraday.as_ref())
                .is_some_and(|f| !f.read)
    }

    /// Whether a write is under way: the window's close waits for it.
    pub fn writing(&self) -> bool {
        self.writing.is_some()
    }

    /// Whether Clear the whole stick first is offered: a new stick, never keep data or a Pi card.
    pub(crate) fn clear_offered(&self) -> bool {
        self.making == Making::Stick && self.write == Write::Whole
    }

    /// Whether the boot file is chosen here: a stick for a PC.
    pub(crate) fn boot_offered(&self) -> bool {
        self.making == Making::Stick
    }

    /// Why a disk's row is refused: nothing can write, no image, not listed, in use or too small.
    fn disk_refusal(&self, id: &str) -> Option<Refusal> {
        if self.seen.no_writer {
            return Some(Refusal::NoWriter);
        }
        if self.listed().is_empty() {
            return Some(Refusal::NoImage(self.making));
        }
        match pick::find(&self.seen.disks, id, self.making) {
            None => Some(Refusal::NoDisk(self.making)),
            Some((_, why)) => why.map(Refusal::Disk),
        }
    }

    /// Why What to write? cannot go on to Confirm.
    pub(crate) fn what_refusal(&self) -> Option<Refusal> {
        let boot_only = {
            let list = self.listed();
            match found::chosen(&list, self.image.as_deref()) {
                Some(image) => image.boot_only(),
                None => return Some(Refusal::NoImage(self.making)),
            }
        };
        match self.write {
            Write::Keep if self.keep_unread() => return Some(Refusal::Reading),
            Write::Keep if self.keep_fit() == Some(Fit::Same) => return Some(Refusal::SameBuild),
            Write::Whole if boot_only => return Some(Refusal::BootOnly),
            Write::Keep | Write::Whole => {}
        }
        if self.boot_offered() && self.boot == Boot::Signed && self.signed.file().is_none() {
            return Some(if self.signed.checking {
                Refusal::Checking
            } else {
                Refusal::NoBootFile
            });
        }
        None
    }

    /// The Name as it is written: none for keep data or an empty field, the label otherwise.
    pub(crate) fn name_label(&self) -> Result<Option<[u8; 11]>, NameRefused> {
        if self.write == Write::Keep {
            return Ok(None);
        }
        pick::name(self.name.read(0).text())
    }

    /// The disk as Confirm checks it at the press: still listed as the one chosen, and neither in
    /// use nor too small now.
    fn confirmed(&self) -> Result<&Disk, Refusal> {
        let Some(disk) = self.chosen_disk() else {
            return Err(Refusal::NotConfirmed(self.making));
        };
        match pick::find(&self.seen.disks, disk.id.as_str(), self.making) {
            Some((_, None)) => Ok(disk),
            Some((_, Some(why))) => Err(Refusal::Disk(why)),
            None => Err(Refusal::NotConfirmed(self.making)),
        }
    }

    /// The write order Confirm's Write sends, or why it is refused: the disk the person chose and
    /// confirmed, as it is listed now; the image chosen, with the sums the adapter checks it
    /// against; what to write; and only what that write takes (Clear first and a Name for a new
    /// stick, the boot file for a stick). Nothing is written without this order, and nothing but
    /// the disk it names.
    pub(crate) fn order(&self) -> Result<WriteOrder, Refusal> {
        if self.seen.no_writer {
            return Err(Refusal::NoWriter);
        }
        if let Some(why) = self.what_refusal() {
            return Err(why);
        }
        let disk = self.confirmed()?;
        let name = self.name_label().map_err(Refusal::Name)?;
        let list = self.listed();
        let image =
            found::chosen(&list, self.image.as_deref()).ok_or(Refusal::NoImage(self.making))?;
        Ok(WriteOrder {
            source: image.source(),
            disk: disk.id.duplicate(),
            device: disk.device.duplicate(),
            serial: disk.serial.duplicate(),
            size: disk.size,
            mode: match self.write {
                Write::Whole => Mode::Whole,
                Write::Keep => Mode::KeepData,
            },
            clear_first: self.clear_offered() && self.clear_first,
            boot_file: match self.boot {
                Boot::Signed if self.boot_offered() => self.signed.file().cloned(),
                Boot::Signed | Boot::Release => None,
            },
            name: name.map(|l| pick::shown(&l)),
        })
    }

    /// Asks the finder for the images in Downloads.
    fn find(&mut self) -> Fx {
        self.images.looking = true;
        Fx::none().ask(
            FindImages {
                dropped: self.dropped.0.iter().map(Text::duplicate).collect(),
            },
            (),
            |(), found| FlowMsg::Own(Own::Images(found)),
        )
    }

    /// A disk's row: chosen, and on to What to write?, where *Replace Faraday, keep data* is
    /// ticked on a Faraday stick that does not already hold this build, and *New Faraday stick*
    /// otherwise.
    fn choose(&mut self, id: &str) {
        if self.disk_refusal(id).is_some() {
            return;
        }
        let Some((disk, _)) = pick::find(&self.seen.disks, id, self.making) else {
            return;
        };
        let chosen = Chosen::of(disk);
        let again = self.disk.as_ref() == Some(&chosen);
        self.disk = Some(chosen);
        if !again {
            self.unread = Unread(None);
            // Keep data is ticked first only on a stick whose version is known: an unread one
            // asks for the read when the person ticks it.
            let known = self
                .chosen_disk()
                .and_then(|d| d.faraday.as_ref())
                .is_some_and(|f| f.read);
            self.write = if self.keep_offered() && known && self.keep_fit() != Some(Fit::Same) {
                Write::Keep
            } else {
                Write::Whole
            };
            self.clear_first = false;
        }
        self.at = Step::What;
    }

    /// Keep data ticked on a stick whose version is not read: the version asked for, once while
    /// the read is under way (STARTER §3.2 What to write?, §4.1).
    fn read_version(&mut self) -> Fx {
        if !self.keep_unread() || self.reading.is_some() {
            return Fx::none();
        }
        let Some(disk) = self.chosen_disk() else {
            return Fx::none();
        };
        let key = (disk.id.duplicate(), disk.serial.duplicate(), disk.size);
        let source = {
            let list = self.listed();
            found::chosen(&list, self.image.as_deref()).map(Image::source)
        };
        self.reading = Some(key.0.duplicate());
        self.unread = Unread(None);
        let ask = ReadVersion {
            disk: key.0.duplicate(),
            serial: key.1.duplicate(),
            size: key.2,
            source,
        };
        Fx::none().ask(ask, key, |(disk, serial, size), v| {
            FlowMsg::Own(Own::VersionRead(disk, serial, size, v.result))
        })
    }

    /// A read of the stick `key` answered: its version kept, or why not; Keep data stays ticked
    /// only on a stick whose version is read and allows it.
    fn version_read(
        &mut self,
        key: DiskKey,
        result: Result<Read, faraday_port::system::Reason>,
    ) -> Fx {
        if self.reading.as_ref() == Some(&key.0) {
            self.reading = None;
        }
        // A read asked before the write, or arriving during it, saw the stick as it was before.
        let stale = self.stale.as_ref() == Some(&key.0);
        if stale {
            self.stale = None;
        }
        if self.writing.is_some() || stale {
            return Fx::none();
        }
        let attached = self
            .seen
            .disks
            .iter()
            .any(|d| (&d.id, &d.serial, d.size) == (&key.0, &key.1, key.2));
        // An answer for a stick no longer attached is not kept: it may be rewritten elsewhere and
        // plugged back.
        if attached {
            let answered_chosen = self
                .disk
                .as_ref()
                .is_some_and(|c| (&c.id, &c.serial, c.size) == (&key.0, &key.1, key.2));
            match result {
                Ok(read) => {
                    self.versions.0.retain(|(k, _)| *k != key);
                    self.versions.0.push((key, read));
                    self.versions.apply(&mut self.seen.disks);
                }
                Err(why) if answered_chosen => self.unread = Unread(Some(why)),
                Err(_) => {}
            }
            if self.write == Write::Keep
                && (self.keep_unread() || self.keep_fit() == Some(Fit::Same))
            {
                self.write = Write::Whole;
            }
        }
        // The answer was another disk's: the chosen disk's own read was skipped while that one
        // was under way, so it is asked now.
        self.read_version()
    }

    /// One I signed lists the `.efi` files once; the release's needs nothing.
    fn boot(&mut self, b: Boot) -> Fx {
        if !self.boot_offered() {
            return Fx::none();
        }
        self.boot = b;
        if b == Boot::Signed && self.signed.folder.is_none() && !self.signed.listing {
            self.signed.listing = true;
            return Fx::none().ask(ListBootFiles, (), |(), (folder, files)| {
                FlowMsg::Own(Own::BootFiles(folder, files))
            });
        }
        Fx::none()
    }

    /// A file dropped on the window: the finder looks at it with the images in Downloads, and on
    /// What to write? with One I signed ticked, and no check under way, it is checked as one
    /// tapped.
    fn dropped(&mut self, path: Text) -> Fx {
        if !self.dropped.0.contains(&path) {
            self.dropped.0.push(path.duplicate());
        }
        let find = self.find();
        let taken = self.at == Step::What
            && self.boot_offered()
            && self.boot == Boot::Signed
            && !self.signed.checking;
        if taken {
            find.and(self.check_boot_file(path))
        } else {
            find
        }
    }

    /// An `.efi` file tapped in the list: checked against the release before Continue goes on.
    fn boot_file(&mut self, path: Text) -> Fx {
        if self.boot != Boot::Signed || !self.signed.files.contains(&path) {
            return Fx::none();
        }
        self.check_boot_file(path)
    }

    /// Asks for the check of the `.efi` file at `path` against the release.
    fn check_boot_file(&mut self, path: Text) -> Fx {
        let source = {
            let list = self.listed();
            match found::chosen(&list, self.image.as_deref()) {
                Some(image) => image.source(),
                None => return Fx::none(),
            }
        };
        self.signed.chosen = Some(path.duplicate());
        self.signed.checking = true;
        self.signed.checked = None;
        let ask = CheckBootFile {
            path: path.duplicate(),
            source,
        };
        Fx::none().ask(ask, path, |path, r| FlowMsg::Own(Own::BootChecked(path, r)))
    }

    /// A key typed in the Name: Enter ends the typing; the Write is Confirm's Continue.
    fn name_key(&mut self, key: Key, cx: &Ctx<'_>) {
        if !self.naming || self.at != Step::Confirm {
            return;
        }
        if key == Key::Enter {
            self.naming = false;
            return;
        }
        let _ = faraday_text_field::update(&mut self.name, FieldMsg::Key(key), cx);
    }

    /// Confirm's Write: the order asked, and the flow at Writing until the answer.
    fn write(&mut self) -> Result<Fx, Refusal> {
        let order = self.order()?;
        let stage = if order.clear_first {
            Stage::Clearing
        } else {
            Stage::Writing
        };
        self.naming = false;
        self.ended = Ended(None);
        self.stale = self.reading.as_ref().map(Text::duplicate);
        self.writing = Some(Progress {
            stage,
            done: 0,
            total: 0,
        });
        self.at = Step::Writing;
        Ok(Fx::none().ask(WriteStick(order), (), |(), r| FlowMsg::Own(Own::Written(r))))
    }

    /// Back to the disks with none chosen: Choose again and Try again.
    fn go_to_disks(&mut self) {
        self.disk = None;
        self.ended = Ended(None);
        self.naming = false;
        self.at = Step::Disk;
    }

    /// A press of the flow's own.
    fn press(&mut self, p: Press, cx: &Ctx<'_>) -> Fx {
        match p {
            Press::CheckStick => self.check_stick(),
            Press::Image(key) => {
                let listed = self.listed().iter().any(|i| i.key() == key.as_str());
                if listed {
                    self.image = Some(key);
                    self.signed.checked = None;
                    self.signed.chosen = None;
                }
                Fx::none()
            }
            Press::Disk(id) => {
                self.choose(id.as_str());
                Fx::none()
            }
            Press::Write(w) => {
                if w == Write::Whole || self.keep_offered() {
                    self.write = w;
                }
                self.read_version()
            }
            Press::Boot(b) => self.boot(b),
            Press::BootFile(path) => self.boot_file(path),
            Press::Clear => {
                self.clear_first = self.clear_offered() && !self.clear_first;
                Fx::none()
            }
            Press::NameField => {
                self.naming = self.at == Step::Confirm && self.write == Write::Whole;
                Fx::none()
            }
            Press::NameAt(at) => {
                if self.at == Step::Confirm && self.write == Write::Whole {
                    self.naming = true;
                    let _ = faraday_text_field::update(&mut self.name, FieldMsg::Press(at), cx);
                }
                Fx::none()
            }
            Press::NameKey(t) => {
                self.name_key(t.key, cx);
                Fx::none()
            }
            Press::ChooseAgain => {
                if self.at == Step::Confirm {
                    self.go_to_disks();
                }
                Fx::none()
            }
            Press::Start => match self.ended.0 {
                Some(Ok(())) if self.making == Making::Stick => Fx::none().out(Out::Start),
                Some(_) | None => Fx::none(),
            },
            Press::TryAgain => {
                if matches!(self.ended.0, Some(Err(_))) {
                    self.go_to_disks();
                }
                Fx::none()
            }
        }
    }
}

impl StepFlow for MakeStick {
    type Step = Step;
    type Own = Own;
    type Out = Out;
    type Refusal = Refusal;
    type Answer = Answer;
    const JOBS: &'static [faraday_kernel::JobKind] = &[];
    const NAVIGATION: Navigation<MakeStick> = Navigation::Runner(MakeStick::go);

    fn steps(&self) -> Steps<Step> {
        Steps {
            list: STEPS.to_vec(),
            known: true,
        }
    }

    fn at(&self) -> Step {
        self.at
    }

    /// Each step's section of the Starter's guide page (`docs/guide/starter-stick.md`).
    fn guide_part(&self, s: Step) -> Option<&'static str> {
        Some(match s {
            Step::Disk => "starter-stick.disks",
            Step::What if self.write == Write::Keep => "starter-stick.keep-data",
            Step::What => "starter-stick.mode",
            Step::Confirm => "starter-stick.confirm",
            Step::Writing => "starter-stick.writing",
            Step::Done => "starter-stick.done",
        })
    }

    fn answer(&self, s: Step) -> Option<Answer> {
        let place = |x: Step| STEPS.iter().position(|y| *y == x);
        let past = place(self.at) > place(s);
        match s {
            Step::Disk => {
                let disk = self.chosen_disk()?;
                let label = pick::label(disk);
                Some(Answer::Disk(if label.is_empty() {
                    disk.device.duplicate()
                } else {
                    label
                }))
            }
            Step::What => {
                (past && self.disk.is_some()).then_some(Answer::Write(self.making, self.write))
            }
            Step::Confirm | Step::Writing => None,
            Step::Done => self.ended.0.as_ref().map(|r| Answer::Written(r.is_ok())),
        }
    }

    /// Once a write is asked, nothing before it is reached again but by Try again.
    fn back_stop(&self) -> Option<Step> {
        (self.writing.is_some() || self.ended.0.is_some()).then_some(Step::Writing)
    }

    fn running(&self) -> bool {
        self.writing.is_some()
    }

    fn begun(&self) -> bool {
        self.disk.is_some() || self.writing.is_some()
    }

    /// A write under way is not cancelled: closing the window does not end it either.
    fn cancel(&self) -> CancelOffer {
        if self.writing.is_some() {
            CancelOffer::NotOffered
        } else {
            CancelOffer::Now
        }
    }

    fn start(_carried: &mut Carried, cx: &Ctx<'_>) -> (MakeStick, Fx) {
        let versions = Versions(Vec::new());
        let mut flow = MakeStick::new(Making::Stick, Seen::of(&cx.view.facts.system, &versions));
        let fx = flow.find();
        (flow, fx)
    }

    fn forward(&mut self, _cx: &Ctx<'_>) -> Result<Fx, Refusal> {
        match self.at {
            Step::Disk => {
                let why = match &self.disk {
                    None => Some(Refusal::NoDisk(self.making)),
                    Some(c) => self.disk_refusal(c.id.as_str()),
                };
                if let Some(why) = why {
                    return Err(why);
                }
                self.at = Step::What;
                Ok(Fx::none())
            }
            Step::What => {
                if let Some(why) = self.what_refusal() {
                    return Err(why);
                }
                self.at = Step::Confirm;
                Ok(Fx::none())
            }
            Step::Confirm => self.write(),
            Step::Writing => Err(Refusal::Writing),
            Step::Done => Ok(Fx::none().out(Out::Leave(Ending::Finished))),
        }
    }

    fn onward(&self, _view: &View<'_>) -> Onward<Refusal> {
        match self.at {
            // A disk's row chooses it and goes on: no disk is chosen for the person.
            Step::Disk | Step::Writing => Onward::Hidden,
            Step::What => Onward::of(self.what_refusal()),
            Step::Confirm => Onward::of(self.order().err()),
            Step::Done => Onward::Ready,
        }
    }

    fn own(&mut self, m: Own, cx: &Ctx<'_>) -> Fx {
        match m {
            Own::Begin(making) => {
                let versions = std::mem::replace(&mut self.versions, Versions(Vec::new()));
                let judged = std::mem::replace(&mut self.judged, Judged::new());
                let dropped = std::mem::replace(&mut self.dropped, Dropped(Vec::new()));
                *self = MakeStick::new(making, Seen::of(&cx.view.facts.system, &versions));
                self.versions = versions;
                self.dropped = dropped;
                self.judged = judged;
                self.find()
            }
            Own::Press(p) => self.press(p, cx),
            Own::Dropped(path) => self.dropped(path),
            Own::Images(findings) => {
                self.images.findings = findings;
                self.images.looking = false;
                let kept = match self.image.as_deref() {
                    Some(k) => self.listed().iter().any(|i| i.key() == k),
                    None => true,
                };
                if !kept {
                    self.image = None;
                }
                // The release's boot sum is known now: a stick that differs is judged.
                self.judge_boots()
            }
            Own::BootFiles(folder, files) => {
                self.signed.folder = Some(folder);
                self.signed.files = files;
                self.signed.listing = false;
                Fx::none()
            }
            Own::BootChecked(path, result) => {
                // Only the answer for the file taken last, while it is checked, is kept.
                if self.signed.checking && self.signed.chosen.as_ref() == Some(&path) {
                    self.signed.checking = false;
                    self.signed.checked = Some(result);
                }
                Fx::none()
            }
            Own::Progress(stage, done, total) => {
                if let Some(p) = self.writing.as_mut() {
                    *p = Progress {
                        stage: Stage::of(stage),
                        done,
                        total,
                    };
                }
                Fx::none()
            }
            Own::VersionRead(disk, serial, size, result) => {
                self.version_read((disk, serial, size), result)
            }
            Own::Checked(disk, serial, size, result, signed) => {
                self.checked((disk, serial, size), result, signed);
                Fx::none()
            }
            Own::BootJudged(disk, serial, size, sum, want, signed) => {
                self.boot_judged(((disk, serial, size), sum, want), signed);
                Fx::none()
            }
            Own::CloseAsked => {
                self.closing = self.writing.is_some();
                Fx::none()
            }
            Own::Written(result) => {
                // An answer with no write asked is not this flow's.
                if self.writing.take().is_some() {
                    // What the elevated copy read is no longer on the stick, done or failed.
                    if let Some(id) = self.disk.as_ref().map(|c| c.id.duplicate()) {
                        self.versions.0.retain(|((v, ..), _)| *v != id);
                        self.forget_judged(&id);
                        self.seen = Seen::of(&cx.view.facts.system, &self.versions);
                    }
                    self.ended = Ended(Some(result));
                    self.at = Step::Done;
                    // The window was asked to close during the write: it closes now, done or
                    // failed.
                    if self.closing {
                        return Fx::none().out(Out::Quit);
                    }
                }
                Fx::none()
            }
        }
    }

    fn begins(m: &Own) -> bool {
        matches!(m, Own::Begin(_))
    }

    /// The disks follow sticks plugged in and pulled out; a page left keeps everything, and a
    /// write under way goes on.
    fn notice(&mut self, n: &Notice<'_>, cx: &Ctx<'_>) -> Fx {
        match n {
            Notice::Facts(FactsChanged::System) => {
                self.seen = Seen::of(&cx.view.facts.system, &self.versions);
                // What was read or judged of a disk no longer attached is not kept.
                self.versions.0.retain(|((i, s, z), _)| {
                    self.seen
                        .disks
                        .iter()
                        .any(|d| (&d.id, &d.serial, d.size) == (i, s, *z))
                });
                self.judged.keep_attached(&self.seen.disks);
                Fx::none().shown().and(self.judge_boots())
            }
            Notice::Left
            | Notice::Hide
            | Notice::Shared(_)
            | Notice::LockStopped
            | Notice::Facts(
                FactsChanged::Sticks
                | FactsChanged::Display
                | FactsChanged::Cameras
                | FactsChanged::Time
                | FactsChanged::Downloads,
            ) => Fx::none(),
        }
    }

    /// The person's presses wait while a write runs; the answers always reach the flow.
    fn allow(m: &Own) -> Allow {
        match m {
            Own::Begin(_) | Own::Press(_) => Allow::NOT_WHILE_BUSY,
            Own::Dropped(_)
            | Own::Images(_)
            | Own::BootFiles(..)
            | Own::BootChecked(..)
            | Own::VersionRead(..)
            | Own::Checked(..)
            | Own::BootJudged(..)
            | Own::CloseAsked
            | Own::Progress(..)
            | Own::Written(_) => Allow::ALWAYS,
        }
    }

    /// The person ended the flow: the Name is emptied.
    fn discard(&mut self) {
        self.name = Field::new(Rules::public().capped(NAME_CAP));
        self.naming = false;
    }

    fn refuses(&self, m: &Own, _view: &View<'_>) -> Option<Refusal> {
        match m {
            Own::Begin(_) | Own::Press(_) if self.writing.is_some() => Some(Refusal::Writing),
            Own::Press(Press::Disk(id)) => self.disk_refusal(id.as_str()),
            Own::Press(Press::Write(Write::Keep)) => {
                (self.keep_fit() == Some(Fit::Same)).then_some(Refusal::SameBuild)
            }
            Own::Press(Press::Write(Write::Whole)) => {
                let list = self.listed();
                found::chosen(&list, self.image.as_deref())
                    .is_some_and(|i| i.boot_only())
                    .then_some(Refusal::BootOnly)
            }
            Own::Begin(_)
            | Own::Press(_)
            | Own::Dropped(_)
            | Own::Images(_)
            | Own::BootFiles(..)
            | Own::BootChecked(..)
            | Own::VersionRead(..)
            | Own::Checked(..)
            | Own::BootJudged(..)
            | Own::CloseAsked
            | Own::Progress(..)
            | Own::Written(_) => None,
        }
    }

    fn cancelled(&mut self) -> Ending {
        Ending::Cancelled
    }
}
