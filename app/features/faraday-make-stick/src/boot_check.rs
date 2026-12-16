//! The check of a Faraday stick's boot partition against the release (STARTER §10.4): the line it
//! shows on Make's stick card, the judgement of a partition that differs only by a boot file the
//! person signed, and Check this stick on Windows, where the partition is the elevated copy's to
//! read. A line belongs to the release it was asked about.

use faraday_kernel::FlowMsg;
use faraday_port::Text;
use faraday_port::system::{
    BootCheck, Bus, Disk, JudgeBoot, Os, ReadVersion, Reason, Version, boot_check,
};

use crate::found;
use crate::pick::Making;
use crate::state::{DiskKey, Read};
use crate::update::Fx;
use crate::{MakeStick, Own};

/// A judged partition: the disk, the partition's sum and the release's boot sum it was judged
/// against.
pub(crate) type Sum = (DiskKey, Text, Text);

/// What was judged of boot partitions this session, kept only while the disk stays attached.
pub struct Judged {
    /// Each partition judged, with whether it is the release's with a boot file the person signed.
    pub(crate) done: Vec<(Sum, bool)>,
    /// The disks and releases a check could not judge: said on the card, and not asked again.
    pub(crate) unjudged: Vec<(DiskKey, Text)>,
    /// Why the last Check this stick did not judge: the disk, the release asked and the reason.
    pub(crate) failed: Option<(DiskKey, Text, Reason)>,
    /// The judgements asked and not answered.
    pub(crate) asked: Vec<Sum>,
    /// The release the Check this stick under way judges by.
    pub(crate) checking: Option<Text>,
}

faraday_kernel::plain_at_lock!(Judged);

impl Judged {
    /// Nothing judged.
    pub(crate) fn new() -> Judged {
        Judged {
            done: Vec::new(),
            unjudged: Vec::new(),
            failed: None,
            asked: Vec::new(),
            checking: None,
        }
    }

    /// Keeps only what concerns a disk still attached: one unplugged may be rewritten elsewhere
    /// and is read afresh when plugged back.
    pub(crate) fn keep_attached(&mut self, disks: &[Disk]) {
        let here = |k: &DiskKey| {
            disks
                .iter()
                .any(|d| (&d.id, &d.serial, d.size) == (&k.0, &k.1, k.2))
        };
        self.done.retain(|(k, _)| here(&k.0));
        self.unjudged.retain(|(k, _)| here(k));
        self.asked.retain(|k| here(&k.0));
        if self.failed.as_ref().is_some_and(|(k, ..)| !here(k)) {
            self.failed = None;
        }
    }
}

fn key_of(d: &Disk) -> DiskKey {
    (d.id.duplicate(), d.serial.duplicate(), d.size)
}

fn dup_key(k: &DiskKey) -> DiskKey {
    (k.0.duplicate(), k.1.duplicate(), k.2)
}

fn dup_sum(k: &Sum) -> Sum {
    (dup_key(&k.0), k.1.duplicate(), k.2.duplicate())
}

impl MakeStick {
    /// The first Faraday stick attached, as the card names it.
    fn stick_disk(&self) -> Option<&Disk> {
        self.seen
            .disks
            .iter()
            .find(|d| d.bus == Bus::Usb && d.faraday.is_some())
    }

    /// The release's stick image: its boot sum and where it is read from.
    fn release(&self) -> Option<(Text, faraday_port::system::Source)> {
        let list = found::offered(
            &self.images.findings,
            self.seen.given.as_ref(),
            Making::Stick,
        );
        let image = list.first()?;
        Some((Text::of(image.boot_sha256()?), image.source()))
    }

    fn judgement(&self, disk: &Disk, sum: &str, want: &str) -> Option<bool> {
        self.judged
            .done
            .iter()
            .find(|((k, s, w), _)| {
                (&k.0, &k.1, k.2) == (&disk.id, &disk.serial, disk.size)
                    && s.as_str() == sum
                    && w.as_str() == want
            })
            .map(|(_, signed)| *signed)
    }

