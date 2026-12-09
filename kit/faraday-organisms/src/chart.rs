//! The chart and wallet card organisms (09 §3.3): a wallet's structure chart (`main`'s
//! `glance` drawing: the wallet, its keys and its backup in three rows joined by lines that run
//! across or down and never through a node) and the wallet's card (`main`'s compact wallet card).
//! The words and what a press does are the model's; nothing here is worked out from a wallet.

use faraday_atoms::button::Look;
use faraday_atoms::tag::Status as Chip;
use faraday_atoms::{Offered, Pressed, Shape, Shown, Ui};
use faraday_tokens::dims::{
    BODY_S, BUTTON_H, CHART_BAND, CHART_BUTTON, CHART_DASHES, CHART_LANE, CHART_NODE_GAP,
    CHART_NODE_MAX, CHART_NODE_MIN, CHART_NODE_PAD, CHART_STROKE, CHART_STROKE_BOLD,
    DISABLED_CONTENT, FIELD_H, FIELD_PAD, GAP, GAP_SMALL, ICON_GLYPH_BUTTON, LABEL_L, LABEL_M, PAD,
    RADIUS, ROW_CHEVRON_ROOM, TITLE_M, TOUCH,
};
use faraday_tokens::palette::{KEY_LINES, Paint, Role};
use faraday_tokens::type_roles::TypeRole;

/// A press the model offers, as the drawing takes it: none where it is not offered.
fn taken<A: Clone>(o: &Option<Offered<A>>) -> Option<A> {
    match o {
        Some(Offered::Yes(a) | Offered::Refused(a, _)) => Some(a.clone()),
        Some(Offered::No) | None => None,
    }
}

/// A line of text in a node, and what a press on that line opens.
pub struct LineModel<'s, A> {
    /// At the line's right: "To check".
    pub mark: Option<(Shown<'s>, Paint)>,
    /// The line's text.
    pub text: Shown<'s>,
    /// The type role.
    pub role: TypeRole,
    /// The colour.
    pub color: Paint,
    /// What a press on the line does; none for a line that only says.
    pub press: Option<Offered<A>>,
    /// Struck through: a thing marked lost or exposed.
    pub struck: bool,
}

