//! Faraday Demo's preview: where the app's frame stands in the window and how the pointer and
//! the host's own presses are carried across (`docs/DESKTOP-HOST.md` §10.2).
//!
//! The app is drawn and handled in its own plane, the frame's pixels. The host (the strip, its
//! menus and the frame's edge) is drawn in the window's pixels over the frame placed in it, and
//! what it drew is carried into the app's plane far from the frame (`HOST_PLANE`), so one list
//! of presses, one Tab order and one set of regions serve both and a press is found where it was
//! drawn. A pointer over a press or region of the host's is carried into that far place, any
//! other into the frame's own pixels (outside them, where nothing is drawn).

use faraday_atoms::{Hit, Pressed, Scrolled};
use faraday_draw::geom::{Rect, Size};
use faraday_port::values::Point;
use faraday_tokens::dims::{HOST_FOCUS_EDGE, HOST_STRIP_H, MARGIN_WIDE};

use crate::root::HostFrame;

/// Where the host's presses and regions stand in the app's plane: far from any frame.
const HOST_PLANE: i32 = 1 << 20;

/// Which of the two planes a pointer is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Plane {
    /// The app's frame's own pixels.
    App,
    /// The host's, drawn in the window's pixels.
    Host,
}

/// The app's frame placed in the window, and the factor that brings the host's pixels to the
/// app's design units' pixels.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Placed {
    /// The frame's place in the window, in pixels.
    pub(crate) at: Rect,
    /// The frame's own size, in pixels.
    pub(crate) frame: (i32, i32),
    /// The app's pixels per host pixel at one design unit: the density the app was drawn at over
    /// the density the host was drawn at.
    pub(crate) host: f32,
}

impl Placed {
    /// The frame, `frame` pixels, centred in the window `window` pixels less the strip's foot
    /// at `strip`, with room for the edge and the margin round it; at its own pixels where it
    /// fits, scaled down to fit where it does not.
    pub(crate) fn of(window: (i32, i32), frame: (i32, i32), f_window: f32, f_app: f32) -> Self {
        let strip = (HOST_STRIP_H * f_window).round() as i32;
        let margin = ((MARGIN_WIDE + HOST_FOCUS_EDGE) * f_window).round() as i32;
        let (room_w, room_h) = (
            (window.0 - 2 * margin).max(1),
            (window.1 - strip - 2 * margin).max(1),
        );
        let (frame_w, frame_h) = (frame.0.max(1), frame.1.max(1));
        let (w, h) = if frame_w <= room_w && frame_h <= room_h {
            (frame_w, frame_h)
        } else {
            let by = (room_w as f32 / frame_w as f32).min(room_h as f32 / frame_h as f32);
            (
                ((frame_w as f32 * by).round() as i32).max(1),
                ((frame_h as f32 * by).round() as i32).max(1),
            )
        };
        Placed {
            at: Rect::new(
                ((window.0 - w) / 2).max(0),
                ((window.1 - strip - h) / 2).max(0),
                w,
                h,
            ),
            frame: (frame_w, frame_h),
            host: f_app / f_window.max(f32::EPSILON),
        }
    }

    /// What the host is told of where the frame stands.
    pub(crate) fn told(&self) -> HostFrame {
        HostFrame {
            x: self.at.x,
            y: self.at.y,
            w: self.at.w,
            h: self.at.h,
        }
    }

    /// A window point in the frame's own pixels; `clamped`, held to the frame's edge first.
    fn in_frame(&self, p: Point, clamped: bool) -> Point {
        let (x, y) = if clamped {
            (
                p.x.clamp(self.at.x, self.at.x + self.at.w - 1),
                p.y.clamp(self.at.y, self.at.y + self.at.h - 1),
            )
        } else {
            (p.x, p.y)
        };
        Point {
            x: ((x - self.at.x) as f32 * self.frame.0 as f32 / self.at.w as f32).floor() as i32,
            y: ((y - self.at.y) as f32 * self.frame.1 as f32 / self.at.h as f32).floor() as i32,
        }
    }

    /// A window point in the host's place in the app's plane.
    fn in_host(&self, p: Point) -> Point {
        Point {
            x: (p.x as f32 * self.host).round() as i32 + HOST_PLANE,
            y: (p.y as f32 * self.host).round() as i32 + HOST_PLANE,
        }
    }

