#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub const fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

impl Rect {
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn cx(&self) -> f32 {
        self.x + self.w / 2.0
    }
    pub fn cy(&self) -> f32 {
        self.y + self.h / 2.0
    }
    pub fn center_point(&self) -> (f32, f32) {
        (self.cx(), self.cy())
    }
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
    pub fn inset(&self, dx: f32, dy: f32) -> Rect {
        rect(self.x + dx, self.y + dy, (self.w - 2.0 * dx).max(0.0), (self.h - 2.0 * dy).max(0.0))
    }
    pub fn offset(&self, dx: f32, dy: f32) -> Rect {
        rect(self.x + dx, self.y + dy, self.w, self.h)
    }
    pub fn scale(&self, k: f32) -> Rect {
        rect(self.x * k, self.y * k, self.w * k, self.h * k)
    }
    /// Where this is when an area of that width is laid out from right to left.
    pub fn mirror(&self, w: f32) -> Rect {
        rect(w - self.right(), self.y, self.w, self.h)
    }
    /// Take a strip off one side; `self` keeps the rest.
    pub fn cut_top(&mut self, h: f32) -> Rect {
        let h = h.min(self.h);
        let r = rect(self.x, self.y, self.w, h);
        self.y += h;
        self.h -= h;
        r
    }
    pub fn cut_bottom(&mut self, h: f32) -> Rect {
        let h = h.min(self.h);
        self.h -= h;
        rect(self.x, self.y + self.h, self.w, h)
    }
    pub fn cut_left(&mut self, w: f32) -> Rect {
        let w = w.min(self.w);
        let r = rect(self.x, self.y, w, self.h);
        self.x += w;
        self.w -= w;
        r
    }
    pub fn cut_right(&mut self, w: f32) -> Rect {
        let w = w.min(self.w);
        self.w -= w;
        rect(self.x + self.w, self.y, w, self.h)
    }
    /// `n` equal columns with `gap` between them.
    pub fn columns(&self, n: usize, gap: f32) -> Vec<Rect> {
        let w = (self.w - gap * (n as f32 - 1.0)) / n as f32;
        (0..n).map(|i| rect(self.x + i as f32 * (w + gap), self.y, w, self.h)).collect()
    }
    pub fn center(&self, w: f32, h: f32) -> Rect {
        rect(self.cx() - w / 2.0, self.cy() - h / 2.0, w, h)
    }
    /// Whether that is the next one: in the same line, in the same column or in the same grid, and not far away. What lies on the
    /// other is not next to it. Things no further apart than `near` are never too far from each other.
    pub fn beside(&self, o: &Rect, near: f32) -> bool {
        // What both have of a side, or the gap between them as less than nothing.
        let shared = |a: (f32, f32), b: (f32, f32)| a.1.min(b.1) - a.0.max(b.0);
        let (x, y) = (shared((self.x, self.right()), (o.x, o.right())), shared((self.y, self.bottom()), (o.y, o.bottom())));
        if x >= self.w.min(o.w) / 2.0 && y >= self.h.min(o.h) / 2.0 {
            return false;
        }
        let far = near.max(self.w.max(self.h).min(o.w.max(o.h)));
        let same = (self.w - o.w).abs() <= 2.0 && (self.h - o.h).abs() <= 2.0;
        x.min(y) >= -far && (same || y >= self.h.max(o.h) * 0.75 || x >= self.w.max(o.w) * 0.75)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mirrored_twice_is_where_it_was() {
        let r = rect(10.0, 5.0, 30.0, 20.0);
        assert_eq!(r.mirror(100.0), rect(60.0, 5.0, 30.0, 20.0));
        assert_eq!(r.mirror(100.0).mirror(100.0), r);
    }
    #[test]
    fn what_lies_beside_what() {
        let sign = rect(100.0, 2.0, 60.0, 24.0);
        let next = |r: Rect| {
            assert_eq!(sign.beside(&r, 40.0), r.beside(&sign, 40.0), "{r:?} is as far from it as it is from that");
            sign.beside(&r, 40.0)
        };
        // Along a line, whatever their width, and a little higher or lower ones too.
        assert!(next(rect(164.0, 2.0, 60.0, 24.0)) && next(rect(164.0, 2.0, 300.0, 24.0)) && next(rect(70.0, 4.0, 22.0, 20.0)));
        // They may share an edge, or a little more than that.
        assert!(next(rect(160.0, 2.0, 24.0, 24.0)) && next(rect(156.0, 2.0, 24.0, 24.0)));
        // Below each other, and in a grid across its corners.
        assert!(next(rect(100.0, 30.0, 60.0, 90.0)) && next(rect(164.0, 30.0, 60.0, 24.0)));
        // At the other end of the line, or where nothing lines up.
        assert!(!next(rect(400.0, 2.0, 60.0, 24.0)) && !next(rect(164.0, 30.0, 90.0, 24.0)) && !next(rect(164.0, 2.0, 60.0, 90.0)));
        // On it, all around it, and where it is itself.
        assert!(!next(rect(140.0, 6.0, 16.0, 16.0)) && !next(rect(90.0, 0.0, 400.0, 30.0)) && !next(sign));
        // Large ones have more room between them than small ones.
        let (card, dot) = (rect(0.0, 0.0, 300.0, 200.0), rect(0.0, 0.0, 30.0, 30.0));
        assert!(card.beside(&card.offset(390.0, 0.0), 40.0) && !dot.beside(&dot.offset(120.0, 0.0), 40.0));
    }
}
