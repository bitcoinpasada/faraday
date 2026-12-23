//! A tool or test-support crate: the tour root's, the journeys' and the leak crate's adapters:
//! fixture sticks, fixed randomness, scripted clock, input and devices, recorded print (09 §8).
//!
//! The device check's watch is the stick adapter's in form (06 §7): `Order::WatchDevices(true)`
//! tells the USB list the script last gave, and while the watch is on a scripted USB list, screen
//! or failed look is told as it comes; with the watch off it is kept and not told.
//!
//! `Fixtures` is one `Adapters` value for the three products (02 §10, the tour-root column). A
//! stick is a folder of the test kit, read once when the fixtures are made; what a journey
//! writes to a stick stays in memory and is listed by `written`, so the kit is never changed.

use std::collections::{BTreeMap, VecDeque};
use std::fs;
use std::path::Path;

use faraday_crypto::Secret;
use faraday_port::ask::{Answer, Failure};
use faraday_port::bytes::{Entropy, EntropyBytes, EntropySource};
use faraday_port::camera;
use faraday_port::devices::{Edid, UsbDevice};
use faraday_port::event::{
    Abilities, CameraFact, DevicesFact, HostFact, Input, Key, Machine, SecureBootAtStart,
    SticksFact, SystemFact, Time, Watched,
};
use faraday_port::event::{Event, Start, TouchPhase};
use faraday_port::host::{HostAnswer, HostAsk, Openable};
use faraday_port::storage::{
    BootMedium, Carry, Codes, OnTaken, Room, Sha256, StickId, StickInfo, StorageAnswer, StorageAsk,
    Unrenamed, Wiped, Written, Zeroing,
};
use faraday_port::system::{
    BitLocker, BitLockerStep, ImageFinding, Reason, RecoveryKey, SystemAnswer, SystemAsk, Version,
    WriteStage,
};
use faraday_port::values::{Display, Medium, Orientation, Point, Preview};
use faraday_port::{Adapters, Ask, Effect, Exit, Order};
use faraday_text::Text;

/// The product the fixtures stand in for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Product {
    Device,
    Demo,
    Starter,
}

/// One fixture stick: a folder of the kit, loaded.
struct Stick {
    id: StickId,
    files: BTreeMap<String, Vec<u8>>,
    attached: bool,
    /// The label the stick was named, until then its folder's name.
    label: Option<Text>,
}

/// Sticks from `out/testkit`, randomness, a clock and an input script.
pub struct Fixtures {
    product: Product,
    sticks: Vec<Stick>,
    now_ms: u64,
    unix_secs: u64,
    started: bool,
    events: VecDeque<Event>,
    script: VecDeque<Scripted>,
    written: Vec<(StickId, Text, Sha256)>,
    orders: Vec<Order>,
    printed: Vec<(Text, bool)>,
    kept: Option<Carry>,
    settings: Option<Text>,
    ended: bool,
    size: Option<(u16, u16, u16)>,
    /// The size of a device's screen the Demo's window previews, in dp, as the app last chose it.
    preview: Option<(u16, u16)>,
    root_writable: bool,
    /// The picture goes to an external screen (`Display::external`).
    external: bool,
    /// Whether the device check's watch is on (`Order::WatchDevices`).
    watching: bool,
    /// The USB devices attached, as the script last gave them.
    usb: Vec<UsbDevice>,
    /// The fixed randomness `Ask::Entropy` is answered with; `None`: there is none.
    randomness: Option<[u8; 32]>,
    /// How many more asks the randomness answers; `None`: every one.
    randomness_left: Option<usize>,
    /// How many answers [`Fixtures::randomness_from`] has given; `None`: they are all the same.
    randomness_drawn: Option<u64>,
    /// `Ask::Memory` is answered with no figure, as a computer that does not say what it has
    /// free; else 1 GiB.
    memory_unknown: bool,
    /// The text `Ask::Clipboard` is answered with where the product has a clipboard; `None`: it
    /// is empty.
    clipboard: Option<String>,
    /// A stick is attached that the disk process cannot list (`Scripted::Unreadable`).
    unreadable: bool,
    /// The cameras the fixture lists, by name; none: every `camera::On` is answered
    /// `Unavailable`.
    cameras: Vec<Text>,
    /// The camera stream running, by the ask that started it, until `Order::CameraOff` or its end.
    stream: Option<faraday_port::AskId>,
    /// The camera that stream reads, by name: the one `camera::On` named, else the first listed.
    reading: Option<Text>,
    /// Why every `camera::On` is answered with a failure, though cameras are listed; `None`: it
    /// starts.
    refusal: Option<camera::Failure>,
    /// The panel: the picture as the frames handed to it left it ([`Fixtures::present`]).
    panel: Vec<u8>,
    /// The rows the last frame presented said it changed, top to bottom.
    said: Vec<(usize, usize)>,
    /// The device boots from an SD card, as the Pi does (`Medium::SdCard`), not from a stick.
    from_card: bool,
    /// The Demo's sticks cannot be prepared, so `SystemAsk::PrepareDemoSticks` is refused.
    sticks_refused: bool,
    /// The images the finder answers with: none unless a test says so.
    images: Vec<ImageFinding>,
    /// A stick write is held: its answer comes when the test ends it.
    write_held: bool,
    /// The held write's ask.
    held_write: Option<faraday_port::AskId>,
    /// BitLocker on the system drive as Windows reads it: none unless a test says so, and then
    /// each ask the elevated copy answers waits for the test to end it.
    bitlocker: Option<BitLocker>,
    /// The BitLocker step the elevated copy was asked for and has not ended.
    held_step: Option<(faraday_port::AskId, BitLockerStep)>,
    /// The recovery key's read the elevated copy was asked for and has not ended.
    held_key: Option<faraday_port::AskId>,
    /// Secure Boot as the firmware left it at start: on, unless a test says otherwise.
    secure_boot: SecureBootAtStart,
    /// The computer's maker, family and model as the firmware reports them.
    maker: Option<(Text, Text, Text)>,
    /// The files of the computer's Downloads folder, by name; `None`: the fixture has no such
    /// folder, and every host ask but an `Open` is refused.
    downloads: Option<Vec<(Text, Vec<u8>)>>,
    /// The names `HostAsk::Save` saved files under, the oldest first.
    saved: Vec<Text>,
    /// Why every `HostAsk::Save` is refused; `None`: it is done.
    save_refused: Option<Failure>,
    /// Why every `HostAsk::Read` is refused; `None`: it is done.
    read_refused: Option<Failure>,
    /// What every `HostAsk::Open` is answered: `Unsupported` unless the test says it opens.
    open_answer: Result<(), Failure>,
    /// What `HostAsk::Open` was asked to open, the oldest first.
    opened: Vec<Openable>,
    /// The PDF of every print asked, the oldest first.
    printed_pdfs: Vec<Vec<u8>>,
    /// The dropped files each image search was asked to look at, the oldest first.
    searches: Vec<Vec<Text>>,
    /// The boot files asked to be checked, the oldest first.
    boot_checks: Vec<Text>,
}

