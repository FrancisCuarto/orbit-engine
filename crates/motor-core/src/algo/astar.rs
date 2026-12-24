// Adapted from Godot Engine (MIT): core/math/a_star.h, core/math/a_star.cpp. See LICENSES/godot-LICENSE.txt
//! A* pathfinding on a graph of connected points. For 2D, use `position.extend(0.0)`.

use glam::Vec3;
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet, BinaryHeap},
};

#[derive(Debug, Clone)]
pub struct Point {
    pub position: Vec3,
    /// Multiplies the cost of stepping onto this point; negative counts as 0. Below 1 the
    /// path found may not be the cheapest.
    pub weight_scale: f32,
    /// Paths can't go through a disabled point.
    pub disabled: bool,
    neighbors: BTreeSet<u32>,
}

impl Point {
    /// Ids of the points that can be reached from this one in one step, in order.
    pub fn connections(&self) -> impl Iterator<Item = u32> + '_ {
        self.neighbors.iter().copied()
    }
}

#[derive(Debug, Clone, Default)]
pub struct AStar {
    points: BTreeMap<u32, Point>,
}

impl AStar {
    /// The lowest id not in use.
    // shortcut: scans the ids, number the points yourself when adding many thousands.
    pub fn available_id(&self) -> u32 {
        let used = self.points.keys().zip(0..).take_while(|(id, i)| *id == i);
        used.count() as u32
    }

    /// Adds a point, or moves and reweights it if `id` exists (it keeps its connections).
    pub fn add_point(&mut self, id: u32, position: Vec3, weight_scale: f32) {
        let point = self.points.entry(id).or_insert_with(|| Point {
            position,
            weight_scale,
            disabled: false,
            neighbors: BTreeSet::new(),
        });
        point.position = position;
        point.weight_scale = weight_scale;
    }

    /// Removes a point and every connection to it.
    pub fn remove_point(&mut self, id: u32) {
        self.points.remove(&id);
        for point in self.points.values_mut() {
            point.neighbors.remove(&id);
        }
    }

    pub fn point(&self, id: u32) -> Option<&Point> {
        self.points.get(&id)
    }

    pub fn point_mut(&mut self, id: u32) -> Option<&mut Point> {
        self.points.get_mut(&id)
    }

