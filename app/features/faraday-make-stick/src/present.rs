//! What Make a stick shows at each step, through the step-flow template and the kit's blocks: the
//! Image list and the disks, What to write?, Confirm with the Name, the write's progress and how
//! it ended (STARTER §3.2, §3.3).

use faraday_kernel::{Line, Show, View, Worded};
use faraday_organisms::content::{Block, Content, EmptyModel};
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, ChoiceModel, KeyFn, Offered, OptionRow,
    ProgressLineModel, PublicField, RowModel, Shown, Style, SwitchModel, Typing,
};
use faraday_paper::build::Fit;
use faraday_port::Text;
use faraday_port::system::{Computer, Disk};
use faraday_present::{ChoiceLine, FlowPress, ShowFlow, system_reason_words};
use faraday_strings::{EN, Strings};

use crate::found::{self, Image, Missing};
use crate::pick::{self, Making, STICK_MAX_BYTES, Unlike};
use crate::state::{Progress, Stage};
use crate::{Answer, Boot, Card, MakeStick, Own, Press, Refusal, Step, Write};

type Pressing = FlowPress<Step, Press>;
type Blocks<'s> = Vec<Block<'s, Pressing>>;

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Refusal::NoWriter => Line::Fixed(s.starter_no_writer),
            Refusal::NoImage(Making::Stick) => Line::Fixed(s.starter_no_stick_image),
            Refusal::NoImage(Making::PiCard) => Line::Fixed(s.starter_no_pi_image),
            Refusal::NoDisk(Making::Stick) => Line::Fixed(s.starter_disks_stick),
            Refusal::NoDisk(Making::PiCard) => Line::Fixed(s.starter_disks_card),
            Refusal::Disk(why) => Line::Filled(why.words()),
            Refusal::SameBuild => Line::Fixed(s.starter_mode_same),
            Refusal::BootOnly => Line::Fixed(s.starter_mode_boot_only),
            Refusal::NoBootFile => Line::Fixed(s.starter_boot_signed_sub),
            Refusal::Checking => Line::Fixed(s.starter_boot_checking),
            Refusal::Reading => Line::Fixed(s.starter_mode_reading),
            Refusal::Name(why) => Line::Fixed(why.words()),
            Refusal::NotConfirmed(Making::Stick) => Line::Fixed(s.starter_not_confirmed_stick),
            Refusal::NotConfirmed(Making::PiCard) => Line::Fixed(s.starter_not_confirmed_card),
            Refusal::Writing => Line::Fixed(s.starter_writing_title),
        }
    }
}

impl faraday_kernel::Refused for Refusal {}

/// A size as a person reads it: GB from 1 GB, MB below.
fn size_text(s: &Strings, bytes: u64) -> Text {
    if bytes >= 1_000_000_000 {
        let gb = bytes.saturating_add(500_000_000) / 1_000_000_000;
        Text::fill(s.starter_size_gb, &[&Text::num(gb)])
    } else {
        Text::fill(s.starter_size_mb, &[&Text::num(bytes.div_ceil(1_000_000))])
    }
}

/// What is on a disk: a Faraday stick and its version, or its volumes, files or "Empty".
fn contents(s: &Strings, d: &Disk) -> Text {
    if let Some(f) = &d.faraday {
        let version = if f.read {
            Text::of(&faraday_paper::build::version(f.release.as_deref()))
        } else {
            Text::of(s.starter_version_not_read)
        };
        return Text::fill(s.starter_on_faraday, &[&version]);
    }
    if d.volumes.is_empty() {
        return Text::of(s.starter_on_empty);
    }
    if d.volumes.iter().any(|v| v.encrypted) {
        return Text::of(s.starter_on_encrypted);
    }
    let n = d.volumes.len();
    let count = if n == 1 {
        Text::of(s.starter_on_volume)
    } else {
        Text::fill(
            s.starter_on_volumes,
            &[&Text::num(u64::try_from(n).unwrap_or(u64::MAX))],
        )
    };
    let files = match (d.volumes.iter().any(|v| v.files), n) {
        (false, _) => s.starter_on_no_files,
        (true, 1) => s.starter_volume_has_files,
        (true, _) => s.starter_on_files_them,
    };
    Text::joined(&[count.as_str(), files], ", ")
}

