//! The codex32 item's rules, which read only what they are given (`docs/CODEX32.md` §9).

use faraday_plan::codex32::{C32, index_char, index_of, string_of};
use faraday_plan::{Answers, Medium, Shape, What, Writing};
use faraday_text::Text;

/// Why a string typed back is not accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Differs {
    /// The box (from 1) where it differs from the string made here, or where it stops short or
    /// runs on.
    Box(usize),
    /// Its checksum fails, or it is no codex32 string.
    Checksum,
    /// The box (4 threshold, 5 identifier, 9 index) that is not the set's.
    NotOfSet(usize),
    /// What a camera read is no codex32 string of this set's length.
    NotAString,
    /// A string of the set at this index, which the set's facts mark destroyed: it neither
    /// proves, disproves nor is kept.
    Destroyed(usize),
    /// A string of the set by its header and checksum, and not the one the key here has in its
    /// place: of an older set of the same name, perhaps, or the key's own is.
    NotTheKeys,
}

/// What a string typed back was found to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Found {
    /// The same as the string made here, or a string of the set at the index wanted, its
    /// checksum holding: the index it is.
    Holds(usize),
    /// Something to look at again.
    Differs(Differs),
}

/// What string `typed`, typed back for index `j` of `form`, is: the box that differs from the
/// string made here where there is one; else its checksum, and its header against the set's
/// facts (`docs/CODEX32.md` §9.4): threshold, identifier and the index wanted.
pub fn check(form: &C32, j: usize, typed: &str, made: Option<&str>) -> Found {
    if let Some(want) = made {
        // The whole string, box for box: one that stops short or runs on differs at the box
        // past the shorter one's end.
        let differs = want
            .bytes()
            .zip(typed.bytes())
            .position(|(a, b)| a != b)
            .or_else(|| (want.len() != typed.len()).then(|| want.len().min(typed.len())));
        return match differs {
            Some(p) => Found::Differs(Differs::Box(p + 1)),
            None => Found::Holds(j),
        };
    }
    let Some(s) = faraday_intake::codex32::header(typed) else {
        return Found::Differs(Differs::Checksum);
    };
    // Box 4 is the threshold, 5 to 8 the identifier, 9 the index.
    let header: [(bool, usize); 3] = [
        (s.threshold == form.k, 4),
        (
            s.identifier == form.identifier
                || crate::brk("a_valid_string_that_is_not_the_one_asked_is_not_accepted"),
            5,
        ),
        (s.index == j, 9),
    ];
    match header.iter().find(|(ok, _)| !ok) {
        Some(&(_, b)) => Found::Differs(Differs::NotOfSet(b)),
        None => Found::Holds(j),
    }
}

/// `found`, unless it is a string of the set at an index of `destroyed`: a string whose paper the
/// person destroyed counts for nothing, so it is not taken.
pub fn not_destroyed(found: Found, destroyed: &[usize]) -> Found {
    match found {
        Found::Holds(j)
            if destroyed.contains(&j)
                && !crate::brk("a_destroyed_index_is_neither_taken_nor_made_again") =>
        {
            Found::Differs(Differs::Destroyed(j))
        }
        other => other,
    }
}

/// What typing back strings of a set the device does not hold proved.
#[derive(Debug, PartialEq, Eq)]
pub struct Proof {
    /// The places in `pending` of the strings that now count as checked.
    pub proved: Vec<usize>,
    /// Some string typed does not rebuild the key with the others.
    pub failed: bool,
}

/// Which of the `pending` strings, typed back and not held here, count as checked
/// (`docs/CODEX32.md` §9.4): `good` are the strings already proved. A secret counts when it
/// makes the key's fingerprint; shares count once `need` of them, with those proved, make it,
/// and each share typed after is tested with `need - 1` proved ones. `own` is how many strings of
/// the set the session has with the key, none of them at an index of `good` or `pending`: they
/// make up the rest, so that with `need - 1` of them each share is tested by itself and none is
/// proved by another typed. `rebuilds` says whether the strings given, with those, make the key:
/// `None` when they are not of one set. A share is never proved
/// by the secret, which would make the key with any share beside it.
pub fn prove(
    need: usize,
    own: usize,
    good: &[&str],
    pending: &[&str],
    rebuilds: impl Fn(&[&str]) -> Option<bool>,
) -> Proof {
    let mut out = Proof {
        proved: Vec::new(),
        failed: false,
    };
    let mut base: Vec<&str> = good
        .iter()
        .copied()
        .filter(|s| {
            !faraday_intake::codex32::is_secret(s)
                || crate::brk("a_share_is_never_proved_by_the_secret")
        })
        .collect();
    let mut rest: Vec<(usize, &str)> = Vec::new();
    for (n, &p) in pending.iter().enumerate() {
        if faraday_intake::codex32::is_secret(p) {
            match rebuilds(&[p]) {
                Some(true) => out.proved.push(n),
                Some(false) | None => out.failed = true,
            }
        } else {
            rest.push((n, p));
        }
    }
    if need < 2 {
        out.failed |= !rest.is_empty();
        return out;
    }
    // The key's own strings make up the rest: with enough of them each is tried by itself.
    let need = need - own.min(need - 1);
    if need > 1 && base.len() < need {
        let take = need - base.len();
        if rest.len() < take {
            return out;
        }
        let first: Vec<(usize, &str)> = rest.drain(..take).collect();
        let mut joint = base.clone();
        joint.extend(first.iter().map(|x| x.1));
        if rebuilds(&joint) != Some(true)
            && !crate::brk("strings_that_rebuild_another_key_check_nothing")
        {
            out.failed = true;
            return out;
        }
        out.proved.extend(first.iter().map(|x| x.0));
        base = joint;
    }
    for (n, p) in rest {
        let mut test = vec![p];
        test.extend(base.iter().take(need - 1));
        if rebuilds(&test) == Some(true) {
            out.proved.push(n);
        } else {
            out.failed = true;
        }
    }
    out
}

