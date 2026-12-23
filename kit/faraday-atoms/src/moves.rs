//! An area that takes the pointer's moves over it: what a person moves the pointer over to add
//! randomness of their own (`docs/OWN-RANDOMNESS.md` §2.1). Every other control only shows that the
//! pointer is over it.

use std::sync::Arc;

use crate::ui::Ui;
use crate::{Pressed, Shape, hit_at};
use faraday_tokens::palette::Paint;

/// What a move over the area sends, from its place in the frame's pixels; `None` once it left.
type To<A> = Arc<dyn Fn(Option<(u16, u16)>) -> A + Send + Sync>;

/// The area of this frame that takes the pointer's moves, and what a move over it sends.
pub struct Moves<A> {
    /// The press the area's own hit sends, by which it is told from what stands over it.
    pub press: A,
    to: To<A>,
}

impl<A: 'static> Moves<A> {
    /// The area for the root the page is drawn in.
    #[must_use]
    pub fn lifted<B: 'static>(
        self,
        lift: impl Fn(A) -> B + Copy + Send + Sync + 'static,
    ) -> Moves<B> {
        let to = self.to;
        Moves {
            press: lift(self.press),
            to: Arc::new(move |at| lift(to(at))),
        }
    }
}

impl<A: Pressed> Ui<'_, A> {
    /// An area of `shape` that takes the pointer's moves: `press` is its own press, `to` what a
    /// move over it sends, the place in the frame's pixels, and `None` once the pointer leaves it.
    pub fn takes_moves(
        &mut self,
        shape: Shape,
        ink: Paint,
        press: A,
        to: fn(Option<(u16, u16)>) -> A,
    ) {
        self.press(shape, ink, press.clone());
        self.moves = Some(Moves {
            press,
            to: Arc::new(to),
        });
    }
}

impl<R: Pressed> crate::FrameOut<R> {
    /// What the pointer at `at` sends the area under it, where that is the topmost thing there and
    /// takes its moves.
    #[must_use]
    pub fn move_over(&self, at: (i32, i32)) -> Option<R> {
        let area = self.moves.as_ref()?;
        let hit = hit_at(&self.hits, at.0, at.1)?;
        let over = hit.press == area.press && hit.rect.contains(at.0, at.1);
        let place = (u16::try_from(at.0).ok()?, u16::try_from(at.1).ok()?);
        over.then(|| (area.to)(Some(place)))
    }

    /// What the area is sent once the pointer has left it.
    #[must_use]
    pub fn move_off(&self) -> Option<R> {
        self.moves.as_ref().map(|area| (area.to)(None))
    }
}