/// The folder the fixture's Downloads files stand in.
const DOWNLOADS: &str = "/downloads";

impl Fixtures {
    /// Fixtures for the device product.
    #[must_use]
    pub fn device(kit: &Path) -> Self {
        Fixtures::new(Product::Device, kit)
    }

    /// Fixtures for Faraday Demo.
    #[must_use]
    pub fn demo(kit: &Path) -> Self {
        Fixtures::new(Product::Demo, kit)
    }

    /// Fixtures for the Starter.
    #[must_use]
    pub fn starter(kit: &Path) -> Self {
        Fixtures::new(Product::Starter, kit)
    }

    /// Every folder of `kit` is a stick, attached at start; a `kit` that is not there gives
    /// none.
    fn new(product: Product, kit: &Path) -> Self {
        let mut sticks = Vec::new();
        if let Ok(folders) = fs::read_dir(kit) {
            for folder in folders.flatten() {
                if !folder.path().is_dir() {
                    continue;
                }
                let mut files = BTreeMap::new();
                if let Ok(entries) = fs::read_dir(folder.path()) {
                    for entry in entries.flatten() {
                        if let (Some(name), Ok(bytes)) =
                            (entry.file_name().to_str(), fs::read(entry.path()))
                        {
                            files.insert(String::from(name), bytes);
                        }
                    }
                }
                if let Some(name) = folder.file_name().to_str() {
                    sticks.push(Stick {
                        id: StickId(Text::of(name)),
                        files,
                        attached: true,
                        label: None,
                    });
                }
            }
        }
        sticks.sort_by(|a, b| a.id.0.as_str().cmp(b.id.0.as_str()));
        Fixtures {
            product,
            sticks,
            now_ms: 0,
            unix_secs: 1_790_000_000,
            started: false,
            events: VecDeque::new(),
            script: VecDeque::new(),
            written: Vec::new(),
            orders: Vec::new(),
            printed: Vec::new(),
            kept: None,
            settings: None,
            ended: false,
            size: None,
            preview: None,
            root_writable: false,
            external: false,
            watching: false,
            usb: Vec::new(),
            randomness: None,
            randomness_left: None,
            randomness_drawn: None,
            memory_unknown: false,
            clipboard: None,
            unreadable: false,
            cameras: Vec::new(),
            reading: None,
            stream: None,
            refusal: None,
            panel: Vec::new(),
            said: Vec::new(),
            from_card: false,
            sticks_refused: false,
            images: Vec::new(),
            write_held: false,
            held_write: None,
            bitlocker: None,
            held_step: None,
            held_key: None,
            secure_boot: SecureBootAtStart::On,
            maker: None,
            downloads: None,
            saved: Vec::new(),
            save_refused: None,
            read_refused: None,
            open_answer: Err(Failure::Unsupported),
            opened: Vec::new(),
            printed_pdfs: Vec::new(),
            searches: Vec::new(),
            boot_checks: Vec::new(),
        }
    }

    /// The display the run starts on: its width and height in pixels and its dpi, in place of the
    /// product's own. Set before the first `poll`.
    pub fn display_of(&mut self, width: u16, height: u16, dpi: u16) {
        self.size = Some((width, height, dpi));
    }

    /// The computer started with Secure Boot as `secure_boot` says, and its firmware names its
    /// maker, family and model. Set before the first `poll`.
    pub fn started_as(
        &mut self,
        secure_boot: SecureBootAtStart,
        maker: &str,
        family: &str,
        model: &str,
    ) {
        self.secure_boot = secure_boot;
        self.maker = Some((Text::of(maker), Text::of(family), Text::of(model)));
    }

    /// The device boots from an SD card, as the Pi does, so the removable medium is a card where
    /// it is a stick otherwise. Set before the first `poll`.
    pub fn boots_from_card(&mut self) {
        self.from_card = true;
    }

    /// The Demo's sticks cannot be prepared: the Starter's ask for them is answered with a
    /// refusal, where it is otherwise answered with the sticks made.
    pub fn sticks_refused(&mut self) {
        self.sticks_refused = true;
    }

    /// The finder answers with `images`, where it answers with none otherwise.
    pub fn images_found(&mut self, images: Vec<ImageFinding>) {
        self.images = images;
    }

    /// A stick write is not answered when asked: the test tells its progress and ends it
    /// ([`Fixtures::write_ends`]).
    pub fn write_held(&mut self) {
        self.write_held = true;
    }

    /// Whether a held stick write is asked and not yet answered.
    #[must_use]
    pub fn write_asked(&self) -> bool {
        self.held_write.is_some()
    }

    /// The held stick write reports how far it has gone, as the operating system's adapter does.
    pub fn write_progress(&mut self, stage: WriteStage, done: u64, total: u64) {
        if let Some(ask) = self.held_write {
            self.events
                .push_back(Event::System(SystemFact::WriteProgress {
                    ask,
                    stage,
                    done,
                    total,
                }));
        }
    }

    /// The held stick write ends with `result`.
    pub fn write_ends(&mut self, result: Result<(), Reason>) {
        if let Some(ask) = self.held_write.take() {
            self.events.push_back(Event::Answer(
                ask,
                Answer::System(SystemAnswer::WriteStick(result)),
            ));
        }
    }

    /// BitLocker on the system drive reads as `drive`. A step and the recovery key's read are then
    /// not answered when asked: the test ends them, as the person ends the elevation prompt
    /// ([`Fixtures::bitlocker_step_ends`], [`Fixtures::recovery_key_read`]).
    pub fn bitlocker_is(&mut self, drive: BitLocker) {
        self.bitlocker = Some(drive);
    }

    /// The BitLocker step asked and not yet ended, if any.
    #[must_use]
    pub fn bitlocker_step_asked(&self) -> Option<BitLockerStep> {
        self.held_step.map(|(_, step)| step)
    }

    /// The BitLocker step ends with `result`, the drive then as `now`. Windows gives a read without
    /// elevation no count, so a later `ReadBitLocker` answers the same drive without it.
    pub fn bitlocker_step_ends(&mut self, result: Result<(), Reason>, now: BitLocker) {
        if let Some((ask, step)) = self.held_step.take() {
            self.bitlocker = Some(BitLocker {
                starts_left: None,
                ..now.clone()
            });
            self.events.push_back(Event::Answer(
                ask,
                Answer::System(SystemAnswer::BitLocker {
                    step,
                    result,
                    now: Some(now),
                }),
            ));
        }
    }

