pub trait WindowFunction {
    fn generate(&self, frame_len: usize) -> Vec<f32>;
    fn apply(&self, frame: &[f32], window: &[f32]) -> Result<Vec<f32>, String> {
        if frame.len() != window.len() {
            return Err("Frame length and window length must match".to_string());
        }

        Ok(frame
            .iter()
            .zip(window.iter())
            .map(|(f, w)| f * w)
            .collect())
    }
}

pub struct HammingWindow;

impl WindowFunction for HammingWindow {
    fn generate(&self, frame_len: usize) -> Vec<f32> {
        if frame_len == 0 {
            return Vec::new();
        }

        let mut window = Vec::with_capacity(frame_len);
        let denom = (frame_len - 1) as f32;

        for n in 0..frame_len {
            let value = 0.54 - 0.46 * (2.0 * std::f32::consts::PI * (n as f32) / denom).cos();
            window.push(value);
        }

        window
    }
}