    pub fn ids(&self) -> impl Iterator<Item = u32> + '_ {
        self.points.keys().copied()
    }

    /// Lets paths go from `from` to `to`, and back if `bidirectional`. `false`, changing
    /// nothing, when a point doesn't exist or both are the same.
    pub fn connect(&mut self, from: u32, to: u32, bidirectional: bool) -> bool {
        if from == to || !self.points.contains_key(&from) || !self.points.contains_key(&to) {
            return false;
        }
        self.link(from, to);
        if bidirectional {
            self.link(to, from);
        }
        true
    }

    fn link(&mut self, from: u32, to: u32) {
        if let Some(point) = self.points.get_mut(&from) {
            point.neighbors.insert(to);
        }
    }

    /// Removes the connection from `from` to `to`, and the one back if `bidirectional`.
    pub fn disconnect(&mut self, from: u32, to: u32, bidirectional: bool) {
        if let Some(point) = self.points.get_mut(&from) {
            point.neighbors.remove(&to);
        }
        if bidirectional {
            self.disconnect(to, from, false);
        }
    }

    /// Whether `from` connects to `to`; with `bidirectional`, in either direction.
    pub fn are_connected(&self, from: u32, to: u32, bidirectional: bool) -> bool {
        let linked = |a, b| self.point(a).is_some_and(|p| p.neighbors.contains(&b));
        linked(from, to) || (bidirectional && linked(to, from))
    }

    /// The point closest to `position`; the lowest id when several are.
    pub fn closest_point(&self, position: Vec3, include_disabled: bool) -> Option<u32> {
        let distance = |p: &Point| p.position.distance_squared(position);
        self.points
            .iter()
            .filter(|(_, p)| include_disabled || !p.disabled)
            .min_by(|(_, a), (_, b)| distance(a).total_cmp(&distance(b)))
            .map(|(&id, _)| id)
    }

    /// The position closest to `position` on any connection between enabled points.
    pub fn closest_position_in_segment(&self, position: Vec3) -> Option<Vec3> {
        let enabled = || self.points.values().filter(|p| !p.disabled);
        enabled()
            .flat_map(|a| a.connections().map(move |b| (a, &self.points[&b])))
            .filter(|(_, b)| !b.disabled)
            .map(|(a, b)| closest_point_to_segment(position, a.position, b.position))
            .min_by(|a, b| {
                let (a, b) = (a.distance_squared(position), b.distance_squared(position));
                a.total_cmp(&b)
            })
    }

    /// Ids from `from` to `to`, both included. `None` when `from` is disabled, either point
    /// doesn't exist or there is no way. With `allow_partial`, a target that can't be reached
    /// gives the path to the reachable point closest to it.
    ///
    /// Equal-cost candidates are tried furthest from the start first, then by id.
    pub fn find_path(&self, from: u32, to: u32, allow_partial: bool) -> Option<Vec<u32>> {
        self.find_path_with_cost(from, to, allow_partial, |a, b| {
            self.points[&a].position.distance(self.points[&b].position)
        })
    }

    /// Like [`find_path`](Self::find_path), with your own cost for each step (before the
    /// weight of the point it enters). It can't be negative; infinite forbids the step. Costs
    /// below the distance between the points may give a path that isn't the cheapest.
    pub fn find_path_with_cost(
        &self,
        from: u32,
        to: u32,
        allow_partial: bool,
        step_cost: impl Fn(u32, u32) -> f32,
    ) -> Option<Vec<u32>> {
        let (start, target) = (self.point(from)?, self.point(to)?);
        if start.disabled || (target.disabled && !allow_partial) {
            return None;
        }

        let estimate = |id: u32| self.points[&id].position.distance(target.position);
        // Bits of non-negative floats sort like the floats, and integers can be heap keys.
        let key = |id: u32, g: f32| {
            let f = g + estimate(id);
            (Reverse(f.to_bits()), g.to_bits(), Reverse(id))
        };
        // Cost of the best way found to each point, and the point before it.
        let mut best = BTreeMap::from([(from, (0.0, from))]);
        let mut closed = BTreeSet::new();
        let mut open = BinaryHeap::from([key(from, 0.0)]);
        let mut closest = (f32::INFINITY, 0.0, from);

        while let Some((_, _, Reverse(id))) = open.pop() {
            // A point is queued again when a cheaper way to it appears; the old entry stays.
            if !closed.insert(id) {
                continue;
            }
            let (cost, left) = (best[&id].0, estimate(id));
            if (left, cost) < (closest.0, closest.1) {
                closest = (left, cost, id);
            }
            if id == to {
                break;
            }
            for next in self.points[&id].connections() {
                let point = &self.points[&next];
                if point.disabled || closed.contains(&next) {
                    continue;
                }
                let g = cost + step_cost(id, next) * point.weight_scale.max(0.0);
                if g < best.get(&next).map_or(f32::INFINITY, |b| b.0) {
                    best.insert(next, (g, id));
                    open.push(key(next, g));
                }
            }
        }

        let mut id = if closed.contains(&to) {
            to
        } else if allow_partial {
            closest.2
        } else {
            return None;
        };
        let mut path = vec![id];
        while id != from {
            id = best[&id].1;
            path.push(id);
        }
        path.reverse();
        Some(path)
    }
}

fn closest_point_to_segment(point: Vec3, a: Vec3, b: Vec3) -> Vec3 {
    let n = b - a;
    let l2 = n.length_squared();
    if l2 < 1e-20 {
        return a; // degenerate segment
    }
    a.lerp(b, (n.dot(point - a) / l2).clamp(0.0, 1.0))
}
