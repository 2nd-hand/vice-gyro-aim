//! Bias, deadzone, smoothing and radians from DualSense gyro samples.

use crate::hid::{Sample, GYRO_LSB_PER_DPS};

#[derive(Clone, Copy, Debug)]
pub struct Filter {
    pub bias_x: f32,
    pub bias_y: f32,
    pub smooth_yaw: f32,
    pub smooth_pitch: f32,
    pub last_ts: u32,
    pub primed: bool,
}

impl Default for Filter {
    fn default() -> Self {
        Self {
            bias_x: 0.0,
            bias_y: 0.0,
            smooth_yaw: 0.0,
            smooth_pitch: 0.0,
            last_ts: 0,
            primed: false,
        }
    }
}

impl Filter {
    pub fn observe_idle(&mut self, sample: Sample) {
        let x = sample.gyro_x as f32;
        let y = sample.gyro_y as f32;
        if !self.primed {
            self.bias_x = x;
            self.bias_y = y;
            self.primed = true;
            return;
        }
        self.bias_x += (x - self.bias_x) * 0.02;
        self.bias_y += (y - self.bias_y) * 0.02;
    }

    pub fn step(
        &mut self,
        sample: Sample,
        deadzone: f32,
        smoothing: f32,
        invert_x: bool,
        invert_y: bool,
    ) -> (f32, f32, f32) {
        let dt = self.dt(sample.timestamp);
        let pitch_dps = ((sample.gyro_x as f32) - self.bias_x) / GYRO_LSB_PER_DPS;
        let yaw_dps = ((sample.gyro_y as f32) - self.bias_y) / GYRO_LSB_PER_DPS;
        let yaw = apply_deadzone(yaw_dps, deadzone);
        let pitch = apply_deadzone(pitch_dps, deadzone);
        let yaw = if invert_x { -yaw } else { yaw };
        let pitch = if invert_y { -pitch } else { pitch };
        let alpha = (1.0 - smoothing).clamp(0.05, 1.0);
        self.smooth_yaw += (yaw - self.smooth_yaw) * alpha;
        self.smooth_pitch += (pitch - self.smooth_pitch) * alpha;
        (self.smooth_yaw, self.smooth_pitch, dt)
    }

    fn dt(&mut self, ts: u32) -> f32 {
        let dt = if self.last_ts == 0 || ts == 0 {
            0.004
        } else {
            let delta = ts.wrapping_sub(self.last_ts);
            // DualSense sensor timestamp is in microseconds.
            (delta as f32) / 1_000_000.0
        };
        self.last_ts = ts;
        dt.clamp(0.0005, 0.02)
    }
}

pub fn apply_deadzone(rate: f32, deadzone: f32) -> f32 {
    if rate.abs() <= deadzone {
        0.0
    } else {
        rate - deadzone.copysign(rate)
    }
}

/// Radians for heading/pitch. Rotate the pad right to look right.
pub fn to_look_delta(yaw_dps: f32, pitch_dps: f32, dt: f32, yaw_sens: f32, pitch_sens: f32) -> (f32, f32) {
    let yaw_rad = yaw_dps * dt * yaw_sens * std::f32::consts::PI / 180.0;
    let pitch_rad = pitch_dps * dt * pitch_sens * std::f32::consts::PI / 180.0;
    (yaw_rad, pitch_rad)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deadzone_cuts_noise_and_keeps_sign() {
        assert_eq!(apply_deadzone(0.03, 0.04), 0.0);
        assert!((apply_deadzone(0.10, 0.04) - 0.06).abs() < 1e-5);
        assert!((apply_deadzone(-0.10, 0.04) + 0.06).abs() < 1e-5);
    }

    #[test]
    fn idle_bias_tracks_resting_sample() {
        let mut f = Filter::default();
        let sample = Sample {
            gyro_x: 40,
            gyro_y: -12,
            ..Sample::default()
        };
        f.observe_idle(sample);
        f.observe_idle(sample);
        assert!((f.bias_x - 40.0).abs() < 1.0);
        assert!((f.bias_y + 12.0).abs() < 1.0);
    }

    #[test]
    fn yaw_right_increases_heading() {
        let (dh, dp) = to_look_delta(10.0, 0.0, 0.01, 1.0, 1.0);
        assert!(dh > 0.0);
        assert_eq!(dp, 0.0);
    }
}