/// Why a disk looks unlike a stick, as its row says it first.
fn unlike_text(s: &Strings, why: Unlike) -> Text {
    match why {
        Unlike::Fixed => Text::of(s.starter_unlike_fixed),
        Unlike::Large => Text::fill(s.starter_unlike_large, &[&size_text(s, STICK_MAX_BYTES)]),
        Unlike::Foreign => Text::of(s.starter_unlike_foreign),
    }
}

/// A disk's row: its maker and model over why it is refused or looks unlike a stick, its size
/// and what is on it.
fn row_text(s: &Strings, d: &Disk, why: Option<&pick::Refused>) -> (Text, Text) {
    let label = pick::label(d);
    let head = if label.is_empty() {
        Text::of(s.starter_disk_unnamed)
    } else {
        label
    };
    let first = match why {
        Some(r) => Some(r.words()),
        None => pick::unlike(d).map(|u| unlike_text(s, u)),
    };
    let size = size_text(s, d.size);
    let on = contents(s, d);
    let line = match &first {
        Some(f) => Text::joined(&[f.as_str(), size.as_str(), on.as_str()], " · "),
        None => Text::joined(&[size.as_str(), on.as_str()], " · "),
    };
    (head, line)
}

/// The entry this computer's boot menu usually lists the stick as (STARTER §3.2 Done): none
/// where the stick reports neither maker nor model.
fn boot_menu(s: &Strings, computer: Option<&Computer>, stick: &str) -> Option<Text> {
    if stick.is_empty() {
        return None;
    }
    let entry = match computer {
        Some(c)
            if (has(c.maker.as_str(), "lenovo") && !has(c.family.as_str(), "thinkpad"))
                || has(c.maker.as_str(), "framework") =>
        {
            s.starter_boot_menu_efi_usb_device
        }
        Some(c) if has(c.maker.as_str(), "hp") || has(c.maker.as_str(), "hewlett") => {
            s.starter_boot_menu_hp
        }
        Some(_) | None => s.starter_boot_menu_default,
    };
    Some(Text::fill(
        s.starter_boot_menu_value,
        &[&Text::fill(entry, &[stick])],
    ))
}

/// Whether `hay` holds `needle`, letters in either case.
fn has(hay: &str, needle: &str) -> bool {
    hay.as_bytes()
        .windows(needle.len())
        .any(|w| w.eq_ignore_ascii_case(needle.as_bytes()))
}

/// A caution line in the body's size.
fn caution<'s>(text: Shown<'s>) -> Block<'s, Pressing> {
    Block::Caution(CautionModel {
        text,
        size: CautionSize::Body,
    })
}

/// The share of a stage done, 0 to 1, in thousandths.
fn share(p: &Progress) -> f32 {
    const WHOLE: u16 = 1000;
    let per_mille = p.done.min(p.total).saturating_mul(u64::from(WHOLE)) / p.total.max(1);
    f32::from(u16::try_from(per_mille).unwrap_or(WHOLE)) / f32::from(WHOLE)
}

impl MakeStick {
    /// What the page's gate answers for a press of the flow's own.
    fn offered(&self, view: &View<'_>, press: Press) -> Offered<Pressing> {
        let own = Own::from(press.clone());
        faraday_present::own_offer(self, &own, FlowPress::Own(press), view)
    }

    /// A stick, or a card.
    fn stick(&self) -> bool {
        self.making == Making::Stick
    }