    /// The point `p` of the window carried into the plane it is in: the host's where one of its
    /// presses or regions (`zone`, in the window's pixels) holds it, else the frame's. `held` is
    /// the plane a press began in, which a drag stays in, the frame's edge holding it.
    pub(crate) fn carry(&self, p: Point, zone: &[Rect], held: Option<Plane>) -> (Point, Plane) {
        let plane = held.unwrap_or_else(|| {
            if zone.iter().any(|z| inside(z, p)) {
                Plane::Host
            } else {
                Plane::App
            }
        });
        match plane {
            Plane::Host => (self.in_host(p), plane),
            Plane::App => (self.in_frame(p, held.is_some()), plane),
        }
    }

    /// A rectangle of the host's, in the window's pixels, in the app's plane.
    pub(crate) fn host_rect(&self, r: Rect) -> Rect {
        let at = self.in_host(Point { x: r.x, y: r.y });
        Rect::new(
            at.x,
            at.y,
            (r.w as f32 * self.host).round() as i32,
            (r.h as f32 * self.host).round() as i32,
        )
    }

    /// A rectangle of the frame's, in the window's pixels.
    pub(crate) fn window_rect(&self, r: Rect) -> Rect {
        let (sx, sy) = (
            self.at.w as f32 / self.frame.0 as f32,
            self.at.h as f32 / self.frame.1 as f32,
        );
        Rect::new(
            self.at.x + (r.x as f32 * sx).round() as i32,
            self.at.y + (r.y as f32 * sy).round() as i32,
            (r.w as f32 * sx).round() as i32,
            (r.h as f32 * sy).round() as i32,
        )
    }

    /// The host's presses and regions drawn in the window, added to the frame's `out` in the
    /// app's plane, each press in the frame's list once more where it stands in the window
    /// (`seen`) for a check that reads the window. Returns where the host's hold the window
    /// (`zone`).
    pub(crate) fn merge<R: Pressed>(
        &self,
        out: &mut faraday_atoms::FrameOut<R>,
        host: faraday_atoms::FrameOut<R>,
    ) -> (Vec<Hit<R>>, Vec<Rect>) {
        let base = out.hits.len();
        let mut seen: Vec<Hit<R>> = out.hits.iter().map(|h| self.window_hit(h)).collect();
        let mut zone = Vec::new();
        for hit in host.hits {
            zone.push(hit.target);
            seen.push(copy(&hit, |r| r));
            out.hits.push(copy(&hit, |r| self.host_rect(r)));
        }
        out.reach.extend(host.reach.into_iter().map(|i| i + base));
        for region in host.regions {
            zone.push(region.view);
            out.regions.push(Scrolled {
                id: region.id,
                view: self.host_rect(region.view),
                extent: {
                    let r = self.host_rect(Rect::new(0, 0, region.extent.w, region.extent.h));
                    Size { w: r.w, h: r.h }
                },
                layer: region.layer,
            });
        }
        if host.pace == faraday_port::values::Pace::Moving {
            out.pace = host.pace;
        }
        // The ink record, where it is on, holds what the host drew after the app's (its boxes are
        // the window's pixels, the app's the frame's).
        if let Some(drawn) = host.ink {
            match &mut out.ink {
                Some(ink) => ink.0.extend(drawn.0),
                None => out.ink = Some(drawn),
            }
        }
        (seen, zone)
    }

    /// A press of the frame's as it stands in the window.
    fn window_hit<R: Pressed>(&self, hit: &Hit<R>) -> Hit<R> {
        copy(hit, |r| self.window_rect(r))
    }
}

/// `hit` again, its rectangles moved by `to`.
fn copy<R: Pressed>(hit: &Hit<R>, to: impl Fn(Rect) -> Rect) -> Hit<R> {
    Hit {
        rect: to(hit.rect),
        target: to(hit.target),
        press: hit.press.clone(),
        layer: hit.layer,
        beside: hit.beside,
        cut: hit.cut,
        key: hit.key,
    }
}

fn inside(r: &Rect, p: Point) -> bool {
    p.x >= r.x && p.x < r.x + r.w && p.y >= r.y && p.y < r.y + r.h
}
