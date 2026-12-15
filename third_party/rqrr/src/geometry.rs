use crate::identify::Point;

#[derive(Debug, PartialEq, Clone)]
pub struct Perspective(pub [f64; 8]);

impl Perspective {
    pub fn create(rect: &[Point; 4], w: f64, h: f64) -> Option<Self> {
        let mut c = [0.0; 8];
        let x0 = rect[0].x as f64;
        let y0 = rect[0].y as f64;
        let x1 = rect[1].x as f64;
        let y1 = rect[1].y as f64;
        let x2 = rect[2].x as f64;
        let y2 = rect[2].y as f64;
        let x3 = rect[3].x as f64;
        let y3 = rect[3].y as f64;
        let wden = w * (x2 * y3 - x3 * y2 + (x3 - x2) * y1 + x1 * (y2 - y3));
        let hden = h * (x2 * y3 + x1 * (y2 - y3) - x3 * y2 + (x3 - x2) * y1);

        if wden < f64::EPSILON || hden < f64::EPSILON {
            return None;
        }

        c[0] = (x1 * (x2 * y3 - x3 * y2)
            + x0 * (-x2 * y3 + x3 * y2 + (x2 - x3) * y1)
            + x1 * (x3 - x2) * y0)
            / wden;
        c[1] = -(x0 * (x2 * y3 + x1 * (y2 - y3) - x2 * y1) - x1 * x3 * y2
            + x2 * x3 * y1
            + (x1 * x3 - x2 * x3) * y0)
            / hden;
        c[2] = x0;
        c[3] = (y0 * (x1 * (y3 - y2) - x2 * y3 + x3 * y2)
            + y1 * (x2 * y3 - x3 * y2)
            + x0 * y1 * (y2 - y3))
            / wden;
        c[4] = (x0 * (y1 * y3 - y2 * y3) + x1 * y2 * y3 - x2 * y1 * y3
            + y0 * (x3 * y2 - x1 * y2 + (x2 - x3) * y1))
            / hden;
        c[5] = y0;
        c[6] = (x1 * (y3 - y2) + x0 * (y2 - y3) + (x2 - x3) * y1 + (x3 - x2) * y0) / wden;
        c[7] = (-x2 * y3 + x1 * y3 + x3 * y2 + x0 * (y1 - y2) - x3 * y1 + (x2 - x1) * y0) / hden;

        Some(Perspective(c))
    }

    /// Where `(u, v)` lands in the image, or `None` when this transform
    /// is degenerate enough to send the point outside the coordinate
    /// type: the denominator is near zero, or the result is infinite or
    /// not a number. Every caller treats `None` as "no such cell" and
    /// rejects the candidate grid.
    ///
    /// Upstream asserted the two bounds here instead of returning, and a
    /// camera frame with a near-degenerate capstone group reaches that
    /// assertion. See `PATCHES.md`.
    pub fn map(&self, u: f64, v: f64) -> Option<Point> {
        let den = self.0[6] * u + self.0[7] * v + 1.0f64;
        let x = ((self.0[0] * u + self.0[1] * v + self.0[2]) / den).round();
        let y = ((self.0[3] * u + self.0[4] * v + self.0[5]) / den).round();

        let in_range = |c: f64| c >= i32::MIN as f64 && c <= i32::MAX as f64;
        if !in_range(x) || !in_range(y) {
            return None;
        }

        Some(Point {
            x: x as i32,
            y: y as i32,
        })
    }

    pub fn unmap(&self, p: &Point) -> (f64, f64) {
        let x = p.x as f64;
        let y = p.y as f64;
        let den = -self.0[0] * self.0[7] * y
            + self.0[1] * self.0[6] * y
            + (self.0[3] * self.0[7] - self.0[4] * self.0[6]) * x
            + self.0[0] * self.0[4]
            - self.0[1] * self.0[3];
        let u = -(self.0[1] * (y - self.0[5]) - self.0[2] * self.0[7] * y
            + (self.0[5] * self.0[7] - self.0[4]) * x
            + self.0[2] * self.0[4])
            / den;
        let v = (self.0[0] * (y - self.0[5]) - self.0[2] * self.0[6] * y
            + (self.0[5] * self.0[6] - self.0[3]) * x
            + self.0[2] * self.0[3])
            / den;

        (u, v)
    }
}

pub fn line_intersect(p0: &Point, p1: &Point, q0: &Point, q1: &Point) -> Option<Point> {
    /* (a, b) is perpendicular to line p */
    let w = |v: i32| i128::from(v);
    let a = -(w(p1.y) - w(p0.y));
    let b = w(p1.x) - w(p0.x);
    /* (c, d) is perpendicular to line q */
    let c = -(w(q1.y) - w(q0.y));
    let d = w(q1.x) - w(q0.x);
    /* e and f are dot products of the respective vectors with p and q */
    let e = a * w(p1.x) + b * w(p1.y);
    let f = c * w(q1.x) + d * w(q1.y);
    /* Now we need to solve:
     *     [a b] [rx]   [e]
     *     [c d] [ry] = [f]
     *
     * We do this by inverting the matrix and applying it to (e, f):
     *       [ d -b] [e]   [rx]
     * 1/det [-c  a] [f] = [ry]
     */
    let det = a * d - b * c;
    if det == 0 {
        return None;
    }
    Some(Point {
        x: i32::try_from((d * e - b * f) / det).ok()?,
        y: i32::try_from((-c * e + a * f) / det).ok()?,
    })
}