    /// Whether the recovery key's read is asked and not yet ended.
    #[must_use]
    pub fn recovery_key_asked(&self) -> bool {
        self.held_key.is_some()
    }

    /// The recovery key's read ends with `keys`.
    pub fn recovery_key_read(&mut self, keys: Result<Vec<RecoveryKey>, Reason>) {
        if let Some(ask) = self.held_key.take() {
            self.events.push_back(Event::Answer(
                ask,
                Answer::System(SystemAnswer::RecoveryKey(keys)),
            ));
        }
    }

    /// Every `Ask::Entropy` is answered with `bytes`, from the operating system's random call;
    /// without it there is none. Fixed randomness, for a test.
    pub fn randomness(&mut self, bytes: [u8; 32]) {
        self.randomness = Some(bytes);
        self.randomness_left = None;
        self.randomness_drawn = None;
    }

    /// Every `Ask::Entropy` is answered with other bytes, worked out from `seed`: the same ones for
    /// the same seed. What a seal needs more of than one answer holds (its entries' identifiers) is
    /// then all different, as with a real system.
    pub fn randomness_from(&mut self, seed: [u8; 32]) {
        self.randomness(seed);
        self.randomness_drawn = Some(0);
    }

    /// The next `n` `Ask::Entropy` are answered with `bytes` and the ones after them have none: a
    /// system whose randomness comes late.
    pub fn randomness_times(&mut self, bytes: [u8; 32], n: usize) {
        self.randomness = Some(bytes);
        self.randomness_left = Some(n);
    }

    /// Every `Ask::Memory` is answered with no figure: the computer does not say what it has
    /// free.
    pub fn memory_unknown(&mut self) {
        self.memory_unknown = true;
    }

    /// `text` is on the clipboard: every `Ask::Clipboard` of a product that has one is answered
    /// with it.
    pub fn clipboard(&mut self, text: &str) {
        self.clipboard = Some(text.to_owned());
    }

    /// The computer's Downloads folder holds these files, the newest first: it is listed right
    /// after the `Start`, or now if the `Start` went already, a read is answered with a file's
    /// bytes, and a file saved joins it, under a name of its own where one has its name.
    pub fn downloads(&mut self, files: &[(&str, &[u8])]) {
        self.downloads = Some(
            files
                .iter()
                .map(|(name, bytes)| (Text::of(name), bytes.to_vec()))
                .collect(),
        );
        if self.started {
            let listed = self.downloads_list();
            self.events.extend(listed);
        }
    }

    /// The Downloads folder as the fact that lists it, where the fixture has one.
    fn downloads_list(&self) -> Option<Event> {
        let files = self.downloads.as_ref()?;
        Some(Event::Host(HostFact::Downloads {
            dir: Text::of(DOWNLOADS),
            files: files
                .iter()
                .map(|(name, bytes)| (name.clone(), bytes.len() as u64))
                .collect(),
        }))
    }

    /// The file `name` of the Downloads folder is dropped on the window.
    pub fn drop_file(&mut self, name: &str) {
        let size = self
            .downloads
            .iter()
            .flatten()
            .find(|(n, _)| n.as_str() == name)
            .map_or(0, |(_, bytes)| bytes.len() as u64);
        self.events.push_back(Event::Host(HostFact::Dropped {
            path: Text::of(&format!("{DOWNLOADS}/{name}")),
            size,
        }));
    }

    /// Every save into Downloads is refused, and why; `None` puts it right.
    pub fn saves_refused(&mut self, why: Option<Failure>) {
        self.save_refused = why;
    }

    /// Every read of a file of Downloads is refused, and why; `None` puts it right.
    pub fn reads_refused(&mut self, why: Option<Failure>) {
        self.read_refused = why;
    }

    /// Every `HostAsk::Open` is answered with this, `Ok` for the computer's viewer opening it;
    /// each is recorded either way ([`Fixtures::opened`]).
    pub fn opens(&mut self, answer: Result<(), Failure>) {
        self.open_answer = answer;
    }

    /// The dropped files each search for images was asked to look at, the oldest first.
    #[must_use]
    pub fn image_searches(&self) -> &[Vec<Text>] {
        &self.searches
    }

    /// The boot files asked to be checked, the oldest first.
    #[must_use]
    pub fn boot_checks(&self) -> &[Text] {
        &self.boot_checks
    }

    /// What was asked to open, the oldest first.
    #[must_use]
    pub fn opened(&self) -> &[Openable] {
        &self.opened
    }

    /// The names files were saved under in Downloads, the oldest first.
    #[must_use]
    pub fn saved(&self) -> Vec<&str> {
        self.saved.iter().map(Text::as_str).collect()
    }

    /// The bytes of the file `name` of the Downloads folder.
    #[must_use]
    pub fn download(&self, name: &str) -> Option<&[u8]> {
        self.downloads
            .iter()
            .flatten()
            .find(|(n, _)| n.as_str() == name)
            .map(|(_, bytes)| bytes.as_slice())
    }

    /// What the computer answers of its Downloads folder.
    fn host(&mut self, ask: HostAsk) -> HostAnswer {
        match ask {
            HostAsk::Open(what) => {
                self.opened.push(what);
                HostAnswer::Opened(self.open_answer.clone())
            }
            HostAsk::Read { .. } if self.read_refused.is_some() => {
                HostAnswer::Read(Err(self.read_refused.clone().unwrap_or(Failure::Adapter)))
            }
            HostAsk::Read { path } => {
                let name = path.as_str().rsplit('/').next().unwrap_or_default();
                HostAnswer::Read(
                    self.download(name)
                        .map(|b| faraday_port::bytes::Bytes::new(b.to_vec()))
                        .ok_or(Failure::Gone),
                )
            }
            HostAsk::Save { name, bytes } => {
                if let Some(why) = &self.save_refused {
                    return HostAnswer::Saved(Err(why.clone()));
                }
                let Some(files) = self.downloads.as_mut() else {
                    return HostAnswer::Saved(Err(Failure::Unsupported));
                };
                let (stem, ext) = match name.as_str().rsplit_once('.') {
                    Some((stem, ext)) => (stem, format!(".{ext}")),
                    None => (name.as_str(), String::new()),
                };
                let mut free = name.clone();
                let mut n = 2;
                while files.iter().any(|(taken, _)| *taken == free) {
                    free = Text::of(&format!("{stem} ({n}){ext}"));
                    n += 1;
                }
                files.insert(0, (free.clone(), bytes.expose().to_vec()));
                self.saved.push(free.clone());
                let listed = self.downloads_list();
                self.events.extend(listed);
                HostAnswer::Saved(Ok(Text::of(&format!("{DOWNLOADS}/{}", free.as_str()))))
            }
        }
    }