    /// Whether Check this stick already found it cannot judge this stick against this release.
    fn check_unjudged(&self) -> bool {
        let (Some(d), Some((want, _))) = (self.stick_disk(), self.release()) else {
            return false;
        };
        self.judged
            .unjudged
            .iter()
            .any(|(k, w)| (&k.0, &k.1, k.2) == (&d.id, &d.serial, d.size) && *w == want)
    }

    /// The Faraday stick's boot partition against the release: read while the disks are listed on
    /// Linux, behind Check this stick on Windows, where no line shows before. A lookup.
    #[must_use]
    pub fn boot_check(&self) -> Option<BootCheck> {
        let disk = self.stick_disk()?;
        let f = disk.faraday.as_ref()?;
        let (want, _) = self.release()?;
        let signed = f
            .boot_sha256
            .as_ref()
            .and_then(|sum| self.judgement(disk, sum.as_str(), want.as_str()));
        boot_check(f, Some(want.as_str()), signed)
    }

    /// Whether Check this stick is offered: on Windows, a Faraday stick attached that has no line
    /// against the release yet (its boot partition not read, or read and not judged), against a
    /// release that lists its sum, and not a stick already found to be beyond judging. A lookup.
    #[must_use]
    pub fn can_check(&self) -> bool {
        let windows = self
            .seen
            .computer
            .as_ref()
            .is_some_and(|c| c.os == Os::Windows);
        windows
            && self.reading.is_none()
            && self
                .stick_disk()
                .and_then(|d| d.faraday.as_ref())
                .is_some_and(|f| !f.read || f.boot_sha256.is_some())
            && self.release().is_some()
            && self.boot_check().is_none()
            && !self.check_unjudged()
    }

    /// Why Check this stick did not judge the stick attached against the release now listed, when
    /// it asked about that stick and release. A lookup.
    #[must_use]
    pub fn check_failure(&self) -> Option<Reason> {
        let disk = self.stick_disk()?;
        let (want, _) = self.release()?;
        if self.boot_check() == Some(BootCheck::Matches) {
            return None;
        }
        if self.check_unjudged() {
            return Some(Reason::NotJudged);
        }
        let (k, asked, why) = self.judged.failed.as_ref()?;
        ((&k.0, &k.1, k.2) == (&disk.id, &disk.serial, disk.size) && *asked == want)
            .then(|| why.clone())
    }

    /// Check this stick: the elevated copy reads the stick's boot partition, one administrator
    /// prompt, and judges it against the release.
    pub(crate) fn check_stick(&mut self) -> Fx {
        if !self.can_check() {
            return Fx::none();
        }
        let (Some(disk), Some((want, source))) = (self.stick_disk(), self.release()) else {
            return Fx::none();
        };
        let key = key_of(disk);
        self.judged.failed = None;
        self.reading = Some(key.0.duplicate());
        self.judged.checking = Some(want);
        let ask = ReadVersion {
            disk: key.0.duplicate(),
            serial: key.1.duplicate(),
            size: key.2,
            source: Some(source),
        };
        Fx::none().ask(ask, key, |(disk, serial, size), v: Version| {
            FlowMsg::Own(Own::Checked(disk, serial, size, v.result, v.signed))
        })
    }

