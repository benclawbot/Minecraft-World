#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QualitySettings {
    pub shadow_distance: f32,
    pub shadow_resolution: u32,
    pub cloud_density: f32,
    pub foliage_motion: f32,
    pub render_distance: i32,
}

#[derive(Clone, Debug)]
pub struct AdaptiveQuality {
    degradation_step: u8,
    low_seconds: f32,
    high_seconds: f32,
}

impl Default for AdaptiveQuality {
    fn default() -> Self {
        Self {
            degradation_step: 0,
            low_seconds: 0.0,
            high_seconds: 0.0,
        }
    }
}

impl AdaptiveQuality {
    pub fn settings(&self) -> QualitySettings {
        let step = self.degradation_step;
        QualitySettings {
            shadow_distance: if step >= 1 { 72.0 } else { 128.0 },
            shadow_resolution: if step >= 1 { 768 } else { 1024 },
            cloud_density: if step >= 2 { 0.65 } else { 1.0 },
            foliage_motion: if step >= 3 { 0.5 } else { 1.0 },
            render_distance: match step {
                0..=3 => 12,
                4 => 10,
                5 => 8,
                _ => 6,
            },
        }
    }

    pub fn degradation_step(&self) -> u8 {
        self.degradation_step
    }

    pub fn update(&mut self, fps: f32, delta_seconds: f32) -> bool {
        let previous = self.degradation_step;
        if fps < 45.0 {
            self.low_seconds += delta_seconds;
            self.high_seconds = 0.0;
            if self.low_seconds >= 1.0 && self.degradation_step < 6 {
                self.degradation_step += 1;
                self.low_seconds = 0.0;
            }
        } else if fps > 57.0 {
            self.high_seconds += delta_seconds;
            self.low_seconds = 0.0;
            if self.high_seconds >= 5.0 && self.degradation_step > 0 {
                self.degradation_step -= 1;
                self.high_seconds = 0.0;
            }
        } else {
            self.low_seconds = 0.0;
            self.high_seconds = 0.0;
        }
        previous != self.degradation_step
    }
}

