// Adapted from Godot Engine (MIT): core/math/a_star_grid_2d.h, core/math/a_star_grid_2d.cpp. See LICENSES/godot-LICENSE.txt
//! A* pathfinding on a rectangular grid of free and solid cells.

use glam::{ivec2, IVec2};
use std::{cmp::Reverse, collections::BinaryHeap};

/// When a path may step diagonally, given the two cells that touch both ends of the step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DiagonalMode {
    #[default]
    Always,
    Never,
    AtLeastOneWalkable,
    OnlyIfNoObstacles,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Heuristic {
    #[default]
    Euclidean,
    /// Meant for [`DiagonalMode::Never`]: it overestimates diagonal paths.
    Manhattan,
    Octile,
    Chebyshev,
}

impl Heuristic {
    pub fn cost(self, from: IVec2, to: IVec2) -> f32 {
        let d = (to - from).as_vec2().abs();
        match self {
            Self::Euclidean => d.length(),
            Self::Manhattan => d.element_sum(),
            Self::Octile => (std::f32::consts::SQRT_2 - 1.0) * d.min_element() + d.max_element(),
            Self::Chebyshev => d.max_element(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct AStarGrid {
    pub diagonal_mode: DiagonalMode,
    /// Cost of each step.
    pub compute_heuristic: Heuristic,
    /// Guess of the cost left to the target.
    pub estimate_heuristic: Heuristic,
    origin: IVec2,
    size: IVec2,
    solid: Vec<bool>,
}

impl AStarGrid {
    /// All cells from `origin` (included) to `origin + size` (excluded), free.
    pub fn new(origin: IVec2, size: IVec2) -> Self {
        let size = size.max(IVec2::ZERO);
        Self {
            diagonal_mode: DiagonalMode::default(),
            compute_heuristic: Heuristic::default(),
            estimate_heuristic: Heuristic::default(),
            origin,
            size,
            solid: vec![false; size.x as usize * size.y as usize],
        }
    }

    fn index(&self, cell: IVec2) -> Option<usize> {
        let p = cell - self.origin;
        let inside = p.cmpge(IVec2::ZERO).all() && p.cmplt(self.size).all();
        inside.then(|| p.y as usize * self.size.x as usize + p.x as usize)
    }

    /// Cells outside the grid are ignored.
    pub fn set_solid(&mut self, cell: IVec2, solid: bool) {
        if let Some(i) = self.index(cell) {
            self.solid[i] = solid;
        }
    }

    /// Cells outside the grid count as solid.
    pub fn is_solid(&self, cell: IVec2) -> bool {
        self.index(cell).is_none_or(|i| self.solid[i])
    }

    fn can_step(&self, from: IVec2, step: IVec2) -> bool {
        if step == IVec2::ZERO || self.is_solid(from + step) {
            return false;
        }
        if step.x == 0 || step.y == 0 {
            return true;
        }
        let side_x = !self.is_solid(from + ivec2(step.x, 0));
        let side_y = !self.is_solid(from + ivec2(0, step.y));
        match self.diagonal_mode {
            DiagonalMode::Always => true,
            DiagonalMode::Never => false,
            DiagonalMode::AtLeastOneWalkable => side_x || side_y,
            DiagonalMode::OnlyIfNoObstacles => side_x && side_y,
        }
    }

    /// Cells from `from` to `to`, both included. `None` when `from` is solid, either cell is
    /// outside the grid or there is no way. With `allow_partial`, a target that can't be
    /// reached gives the path to the reachable cell closest to it.
    ///
    /// Equal-cost candidates are tried furthest from the start first, then by row and column.
    pub fn find_path(&self, from: IVec2, to: IVec2, allow_partial: bool) -> Option<Vec<IVec2>> {
        let (start, target) = (self.index(from)?, self.index(to)?);
        if self.solid[start] || (self.solid[target] && !allow_partial) {
            return None;
        }

        // Bits of non-negative floats sort like the floats, and integers can be heap keys.
        let key = |cell: IVec2, g: f32, i: usize| {
            let f = g + self.estimate_heuristic.cost(cell, to);
            (Reverse(f.to_bits()), g.to_bits(), Reverse(i))
        };
        let mut cost = vec![f32::INFINITY; self.solid.len()];
        let mut previous = vec![start; self.solid.len()];
        let mut closed = vec![false; self.solid.len()];
        let mut open = BinaryHeap::from([key(from, 0.0, start)]);
        cost[start] = 0.0;
        let mut closest = (f32::INFINITY, 0.0, start);

        while let Some((_, _, Reverse(i))) = open.pop() {
            // A cell is queued again when a cheaper way to it appears; the old entry stays.
            if std::mem::replace(&mut closed[i], true) {
                continue;
            }
            let cell = self.cell(i);
            let left = self.estimate_heuristic.cost(cell, to);
            if (left, cost[i]) < (closest.0, closest.1) {
                closest = (left, cost[i], i);
            }
            if i == target {
                break;
            }
            for step in (-1..=1).flat_map(|y| (-1..=1).map(move |x| ivec2(x, y))) {
                if !self.can_step(cell, step) {
                    continue;
                }
                let next = cell + step;
                let Some(n) = self.index(next) else { continue };
                let g = cost[i] + self.compute_heuristic.cost(cell, next);
                if !closed[n] && g < cost[n] {
                    cost[n] = g;
                    previous[n] = i;
                    open.push(key(next, g, n));
                }
            }
        }

        let mut i = if closed[target] {
            target
        } else if allow_partial {
            closest.2
        } else {
            return None;
        };
        let mut path = vec![self.cell(i)];
        while i != start {
            i = previous[i];
            path.push(self.cell(i));
        }
        path.reverse();
        Some(path)
    }

    fn cell(&self, index: usize) -> IVec2 {
        let width = self.size.x as usize;
        self.origin + ivec2((index % width) as i32, (index / width) as i32)
    }
}