    /// The Image section: the images that can be written, one ticked, and Not found.
    fn image_blocks<'s>(&'s self, s: &'static Strings) -> Blocks<'s> {
        let list = self.listed();
        let missing = found::missing(&self.seen.wanted, &self.images.findings, self.making);
        if list.is_empty() && missing.is_empty() {
            // Nothing to write and the finder has answered: what the page cannot do, said once.
            return if self.images.looking {
                Vec::new()
            } else {
                vec![caution(Shown::plain(if self.stick() {
                    s.starter_no_stick_image
                } else {
                    s.starter_no_pi_image
                }))]
            };
        }
        let mut blocks = vec![Block::Heading(Shown::plain(s.starter_images))];
        if !list.is_empty() {
            let on = found::chosen(&list, self.image.as_deref()).map(Image::key);
            let rows = list
                .iter()
                .map(|i| OptionRow {
                    name: Shown::made(Text::of(i.name())),
                    line: Shown::made(image_line(s, i)),
                    on: on == Some(i.key()),
                    press: FlowPress::Own(Press::Image(Text::of(i.key()))),
                    tip: None,
                })
                .collect();
            blocks.push(Block::Choose(ChoiceModel {
                rows,
                more: None,
                enabled: self.writing.is_none(),
            }));
        }
        if !missing.is_empty() {
            blocks.push(Block::Heading(Shown::plain(s.starter_images_missing)));
            let rows = missing
                .iter()
                .map(|m| {
                    let (name, line) = match m {
                        Missing::Wanted(n) => (*n, Text::of(s.starter_image_download)),
                        Missing::Mismatch(n) => (*n, Text::of(s.starter_image_mismatch)),
                        Missing::Other(n, needs) => {
                            (*n, Text::fill(s.starter_image_other, &[*needs]))
                        }
                    };
                    RowModel::info(Shown::made(Text::of(name)), Shown::made(line))
                })
                .collect();
            blocks.push(Block::Rows(rows));
        }
        blocks
    }

