//! A sub-pixel canvas: each terminal cell is 2 x 4 sub-pixels. On a terminal
//! whose cells are about twice as tall as wide, sub-pixels come out roughly
//! square, so animations can treat x and y alike.

use crate::color::Rgb;

pub const SUB_X: usize = 2;
pub const SUB_Y: usize = 4;

#[derive(Clone, Debug, Default)]
pub struct Pixels {
    cols: u16,
    rows: u16,
    data: Vec<Rgb>,
}

impl Pixels {
    pub fn new(cols: u16, rows: u16) -> Self {
        let mut p = Pixels::default();
        p.resize(cols, rows);
        p
    }

    /// Resizes to `cols` x `rows` cells and clears to black.
    pub fn resize(&mut self, cols: u16, rows: u16) {
        self.cols = cols;
        self.rows = rows;
        self.data.clear();
        self.data.resize(self.width() * self.height(), Rgb::BLACK);
    }

    pub fn cols(&self) -> u16 {
        self.cols
    }

    pub fn rows(&self) -> u16 {
        self.rows
    }

    /// Width in sub-pixels.
    pub fn width(&self) -> usize {
        self.cols as usize * SUB_X
    }

    /// Height in sub-pixels.
    pub fn height(&self) -> usize {
        self.rows as usize * SUB_Y
    }

    pub fn clear(&mut self, c: Rgb) {
        self.data.fill(c);
    }

    /// Sets one sub-pixel; out-of-range writes are ignored.
    pub fn set(&mut self, x: usize, y: usize, c: Rgb) {
        if x < self.width() && y < self.height() {
            let w = self.width();
            self.data[y * w + x] = c;
        }
    }

    /// Black outside the canvas.
    pub fn get(&self, x: usize, y: usize) -> Rgb {
        if x < self.width() && y < self.height() {
            self.data[y * self.width() + x]
        } else {
            Rgb::BLACK
        }
    }

    /// Fills a rectangle, clipped to the canvas.
    pub fn fill_rect(&mut self, x: usize, y: usize, w: usize, h: usize, c: Rgb) {
        let (x1, y1) = ((x + w).min(self.width()), (y + h).min(self.height()));
        let width = self.width();
        for yy in y.min(y1)..y1 {
            self.data[yy * width + x.min(x1)..yy * width + x1].fill(c);
        }
    }

    /// The 8 sub-pixels of cell (col, row) in mask bit order.
    pub fn cell(&self, col: u16, row: u16) -> [Rgb; 8] {
        let (x, y) = (col as usize * SUB_X, row as usize * SUB_Y);
        std::array::from_fn(|i| self.get(x + i % SUB_X, y + i / SUB_X))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipping_and_cells() {
        let mut p = Pixels::new(2, 1);
        assert_eq!((p.width(), p.height()), (4, 4));
        let red = Rgb::new(255, 0, 0);
        p.fill_rect(2, 0, 10, 2, red);
        p.set(99, 99, red);
        let c = p.cell(1, 0);
        assert_eq!(&c[..4], &[red; 4]);
        assert_eq!(&c[4..], &[Rgb::BLACK; 4]);
        assert_eq!(p.cell(0, 0), [Rgb::BLACK; 8]);
    }

    #[test]
    fn empty_is_fine() {
        let mut p = Pixels::new(0, 0);
        p.fill_rect(0, 0, 5, 5, Rgb::new(1, 2, 3));
        p.set(0, 0, Rgb::new(1, 2, 3));
        assert_eq!(p.get(0, 0), Rgb::BLACK);
    }
}
