use glam::{EulerRot, Quat, Vec3};

/// Pinhole camera, right-handed, Y up, looking down -Z at zero rotation. This convention is ours;
/// nothing here claims it is the game's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    pub position: Vec3,
    pub yaw_deg: f32,
    pub pitch_deg: f32,
    pub roll_deg: f32,
    pub fov_y_deg: f32,
}

impl Camera {
    pub fn orientation(&self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, self.yaw_deg.to_radians(), self.pitch_deg.to_radians(), self.roll_deg.to_radians())
    }

    /// Pixel coordinates (origin top-left, y down), or `None` for points at or behind the camera plane.
    pub fn project(&self, p: Vec3, width: u32, height: u32) -> Option<[f32; 2]> {
        let pc = self.orientation().inverse() * (p - self.position);
        if !(pc.z < -1e-6) {
            return None;
        }
        let f = 1.0 / (self.fov_y_deg.to_radians() * 0.5).tan();
        let aspect = width as f32 / height as f32;
        let ndc_x = f / aspect * pc.x / -pc.z;
        let ndc_y = f * pc.y / -pc.z;
        Some([(ndc_x * 0.5 + 0.5) * width as f32, (1.0 - (ndc_y * 0.5 + 0.5)) * height as f32])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cam() -> Camera {
        Camera { position: Vec3::new(0.0, 0.0, 5.0), yaw_deg: 0.0, pitch_deg: 0.0, roll_deg: 0.0, fov_y_deg: 60.0 }
    }

    #[test]
    fn point_in_front_projects_to_centre() {
        let p = cam().project(Vec3::ZERO, 200, 100).unwrap();
        assert!((p[0] - 100.0).abs() < 1e-3 && (p[1] - 50.0).abs() < 1e-3, "{p:?}");
    }
    #[test]
    fn point_behind_camera_is_none() {
        assert!(cam().project(Vec3::new(0.0, 0.0, 10.0), 200, 100).is_none());
        assert!(cam().project(Vec3::new(0.0, 0.0, 5.0), 200, 100).is_none());
    }
    #[test]
    fn up_in_world_is_up_on_screen() {
        let p = cam().project(Vec3::new(0.0, 1.0, 0.0), 200, 100).unwrap();
        assert!(p[1] < 50.0, "{p:?}");
    }
    #[test]
    fn fov_changes_screen_size() {
        let wide = Camera { fov_y_deg: 90.0, ..cam() }.project(Vec3::new(1.0, 0.0, 0.0), 200, 100).unwrap();
        let tele = Camera { fov_y_deg: 30.0, ..cam() }.project(Vec3::new(1.0, 0.0, 0.0), 200, 100).unwrap();
        assert!(tele[0] - 100.0 > wide[0] - 100.0);
    }
    #[test]
    fn yaw_moves_the_point_sideways() {
        let c = Camera { yaw_deg: 10.0, ..cam() };
        let p = c.project(Vec3::ZERO, 200, 100).unwrap();
        assert!(p[0] > 100.0 + 1.0, "{p:?}");
    }
}