    /// Which stick? or Which card?: what cannot be done, the Image section, a Pi card's boards,
    /// and every listed disk, none chosen for the person, the refused ones dimmed with why.
    fn disk_card<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Blocks<'s> {
        let mut blocks = Vec::new();
        if self.seen.no_writer {
            blocks.push(caution(Shown::plain(s.starter_no_writer)));
        }
        blocks.extend(self.image_blocks(s));
        if !self.stick() {
            blocks.push(Block::Heading(Shown::plain(s.starter_pi_supported_boards)));
            blocks.push(Block::Heading(Shown::plain(s.starter_pi_cameras)));
        }
        let offered = pick::offered(&self.seen.disks, self.making);
        let mut texts: Vec<(Text, Text)> = offered
            .iter()
            .map(|(d, why)| row_text(s, d, why.as_ref()))
            .collect();
        // Rows that would read the same each add what tells them apart.
        let same: Vec<bool> = (0..texts.len())
            .map(|i| {
                texts
                    .iter()
                    .enumerate()
                    .any(|(j, t)| j != i && *t == texts[i])
            })
            .collect();
        for ((text, (d, _)), same) in texts.iter_mut().zip(&offered).zip(same) {
            if !same {
                continue;
            }
            text.1 = if d.serial.is_empty() {
                Text::fill(s.starter_row_device, &[&text.1, &d.device])
            } else {
                Text::fill(s.starter_row_serial, &[&text.1, &d.serial])
            };
        }
        let rows = offered
            .iter()
            .zip(texts)
            .map(|((d, _), (head, line))| {
                let chosen = self.disk.as_ref().is_some_and(|c| c.is(d));
                let press = self.offered(view, Press::Disk(d.id.duplicate()));
                RowModel::pick(Shown::made(head), Shown::made(line), press).chosen(chosen)
            })
            .collect();
        let empty = if self.stick() {
            s.starter_no_disks_stick
        } else {
            s.starter_no_disks_card
        };
        blocks.push(Block::List {
            rows,
            empty: EmptyModel {
                line: Shown::plain(empty),
                ways: Vec::new(),
            },
        });
        blocks
    }

    /// What to write?: New Faraday stick or Replace Faraday, keep data, the boot file for a
    /// stick, and Clear the whole stick first for a new one. The Name is on Confirm.
    fn what_card<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Blocks<'s> {
        let faraday = self.chosen_disk().is_some_and(|d| d.faraday.is_some());
        let mut rows = Vec::new();
        if self.keep_offered() {
            rows.push(OptionRow {
                name: Shown::plain(s.starter_mode_keep),
                line: Shown::plain(if self.reading.is_some() {
                    s.starter_mode_reading
                } else {
                    s.starter_mode_keep_sub
                }),
                on: self.write == Write::Keep,
                press: FlowPress::Own(Press::Write(Write::Keep)),
                tip: None,
            });
        }
        rows.push(OptionRow {
            name: Shown::plain(if self.stick() {
                s.starter_mode_whole_stick
            } else {
                s.starter_mode_whole_card
            }),
            line: Shown::plain(if faraday {
                s.starter_mode_whole_data_sub
            } else {
                s.starter_mode_whole_sub
            }),
            on: self.write == Write::Whole,
            press: FlowPress::Own(Press::Write(Write::Whole)),
            tip: None,
        });
        let mut blocks = vec![Block::Choose(ChoiceModel {
            rows,
            more: None,
            enabled: true,
        })];
        // Why the stick's version could not be read: Keep data is unticked then.
        if let Some(why) = &self.unread.0
            && self.write != Write::Keep
        {
            blocks.push(caution(Shown::made(system_reason_words(why, s))));
        }
        // Keep data's fact; the same build is the Continue's own refusal.
        if self.write == Write::Keep && self.keep_fit() != Some(Fit::Same) {
            blocks.push(caution(Shown::plain(s.starter_mode_keep_fact)));
        }
        if self.boot_offered() {
            blocks.extend(self.boot_blocks(view, s));
        }
        if self.clear_offered() {
            let minutes = self
                .chosen_disk()
                .map_or(0, |d| pick::clear_minutes(d.size));
            blocks.push(Block::Switch(SwitchModel {
                on: self.clear_first,
                offered: self.offered(view, Press::Clear),
                label: Shown::plain(s.starter_clear_first),
            }));
            blocks.push(Block::Heading(Shown::made(Text::fill(
                s.starter_clear_adds,
                &[&Text::num(minutes)],
            ))));
        }
        blocks
    }

    /// Boot file: the release's or One I signed, its `.efi` files, and the check of the one
    /// taken.
    fn boot_blocks<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Blocks<'s> {
        let mut blocks = vec![
            Block::Heading(Shown::plain(s.starter_boot_file)),
            Block::Choose(ChoiceModel {
                rows: vec![
                    OptionRow {
                        name: Shown::plain(s.starter_boot_release),
                        line: Shown::plain(""),
                        on: self.boot == Boot::Release,
                        press: FlowPress::Own(Press::Boot(Boot::Release)),
                        tip: None,
                    },
                    OptionRow {
                        name: Shown::plain(s.starter_boot_signed),
                        line: Shown::plain(s.starter_boot_signed_sub),
                        on: self.boot == Boot::Signed,
                        press: FlowPress::Own(Press::Boot(Boot::Signed)),
                        tip: None,
                    },
                ],
                more: None,
                enabled: true,
            }),
        ];
        if self.boot != Boot::Signed {
            return blocks;
        }
        let signed = &self.signed;
        if let (Some(folder), false) = (&signed.folder, signed.listing) {
            blocks.push(Block::Heading(Shown::made(Text::fill(
                s.starter_boot_in,
                &[folder],
            ))));
            let rows = signed
                .files
                .iter()
                .map(|f| {
                    let press = self.offered(view, Press::BootFile(f.duplicate()));
                    RowModel::pick(
                        Shown::made(Text::of(found::file_name(f))),
                        Shown::plain(""),
                        press,
                    )
                    .chosen(signed.chosen.as_ref() == Some(f))
                })
                .collect();
            blocks.push(Block::List {
                rows,
                empty: EmptyModel {
                    line: Shown::made(Text::fill(s.starter_boot_none_in, &[folder])),
                    ways: Vec::new(),
                },
            });
        }
        if signed.checking {
            blocks.push(Block::Heading(Shown::plain(s.starter_boot_checking)));
        }
        match &signed.checked {
            Some(Ok((_, signer))) => {
                let name = if signer.subject.is_empty() {
                    Shown::plain(s.starter_boot_signer_unnamed)
                } else {
                    Shown::plain(&signer.subject)
                };
                blocks.push(Block::fact(Shown::plain(s.starter_boot_cert_name), name));
                blocks.push(Block::fact_mono(
                    Shown::plain(s.starter_boot_fingerprint),
                    Shown::plain(&signer.fingerprint),
                ));
            }
            Some(Err(why)) => blocks.push(caution(Shown::made(system_reason_words(why, s)))),
            None => {}
        }
        blocks
    }

    /// Confirm: the disk as it is now, what is written over it, the Name for a new stick or
    /// card, and the warning the write carries; or, where the disk changed, Choose again.
    fn confirm_card<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Blocks<'s> {
        let Some(disk) = self.chosen_disk() else {
            let press = self.offered(view, Press::ChooseAgain);
            return vec![
                caution(Shown::plain(if self.stick() {
                    s.starter_not_confirmed_stick
                } else {
                    s.starter_not_confirmed_card
                })),
                Block::Buttons(vec![ButtonModel::new(
                    Shown::plain(s.starter_choose_again),
                    Style::Tonal,
                    press,
                )]),
            ];
        };
        let label = pick::label(disk);
        let mut blocks = vec![
            Block::fact(
                Shown::plain(if self.stick() {
                    s.starter_stick
                } else {
                    s.starter_card
                }),
                if label.is_empty() {
                    Shown::plain(s.starter_disk_unnamed)
                } else {
                    Shown::made(label)
                },
            ),
            Block::fact(
                Shown::plain(s.starter_size),
                Shown::made(size_text(s, disk.size)),
            ),
            Block::fact_mono(Shown::plain(s.starter_device), Shown::plain(&disk.device)),
            Block::fact_mono(
                Shown::plain(s.starter_serial),
                if disk.serial.is_empty() {
                    Shown::plain(s.starter_serial_none)
                } else {
                    Shown::plain(&disk.serial)
                },
            ),
            Block::fact(
                Shown::plain(s.starter_disk_contents_row),
                Shown::made(contents(s, disk)),
            ),
        ];
        let list = self.listed();
        if let Some(image) = found::chosen(&list, self.image.as_deref()) {
            blocks.push(Block::fact_mono(
                Shown::plain(s.starter_writes),
                Shown::made(Text::of(image.name())),
            ));
            if self.boot_offered() {
                blocks.push(self.boot_fact(s));
            }
            blocks.extend(self.name_blocks(view, s));
            if self.clear_offered() && self.clear_first {
                blocks.push(Block::fact(
                    Shown::plain(s.starter_clear_row),
                    Shown::made(Text::fill(
                        s.starter_clear_row_value,
                        &[&Text::num(pick::clear_minutes(disk.size))],
                    )),
                ));
            }
            blocks.push(Block::fact_mono(
                Shown::plain(s.starter_build),
                match image.build() {
                    Some(b) => Shown::made(Text::of(b)),
                    None => Shown::plain(s.starter_build_unknown),
                },
            ));
            blocks.push(Block::fact_mono(
                Shown::plain(s.starter_img_sha),
                Shown::made(Text::of(image.key())),
            ));
        }
        blocks.extend(self.warnings(s, disk));
        blocks
    }

    /// The boot file Confirm names: the release's, or one signed with its certificate's name.
    fn boot_fact<'s>(&'s self, s: &'static Strings) -> Block<'s, Pressing> {
        let value = match (&self.boot, &self.signed.checked) {
            (Boot::Signed, Some(Ok((file, signer)))) => {
                let who = if signer.subject.is_empty() {
                    s.starter_boot_signer_unnamed
                } else {
                    signer.subject.as_str()
                };
                Shown::made(Text::joined(&[who, file.sha256.as_str()], " · "))
            }
            (Boot::Signed, _) => Shown::plain(s.starter_boot_signed),
            (Boot::Release, _) => Shown::plain(s.starter_boot_release),
        };
        Block::fact(Shown::plain(s.starter_boot_file), value)
    }

    /// The Name, for a new stick or card: the text field, empty at first, and what FAT writes.
    fn name_blocks<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Blocks<'s> {
        if self.write != Write::Whole {
            return Vec::new();
        }
        let read = self.name.read(0);
        let mut field = faraday_present::text_field_model(
            &read,
            Some(Shown::plain(s.starter_name_label)),
            self.naming,
            self.offered(view, Press::NameField),
            |p| FlowPress::Own(Press::NameAt(p)),
            KeyFn::new(Typing::Public(PublicField::Name), |t| {
                FlowPress::Own(Press::NameKey(t))
            }),
        );
        let label = self.name_label();
        field.error = label.err().map(|why| Shown::plain(why.words()));
        let mut blocks = vec![Block::Field(field)];
        if let Ok(Some(l)) = label {
            blocks.push(Block::Heading(Shown::made(Text::fill(
                s.starter_name_written_as,
                &[&pick::shown(&l)],
            ))));
        }
        blocks
    }

    /// The warning the write carries: a newer Faraday replaced by an older one, a dev build.
    fn warnings<'s>(&'s self, s: &'static Strings, disk: &Disk) -> Blocks<'s> {
        if self.write != Write::Keep {
            return Vec::new();
        }
        match self.keep_fit() {
            Some(Fit::Newer) => {
                let held = disk.faraday.as_ref().and_then(|f| f.release.as_deref());
                let version = Text::of(&faraday_paper::build::version(held));
                vec![
                    caution(Shown::made(Text::fill(s.starter_keep_newer, &[&version]))),
                    caution(Shown::plain(s.starter_keep_older_case)),
                ]
            }
            Some(Fit::Dev) => vec![caution(Shown::plain(s.starter_keep_dev))],
            Some(Fit::Fits | Fit::Same) | None => Vec::new(),
        }
    }

    /// Writing: the stage under way and how much of it is done.
    fn writing_card<'s>(&'s self, s: &'static Strings) -> Blocks<'s> {
        let Some(p) = &self.writing else {
            return Vec::new();
        };
        let of = if p.total > 0 {
            Text::fill(
                s.starter_progress_bytes,
                &[&size_text(s, p.done), &size_text(s, p.total)],
            )
        } else {
            size_text(s, p.done)
        };
        let line = match p.stage {
            Stage::Clearing => s.starter_clearing,
            Stage::Writing => s.starter_progress_writing,
            Stage::ReadingBack => s.starter_reading_back,
        };
        let mut blocks = vec![Block::Progress(ProgressLineModel {
            line: Shown::made(Text::fill(line, &[&of])),
            done: share(p),
        })];
        if self.closing {
            blocks.push(Block::Heading(Shown::plain(s.starter_close_after_write)));
        }
        if p.stage == Stage::Clearing && p.total > 0 {
            let left = pick::clear_minutes(p.total.saturating_sub(p.done));
            blocks.push(Block::Heading(Shown::made(Text::fill(
                s.starter_clearing_left,
                &[&Text::num(left)],
            ))));
        }
        blocks
    }

    /// Written: what was checked, what to do with the stick and its boot menu entry; or Not
    /// written, with the reason the writer gave. Nothing claims success on a failure.
    fn done_card<'s>(&'s self, s: &'static Strings) -> Blocks<'s> {
        match &self.ended.0 {
            Some(Ok(())) => {
                let checked = match (self.making, self.boot) {
                    (Making::PiCard, _) if matches!(self.name_label(), Ok(Some(_))) => {
                        s.starter_checked_card_named
                    }
                    (Making::PiCard, _) => s.starter_checked_card,
                    (Making::Stick, Boot::Signed) => s.starter_checked_boot_signed,
                    (Making::Stick, Boot::Release) => s.starter_checked_boot,
                };
                let mut blocks = vec![
                    Block::Heading(Shown::plain(checked)),
                    Block::Heading(Shown::plain(if self.stick() {
                        s.starter_pull_stick
                    } else {
                        s.starter_pull_card
                    })),
                ];
                let stick = self.chosen_disk().map(pick::label).unwrap_or_default();
                if self.stick()
                    && let Some(entry) = boot_menu(s, self.seen.computer.as_ref(), &stick)
                {
                    blocks.push(Block::fact(
                        Shown::plain(s.starter_boot_menu_label),
                        Shown::made(entry),
                    ));
                }
                blocks
            }
            Some(Err(why)) => vec![caution(Shown::made(system_reason_words(why, s)))],
            None => Vec::new(),
        }
    }
}