    /// The fixture has these cameras, by name: it lists them right after the `Start` (and now,
    /// if the `Start` went already, as an adapter does when its list changes) and before every
    /// answer to `camera::On` (P29), and answers it `Started`, the stream running until
    /// `Order::CameraOff` or its end. Without it every `camera::On` is answered `Unavailable`
    /// and the `Start` says no camera.
    pub fn camera(&mut self, names: &[&str]) {
        self.cameras = names.iter().map(|n| Text::of(n)).collect();
        if self.started {
            let listed = self.camera_list();
            self.events.push_back(listed);
        }
    }

    /// The cameras the fixture has, as the fact that lists them.
    fn camera_list(&self) -> Event {
        let listed = self
            .cameras
            .iter()
            .map(|name| camera::CameraInfo {
                id: camera::CameraId(name.clone()),
                name: name.clone(),
            })
            .collect();
        Event::Camera(CameraFact::Listed(listed))
    }

    /// Every `camera::On` is answered `why`, the cameras listed all the same (the camera is in
    /// use, or was refused): no stream runs. `None` puts it right.
    pub fn camera_refuses(&mut self, why: Option<camera::Failure>) {
        self.refusal = why;
    }

    /// The running stream sends a frame of `width` by `height` grey levels, `luma` a byte a pixel
    /// row by row; nothing while no stream runs.
    pub fn camera_frame(&mut self, width: u16, height: u16, luma: &[u8]) {
        self.camera_picture(width, height, luma, None);
    }

    /// [`Fixtures::camera_frame`] in colour: `chroma` is the NV12 plane of interleaved U and V.
    pub fn camera_picture(&mut self, width: u16, height: u16, luma: &[u8], chroma: Option<&[u8]>) {
        if let Some(stream) = self.stream {
            self.events.push_back(Event::Camera(CameraFact::Frame {
                stream,
                frame: camera::CameraFrame {
                    width,
                    height,
                    luma: faraday_port::bytes::Bytes::new(luma.to_vec()),
                    chroma: chroma.map(|c| faraday_port::bytes::Bytes::new(c.to_vec())),
                },
            }));
        }
    }

    /// The running stream's scanner reads a code of these bytes; nothing while no stream runs.
    pub fn camera_code(&mut self, bytes: &[u8]) {
        if let Some(stream) = self.stream {
            self.events.push_back(Event::Camera(CameraFact::Code {
                stream,
                bytes: faraday_port::bytes::Bytes::new(bytes.to_vec()),
            }));
        }
    }

    /// The running stream's camera sees a QR code of `payload` held still before it: the frame
    /// goes to the viewfinder as [`Fixtures::camera_frame`] sends it, and the scanner's own pass
    /// over it (`faraday_scanner::look`, which the camera adapters run on each frame) reads the
    /// code, whose bytes come as the stream's code; nothing while no stream runs. Digits are
    /// drawn in numeric mode, as a SeedQR is, and anything else as bytes.
    pub fn camera_sees_qr(&mut self, payload: &[u8]) {
        let (width, height, luma) = qr_frame(payload);
        self.camera_frame(width, height, &luma);
        let Some(stream) = self.stream else {
            return;
        };
        let (code, _) = faraday_scanner::look(
            usize::from(width),
            usize::from(height),
            &luma,
            1,
            (width, height),
        );
        if let Some(bytes) = code {
            self.events.push_back(Event::Camera(CameraFact::Code {
                stream,
                bytes: faraday_port::bytes::Bytes::new(bytes),
            }));
        }
    }

    /// One scan pass of the running stream saw a code, read or not, at eight pixels a module over
    /// the whole frame; nothing while no stream runs.
    pub fn camera_seen(&mut self, read: bool) {
        self.camera_seen_at(read, 8.0, true);
    }

    /// [`Fixtures::camera_seen`] with the module's side in frame pixels, and whether the pass
    /// looked at the whole frame.
    pub fn camera_seen_at(&mut self, read: bool, module_px: f32, whole: bool) {
        if let Some(stream) = self.stream {
            self.events.push_back(Event::Camera(CameraFact::Seen {
                stream,
                seen: camera::QrSeen {
                    width: 640,
                    height: 480,
                    corners: [(200, 120), (440, 120), (440, 360), (200, 360)],
                    module_px,
                    read,
                    whole,
                },
            }));
        }
    }

    /// The running stream ends without being asked to, for `why`; nothing while no stream runs.
    pub fn camera_ended(&mut self, why: camera::Failure) {
        if let Some(stream) = self.stream.take() {
            self.events
                .push_back(Event::Camera(CameraFact::Ended { stream, why }));
        }
    }

    /// The running stream's camera sends a frame, as [`Fixtures::camera_frame`] does, only where
    /// the stream reads the camera named `name`: one camera of several sees what it sees.
    pub fn camera_frame_of(&mut self, name: &str, width: u16, height: u16, luma: &[u8]) {
        if self.reading.as_ref().is_some_and(|r| r.as_str() == name) {
            self.camera_frame(width, height, luma);
        }
    }

    /// The camera the running stream reads, by name; none while no stream runs.
    #[must_use]
    pub fn camera_reading(&self) -> Option<&str> {
        self.stream
            .and_then(|_| self.reading.as_ref().map(Text::as_str))
    }

    /// Whether a camera stream runs: started and not turned off or ended.
    #[must_use]
    pub fn camera_running(&self) -> bool {
        self.stream.is_some()
    }

    /// The camera's answer to `camera::On` asked as `id`: with cameras, the list first and the
    /// stream started; without, `Unavailable`.
    fn camera_on(&mut self, id: faraday_port::AskId, wanted: Option<camera::CameraId>) -> Answer {
        if self.cameras.is_empty() {
            return Answer::Camera(Err(camera::Failure::Unavailable));
        }
        let listed = self.camera_list();
        self.events.push_back(listed);
        if let Some(why) = self.refusal {
            return Answer::Camera(Err(why));
        }
        // The camera named, which must be one listed; none named, the first.
        let reading = match wanted {
            Some(camera::CameraId(name)) if self.cameras.contains(&name) => name,
            Some(_) => return Answer::Camera(Err(camera::Failure::NotFound)),
            None => self.cameras[0].clone(),
        };
        self.reading = Some(reading);
        self.stream = Some(id);
        Answer::Camera(Ok(camera::Started { stream: id }))
    }

    /// The root file system is mounted writable: the self-test the run makes at its start
    /// fails, as it does on a device whose root can be written. Set before the first `poll`.
    pub fn root_writable(&mut self) {
        self.root_writable = true;
    }