#[derive(Debug, Clone)]
pub struct BresenhamScan {
    x: i32,
    y: i32,
    dom_step: i32,
    non_step: i32,
    i: i32,
    d: i32,
    n: i32,
    a: i32,
    x_dom: bool,
}

impl BresenhamScan {
    /// The scan from `from` to `to`, or `None` when either difference is
    /// `MAX_SCAN` or more (no frame is that wide, and the counters would
    /// wrap).
    pub fn new(from: &Point, to: &Point) -> Option<Self> {
        const MAX_SCAN: i32 = 1 << 30;
        let n = to.x.checked_sub(from.x)?;
        let d = to.y.checked_sub(from.y)?;
        if n.unsigned_abs() >= MAX_SCAN as u32 || d.unsigned_abs() >= MAX_SCAN as u32 {
            return None;
        }
        let x = from.x;
        let y = from.y;

        let (x_dom, n, d) = if n.abs() > d.abs() {
            (true, d, n)
        } else {
            (false, n, d)
        };

        let (n, non_step) = if n < 0 { (-n, -1) } else { (n, 1) };

        let (d, dom_step) = if d < 0 { (-d, -1) } else { (d, 1) };

        Some(BresenhamScan {
            x,
            y,
            dom_step,
            non_step,
            i: 0,
            d,
            n,
            a: n,
            x_dom,
        })
    }
}

impl Iterator for BresenhamScan {
    type Item = Point;