impl<'s, A> LineModel<'s, A> {
    /// A line that only says: `text` in `role` and `color`.
    pub fn say(text: Shown<'s>, role: TypeRole, color: impl Into<Paint>) -> LineModel<'s, A> {
        LineModel {
            mark: None,
            text,
            role,
            color: color.into(),
            press: None,
            struck: false,
        }
    }

    /// A line of body text that only says.
    pub fn body(text: Shown<'s>, color: Role) -> LineModel<'s, A> {
        LineModel::say(text, BODY_S, color)
    }

    /// A line of label text that only says.
    pub fn label(text: Shown<'s>, color: Role) -> LineModel<'s, A> {
        LineModel::say(text, LABEL_M, color)
    }

    /// The width the mark takes, with its gap.
    fn mark_w(&self, ui: &Ui<'_, A>) -> f32
    where
        A: Pressed,
    {
        self.mark
            .as_ref()
            .map_or(0.0, |(m, _)| ui.measure_as(LABEL_M, m.as_str()) + GAP)
    }
}

/// A node as drawn: its title, the tag at its right, the lines under it, a button at its foot,
/// and what a press on it does.
pub struct NodeModel<'s, A> {
    /// The node's title, at its top left.
    pub title: Shown<'s>,
    /// The tag, if any.
    pub tag: Option<(Shown<'s>, Paint)>,
    /// The lines of text under the title.
    pub lines: Vec<LineModel<'s, A>>,
    /// The button, if any.
    pub button: Option<(Shown<'s>, Look, Offered<A>)>,
    /// What a press on the node opens; a node that opens something ends in a chevron. A node has
    /// a `press` or a `tick`, never both.
    pub press: Option<Offered<A>>,
    /// A tick box at the title's start, the sign of the node's choice: whether it is ticked, and
    /// what a press on the node sends. A choice, so it has no chevron.
    pub tick: Option<(bool, Offered<A>)>,
}

impl<A: Pressed> NodeModel<'_, A> {
    /// The room the tick box takes at the title's start.
    fn tick_room(&self) -> f32 {
        if self.tick.is_some() {
            ICON_GLYPH_BUTTON + GAP
        } else {
            0.0
        }
    }

    /// The room the chevron takes from the title's line.
    fn chevron_room(&self) -> f32 {
        if self.press.is_some() {
            ROW_CHEVRON_ROOM
        } else {
            0.0
        }
    }

    /// The width its title and lines ask for, with its padding.
    fn natural(&self, ui: &Ui<'_, A>) -> f32 {
        let tag = self
            .tag
            .as_ref()
            .map_or(0.0, |(t, _)| ui.measure_as(BODY_S, t.as_str()) + GAP);
        let title = ui.measure_as(LABEL_L, self.title.as_str())
            + tag
            + self.chevron_room()
            + self.tick_room();
        let lines = self
            .lines
            .iter()
            .map(|l| ui.measure_as(l.role, l.text.as_str()) + l.mark_w(ui))
            .fold(title, f32::max);
        let button = self.button.as_ref().map_or(0.0, |(l, ..)| {
            ui.measure_as(LABEL_M, l.as_str()) + 2.0 * PAD
        });
        lines.max(button) + 2.0 * CHART_NODE_PAD
    }

    /// Whether its tag goes under its title, the two not fitting side by side at width `w`.
    fn tag_under(&self, ui: &Ui<'_, A>, w: f32) -> bool {
        self.tag.as_ref().is_some_and(|(t, _)| {
            let inner = w - 2.0 * CHART_NODE_PAD - self.chevron_room() - self.tick_room();
            ui.measure_as(LABEL_L, self.title.as_str()) + GAP + ui.measure_as(BODY_S, t.as_str())
                > inner
        })
    }

    /// Its height at width `w`.
    fn height(&self, ui: &Ui<'_, A>, w: f32) -> f32 {
        let inner = w - 2.0 * CHART_NODE_PAD;
        let mut h = 2.0 * CHART_NODE_PAD + ui.line_as(LABEL_L);
        if self.tag_under(ui, w) {
            h += ui.line_as(BODY_S);
        }
        for l in &self.lines {
            h += ui.wrap_lines_as(l.role, l.text.as_str(), inner - l.mark_w(ui)) as f32
                * ui.line_as(l.role);
        }
        if self.button.is_some() {
            h += GAP + CHART_BUTTON;
        }
        h
    }

    fn draw(&self, ui: &mut Ui<'_, A>, (x, y, w, h): (f32, f32, f32, f32)) {
        let pad = CHART_NODE_PAD;
        ui.fill(x, y, w, h, RADIUS, Role::SurfaceContainerHighest);
        ui.stroke(x, y, w, h, RADIUS, Role::OutlineVariant);
        let inner = w - 2.0 * pad;
        let mut cy = y + pad;
        let under = self.tag_under(ui, w);
        let tag_w = match &self.tag {
            Some(_) if under => 0.0,
            Some((t, c)) => {
                let tw = ui.measure_as(BODY_S, t.as_str());
                let lh = ui.line_as(LABEL_L);
                ui.showing(t, |ui| {
                    ui.text_right_as(
                        (x + w - pad - self.chevron_room(), cy, lh),
                        BODY_S,
                        *c,
                        t.as_str(),
                    )
                });
                tw + GAP
            }
            None => 0.0,
        };
        // The node's own press first: a line pressed on its own is found over it.
        if let Some(a) = taken(&self.press) {
            ui.press(Shape::new(x, y, w, h, RADIUS), Role::OnSurface.paint(), a);
        }
        // A tick's press is the whole node's, the box its sign.
        if let Some((on, offered)) = &self.tick {
            let lh = ui.line_as(LABEL_L);
            let (bx, by) = (x + pad, cy + (lh - ICON_GLYPH_BUTTON) / 2.0);
            ui.offered(offered, |ui, press, dimmed| {
                if let Some(a) = press {
                    ui.press(Shape::new(x, y, w, h, RADIUS), Role::OnSurface.paint(), a);
                }
                ui.checkbox(bx, by, *on, !dimmed);
            });
        }
        ui.showing(&self.title, |ui| {
            let lh = ui.line_as(LABEL_L);
            if self.press.is_some() {
                ui.row_chevron(x + w - pad, cy, lh, Role::OnSurfaceVariant);
            }
            // A one-line slot: fitted down toward Standard before it is cut (`docs/TEXT-SIZE.md`
            // §3).
            let room = inner - tag_w - self.chevron_room() - self.tick_room();
            let title = self.title.as_str();
            ui.text_fit_as(
                (x + pad + self.tick_room(), cy, lh, room),
                LABEL_L,
                Role::OnSurface,
                title,
            );
        });
        cy += ui.line_as(LABEL_L);
        if let Some((t, c)) = self.tag.as_ref().filter(|_| under) {
            ui.showing(t, |ui| ui.text_as(x + pad, cy, BODY_S, *c, t.as_str()));
            cy += ui.line_as(BODY_S);
        }
        for l in &self.lines {
            let mw = l.mark_w(ui);
            // A line whose press is not offered is drawn dimmed, as a dimmed button is.
            let color = if matches!(l.press, Some(Offered::No)) {
                Role::OnSurface.at(DISABLED_CONTENT)
            } else {
                l.color
            };
            let lh = ui.showing(&l.text, |ui| {
                ui.wrap_as((x + pad, cy, inner - mw), l.role, color, l.text.as_str())
            });
            if let Some((m, c)) = &l.mark {
                let one = ui.line_as(l.role);
                ui.showing(m, |ui| {
                    ui.text_right_as((x + w - pad, cy, one), LABEL_M, *c, m.as_str())
                });
            }
            if l.struck {
                let one = ui.line_as(l.role);
                let tw = ui.measure_as(l.role, l.text.as_str()).min(inner);
                ui.rule(x + pad, cy + one / 2.0, tw, l.color);
            }
            if let Some(a) = taken(&l.press) {
                ui.press_box(x + pad, cy, inner, lh, a);
            }
            cy += lh;
        }
        if let Some((label, look, offered)) = &self.button {
            ui.offered(offered, |ui, press, dimmed| {
                let label_fit = ui.fit_as(LABEL_M, label.as_str(), inner);
                let look = if dimmed { Look::Disabled } else { *look };
                if let Some(a) = press {
                    ui.button(
                        x + pad,
                        cy + GAP,
                        Some(inner),
                        CHART_BUTTON,
                        &label_fit,
                        look,
                        a,
                    );
                }
            });
        }
    }
}

/// Which way the chart reads: the wallet on top, its keys under it and its backup at the foot; or
/// the backup on top, through the keys, to the wallet at the foot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// The wallet, then its keys, then its backup.
    WalletFirst,
    /// The backup, then the keys, then the wallet.
    BackupFirst,
}

impl Direction {
    /// The rows top down, by number: 0 the wallet, 1 its keys, 2 its backup.
    pub fn rows(self) -> [usize; 3] {
        match self {
            Direction::WalletFirst => [0, 1, 2],
            Direction::BackupFirst => [2, 1, 0],
        }
    }
}

/// How a source's lines are drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineLook {
    /// The colour the lines are drawn in.
    pub paint: Paint,
    /// On, off, on, off lengths; no off length is a solid line.
    pub dash: [f32; 4],
    /// The lines' width.
    pub stroke: f32,
}

impl LineLook {
    /// The wallet's lines to its keys: quiet.
    pub const WALLET: LineLook = LineLook {
        paint: Paint::role(Role::OutlineVariant),
        dash: CHART_DASHES[0],
        stroke: CHART_STROKE,
    };

    /// The lines of the `held`th key held here, in its colour and dashes; `focus` says whether
    /// every line is dimmed (`dimmed`) or this key's is bold (`bold`).
    pub fn key(held: usize, bold: bool, dimmed: bool) -> LineLook {
        LineLook {
            paint: if dimmed {
                Paint::role(Role::OutlineVariant)
            } else {
                KEY_LINES[held % KEY_LINES.len()]
            },
            dash: CHART_DASHES[held % CHART_DASHES.len()],
            stroke: if bold {
                CHART_STROKE_BOLD
            } else {
                CHART_STROKE
            },
        }
    }
}

/// A source of lines: a node, by row and place in it, the nodes its lines go to, and how they
/// look.
pub struct Source {
    /// Where it starts.
    pub from: (usize, usize),
    /// Where it ends.
    pub to: Vec<(usize, usize)>,
    /// How it looks.
    pub look: LineLook,
}

/// The model: the chart's three rows of nodes (0 the wallet, 1 its keys, 2 its backup) and the
/// lines between them.
pub struct ChartModel<'s, A> {
    /// Which of the wallet and its backup comes first.
    pub direction: Direction,
    /// The nodes of each row.
    pub rows: [Vec<NodeModel<'s, A>>; 3],
    /// The sources of lines between the rows.
    pub sources: Vec<Source>,
}

/// Where a node is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    /// The horizontal position.
    pub x: f32,
    /// The vertical position.
    pub y: f32,
    /// The width.
    pub w: f32,
    /// Its line's tallest node's.
    pub h: f32,
    /// Its line of nodes, counted down the whole chart.
    pub line: usize,
}

/// A source's node and the nodes its lines go to, by row and place.
type Link = ((usize, usize), Vec<(usize, usize)>);

/// One line: its source, its upper node and its lower node.
type Edge = (usize, (usize, usize), (usize, usize));

/// The chart laid out: each row's nodes, each line drawn by its source and its points, and how
/// tall the chart is.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    /// The placed nodes of each row.
    pub nodes: [Vec<Placed>; 3],
    /// Each line's source and the points it passes through.
    pub paths: Vec<(usize, Vec<(f32, f32)>)>,
    /// The chart's total height.
    pub height: f32,
}