/// The line under an image's name: where it was found and its build, or that it is not the
/// release's.
fn image_line(s: &Strings, i: &Image<'_>) -> Text {
    match i {
        Image::Found(f) => Text::fill(
            s.starter_image_found,
            &[found::folder(&f.path), &f.build_id],
        ),
        Image::Given(_) => Text::of(s.starter_dev_image),
    }
}

impl MakeStick {
    /// What Make's page says of what `making` needs: for a stick, the Faraday stick attached
    /// now (its version) or none; for a card, the Pi image found (its build) or none. `ready` is
    /// whether the stick is attached or the image found.
    pub fn card(&self, making: Making) -> Card {
        match making {
            Making::Stick => {
                let stick = self
                    .seen
                    .disks
                    .iter()
                    .find(|d| d.bus == faraday_port::system::Bus::Usb && d.faraday.is_some());
                let version = stick.and_then(|d| d.faraday.as_ref()).map(|f| {
                    if f.read {
                        faraday_paper::build::version(f.release.as_ref().map(Text::as_str))
                    } else {
                        EN.starter_version_not_read.to_string()
                    }
                });
                match version {
                    Some(v) => Card {
                        line: Text::fill(EN.starter_state_stick, &[&v]),
                        ready: true,
                        boot: self.boot_check(),
                        check: self.can_check(),
                        failure: self.check_failure(),
                    },
                    None => Card {
                        line: Text::of(EN.starter_state_no_stick),
                        ready: false,
                        boot: None,
                        check: false,
                        failure: None,
                    },
                }
            }
            Making::PiCard => {
                let list = found::offered(&self.images.findings, self.seen.given.as_ref(), making);
                match list.first() {
                    Some(image) => Card {
                        line: match image.build() {
                            Some(build) => Text::fill(
                                EN.starter_card_version,
                                &[&faraday_paper::build::describe(build)],
                            ),
                            None => Text::of(EN.starter_card_pi_none),
                        },
                        ready: true,
                        boot: None,
                        check: false,
                        failure: None,
                    },
                    None => Card {
                        line: Text::of(EN.starter_card_pi_none),
                        ready: false,
                        boot: None,
                        check: false,
                        failure: None,
                    },
                }
            }
        }
    }
}

