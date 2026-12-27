#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub pos: f32,
    pub vel: f32,
    pub target: f32,
}

impl Spring {
    pub const fn new(initial: f32) -> Self {
        Self {
            pos: initial,
            vel: 0.0,
            target: initial,
        }
    }

    pub fn set_target(&mut self, target: f32, reduced_motion: bool) {
        self.target = target;
        if reduced_motion {
            self.pos = target;
            self.vel = 0.0;
        }
    }

    /// Advances the spring by `dt` seconds. Returns `true` while still in motion.
    pub fn step(&mut self, dt: f32, reduced_motion: bool) -> bool {
        if reduced_motion {
            self.pos = self.target;
            self.vel = 0.0;
            return false;
        }
        let dt = dt.clamp(0.001, 0.033);
        let expanding = self.target > self.pos;
        let (stiffness, damping) = if expanding {
            (290.0, 23.0) // subtle natural overshoot on expand
        } else {
            (360.0, 38.0) // crisp, non-bouncing collapse
        };
        let force = (self.target - self.pos) * stiffness;
        let accel = force - self.vel * damping;
        self.vel += accel * dt;
        self.pos += self.vel * dt;

        let settled = (self.target - self.pos).abs() < 0.0025 && self.vel.abs() < 0.004;
        if settled {
            self.pos = self.target;
            self.vel = 0.0;
            false
        } else {
            true
        }
    }

    /// Symmetric slide spring with optional overshoot suppression when `reduced_motion` is true.
    pub fn step_slide(&mut self, dt: f32, reduced_motion: bool) -> bool {
        if reduced_motion {
            self.pos = self.target;
            self.vel = 0.0;
            return false;
        }
        let dt = dt.clamp(0.001, 0.033);
        let force = (self.target - self.pos) * 260.0;
        let accel = force - self.vel * 24.0;
        self.vel += accel * dt;
        self.pos += self.vel * dt;
        let settled = (self.target - self.pos).abs() < 0.002 && self.vel.abs() < 0.004;
        if settled {
            self.pos = self.target;
            self.vel = 0.0;
            false
        } else {
            true
        }
    }
}

pub const COLLAPSED_W: f32 = 200.0;
pub const COLLAPSED_H: f32 = 32.0;
pub const EXPANDED_W: f32 = 640.0;
pub const EXPANDED_H: f32 = 220.0;

#[derive(Clone, Copy, Debug)]
pub struct NotchMetrics {
    pub body_w: f32,
    pub height: f32,
    pub shoulder_r: f32,
    pub bottom_r: f32,
    pub total_w: f32,
    pub progress: f32,
}

pub fn interpolate_notch(progress: f32) -> NotchMetrics {
    let p = progress.max(0.0);
    let clamped = p.clamp(0.0, 1.0);
    let body_w = (COLLAPSED_W + (EXPANDED_W - COLLAPSED_W) * p).max(160.0);
    let height = (COLLAPSED_H + (EXPANDED_H - COLLAPSED_H) * p).max(24.0);
    let shoulder_r = 10.0 + (16.0 - 10.0) * clamped;
    let bottom_r = 14.0 + (24.0 - 14.0) * clamped;
    NotchMetrics {
        body_w,
        height,
        shoulder_r,
        bottom_r,
        total_w: body_w + shoulder_r * 2.0,
        progress: clamped,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ClickRipple {
    pub x: f32,
    pub y: f32,
    pub age: f32,
}

#[cfg(test)]
mod tests {
    use super::{interpolate_notch, Spring, COLLAPSED_H, COLLAPSED_W, EXPANDED_H, EXPANDED_W};

    #[test]
    fn spring_converges_to_target() {
        let mut s = Spring::new(0.0);
        s.set_target(1.0, false);
        for _ in 0..240 {
            if !s.step(1.0 / 60.0, false) {
                break;
            }
        }
        assert!((s.pos - 1.0).abs() < 0.01);
        assert_eq!(s.vel, 0.0);
    }

    #[test]
    fn reduced_motion_snaps_immediately() {
        let mut s = Spring::new(0.0);
        s.set_target(1.0, true);
        assert_eq!(s.pos, 1.0);
        assert!(!s.step(0.016, true));
    }

    #[test]
    fn notch_metrics_match_endpoints() {
        let c = interpolate_notch(0.0);
        assert_eq!(c.body_w, COLLAPSED_W);
        assert_eq!(c.height, COLLAPSED_H);
        let e = interpolate_notch(1.0);
        assert_eq!(e.body_w, EXPANDED_W);
        assert_eq!(e.height, EXPANDED_H);
    }
}