/// Places `n` nodes in lines across `w` from `x`: as many on a line as fit at the least node
/// width, each line centred. Returns each node's x, width and line within the row.
fn arrange(n: usize, x: f32, w: f32) -> Vec<(f32, f32, usize)> {
    if n == 0 {
        return Vec::new();
    }
    let gap = CHART_NODE_GAP;
    let per_line = (((w + gap) / (CHART_NODE_MIN + gap)).floor() as usize).max(1);
    let node_w = if n <= per_line {
        ((w - (n - 1) as f32 * gap) / n as f32).min(CHART_NODE_MAX)
    } else {
        (w - (per_line - 1) as f32 * gap) / per_line as f32
    };
    (0..n)
        .map(|i| {
            let line = i / per_line;
            let on_line = (n - line * per_line).min(per_line);
            let line_w = on_line as f32 * node_w + (on_line - 1) as f32 * gap;
            let start = x + (w - line_w) / 2.0;
            (start + (i % per_line) as f32 * (node_w + gap), node_w, line)
        })
        .collect()
}

/// Lays the chart out at (x, y), `width` wide: the wallet's node `wallet_w` wide and centred,
/// `counts` nodes in each row, each `height(row, i, width)` tall, and the lines of `sources`. A
/// line leaves the middle of the upper node's bottom edge (or, with more sources there, its own
/// point along it), runs down into the band under that line of nodes, across, down through the
/// gap between two nodes of each line it passes, and into the lower node's top edge: across or
/// down, never through a node.
fn layout(
    direction: Direction,
    (x, y, width): (f32, f32, f32),
    wallet_w: f32,
    counts: [usize; 3],
    height: &dyn Fn(usize, usize, f32) -> f32,
    sources: &[Link],
) -> Layout {
    let mut placed: [Vec<Placed>; 3] = Default::default();
    let mut line = 0;
    for r in direction.rows() {
        let spots: Vec<(f32, f32, usize)> = if r == 0 {
            let nw = wallet_w.max(CHART_NODE_MIN).min(width);
            (0..counts[0])
                .map(|_| (x + (width - nw) / 2.0, nw, 0))
                .collect()
        } else {
            arrange(counts[r], x, width)
        };
        let lines = spots.iter().map(|s| s.2 + 1).max().unwrap_or(0);
        placed[r] = spots
            .iter()
            .enumerate()
            .map(|(i, &(nx, nw, l))| Placed {
                x: nx,
                y: 0.0,
                w: nw,
                h: height(r, i, nw),
                line: line + l,
            })
            .collect();
        line += lines;
    }
    let lines = line;
    // Every line, from its upper node to its lower one.
    let edges: Vec<Edge> = sources
        .iter()
        .enumerate()
        .flat_map(|(s, (from, to))| {
            let placed = &placed;
            to.iter().filter_map(move |&t| {
                let (a, b) = (placed[from.0].get(from.1)?, placed[t.0].get(t.1)?);
                Some(if a.line <= b.line {
                    (s, *from, t)
                } else {
                    (s, t, *from)
                })
            })
        })
        .collect();
    let at = |p: (usize, usize)| placed[p.0][p.1];
    // The sources each band between two lines of nodes carries, in order.
    let band_of: Vec<Vec<usize>> = (0..lines.saturating_sub(1))
        .map(|b| {
            let mut v: Vec<usize> = edges
                .iter()
                .filter(|(_, u, d)| at(*u).line <= b && b < at(*d).line)
                .map(|(s, ..)| *s)
                .collect();
            v.sort_unstable();
            v.dedup();
            v
        })
        .collect();
    let band_h: Vec<f32> = band_of
        .iter()
        .map(|v| match v.len() {
            0 => CHART_NODE_GAP,
            n => 2.0 * CHART_BAND + (n - 1) as f32 * CHART_LANE,
        })
        .collect();
    // Each line's top and height.
    let mut line_h = vec![0.0f32; lines];
    for p in placed.iter().flatten() {
        line_h[p.line] = line_h[p.line].max(p.h);
    }
    let mut line_y = vec![y; lines];
    for l in 1..lines {
        line_y[l] = line_y[l - 1] + line_h[l - 1] + band_h[l - 1];
    }
    for p in placed.iter_mut().flatten() {
        p.y = line_y[p.line];
        p.h = line_h[p.line];
    }
    let at = |p: (usize, usize)| placed[p.0][p.1];
    let lane_y = |b: usize, s: usize| {
        let slot = band_of[b].iter().position(|&x| x == s).unwrap_or(0);
        line_y[b] + line_h[b] + CHART_BAND + slot as f32 * CHART_LANE
    };
    // Where a line runs down through line `l`: the gap between two of its nodes, or beside them,
    // nearest both ends.
    let gap_x = |l: usize, from: f32, to: f32| -> f32 {
        let mut on: Vec<Placed> = placed
            .iter()
            .flatten()
            .copied()
            .filter(|p| p.line == l)
            .collect();
        on.sort_by(|a, b| a.x.total_cmp(&b.x));
        let half = CHART_NODE_GAP / 2.0;
        let mut ways: Vec<f32> = on
            .windows(2)
            .map(|p| (p[0].x + p[0].w + p[1].x) / 2.0)
            .collect();
        if let Some(first) = on.first()
            && first.x - x >= half
        {
            ways.push(first.x - half);
        }
        if let Some(last) = on.last()
            && x + width - (last.x + last.w) >= half
        {
            ways.push(last.x + last.w + half);
        }
        ways.into_iter()
            .min_by(|a, b| {
                ((a - from).abs() + (a - to).abs()).total_cmp(&((b - from).abs() + (b - to).abs()))
            })
            .unwrap_or(to)
    };
    // A node's point along its bottom (`below`) or top edge for source `s`: one per source
    // meeting it there, spread evenly.
    let port = |n: (usize, usize), below: bool, s: usize| -> f32 {
        let mut meet: Vec<usize> = edges
            .iter()
            .filter(|(_, u, d)| if below { *u == n } else { *d == n })
            .map(|(s, ..)| *s)
            .collect();
        meet.sort_unstable();
        meet.dedup();
        let j = meet.iter().position(|&i| i == s).unwrap_or(0);
        let p = at(n);
        p.x + p.w * (j + 1) as f32 / (meet.len() + 1) as f32
    };
    let mut paths = Vec::new();
    for &(s, u, d) in &edges {
        let (up, down) = (at(u), at(d));
        let sx = port(u, true, s);
        let tx = port(d, false, s);
        let mut pts = vec![(sx, up.y + up.h)];
        let mut cx = sx;
        for (b, carried) in band_of.iter().enumerate().take(down.line).skip(up.line) {
            let ly = lane_y(b, s);
            pts.push((cx, ly));
            if b + 1 < down.line {
                let n = carried.len() as f32;
                let slot = carried.iter().position(|&i| i == s).unwrap_or(0) as f32;
                cx = gap_x(b + 1, cx, tx) + (slot - (n - 1.0) / 2.0) * CHART_LANE;
                pts.push((cx, ly));
                pts.push((cx, lane_y(b + 1, s)));
            } else {
                cx = tx;
                pts.push((cx, ly));
            }
        }
        pts.push((tx, down.y));
        pts.dedup();
        paths.push((s, pts));
    }
    let bottom = (0..lines).map(|l| line_y[l] + line_h[l]).fold(y, f32::max);
    Layout {
        nodes: placed,
        paths,
        height: bottom - y,
    }
}