impl ShowFlow for MakeStick {
    type Press = Press;

    fn title(&self, st: Step, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Fixed(match st {
            Step::Disk if self.stick() => s.starter_disks_stick,
            Step::Disk => s.starter_disks_card,
            Step::What => s.starter_mode_title,
            Step::Confirm => s.starter_confirm_title,
            Step::Writing => s.starter_writing_title,
            Step::Done => match &self.ended.0 {
                Some(Err(_)) => s.starter_failed_title,
                Some(Ok(())) | None => s.starter_done_title,
            },
        })
    }

    fn choice(&self, a: &Answer, show: &Show<'_>) -> ChoiceLine {
        let s = show.strings();
        ChoiceLine::plain(match a {
            Answer::Disk(t) => Line::Filled(t.duplicate()),
            Answer::Write(_, Write::Keep) => Line::Fixed(s.starter_mode_keep),
            Answer::Write(Making::Stick, Write::Whole) => Line::Fixed(s.starter_mode_whole_stick),
            Answer::Write(Making::PiCard, Write::Whole) => Line::Fixed(s.starter_mode_whole_card),
            Answer::Written(true) => Line::Fixed(s.starter_done_title),
            Answer::Written(false) => Line::Fixed(s.starter_failed_title),
        })
    }

    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Content<'s, Pressing> {
        let s = show.strings();
        Content(match self.at {
            Step::Disk => self.disk_card(view, s),
            Step::What => self.what_card(view, s),
            Step::Confirm => self.confirm_card(view, s),
            Step::Writing => self.writing_card(s),
            Step::Done => self.done_card(s),
        })
    }

    /// Confirm's act names what it writes: Write Faraday for a new stick, Write for keep data,
    /// each a hold where it erases data or goes back to an older release.
    fn onward_label(&self, at: Step, _view: &View<'_>, show: &Show<'_>) -> &'static str {
        let s = show.strings();
        match at {
            Step::Confirm => {
                let faraday = self.chosen_disk().is_some_and(|d| d.faraday.is_some());
                match self.write {
                    Write::Whole if faraday => s.starter_erase_data_hold,
                    Write::Whole => s.starter_write_faraday,
                    Write::Keep if self.keep_fit() == Some(Fit::Newer) => s.starter_keep_older_hold,
                    Write::Keep => s.starter_write,
                }
            }
            Step::Done => s.starter_done,
            Step::Disk | Step::What | Step::Writing => s.starter_continue,
        }
    }

    /// A disk that looks unlike a stick is erased only by a hold that names its size.
    fn onward_text(&self, at: Step, _view: &View<'_>, show: &Show<'_>) -> Option<Text> {
        let disk = self.chosen_disk()?;
        (at == Step::Confirm
            && self.write == Write::Whole
            && disk.faraday.is_none()
            && pick::unlike(disk).is_some())
        .then(|| {
            let s = show.strings();
            Text::fill(s.starter_unlike_hold, &[&size_text(s, disk.size)])
        })
    }

    /// The write is a hold where it erases a Faraday stick's data partition, writes over a disk
    /// that looks unlike a stick, or puts an older release over a newer one (F136).
    fn onward_held(&self, at: Step, _view: &View<'_>, _show: &Show<'_>) -> bool {
        if at != Step::Confirm {
            return false;
        }
        let Some(disk) = self.chosen_disk() else {
            return false;
        };
        match self.write {
            Write::Whole => disk.faraday.is_some() || pick::unlike(disk).is_some(),
            Write::Keep => self.keep_fit() == Some(Fit::Newer),
        }
    }

    /// Done's next things: Start this computer from the stick, or Try again after a failure.
    fn ways_on(&self, at: Step, _view: &View<'_>, show: &Show<'_>) -> Vec<(&'static str, Press)> {
        let s = show.strings();
        match (at, &self.ended.0) {
            (Step::Done, Some(Ok(()))) if self.stick() => {
                vec![(s.starter_item_start, Press::Start)]
            }
            (Step::Done, Some(Err(_))) => vec![(s.starter_try_again, Press::TryAgain)],
            _ => Vec::new(),
        }
    }
}