    /// The picture goes to an external screen, as on a Pi's HDMI screen (`Display::external`).
    /// Set before the first `poll`.
    pub fn external_screen(&mut self) {
        self.external = true;
    }

    /// What the next start gives back as `carried`, as if a lock had kept it: a journey that needs
    /// a file in the session (the Outbox holds a sealed vault) before Files can read a stick.
    pub fn carrying(&mut self, carry: Carry) {
        self.kept = Some(carry);
    }

    /// The window is made this size, or its screen this density (a change of scale): the next
    /// `poll` tells the app the display, as a window does.
    pub fn resize(&mut self, width: u16, height: u16, dpi: u16) {
        self.size = Some((width, height, dpi));
        self.events.push_back(Event::Display(self.display()));
    }

    /// Takes a frame as a window or a panel does: over a picture of the same size, only the
    /// rectangles the frame says changed are copied in; a frame of another size, or one that does
    /// not say what changed, is taken whole.
    pub fn present(&mut self, frame: &faraday_port::Frame<'_>) {
        let stride = usize::from(frame.width) * 4;
        let rows = usize::from(frame.height);
        let whole = frame.changed.is_empty() || self.panel.len() != frame.rgba.len();
        if whole {
            self.panel.clear();
            self.panel.extend_from_slice(frame.rgba);
            self.said = vec![(0, rows)];
            return;
        }
        let mut said: Vec<(usize, usize)> = Vec::new();
        for r in frame.changed {
            let clip = |v: i32, most: usize| usize::try_from(v.max(0)).unwrap_or(0).min(most);
            let (x0, x1) = (
                clip(r.x, stride / 4) * 4,
                clip(r.x.saturating_add(r.w), stride / 4) * 4,
            );
            let (y0, y1) = (clip(r.y, rows), clip(r.y.saturating_add(r.h), rows));
            for y in y0..y1 {
                let at = y * stride;
                self.panel[at + x0..at + x1].copy_from_slice(&frame.rgba[at + x0..at + x1]);
            }
            if y1 > y0 {
                said.push((y0, y1));
            }
        }
        said.sort_unstable();
        self.said = said;
    }

    /// The picture on the panel, as the frames presented left it.
    #[must_use]
    pub fn panel(&self) -> &[u8] {
        &self.panel
    }

    /// The rows the last frame presented said it changed, as `(first, end)` runs, top to
    /// bottom.
    #[must_use]
    pub fn said(&self) -> &[(usize, usize)] {
        &self.said
    }

    /// Queues a script of input, in order.
    pub fn input(&mut self, script: &[Scripted]) {
        self.script.extend(script.iter().cloned());
    }

    /// Moves the scripted clock on by `ms`; the next `poll` gives the `Time` event.
    pub fn advance(&mut self, ms: u64) {
        self.pass(ms);
        self.events.push_back(Event::Time(self.time()));
    }

    /// The clock moved on by `ms`: the wall clock turns a second each time the ticks pass a
    /// whole second, as a real clock does, whatever the steps.
    fn pass(&mut self, ms: u64) {
        self.unix_secs += (self.now_ms + ms) / 1000 - self.now_ms / 1000;
        self.now_ms += ms;
    }

    /// What a journey asserts: every file written, by stick, name and hash.
    #[must_use]
    pub fn written(&self) -> &[(StickId, Text, Sha256)] {
        &self.written
    }

    /// The bytes of file `name` on stick `stick` as they are now.
    #[must_use]
    pub fn on_stick(&self, stick: &StickId, name: &str) -> Option<&[u8]> {
        let stick = self.sticks.iter().find(|s| s.id == *stick)?;
        stick.files.get(name).map(Vec::as_slice)
    }

    /// Every order carried, in order.
    #[must_use]
    pub fn orders(&self) -> &[Order] {
        &self.orders
    }

    /// Every print asked: the name and whether it holds a secret (print is recorded, not done).
    #[must_use]
    pub fn printed(&self) -> &[(Text, bool)] {
        &self.printed
    }

    /// The PDF of every print asked, in the order of [`Fixtures::printed`].
    #[must_use]
    pub fn printed_pdfs(&self) -> &[Vec<u8>] {
        &self.printed_pdfs
    }

    /// What the last `Ask::Keep` carried, which the next start gives back as `carried`.
    #[must_use]
    pub fn kept(&self) -> Option<&Carry> {
        self.kept.as_ref()
    }

    /// Whether `Exit::End` was carried: the run is over.
    #[must_use]
    pub fn ended(&self) -> bool {
        self.ended
    }

    fn time(&self) -> Time {
        Time {
            now_ms: self.now_ms,
            unix_secs: self.unix_secs,
        }
    }

    fn display(&self) -> Display {
        let (width, height) = if self.product == Product::Device {
            (1024, 600)
        } else {
            (1280, 800)
        };
        let (width, height, dpi) = self.size.unwrap_or((width, height, 96));
        // The device shell offers Rotation on the panels of `docs/ORIENTATION.md` §10, at either
        // turn; the panel is landscape natively. Faraday Demo and the Starter never offer it.
        let panel = matches!(
            (width.max(height), width.min(height), dpi),
            (1024, 600, 170) | (1280, 800, 150)
        );
        Display {
            width,
            height,
            dpi,
            orientation: if width >= height {
                Orientation::Landscape
            } else {
                Orientation::Portrait
            },
            rotation_offered: (self.product == Product::Device && panel)
                .then_some(Orientation::Landscape),
            external: self.external,
            // The Demo's and the Starter's windows offer a preview of a device's size (02 §10);
            // the device's screen does not.
            preview: (self.product != Product::Device).then_some(Preview {
                chosen: self.preview,
                window: (width, height),
            }),
        }
    }

    fn start(&mut self) -> Event {
        let device = self.product == Product::Device;
        let starter = self.product == Product::Starter;
        let abilities = Abilities {
            clipboard: !device,
            print: !device,
            host_files: !device,
            opens: !device,
            camera: !self.cameras.is_empty(),
            names_sticks: device,
            holds_back_input: device,
            restart_computer: device,
            moves_window: !device,
            system: starter,
            lock_ends_process: device,
        };
        self.listed();
        if !self.cameras.is_empty() {
            let listed = self.camera_list();
            self.events.push_back(listed);
        }
        let downloads = self.downloads_list();
        self.events.extend(downloads);
        Event::Start(Start {
            display: self.display(),
            medium: if self.from_card {
                Medium::SdCard
            } else if device {
                Medium::Stick
            } else {
                Medium::Desktop
            },
            abilities,
            machine: Machine {
                maker: self.maker.as_ref().map(|m| m.0.clone()),
                product: self.maker.as_ref().map(|m| m.2.clone()),
                family: self.maker.as_ref().map(|m| m.1.clone()),
                chassis: None,
                hypervisor: false,
                screen: None,
                secure_boot: self.secure_boot,
                memory_total_mib: None,
                cores: 4,
            },
            time: self.time(),
            carried: self.kept.take(),
            settings: self.settings.clone(),
            scheme: None,
            root_read_only: if self.root_writable {
                Some(false)
            } else {
                device.then_some(true)
            },
        })
    }