/// An orthogonal run from `a` to `b`, in `look`.
fn segment<A: Pressed>(ui: &mut Ui<'_, A>, a: (f32, f32), b: (f32, f32), look: LineLook) {
    let LineLook {
        paint: color,
        dash,
        stroke,
    } = look;
    let across = (a.1 - b.1).abs() < f32::EPSILON;
    let (start, end) = if across {
        (a.0.min(b.0), a.0.max(b.0))
    } else {
        (a.1.min(b.1), a.1.max(b.1))
    };
    let half = stroke / 2.0;
    let run = |from: f32, to: f32, ui: &mut Ui<'_, A>| {
        if to <= from {
            return;
        }
        match (across, stroke > CHART_STROKE) {
            (true, false) => ui.rule(from, a.1 - half, to - from, color),
            (false, false) => ui.vrule(a.0 - half, from, to - from, color),
            (true, true) => ui.fill(from, a.1 - half, to - from, stroke, 0.0, color),
            (false, true) => ui.fill(a.0 - half, from, stroke, to - from, 0.0, color),
        }
    };
    if dash[1] <= 0.0 {
        run(start, end, ui);
        return;
    }
    let mut at = start;
    let mut k = 0;
    while at < end {
        let len = dash[k % 4];
        if k % 2 == 0 {
            run(at, (at + len).min(end), ui);
        }
        at += len;
        k += 1;
    }
}