    /// A Check this stick answered: the sum it read and its judgement kept under the release it
    /// was asked for, or why it could not judge.
    pub(crate) fn checked(
        &mut self,
        key: DiskKey,
        result: Result<Read, Reason>,
        signed: Option<bool>,
    ) {
        if self.reading.as_ref() == Some(&key.0) {
            self.reading = None;
        }
        let want = self.judged.checking.take();
        let attached = self
            .seen
            .disks
            .iter()
            .any(|d| (&d.id, &d.serial, d.size) == (&key.0, &key.1, key.2));
        // An answer for a stick no longer attached is not kept: it may be rewritten elsewhere and
        // plugged back.
        if !attached || self.writing.is_some() {
            return;
        }
        let Some(want) = want else {
            return;
        };
        match result {
            Ok(read) => {
                if self.judged.failed.as_ref().is_some_and(|(k, ..)| *k == key) {
                    self.judged.failed = None;
                }
                match (signed, read.1.as_ref()) {
                    (Some(signed), Some(sum)) => {
                        let judged = (dup_key(&key), sum.duplicate(), want);
                        self.judged.done.retain(|(k, _)| *k != judged);
                        self.judged.done.push((judged, signed));
                    }
                    // A read that came back with no judgement of a partition that is not the
                    // release's: it could not be judged, never a match.
                    (None, Some(sum)) if !sum.as_str().eq_ignore_ascii_case(want.as_str()) => {
                        self.not_judged(dup_key(&key), want);
                    }
                    _ => {}
                }
                self.versions.0.retain(|(k, _)| *k != key);
                self.versions.0.push((key, read));
                self.versions.apply(&mut self.seen.disks);
            }
            Err(Reason::NotJudged) => self.not_judged(key, want),
            Err(why) => self.judged.failed = Some((key, want, why)),
        }
    }

    /// Says that the stick `key` cannot be judged against the release whose boot sum is `want`,
    /// and does not ask again.
    fn not_judged(&mut self, key: DiskKey, want: Text) {
        if !self
            .judged
            .unjudged
            .iter()
            .any(|(k, w)| *k == key && *w == want)
        {
            self.judged.unjudged.push((key, want));
        }
    }

    /// Asks the adapter, once per boot partition read, whether each Faraday stick whose boot
    /// partition is not the release's is the release's with a boot file the person signed. On
    /// Linux only: Windows' elevated read answers the judgement with the sum.
    pub(crate) fn judge_boots(&mut self) -> Fx {
        if !self
            .seen
            .computer
            .as_ref()
            .is_some_and(|c| c.os == Os::Linux)
        {
            return Fx::none();
        }
        let Some((want, source)) = self.release() else {
            return Fx::none();
        };
        let mut asks = Vec::new();
        for d in &self.seen.disks {
            let Some(sum) = d.faraday.as_ref().and_then(|f| f.boot_sha256.as_ref()) else {
                continue;
            };
            let key = (key_of(d), sum.duplicate(), want.duplicate());
            let known = sum.as_str().eq_ignore_ascii_case(want.as_str())
                || self.judgement(d, sum.as_str(), want.as_str()).is_some()
                || self
                    .judged
                    .unjudged
                    .iter()
                    .any(|(k, w)| *k == key.0 && *w == want)
                || self.judged.asked.contains(&key);
            if !known {
                asks.push(key);
            }
        }
        let mut fx = Fx::none();
        for key in asks {
            let ask = JudgeBoot {
                disk: key.0.0.duplicate(),
                serial: key.0.1.duplicate(),
                size: key.0.2,
                sha256: key.1.duplicate(),
                want: key.2.duplicate(),
                source: source.clone(),
            };
            self.judged.asked.push(dup_sum(&key));
            fx = fx.and(Fx::none().ask(ask, key, |(k, sum, want), signed| {
                FlowMsg::Own(Own::BootJudged(k.0, k.1, k.2, sum, want, signed))
            }));
        }
        fx
    }

    /// A judgement answered: kept under the whole key, the release it was asked for included; an
    /// answer whose key no longer pends is dropped.
    pub(crate) fn boot_judged(&mut self, key: Sum, signed: Option<bool>) {
        if !self.judged.asked.contains(&key) {
            return;
        }
        self.judged.asked.retain(|k| *k != key);
        match signed {
            Some(signed) => {
                self.judged.done.retain(|(k, _)| *k != key);
                self.judged.done.push((key, signed));
            }
            None => self.not_judged(key.0, key.2),
        }
    }

    /// What the elevated copy read or judged of the disk `id` is no longer on the stick once it
    /// is written.
    pub(crate) fn forget_judged(&mut self, id: &Text) {
        self.judged.unjudged.retain(|(k, _)| k.0 != *id);
        if self
            .judged
            .failed
            .as_ref()
            .is_some_and(|(k, ..)| k.0 == *id)
        {
            self.judged.failed = None;
        }
    }
}
