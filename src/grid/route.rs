use pathfinding::prelude::astar;

use crate::grid::{Grid, hex::Hex};

impl Grid {
    /// Shortest chain of hexes a conveyor could be laid along from `from` to `to`.
    ///
    /// Both endpoints are included in the result. Every hex in between must be
    /// free (see [`Grid::is_free`]); `from` and `to` themselves may be occupied,
    /// so they can be the hexes of the source and target buildings.
    ///
    /// Hexes in `avoid` are treated as occupied, for routes laid in several parts.
    ///
    /// Returns `None` when no such path exists.
    pub fn conveyor_path(&self, from: Hex, to: Hex, avoid: &[Hex]) -> Option<Vec<Hex>> {
        astar(
            &from,
            |&hex| {
                hex.neighbors()
                    .filter(|&n| n == to || (self.is_free(n) && !avoid.contains(&n)))
                    .map(|n| (n, 1))
                    .collect::<Vec<_>>()
            },
            |&hex| hex.distance(to),
            |&hex| hex == to,
        )
        .map(|(path, _cost)| path)
    }
}