/// The widest the chart is drawn: its longest row of nodes at the greatest node width with the
/// gaps between them. Given more, the chart only stands further apart; given less, its nodes
/// narrow and wrap.
pub fn natural_width<A>(m: &ChartModel<'_, A>) -> f32 {
    let n = m.rows[1].len().max(m.rows[2].len()).max(1) as f32;
    n * CHART_NODE_MAX + (n - 1.0) * CHART_NODE_GAP
}

/// Draws the chart from (x, y), `w` wide. Returns the height it took.
pub fn draw<A: Pressed>(
    m: &ChartModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let wallet_w = m.rows[0].iter().map(|n| n.natural(ui)).fold(0.0, f32::max);
    let counts = [m.rows[0].len(), m.rows[1].len(), m.rows[2].len()];
    let sources: Vec<Link> = m.sources.iter().map(|s| (s.from, s.to.clone())).collect();
    let laid = {
        let ui: &Ui<'_, A> = ui;
        let height = |r: usize, i: usize, nw: f32| m.rows[r][i].height(ui, nw);
        layout(m.direction, (x, y, w), wallet_w, counts, &height, &sources)
    };
    // The lines, under the nodes.
    for (s, pts) in &laid.paths {
        let look = m.sources[*s].look;
        for seg in pts.windows(2) {
            segment(ui, seg[0], seg[1], look);
        }
    }
    for (r, nodes) in m.rows.iter().enumerate() {
        for (node, p) in nodes.iter().zip(&laid.nodes[r]) {
            node.draw(ui, (p.x, p.y, p.w, p.h));
        }
    }
    laid.height
}

/// What a card's name line is: the name with its Rename, or the new name as it is typed.
pub enum CardName<'s, A> {
    /// The name, and Rename beside it.
    Shown {
        /// The wallet's name.
        name: Shown<'s>,
        /// The label of the Rename button.
        rename_label: Shown<'s>,
        /// Whether Rename is offered, and what a press sends.
        rename: Offered<A>,
    },
    /// The new name being typed, in a field that takes the keyboard.
    Typing {
        /// The new name as typed so far.
        typed: Shown<'s>,
        /// What a press sends.
        press: A,
        /// The field's own key route: the keys typed while it is open go to it, not to the page's
        /// search.
        keys: faraday_atoms::field::KeyFn<A>,
    },
}