/// The marks of rotating a set (`docs/CODEX32.md` §9.7 step 2): an old string held, lost or
/// exposed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// The string is still held.
    Held,
    /// The string is lost.
    Lost,
    /// The string is exposed.
    Exposed,
}

/// What rotating a set says once its old strings are marked.
#[derive(Debug, PartialEq, Eq)]
pub enum Rotation {
    /// The held strings to destroy, and those marked lost or exposed.
    Destroy {
        /// Strings still held.
        held: Vec<usize>,
        /// Strings marked lost or exposed.
        out: Vec<usize>,
    },
    /// So many strings may be in other hands that rotating is not enough.
    NotEnough {
        /// How many strings may be in other hands.
        maybe: usize,
    },
}

/// What rotating a set says once its old strings are marked: `marks` are each old string's
/// index and mark.
pub fn rotation(form: &C32, marks: &[(usize, Mark)]) -> Rotation {
    let out: Vec<usize> = marks
        .iter()
        .filter(|(_, m)| *m != Mark::Held)
        .map(|&(j, _)| j)
        .collect();
    let held: Vec<usize> = marks
        .iter()
        .filter(|(_, m)| *m == Mark::Held)
        .map(|&(j, _)| j)
        .collect();
    // Strings whose index is not known may be anywhere.
    let maybe = out.len() + usize::from(form.unknown);
    if maybe > form.need()
        || maybe == form.need()
            && !crate::brk("rotating_is_not_enough_once_the_threshold_of_strings_may_be_out")
    {
        return Rotation::NotEnough { maybe };
    }
    Rotation::Destroy { held, out }
}

/// The next share index a set has not used: BIP 93's order, past every index the set has and
/// every index of `destroyed`, whose string was made once and is gone (a share made there again
/// would be that very string).
pub fn next_index(form: &C32, destroyed: &[usize]) -> Option<usize> {
    faraday_bip::codex32::INDEX_ORDER
        .iter()
        .filter_map(|&c| index_of(c))
        .find(|j| !form.indices.contains(j) && !destroyed.contains(j))
}

/// The name codex32 string `j` of the seed with fingerprint `fp` is written as on a stick
/// (`docs/CODEX32.md` §9.5): `codex32-{fp}-{index}.txt` for the string, `codex32qr-{fp}-{index}.png`
/// for its Codex32QR, the fingerprint and the index in lower case.
pub fn stick_name(what: What, fp: &str, j: usize) -> Option<Text> {
    let What::Written(c) = what else {
        return None;
    };
    if c.form != faraday_plan::KeyForm::Codex32 || c.medium != Medium::File {
        return None;
    }
    let fp = if crate::brk("a_string_is_written_to_a_stick_under_its_lower_case_name") {
        Text::of(fp)
    } else {
        faraday_text::Text::lowercase(fp)
    };
    let index = index_char(j);
    match c.writing {
        Writing::Codex32String => Some(faraday_text::text!("codex32-{}-{index}.txt", fp.as_str())),
        Writing::Codex32Qr => Some(faraday_text::text!("codex32qr-{}-{index}.png", fp.as_str())),
        _ => None,
    }
}

/// The names codex32 string `what` (a file or a Codex32QR picture) is written as on a stick
/// under the plan `(shape, a)`: a string of a split set, its Codex32QR at 48 characters only
/// (`docs/CODEX32.md` §9.5, §10.4).
pub fn stick_names(shape: &Shape, a: &Answers, what: What) -> Vec<Text> {
    let Some((i, j)) = string_of(what) else {
        return Vec::new();
    };
    let Some(f) = a.c32(i).filter(|f| f.k >= 2) else {
        return Vec::new();
    };
    let qr = matches!(what, What::Written(c) if c.writing == Writing::Codex32Qr);
    match shape.seeds.get(i).filter(|x| x.here) {
        Some(x) if !qr || f.length == 48 => stick_name(what, &x.name, j).into_iter().collect(),
        _ => Vec::new(),
    }
}

/// Whether `name` is codex32 string `what`'s file on a stick, for a seed of `shape` here.
pub fn stick_name_is(shape: &Shape, what: What, name: &str) -> bool {
    let Some((i, j)) = string_of(what) else {
        return false;
    };
    shape
        .seeds
        .get(i)
        .filter(|x| x.here)
        .is_some_and(|x| stick_name(what, &x.name, j).is_some_and(|n| n.as_str() == name))
}
