//! 音声前処理モジュール
//!
//! モノラル変換、プリエンファシスなどの前処理を提供します。

pub trait Preprocessor {
    fn process(&self, samples: &[f32]) -> Vec<f32>;
}

/// 音声前処理を担当する構造体
pub struct AudioPreprocessor {
    pre_emphasis_coeff: f32,
}

impl AudioPreprocessor {
    /// 新しい前処理器を作成
    ///
    /// # 引数
    /// - `pre_emphasis_coeff`: プリエンファシス係数（通常0.97）
    pub fn new(pre_emphasis_coeff: f32) -> Self {
        Self { pre_emphasis_coeff }
    }

    /// デフォルト設定（係数0.97）で前処理器を作成
    pub fn default() -> Self {
        Self::new(0.97)
    }

    pub fn pre_emphasis(&self, samples: &[f32]) -> Vec<f32> {
        let mut out = Vec::with_capacity(samples.len());
        if samples.is_empty() {
            return out;
        }

        out.push(samples[0]);
        for i in 1..samples.len() {
            out.push(samples[i] - self.pre_emphasis_coeff * samples[i - 1]);
        }

        out
    }
}

impl Preprocessor for AudioPreprocessor {
    /// プリエンファシスフィルタを適用
    ///
    /// 高周波成分を強調するハイパスフィルタ。
    /// 式: `y[n] = x[n] - α * x[n-1]`
    fn process(&self, samples: &[f32]) -> Vec<f32> {
        self.pre_emphasis(samples)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_process() {
        let preprocessor = AudioPreprocessor::new(0.97);
        let input = vec![1.0, 0.5, 0.3];
        let output = preprocessor.pre_emphasis(&input);

        assert_eq!(output.len(), 3);
        assert_eq!(output[0], 1.0); // 最初はそのまま
        // output[1] = 0.5 - 0.97 * 1.0 = -0.47
        assert!((output[1] - (-0.47)).abs() < 0.001);
    }
}