/// A line of the card under its name: it says, or opens something and ends in a chevron.
pub struct CardLine<'s, A> {
    /// The line's text.
    pub text: Shown<'s>,
    /// The colour of the line's text.
    pub tone: Paint,
    /// What a press sends.
    pub press: Option<Offered<A>>,
}

/// A status tag's tone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// The good tone.
    Ok,
    /// The warning tone.
    Warning,
    /// The error tone.
    Error,
}

impl Tone {
    fn chip(self) -> Chip {
        match self {
            Tone::Ok => Chip::Ok,
            Tone::Warning => Chip::Warning,
            Tone::Error => Chip::Error,
        }
    }
}

/// What the signatures box ends in.
pub enum Signing<'s, A> {
    /// Enough keys are here: a status tag.
    Can {
        /// The words of the status tag.
        tag: Shown<'s>,
        /// The tone the tag is drawn in.
        status: Tone,
    },
    /// Short: the button that scans a key.
    Short {
        /// The text shown.
        label: Shown<'s>,
        /// Whether the press is offered, and how it shows.
        offered: Offered<A>,
    },
}

/// The signatures the keys here can make: pips for the quorum, the count line, then `Signing`.
pub struct Signatures<'s, A> {
    /// How many keys the wallet needs to sign.
    pub needed: usize,
    /// How many of those keys are here.
    pub here: usize,
    /// The line of text.
    pub line: Shown<'s>,
    /// What the box ends in: a status tag or a button.
    pub signing: Signing<'s, A>,
}

/// The model: a wallet's card.
pub struct WalletCardModel<'s, A> {
    /// The wallet's name line, with Rename or the field that renames.
    pub name: CardName<'s, A>,
    /// The lines under the name.
    pub lines: Vec<CardLine<'s, A>>,
    /// "What you can do": its heading and a list row for each action, the first with its icon in
    /// the accent, a dangerous one in the error tone (`docs/DESIGN.md` §5, Wallets). None: the
    /// card has no group.
    pub offers: Option<(Shown<'s>, Vec<crate::row_details::OfferModel<'s, A>>)>,
    /// The signatures, if any.
    pub signatures: Option<Signatures<'s, A>>,
}

/// Draws the card from (x, y), `w` wide. Returns the height it took.
pub fn draw_card<A: Pressed>(
    m: &WalletCardModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let mut cy = y;
    match &m.name {
        CardName::Shown {
            name,
            rename_label,
            rename,
        } => {
            let rw = ui.measure_as(LABEL_L, rename_label.as_str()) + 2.0 * PAD;
            let name_h = ui.showing(name, |ui| {
                ui.wrap_as(
                    (x, cy + GAP_SMALL, w - rw - GAP),
                    TITLE_M,
                    Role::OnSurface,
                    name.as_str(),
                )
            });
            ui.offered(rename, |ui, press, dimmed| {
                if let Some(a) = press {
                    let look = if dimmed { Look::Disabled } else { Look::Ghost };
                    ui.button(
                        x + w - rw,
                        cy,
                        Some(rw),
                        BUTTON_H,
                        rename_label.as_str(),
                        look,
                        a,
                    );
                }
            });
            cy += name_h.max(TOUCH) + GAP_SMALL;
        }
        CardName::Typing { typed, press, keys } => {
            ui.field_box((x, cy, w), true, None);
            ui.press_box(x, cy, w, FIELD_H, press.clone());
            let before = ui.fields.len();
            ui.showing(typed, |ui| {
                ui.typed(
                    x + FIELD_PAD,
                    cy,
                    FIELD_H,
                    TITLE_M.size,
                    faraday_atoms::W::from(TITLE_M.face),
                    Role::OnSurface,
                    typed.as_str(),
                    w - 2.0 * FIELD_PAD,
                    true,
                    press.clone(),
                );
            });
            for f in &mut ui.fields[before..] {
                f.keys = keys.clone();
            }
            ui.focus_keys = Some(keys.clone());
            cy += FIELD_H + GAP;
        }
    }
    for l in &m.lines {
        let room = if l.press.is_some() {
            ROW_CHEVRON_ROOM
        } else {
            0.0
        };
        let h = ui.showing(&l.text, |ui| {
            ui.wrap_as((x, cy, w - room), BODY_S, l.tone, l.text.as_str())
        });
        if let Some(a) = taken(&l.press) {
            ui.press_box(x, cy - GAP_SMALL, w, h + 2.0 * GAP_SMALL, a);
            ui.row_chevron(
                x + w,
                cy - GAP_SMALL,
                h + 2.0 * GAP_SMALL,
                Role::OnSurfaceVariant,
            );
        }
        cy += h + GAP;
    }
    if let Some((heading, list)) = &m.offers
        && !list.is_empty()
    {
        cy += crate::row_details::offers(heading, list, ui, (x, cy, w)) + GAP;
    }
    if let Some(s) = &m.signatures {
        let box_h = PAD
            + TOUCH
            + match &s.signing {
                Signing::Can { .. } => TOUCH / 2.0,
                Signing::Short { .. } => BUTTON_H + GAP,
            };
        ui.fill(x, cy, w, box_h, RADIUS, Role::SurfaceContainerHighest);
        ui.stroke(x, cy, w, box_h, RADIUS, Role::OutlineVariant);
        let pw = ui.pips(x + PAD, cy + PAD, s.needed, s.here);
        ui.showing(&s.line, |ui| {
            let line = ui.fit_as(LABEL_L, s.line.as_str(), w - pw - 3.0 * PAD);
            ui.text_mid_as(
                (x + PAD + GAP + pw, cy + GAP_SMALL, TOUCH * 2.0 / 3.0),
                LABEL_L,
                Role::OnSurface,
                &line,
            );
        });
        match &s.signing {
            Signing::Can { tag, status } => {
                ui.showing(tag, |ui| {
                    ui.tag(x + PAD, cy + TOUCH, tag.as_str(), status.chip())
                });
            }
            Signing::Short { label, offered } => {
                ui.offered(offered, |ui, press, dimmed| {
                    if let Some(a) = press {
                        let look = if dimmed {
                            Look::Disabled
                        } else {
                            Look::Primary
                        };
                        ui.button(
                            x + GAP,
                            cy + TOUCH,
                            Some(w - 2.0 * GAP),
                            BUTTON_H,
                            label.as_str(),
                            look,
                            a,
                        );
                    }
                });
            }
        }
        cy += box_h + PAD;
    }
    cy - y
}