    /// Queues the facts of the sticks attached now.
    fn listed(&mut self) {
        let attached: Vec<StickInfo> = self
            .sticks
            .iter()
            .filter(|s| s.attached)
            .map(Stick::info)
            .collect();
        self.events.push_back(Event::Sticks(SticksFact::Attached(
            !attached.is_empty() || self.unreadable,
        )));
        self.events
            .push_back(Event::Sticks(SticksFact::Listed(attached)));
    }

    fn stick(&mut self, id: &StickId) -> Option<&mut Stick> {
        self.sticks.iter_mut().find(|s| s.id == *id && s.attached)
    }

    /// The next event the script gives, if any.
    fn scripted(&mut self) -> Option<Event> {
        while let Some(step) = self.script.pop_front() {
            match step {
                Scripted::Touch(at) => {
                    self.events.push_back(Event::Input(Input::Touch {
                        at,
                        phase: TouchPhase::Up,
                    }));
                    return Some(Event::Input(Input::Touch {
                        at,
                        phase: TouchPhase::Down,
                    }));
                }
                Scripted::Wheel(at, dy) => {
                    return Some(Event::Input(Input::Wheel { at, dx: 0, dy }));
                }
                Scripted::Key(key) => return Some(Event::Input(Input::Key(key))),
                Scripted::Text(text) => {
                    let mut chars = text.as_str().chars();
                    let Some(first) = chars.next() else {
                        continue;
                    };
                    for c in chars {
                        self.events
                            .push_back(Event::Input(Input::Key(Key::Char(c))));
                    }
                    return Some(Event::Input(Input::Key(Key::Char(first))));
                }
                Scripted::Stick(id, attached) => {
                    if let Some(stick) = self.sticks.iter_mut().find(|s| s.id == id) {
                        stick.attached = attached;
                        self.listed();
                        return self.events.pop_front();
                    }
                }
                Scripted::Unreadable(attached) => {
                    self.unreadable = attached;
                    self.listed();
                    return self.events.pop_front();
                }
                Scripted::BootMedium(medium) => {
                    return Some(Event::Sticks(SticksFact::BootMedium(medium)));
                }
                Scripted::Wait(ms) => {
                    self.pass(ms);
                    return Some(Event::Time(self.time()));
                }
                Scripted::Usb(devices) => {
                    self.usb = devices;
                    if self.watching {
                        return Some(Event::Devices(DevicesFact::Usb(self.usb.clone())));
                    }
                }
                Scripted::Screen(edid) => {
                    if self.watching {
                        return Some(Event::Devices(DevicesFact::Screen(edid)));
                    }
                }
                Scripted::Unread(watched) => {
                    if self.watching {
                        return Some(Event::Devices(DevicesFact::Unread(watched)));
                    }
                }
                Scripted::BootUsb(names) => {
                    return Some(Event::Devices(DevicesFact::BootUsb(names)));
                }
                Scripted::Cameras(names) => {
                    let names: Vec<&str> = names.iter().map(Text::as_str).collect();
                    self.camera(&names);
                    if let Some(listed) = self.events.pop_front() {
                        return Some(listed);
                    }
                }
                Scripted::CameraFrame {
                    width,
                    height,
                    luma,
                } => {
                    self.camera_frame(width, height, &luma);
                    if let Some(frame) = self.events.pop_front() {
                        return Some(frame);
                    }
                }
                Scripted::CameraSeen(read) => {
                    self.camera_seen(read);
                    if let Some(seen) = self.events.pop_front() {
                        return Some(seen);
                    }
                }
                Scripted::System(fact) => return Some(Event::System(fact)),
            }
        }
        None
    }

    /// 02 §10's tour-root column, one ask at a time.
    fn answer(&mut self, ask: Ask) -> Answer {
        let device = self.product == Product::Device;
        match ask {
            Ask::Storage(ask) => Answer::Storage(self.storage(ask)),
            Ask::Keep(carry) => {
                self.kept = Some(carry);
                Answer::Kept(Ok(()))
            }
            Ask::Forget => {
                self.kept = None;
                Answer::Forgotten(Ok(()))
            }
            Ask::Host(ask) => Answer::Host(self.host(ask)),
            // Answered in `carry`, which knows the ask's id: the stream is named by it.
            Ask::Camera(_) => Answer::Camera(Err(camera::Failure::Adapter)),
            Ask::Clipboard => Answer::Clipboard(match (&self.clipboard, device) {
                (_, true) => Err(Failure::Unsupported),
                (Some(text), false) => Ok(faraday_text::secret::SecretText::of(text)),
                (None, false) => Err(Failure::Empty),
            }),
            Ask::Print(job) => {
                self.printed.push((job.name.clone(), job.holds_secret));
                self.printed_pdfs.push(job.pdf.expose().to_vec());
                Answer::Printed(Ok(job.name))
            }
            Ask::Entropy => Answer::Entropy(match (self.randomness, &mut self.randomness_left) {
                (None, _) | (_, Some(0)) => Err(Failure::Unavailable),
                (Some(bytes), left) => {
                    if let Some(n) = left {
                        *n -= 1;
                    }
                    let bytes = match &mut self.randomness_drawn {
                        None => bytes,
                        Some(n) => {
                            *n += 1;
                            faraday_crypto::sha256(&[&bytes[..], &n.to_le_bytes()].concat())
                        }
                    };
                    Ok(Entropy {
                        bytes: EntropyBytes::new(bytes),
                        source: EntropySource::Os,
                    })
                }
            }),
            Ask::Memory => Answer::Memory((!self.memory_unknown).then_some(1024)),
            Ask::Settings(text) => {
                if self.product == Product::Starter {
                    self.settings = Some(text);
                    Answer::Settings(Ok(()))
                } else {
                    Answer::Settings(Err(Failure::Unsupported))
                }
            }
            Ask::System(ask) => {
                match &ask {
                    SystemAsk::FindImages { dropped } => self.searches.push(dropped.clone()),
                    SystemAsk::CheckBootFile { path, .. } => self.boot_checks.push(path.clone()),
                    _ => {}
                }
                Answer::System(system(ask, self.sticks_refused, &self.images))
            }
        }
    }

