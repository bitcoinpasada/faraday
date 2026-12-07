//! Edges drawn at a width of their own (09 §3.2): the board's boxes are edged heavier than a
//! card's one unit, and its **+ stick** and **+ place** by a dashed edge.

use faraday_draw::Rect;
use faraday_tokens::palette::Paint;

use crate::Pressed;
use crate::ui::Ui;

impl<A: Pressed> Ui<'_, A> {
    /// An outlined rectangle with rounded corners, the edge `width` units thick, inside the
    /// rectangle; at least a pixel. At High contrast a see-through colour is drawn at full
    /// strength, as [`Ui::stroke`] does.
    pub fn stroke_width(
        &mut self,
        (x, y, w, h): (f32, f32, f32, f32),
        r: f32,
        width: f32,
        color: impl Into<Paint>,
    ) {
        let color: Paint = color.into();
        let color = self.col(self.solid(color));
        let rect = self.rect(x, y, w, h);
        self.c
            .stroke_rounded_rect(rect, r * self.f, (width * self.f).max(1.0), color);
    }

    /// A dashed rectangle, square cornered: dashes `dash` units long with `dash` between,
    /// the edge `width` units thick, inside the rectangle.
    pub fn stroke_dashed(
        &mut self,
        (x, y, w, h): (f32, f32, f32, f32),
        width: f32,
        dash: f32,
        color: impl Into<Paint>,
    ) {
        let color: Paint = color.into();
        let color = self.col(self.solid(color));
        let t = width.max(1.0 / self.f.max(f32::EPSILON));
        let step = dash.max(1.0);
        let run = |ui: &mut Self, fx: f32, fy: f32, fw: f32, fh: f32| {
            let r = ui.rect(fx, fy, fw, fh);
            let rect = Rect::new(r.x, r.y, r.w.max(1), r.h.max(1));
            ui.c.fill_rect(rect, color);
        };
        let mut at = 0.0;
        while at < w {
            let len = step.min(w - at);
            run(self, x + at, y, len, t);
            run(self, x + at, y + h - t, len, t);
            at += step * 2.0;
        }
        let mut at = 0.0;
        while at < h {
            let len = step.min(h - at);
            run(self, x, y + at, t, len);
            run(self, x + w - t, y + at, t, len);
            at += step * 2.0;
        }
    }

    /// A drawn ×, `size` units across, centred on (cx, cy), its strokes `width` units thick
    /// (`BOARD_MARK`, `BOARD_MARK_STROKE`): the mark that takes a thing off the board.
    pub fn cross(&mut self, (cx, cy): (f32, f32), size: f32, width: f32, color: impl Into<Paint>) {
        let color: Paint = color.into();
        let color = self.col(self.solid(color));
        let half = size / 2.0;
        let r = self.rect(cx - half, cy - half, size, size);
        let (x0, y0) = (r.x as f32, r.y as f32);
        let (x1, y1) = ((r.x + r.w) as f32, (r.y + r.h) as f32);
        let t = (width * self.f).max(1.0);
        self.c.line(x0, y0, x1, y1, t, color);
        self.c.line(x0, y1, x1, y0, t, color);
    }
}
