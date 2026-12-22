//! Conway's Game of Life on a torus, with cell ages and fading ghosts of dead
//! cells. Adapted from fifo (`src/life.rs`, vendored in gayncmpcpp as `rust/vendor/fifo`): the RNG is
//! passed in, and an empty grid is safe to use.

use crate::rng::Rng;

/// R-pentomino: five cells that churn for over a thousand generations.
const R_PENTOMINO: [(usize, usize); 5] = [(1, 0), (2, 0), (0, 1), (1, 1), (1, 2)];

#[derive(Clone, Debug, Default)]
pub struct Grid {
    pub width: usize,
    pub height: usize,
    /// Generations each cell has been alive; 0 is dead.
    age: Vec<u16>,
    next: Vec<u16>,
    /// Brightness left behind by dead cells, fading from 1 to 0.
    ghost: Vec<f32>,
}

impl Grid {
    pub fn new(width: usize, height: usize) -> Self {
        let n = width * height;
        Grid {
            width,
            height,
            age: vec![0; n],
            next: vec![0; n],
            ghost: vec![0.0; n],
        }
    }

    pub fn is_empty(&self) -> bool {
        self.width == 0 || self.height == 0
    }

    fn idx(&self, x: usize, y: usize) -> usize {
        (y % self.height) * self.width + x % self.width
    }

    pub fn age(&self, x: usize, y: usize) -> u16 {
        if self.is_empty() {
            0
        } else {
            self.age[self.idx(x, y)]
        }
    }

    pub fn ghost(&self, x: usize, y: usize) -> f32 {
        if self.is_empty() {
            0.0
        } else {
            self.ghost[self.idx(x, y)]
        }
    }

    /// Brings (x, y) to life; coordinates wrap.
    pub fn set(&mut self, x: usize, y: usize) {
        if self.is_empty() {
            return;
        }
        let i = self.idx(x, y);
        if self.age[i] == 0 {
            self.age[i] = 1;
        }
    }

    /// Brings each cell of the 3x3 block around (x, y) to life with
    /// probability `density`.
    pub fn splat(&mut self, rng: &mut Rng, x: usize, y: usize, density: f64) {
        for dy in 0..3 {
            for dx in 0..3 {
                if rng.random() < density {
                    self.set(x + self.width + dx - 1, y + self.height + dy - 1);
                }
            }
        }
    }

    /// Drops an R-pentomino with a random orientation at (x, y).
    pub fn pentomino(&mut self, rng: &mut Rng, x: usize, y: usize) {
        let flip = rng.below(8);
        for &(dx, dy) in &R_PENTOMINO {
            let (dx, dy) = if flip & 1 != 0 { (dy, dx) } else { (dx, dy) };
            let dx = if flip & 2 != 0 { 2 - dx } else { dx };
            let dy = if flip & 4 != 0 { 2 - dy } else { dy };
            self.set(x + dx, y + dy);
        }
    }

    /// Advances one generation. Cells older than `max_age` die anyway, so
    /// still lifes don't clutter the screen forever.
    pub fn step(&mut self, max_age: u16) {
        let (w, h) = (self.width, self.height);
        if self.is_empty() {
            return;
        }
        for y in 0..h {
            let (up, down) = ((y + h - 1) % h * w, (y + 1) % h * w);
            let row = y * w;
            for x in 0..w {
                let (left, right) = ((x + w - 1) % w, (x + 1) % w);
                let n = [
                    up + left,
                    up + x,
                    up + right,
                    row + left,
                    row + right,
                    down + left,
                    down + x,
                    down + right,
                ]
                .iter()
                .filter(|&&i| self.age[i] > 0)
                .count();
                let age = self.age[row + x];
                self.next[row + x] = match (age, n) {
                    (0, 3) => 1,
                    (a, 2 | 3) if a > 0 && a < max_age => a + 1,
                    _ => 0,
                };
            }
        }
        for (i, (&old, &new)) in self.age.iter().zip(&self.next).enumerate() {
            if old > 0 && new == 0 {
                self.ghost[i] = 1.0;
            }
        }
        std::mem::swap(&mut self.age, &mut self.next);
    }

    pub fn fade_ghosts(&mut self, factor: f32) {
        for g in &mut self.ghost {
            *g *= factor;
        }
    }

    pub fn population(&self) -> usize {
        self.age.iter().filter(|&&a| a > 0).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blinker_oscillates() {
        let mut g = Grid::new(5, 5);
        for x in 1..4 {
            g.set(x, 2);
        }
        g.step(u16::MAX);
        let vertical: Vec<_> = (0..5).filter(|&y| g.age(2, y) > 0).collect();
        assert_eq!(vertical, [1, 2, 3]);
        assert_eq!(g.age(2, 2), 2, "centre survives and ages");
        assert!(g.ghost(1, 2) > 0.0, "dead cells leave ghosts");
        g.step(u16::MAX);
        assert!((1..4).all(|x| g.age(x, 2) > 0));
    }

    #[test]
    fn old_cells_die() {
        let mut g = Grid::new(6, 6);
        for (x, y) in [(2, 2), (3, 2), (2, 3), (3, 3)] {
            g.set(x, y);
        }
        for _ in 0..10 {
            g.step(5);
        }
        assert_eq!(g.population(), 0);
    }

    #[test]
    fn empty_grid_is_safe() {
        let mut g = Grid::new(0, 0);
        let mut rng = Rng::new(1);
        g.splat(&mut rng, 3, 3, 1.0);
        g.pentomino(&mut rng, 0, 0);
        g.step(10);
        assert_eq!((g.age(1, 1), g.population()), (0, 0));
    }
}