#[cfg(test)]
mod tests {
    use super::*;
    use faraday_atoms::ui::testing::{P, at_rest, canvas, frame};

    fn node(title: &'static str, press: Option<u8>) -> NodeModel<'static, P> {
        NodeModel {
            title: Shown::plain(title),
            tag: None,
            lines: vec![LineModel::body(Shown::plain("1a2b3c4d"), Role::OnSurface)],
            button: None,
            press: press.map(|n| Offered::Yes(P(n))),
            tick: None,
        }
    }

    /// The least width the layout gives a node.
    fn least_node() -> f32 {
        CHART_NODE_MIN
    }

    fn chart(keys: usize) -> ChartModel<'static, P> {
        ChartModel {
            direction: Direction::WalletFirst,
            rows: [
                vec![node("Wallet", None)],
                (0..keys).map(|k| node("Key", Some(k as u8 + 1))).collect(),
                Vec::new(),
            ],
            sources: vec![Source {
                from: (0, 0),
                to: (0..keys).map(|k| (1, k)).collect(),
                look: LineLook::WALLET,
            }],
        }
    }

    /// Invariant: the chart's nodes stand in rows without overlapping each other, the lines from the wallet to every key run across or down only, and a press on a key node is drawn once per key that opens something.
    /// Regression: lines drawn slanted or through a node, or a key node that opens something with no press drawn.
    /// Owner: kit
    #[test]
    fn the_chart_stands_in_rows_and_each_key_is_pressable() {
        let m = chart(3);
        let mut c = canvas(160);
        let out = frame(&mut c, &at_rest(None), |ui| {
            let h = draw(&m, ui, (0.0, 0.0, 480.0));
            assert!(h > 0.0);
        });
        assert_eq!(out.hits.len(), 3);
        let sources: Vec<_> = m.sources.iter().map(|s| (s.from, s.to.clone())).collect();
        let laid = layout(
            Direction::WalletFirst,
            (0.0, 0.0, 480.0),
            200.0,
            [1, 3, 0],
            &|_, _, _| 60.0,
            &sources,
        );
        let keys = &laid.nodes[1];
        for pair in keys.windows(2) {
            assert!(pair[0].x + pair[0].w <= pair[1].x);
        }
        assert!(laid.nodes[0][0].y + laid.nodes[0][0].h <= keys[0].y);
        assert_eq!(laid.paths.len(), 3);
        for (_, pts) in &laid.paths {
            for seg in pts.windows(2) {
                let same_x = (seg[0].0 - seg[1].0).abs() < f32::EPSILON;
                let same_y = (seg[0].1 - seg[1].1).abs() < f32::EPSILON;
                assert!(same_x || same_y, "slanted run {seg:?}");
            }
        }
    }

    /// Invariant: more keys than fit a line at the least node width wrap onto another line of nodes, each node at least that wide, and the chart grows taller.
    /// Regression: nodes squeezed narrower than their least width on a small panel, or drawn off the right edge.
    /// Owner: kit
    #[test]
    fn keys_that_do_not_fit_a_line_wrap_onto_the_next() {
        let spots = arrange(5, 0.0, 400.0);
        assert!(spots.iter().all(|s| s.1 >= least_node()));
        assert!(spots.iter().any(|s| s.2 == 1));
        assert!(spots.iter().all(|s| s.0 >= 0.0 && s.0 + s.1 <= 400.01));
        let mut c = canvas(160);
        let mut heights = (0.0, 0.0);
        frame(&mut c, &at_rest(None), |ui| {
            heights = (
                draw(&chart(5), ui, (0.0, 0.0, 400.0)),
                draw(&chart(2), ui, (0.0, 0.0, 400.0)),
            );
        });
        assert!(heights.0 > heights.1);
    }