    fn storage(&mut self, ask: StorageAsk) -> StorageAnswer {
        match ask {
            StorageAsk::Read { stick, name } => StorageAnswer::Read(
                self.stick(&stick)
                    .and_then(|s| s.files.get(name.as_str()))
                    .map(|bytes| Secret::new(bytes.clone()))
                    .ok_or(Failure::Gone),
            ),
            StorageAsk::ReadCodes { stick, name } => StorageAnswer::Codes(
                self.stick(&stick)
                    .and_then(|s| s.files.get(name.as_str()))
                    .map(|bytes| picture_codes(bytes))
                    .ok_or(Failure::Gone),
            ),
            StorageAsk::Write {
                stick,
                name,
                bytes,
                replace,
                on_taken,
                ..
            } => {
                let sha = Sha256(faraday_crypto::sha256(bytes.expose()));
                let Some(found) = self.stick(&stick) else {
                    return StorageAnswer::Written(Err(Failure::Gone));
                };
                let taken = found.files.get(name.as_str()).cloned();
                let as_name = match (taken, replace, on_taken) {
                    (Some(old), false, OnTaken::Ask) => {
                        return StorageAnswer::Written(Ok(Written::NameTaken {
                            on_stick: name,
                            sha: Some(Sha256(faraday_crypto::sha256(&old))),
                        }));
                    }
                    (Some(_), false, OnTaken::Beside) => Text::of(&beside(name.as_str())),
                    _ => name,
                };
                found
                    .files
                    .insert(String::from(as_name.as_str()), bytes.expose().clone());
                self.written.push((stick, as_name.clone(), sha));
                StorageAnswer::Written(Ok(Written::Wrote { wrote_as: as_name }))
            }
            StorageAsk::Wipe { stick, name } => StorageAnswer::Wiped(
                self.stick(&stick)
                    .and_then(|s| s.files.remove(name.as_str()))
                    .map(|_| Wiped::Zeroed)
                    .ok_or(Failure::Gone),
            ),
            StorageAsk::Space { stick } => StorageAnswer::Space(
                self.stick(&stick)
                    .map(|_| Room {
                        free: 64 << 20,
                        size: 128 << 20,
                    })
                    .ok_or(Failure::Gone),
            ),
            StorageAsk::ZeroFree { stick, .. } => StorageAnswer::Zeroing(
                self.stick(&stick)
                    .map(|_| Zeroing {
                        next: 0,
                        total: 1,
                        done: true,
                    })
                    .ok_or(Failure::Gone),
            ),
            StorageAsk::MakeEmpty { stick } => StorageAnswer::Emptied(
                self.stick(&stick)
                    .map(|s| s.files.clear())
                    .ok_or(Failure::Gone),
            ),
            StorageAsk::Rename {
                stick, from, to, ..
            } => StorageAnswer::Renamed(match self.stick(&stick) {
                None => Err(Unrenamed::Failed(Failure::Gone)),
                Some(s) if s.files.contains_key(to.as_str()) => Err(Unrenamed::Taken),
                Some(s) => match s.files.remove(from.as_str()) {
                    Some(bytes) => {
                        s.files.insert(String::from(to.as_str()), bytes);
                        Ok(())
                    }
                    None => Err(Unrenamed::Failed(Failure::Gone)),
                },
            }),
            StorageAsk::Name { stick, label } => StorageAnswer::Named(
                self.stick(&stick)
                    .map(|s| s.label = Some(label).filter(|l| !l.is_empty()))
                    .ok_or(faraday_port::storage::NameRefused::Failed(Failure::Gone)),
            ),
            StorageAsk::Hash { stick, name } => StorageAnswer::Hashed(
                self.stick(&stick)
                    .and_then(|s| s.files.get(name.as_str()))
                    .map(|bytes| Sha256(faraday_crypto::sha256(bytes)))
                    .ok_or(Failure::Gone),
            ),
        }
    }
}

impl Stick {
    fn info(&self) -> StickInfo {
        StickInfo {
            id: self.id.clone(),
            label: self.label.clone().unwrap_or_else(|| self.id.0.clone()),
            // A kit folder named `boot` is the stick the computer started from.
            boot: self.id.0.as_str() == "boot",
            serial: None,
            files: self
                .files
                .iter()
                .map(|(name, bytes)| (Text::of(name), bytes.len() as u64))
                .collect(),
            vaults: self
                .files
                .keys()
                .filter(|name| name.ends_with(".kdbx"))
                .map(|name| Text::of(name))
                .collect(),
            make: faraday_port::storage::StickMake::default(),
        }
    }
}

/// `name` with a number before its extension, as a write beside a taken name is made.
fn beside(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((stem, ext)) => format!("{stem} 2.{ext}"),
        None => format!("{name} 2"),
    }
}

/// Every system ask is answered as not carried: the fixtures have no operating system to act on.
fn system(ask: SystemAsk, sticks_refused: bool, images: &[ImageFinding]) -> SystemAnswer {
    let no = || Reason::NotCarried;
    match ask {
        SystemAsk::WriteStick(_) => SystemAnswer::WriteStick(Err(no())),
        SystemAsk::Install => SystemAnswer::Install(Err(no())),
        SystemAsk::Uninstall => SystemAnswer::Uninstall(Err(no())),
        SystemAsk::RemoveBootEntry => SystemAnswer::RemoveBootEntry(Err(no())),
        SystemAsk::RestartIntoFirmware => SystemAnswer::RestartIntoFirmware(Err(no())),
        SystemAsk::RestartFromStick { .. } => SystemAnswer::RestartFromStick(Err(no())),
        SystemAsk::ReadBitLocker => SystemAnswer::ReadBitLocker(None),
        SystemAsk::BitLocker(step) => SystemAnswer::BitLocker {
            step,
            result: Err(no()),
            now: None,
        },
        SystemAsk::ReadRecoveryKey => SystemAnswer::RecoveryKey(Err(no())),
        SystemAsk::ReadVersion {
            disk, serial, size, ..
        } => SystemAnswer::VersionRead {
            disk,
            serial,
            size,
            version: Version {
                result: Err(no()),
                signed: None,
            },
        },
        SystemAsk::ListBootFiles => SystemAnswer::BootFiles {
            folder: Text::of(""),
            files: Vec::new(),
        },
        SystemAsk::JudgeBoot {
            disk,
            serial,
            size,
            sha256,
            want,
            ..
        } => SystemAnswer::BootJudged {
            disk,
            serial,
            size,
            sha256,
            want,
            signed: None,
        },
        SystemAsk::CheckBootFile { path, .. } => SystemAnswer::BootFileChecked {
            path,
            result: Err(no()),
        },
        SystemAsk::FindImages { .. } => SystemAnswer::ImagesFound(images.to_vec()),
        SystemAsk::CheckAgain => SystemAnswer::CheckedAgain,
        SystemAsk::PrepareDemoSticks => {
            SystemAnswer::PrepareDemoSticks(if sticks_refused { Err(no()) } else { Ok(()) })
        }
    }
}

