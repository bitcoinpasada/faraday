//! The application kernel (03 §1): features and their messages, effects, `Ctx` and `View`, the
//! shared owners' traits, step flows, locks, navigation, handles and the wording of refusals.
//! It holds no feature's types (A1) and names no root and no kit crate.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

// The derives write `::faraday_kernel::..` paths; inside this crate they name the crate itself.
extern crate self as faraday_kernel;

pub mod carry;
pub mod cx;
pub mod effects;
pub mod feature;
pub mod flow;
pub mod handle;
pub mod lock;
pub mod medium;
pub mod message;
pub mod nav;
pub mod public_code;
pub mod reveal;
pub mod secret;
pub mod shared;
pub mod wired;
pub mod words;

/// What the derives name; `lint-secrets` refuses this path anywhere but in derive output (A14).
#[doc(hidden)]
pub mod __private {
    pub use faraday_port::bytes::Bytes;

    pub trait Sealed {}
}

pub use carry::CarryField;
pub use cx::{
    Clock, ClockLent, Ctx, Derived, Downloads, Edits, Facts, FactsChanged, Handout, HoldDone,
    HoldLent, Memo, Mode, Modes, NoStick, NoteUp, PracticeSamples, Running, SAMPLE_AEZEED,
    SampleText, SelfTest, Show, SignerSamples, Slot, Started, Sticks, SystemFacts, View,
};
pub use effects::{
    AskFor, ChangeFor, ChangeReply, Effects, Fault, Fx, Job, JobKind, JobParts, KeptChangeReply,
    Note, Reply, Route, ViewOrder,
};
pub use feature::{End, Feature, Lock, Notice, Top, route, withheld};
pub use flow::{
    Back, CancelOffer, Ending, Flow, FlowFx, FlowMsg, FlowRefusal, Forget, Navigation, Onward,
    Owed, Reach, StepFlow, Steps, Width, withheld_own,
};
pub use handle::{
    CodeOf, FileId, Gate, KeyId, KruxFrom, NodeKind, SampleAsk, ScanFor, Ticket, Tool, Waiting,
    WaitingSet, WalletId,
};
pub use lock::{
    AtLock, Carried, CarriedFiles, CarryName, CarryValue, FileBox, Holds, INPUT_COUNTS, Loss,
    Losses, MODE_ASKED, MOVED, Moved, Underway, Wiped,
};
pub use message::{Message, Never, Public};
pub use nav::{Frame, FrameSheet, Holder, Nav};
pub use public_code::PublicCode;
pub use secret::{Ack, Keep, Plain, SecretFile, SecretOut, Then};
pub use shared::{AnyChange, Change, ChangeId, Done, Owner, session, settings, vaults};
pub use words::{Allow, Drawn, Line, Refused, Withheld, Worded, failure_words};