    /// Invariant: a node that is not offered a press draws no press, and one offered draws one.
    /// Regression: a chart whose every node takes a press, so a tap on the wallet's own node did something it was never offered.
    /// Owner: kit
    #[test]
    fn a_node_draws_a_press_only_where_it_is_offered() {
        let mut m = chart(1);
        let n = |m: &ChartModel<'_, P>| {
            let mut c = canvas(160);
            frame(&mut c, &at_rest(None), |ui| {
                draw(m, ui, (0.0, 0.0, 480.0));
            })
            .hits
            .len()
        };
        assert_eq!(n(&m), 1);
        m.rows[1][0].press = None;
        assert_eq!(n(&m), 0);
    }

    /// Invariant: a node that chooses draws a tick box of its own, a hit that sends the tick's press and is the whole node, and no chevron; a node that opens still ends in a chevron.
    /// Regression: a key's tick drawn as a door (a chevron, the whole node a press), so a choice looked like it opens a page.
    /// Owner: kit
    #[test]
    fn a_tick_is_a_box_and_a_press_is_a_chevron() {
        let drawn = |m: &ChartModel<'_, P>| {
            let mut c = canvas(160);
            c.record_ink(true);
            let out = frame(&mut c, &at_rest(None), |ui| {
                draw(m, ui, (0.0, 0.0, 480.0));
            });
            let chevrons = c
                .ink()
                .iter()
                .filter(|i| {
                    matches!(
                        i.kind,
                        faraday_draw::canvas::InkKind::Icon(faraday_atoms::Icon::ChevronRight)
                    )
                })
                .count();
            (out.hits, chevrons)
        };
        let mut m = chart(1);
        let (hits, chevrons) = drawn(&m);
        assert_eq!((hits.len(), chevrons), (1, 1));
        m.rows[1][0].press = None;
        m.rows[1][0].tick = Some((false, Offered::Yes(P(9))));
        let (hits, chevrons) = drawn(&m);
        assert_eq!(chevrons, 0);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].press.0, 9);
        assert!(
            hits[0].rect.w > hits[0].rect.h,
            "the whole node is the target"
        );
    }

    fn card(typing: bool, short: bool) -> WalletCardModel<'static, P> {
        WalletCardModel {
            name: if typing {
                CardName::Typing {
                    typed: Shown::plain("Savings"),
                    press: P(1),
                    keys: faraday_atoms::field::KeyFn::new(faraday_atoms::Typing::Private, |_| {
                        P(1)
                    }),
                }
            } else {
                CardName::Shown {
                    name: Shown::plain("Savings"),
                    rename_label: Shown::plain("Rename"),
                    rename: Offered::Yes(P(2)),
                }
            },
            lines: vec![CardLine {
                text: Shown::plain("2 of 3"),
                tone: Role::OnSurfaceVariant.paint(),
                press: Some(Offered::Yes(P(3))),
            }],
            offers: None,
            signatures: Some(Signatures {
                needed: 2,
                here: 1,
                line: Shown::plain("1 of 2 signatures"),
                signing: if short {
                    Signing::Short {
                        label: Shown::plain("Scan a key"),
                        offered: Offered::Yes(P(4)),
                    }
                } else {
                    Signing::Can {
                        tag: Shown::plain("Can spend"),
                        status: Tone::Ok,
                    }
                },
            }),
        }
    }

    /// Invariant: the card draws the presses it is given and no others: Rename (or the field it becomes), the line that opens something, each row of What you can do in its order, and Scan a key only where the wallet is short of keys.
    /// Regression: Scan a key drawn on a wallet that can already spend, Rename still drawn while the new name is typed, or an action of the card's group not pressable.
    /// Owner: kit
    #[test]
    fn the_card_draws_the_presses_it_is_given() {
        let hits = |m: &WalletCardModel<'_, P>| {
            let mut c = canvas(160);
            frame(&mut c, &at_rest(None), |ui| {
                draw_card(m, ui, (0.0, 0.0, 480.0));
            })
            .hits
            .iter()
            .map(|h| h.press.0)
            .collect::<Vec<_>>()
        };
        assert_eq!(hits(&card(false, false)), [2, 3]);
        assert_eq!(hits(&card(false, true)), [2, 3, 4]);
        assert_eq!(hits(&card(true, false)), [1, 3]);
        let offer = |n: u8, danger: bool| crate::row_details::OfferModel {
            label: Shown::plain("Back up"),
            icon: None,
            press: P(n),
            opens: !danger,
            danger,
        };
        let mut acts = card(false, true);
        acts.offers = Some((
            Shown::plain("What you can do"),
            vec![offer(5, false), offer(6, true)],
        ));
        assert_eq!(hits(&acts), [2, 3, 5, 6, 4]);
    }
}
