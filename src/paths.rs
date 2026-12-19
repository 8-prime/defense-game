use bevy::prelude::*;

#[derive(Resource)]
pub struct Paths {
    pub paths: Vec<Vec<Vec3>>,
}

#[derive(Component)]
pub struct PathFollower {
    pub path: usize,
    pub waypoint: usize,
}

impl PathFollower {
    /// Where a follower at `position` will be once it has walked `distance` further.
    pub fn ahead(&self, paths: &Paths, mut position: Vec3, mut distance: f32) -> Vec3 {
        let Some(path) = paths.paths.get(self.path) else {
            return position;
        };
        for &waypoint in path.iter().skip(self.waypoint) {
            let leg = position.distance(waypoint);
            if leg >= distance {
                return position.move_towards(waypoint, distance);
            }
            distance -= leg;
            position = waypoint;
        }
        position
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looking_ahead_follows_the_corners_and_stops_at_the_end() {
        let paths = Paths {
            paths: vec![vec![Vec3::ZERO, Vec3::X * 2.0, Vec3::new(2.0, 0.0, 3.0)]],
        };
        let follower = PathFollower {
            path: 0,
            waypoint: 1,
        };
        let ahead = |distance| follower.ahead(&paths, Vec3::X, distance);
        assert_eq!(ahead(0.5), Vec3::X * 1.5);
        assert_eq!(ahead(2.0), Vec3::new(2.0, 0.0, 1.0));
        assert_eq!(ahead(50.0), Vec3::new(2.0, 0.0, 3.0));
    }
}