    fn next(&mut self) -> Option<<Self as Iterator>::Item> {
        if self.i > self.d {
            return None;
        }

        let ret = Point {
            x: self.x,
            y: self.y,
        };

        if self.i == self.d {
            // The last point: nothing is stepped past it (the step would
            // overflow when the end lies at the edge of `i32`).
            self.i += 1;
            return Some(ret);
        }

        self.a += self.n;
        let (dom, non) = match (self.x_dom, &mut self.x, &mut self.y) {
            (true, x, y) => (x, y),
            (false, x, y) => (y, x),
        };

        *dom += self.dom_step;
        if self.a >= self.d {
            *non += self.non_step;
            self.a -= self.d;
        }
        self.i += 1;
        Some(ret)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bresenham_straight() {
        let middle = Point { x: 100, y: 100 };

        let up = Point { x: 100, y: 200 };

        let right = Point { x: 300, y: 100 };

        let scan_up = BresenhamScan::new(&middle, &up).unwrap();
        for (i, p) in scan_up.enumerate() {
            assert_eq!(100 + i as i32, p.y);
            assert_eq!(100, p.x);
        }

        let scan_down = BresenhamScan::new(&up, &middle).unwrap();
        for (i, p) in scan_down.enumerate() {
            assert_eq!(200 - i as i32, p.y);
            assert_eq!(100, p.x);
        }

        let scan_right = BresenhamScan::new(&middle, &right).unwrap();
        for (i, p) in scan_right.enumerate() {
            assert_eq!(100, p.y);
            assert_eq!(100 + i as i32, p.x);
        }

        let scan_right = BresenhamScan::new(&right, &middle).unwrap();
        for (i, p) in scan_right.enumerate() {
            assert_eq!(100, p.y);
            assert_eq!(300 - i as i32, p.x);
        }
    }

    // Regression: A line ending at the largest or smallest i32 overflows the scan's step past its last point. (main 1e0d0545d).
    #[test]
    fn test_bresenham_ends_at_i32_edge() {
        let p = |x, y| Point { x, y };
        let max = i32::MAX;
        let min = i32::MIN;
        let ends = [
            (p(max - 3, 5), p(max, 5)),
            (p(5, max - 3), p(5, max)),
            (p(max - 4, max - 2), p(max, max)),
            (p(min + 3, 5), p(min, 5)),
            (p(5, min + 3), p(5, min)),
            (p(min + 4, min + 2), p(min, min)),
        ];
        for (from, to) in ends {
            let points: Vec<Point> = BresenhamScan::new(&from, &to).unwrap().collect();
            assert_eq!(points.first(), Some(&from));
            assert_eq!(points.last(), Some(&to));
            assert_eq!(points.len(), 4.max((to.x - from.x).unsigned_abs() as usize + 1));
        }
    }

    #[test]
    fn test_bresenham_zero() {
        let start = Point { x: 37, y: 45 };

        let mut scan = BresenhamScan::new(&start, &start).unwrap();
        assert_eq!(scan.next(), Some(Point { x: 37, y: 45 }));
        assert_eq!(scan.next(), None)
    }

    #[test]
    fn test_bresenham_major_x() {
        // Taken from https://en.wikipedia.org/wiki/Bresenham%27s_line_algorithm

        let start = Point { x: 1, y: 1 };
        let end = Point { x: 11, y: 5 };

        let mut scan = BresenhamScan::new(&start, &end).unwrap();

        assert_eq!(scan.next(), Some(Point { x: 1, y: 1 }));
        assert_eq!(scan.next(), Some(Point { x: 2, y: 1 }));
        assert_eq!(scan.next(), Some(Point { x: 3, y: 2 }));
        assert_eq!(scan.next(), Some(Point { x: 4, y: 2 }));
        assert_eq!(scan.next(), Some(Point { x: 5, y: 3 }));
        assert_eq!(scan.next(), Some(Point { x: 6, y: 3 }));
        assert_eq!(scan.next(), Some(Point { x: 7, y: 3 }));
        assert_eq!(scan.next(), Some(Point { x: 8, y: 4 }));
        assert_eq!(scan.next(), Some(Point { x: 9, y: 4 }));
        assert_eq!(scan.next(), Some(Point { x: 10, y: 5 }));
        assert_eq!(scan.next(), Some(Point { x: 11, y: 5 }));
        assert_eq!(scan.next(), None);
    }

    #[test]
    fn test_bresenham_major_y() {
        // Taken from https://en.wikipedia.org/wiki/Bresenham%27s_line_algorithm

        let start = Point { x: 5, y: 11 };
        let end = Point { x: 1, y: 1 };

        let mut scan = BresenhamScan::new(&start, &end).unwrap();

        assert_eq!(scan.next(), Some(Point { x: 5, y: 11 }));
        assert_eq!(scan.next(), Some(Point { x: 5, y: 10 }));
        assert_eq!(scan.next(), Some(Point { x: 4, y: 9 }));
        assert_eq!(scan.next(), Some(Point { x: 4, y: 8 }));
        assert_eq!(scan.next(), Some(Point { x: 3, y: 7 }));
        assert_eq!(scan.next(), Some(Point { x: 3, y: 6 }));
        assert_eq!(scan.next(), Some(Point { x: 3, y: 5 }));
        assert_eq!(scan.next(), Some(Point { x: 2, y: 4 }));
        assert_eq!(scan.next(), Some(Point { x: 2, y: 3 }));
        assert_eq!(scan.next(), Some(Point { x: 1, y: 2 }));
        assert_eq!(scan.next(), Some(Point { x: 1, y: 1 }));
        assert_eq!(scan.next(), None);
    }

    #[test]
    fn test_line_intersect_parallel() {
        let p0 = Point { x: 0, y: 0 };

        let p1 = Point { x: 0, y: 10 };

        let q0 = Point { x: 1, y: 1 };

        let q1 = Point { x: 1, y: -9 };

        assert_eq!(line_intersect(&p0, &p1, &q0, &q1), None)
    }

    #[test]
    fn test_line_intersect_values() {
        let p0 = Point { x: 0, y: 0 };

        let p1 = Point { x: 0, y: 10 };

        let q0 = Point { x: 1, y: 1 };

        let q1 = Point { x: 10, y: -9 };

        // Check that all permutations produce same result
        assert_eq!(
            line_intersect(&p0, &p1, &q0, &q1),
            Some(Point { x: 0, y: 2 })
        );
        assert_eq!(
            line_intersect(&p0, &p1, &q1, &q0),
            Some(Point { x: 0, y: 2 })
        );
        assert_eq!(
            line_intersect(&p1, &p0, &q0, &q1),
            Some(Point { x: 0, y: 2 })
        );
        assert_eq!(
            line_intersect(&p1, &p0, &q1, &q0),
            Some(Point { x: 0, y: 2 })
        );
    }

    #[test]
    fn crossing_of_far_corners_is_refused_not_wrapped() {
        let p = |x, y| Point { x, y };
        // Nearly parallel lines cross millions of pixels away.
        assert_eq!(
            line_intersect(&p(0, 0), &p(1900, 1), &p(0, 3), &p(1900, 1)),
            Some(p(1900, 1))
        );
        assert_eq!(
            line_intersect(&p(0, 0), &p(1900, 1), &p(0, 1000), &p(1900, 1000)),
            Some(p(1_900_000, 1000))
        );
        assert_eq!(
            line_intersect(&p(0, 0), &p(1900, 1), &p(0, 2_000_000_000), &p(1900, 2_000_000_000)),
            None
        );
    }

    // Regression: A scan span of 2^30 is not refused. (main 5e5913398).
    #[test]
    fn scan_of_a_span_the_counters_cannot_hold_is_refused() {
        let p = |x, y| Point { x, y };
        assert!(BresenhamScan::new(&p(i32::MIN, 0), &p(i32::MAX, 0)).is_none());
        assert!(BresenhamScan::new(&p(0, 0), &p(i32::MIN, 0)).is_none());
        assert!(BresenhamScan::new(&p(0, 0), &p(1 << 30, 1 << 30)).is_none());
        assert!(BresenhamScan::new(&p(0, 0), &p(1900, 3)).is_some());
    }
}