impl Adapters for Fixtures {
    /// 02 §10's tour-root column: an ask is answered at once, the answer coming back through
    /// `poll`; an order is recorded and acted on where it changes what the fixtures report.
    fn carry(&mut self, effect: Effect) {
        match effect {
            Effect::Ask(id, Ask::Camera(on)) => {
                let answer = self.camera_on(id, on.camera);
                self.events.push_back(Event::Answer(id, answer));
            }
            Effect::Ask(id, Ask::System(SystemAsk::WriteStick(_))) if self.write_held => {
                self.held_write = Some(id);
            }
            Effect::Ask(id, Ask::System(SystemAsk::ReadBitLocker)) => {
                let read = SystemAnswer::ReadBitLocker(self.bitlocker.clone());
                self.events
                    .push_back(Event::Answer(id, Answer::System(read)));
            }
            Effect::Ask(id, Ask::System(SystemAsk::BitLocker(step)))
                if self.bitlocker.is_some() =>
            {
                self.held_step = Some((id, step));
            }
            Effect::Ask(id, Ask::System(SystemAsk::ReadRecoveryKey))
                if self.bitlocker.is_some() =>
            {
                self.held_key = Some(id);
            }
            Effect::Ask(id, ask) => {
                let answer = self.answer(ask);
                self.events.push_back(Event::Answer(id, answer));
            }
            Effect::Order(order) => {
                match &order {
                    Order::ToggleStick(id) => {
                        if let Some(stick) = self.sticks.iter_mut().find(|s| s.id == *id) {
                            stick.attached = !stick.attached;
                        }
                        self.listed();
                    }
                    // A window's preview of a device's size: kept, and the display told with it.
                    Order::PreviewSize(chosen) => {
                        if self.product != Product::Device {
                            self.preview = *chosen;
                            let display = self.display();
                            self.events.push_back(Event::Display(display));
                        }
                    }
                    // A turn the shell offers: the frame's sides swap and the display is told.
                    Order::Turn(chosen) => {
                        let shown = self.display();
                        if shown.rotation_offered.is_some() && shown.orientation != *chosen {
                            self.size = Some((shown.height, shown.width, shown.dpi));
                            let display = self.display();
                            self.events.push_back(Event::Display(display));
                        }
                    }
                    Order::Exit(Exit::End) => self.ended = true,
                    Order::CameraOff => self.stream = None,
                    // Every `true` is a check told nothing: the first look tells the list.
                    Order::WatchDevices(on) => {
                        self.watching = *on;
                        if *on {
                            self.events
                                .push_back(Event::Devices(DevicesFact::Usb(self.usb.clone())));
                        }
                    }
                    _ => {}
                }
                self.orders.push(order);
            }
        }
    }

    /// `Start` first and once, then what an answer or a clock step queued, then the script.
    fn poll(&mut self) -> Option<Event> {
        if !self.started {
            self.started = true;
            return Some(self.start());
        }
        if let Some(event) = self.events.pop_front() {
            return Some(event);
        }
        self.scripted()
    }
}

/// One step of an input script.
#[derive(Clone)]
pub enum Scripted {
    /// A press and its release at the point.
    Touch(Point),
    /// The wheel turned over this point, so many pixels down the page.
    Wheel(Point, i16),
    /// A press of the key.
    Key(Key),
    /// Typed, one key a character.
    Text(Text),
    /// A stick plugged in or pulled out.
    Stick(StickId, bool),
    /// A stick the disk process cannot list (one with no file system it reads) plugged in or
    /// pulled out: the kernel shows storage attached, and nothing more is listed.
    Unreadable(bool),
    /// The medium Faraday started from, as the device's adapter reads its record: known, two
    /// sticks of this build, or none found.
    BootMedium(BootMedium),
    /// The clock moves on by this many milliseconds.
    Wait(u64),
    /// The USB devices attached now, told while the device check watches.
    Usb(Vec<UsbDevice>),
    /// The screen's EDID changed to this, told while the device check watches.
    Screen(Option<Edid>),
    /// A look at this source failed, told while the device check watches.
    Unread(Watched),
    /// The USB devices present when the start window closed, by name: told whether or not the
    /// device check watches, as the adapter tells it at every start.
    BootUsb(Vec<Text>),
    /// The machine lists these cameras (by name), told as [`Fixtures::camera`] tells them.
    Cameras(Vec<Text>),
    /// The running stream sends a frame of grey levels; nothing while no stream runs.
    CameraFrame {
        /// The frame's width in pixels.
        width: u16,
        /// The frame's height in pixels.
        height: u16,
        /// One luma byte a pixel, row by row.
        luma: Vec<u8>,
    },
    /// One scan pass of the running stream saw a code, read or not.
    CameraSeen(bool),
    /// The Starter's operating system tells a fact (this computer, what is installed, the boot
    /// entry), as the system adapter does.
    System(SystemFact),
}

/// A camera's grey frame of a QR code of `payload`, four pixels a module inside its quiet zone.
/// Digits are drawn in numeric mode, as a SeedQR is, and anything else as bytes.
/// A stick's picture decoded as the disk process decodes it: its bytes and its codes, none when
/// none read.
#[expect(
    clippy::disallowed_methods,
    reason = "the token that counts nothing, for a fixture's picture (docs/COMPUTE.md §3)"
)]
fn picture_codes(bytes: &[u8]) -> Codes {
    let c = faraday_crypto::work::Compute::unchecked();
    let codes = faraday_files::qr_in_png(&c, bytes).unwrap_or_default();
    Codes {
        picture: Secret::new(bytes.to_vec()),
        codes: codes.iter().map(|k| Secret::new(k.clone())).collect(),
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "the token that counts nothing, for a fixture's picture (docs/COMPUTE.md §3)"
)]
fn qr_frame(payload: &[u8]) -> (u16, u16, Vec<u8>) {
    use faraday_codec::qr::{self, Ecc, Payload, QUIET_ZONE};
    let c = faraday_crypto::work::Compute::unchecked();
    let data = if !payload.is_empty() && payload.iter().all(u8::is_ascii_digit) {
        Payload::Numeric(payload)
    } else {
        Payload::Bytes(payload)
    };
    let Ok(matrix) = qr::encode(&c, data, Ecc::Low) else {
        return (0, 0, Vec::new());
    };
    let (w, h, luma) = matrix.to_luma(4, QUIET_ZONE);
    match (u16::try_from(w), u16::try_from(h)) {
        (Ok(w), Ok(h)) => (w, h, luma),
        _ => (0, 0, Vec::new()),
    }
}
