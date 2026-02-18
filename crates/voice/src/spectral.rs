//! スペクトル解析モジュール
//!
//! FFT、パワースペクトル、メルフィルタバンクなどの周波数領域処理を提供します。

use rustfft::FftPlanner;
use rustfft::num_complex::Complex;

/// Hz から Mel スケールへの変換
fn hz_to_mel(hz: f32) -> f32 {
    2595.0 * (1.0 + hz / 700.0).log10()
}

/// Mel スケールから Hz への変換
fn mel_to_hz(mel: f32) -> f32 {
    700.0 * (10.0f32.powf(mel / 2595.0) - 1.0)
}

pub trait SpectralAnalyzer {
    fn analyze(&self, frame: &[f32]) -> Result<Vec<f32>, String>;
}

/// スペクトル解析を担当する構造体
pub struct MelSpectralAnalyzer {
    n_fft: usize,
    num_filters: usize,
    mel_filterbank: Vec<Vec<f32>>,
}

impl MelSpectralAnalyzer {
    /// 新しいスペクトル解析器を作成
    ///
    /// # 引数
    /// - `sample_rate`: サンプリングレート (Hz)
    /// - `n_fft`: FFTサイズ（2のべき乗）
    /// - `num_filters`: メルフィルタの数（通常40）
    pub fn new(sample_rate: u32, n_fft: usize, num_filters: usize) -> Self {
        let mel_filterbank = Self::build_mel_filterbank(sample_rate, n_fft, num_filters);

        Self {
            n_fft,
            num_filters,
            mel_filterbank,
        }
    }

    /// メルフィルタバンクを構築
    ///
    /// 人間の聴覚特性を模倣した三角フィルタを生成。
    /// 低周波は細かく、高周波は粗くサンプリング。
    fn build_mel_filterbank(sample_rate: u32, n_fft: usize, num_filters: usize) -> Vec<Vec<f32>> {
        let n_fft_bins = n_fft / 2 + 1;
        let mel_min = hz_to_mel(0.0);
        let mel_max = hz_to_mel(sample_rate as f32 / 2.0);

        // メル周波数の等間隔なポイントを生成
        let mut mel_points = Vec::with_capacity(num_filters + 2);
        for i in 0..(num_filters + 2) {
            let mel = mel_min + (mel_max - mel_min) * (i as f32) / (num_filters + 1) as f32;
            mel_points.push(mel_to_hz(mel));
        }

        // 周波数をFFTビンに変換
        let mut bins = Vec::with_capacity(num_filters + 2);
        for hz in mel_points {
            let bin = ((n_fft as f32 + 1.0) * hz / sample_rate as f32).floor() as usize;
            bins.push(bin.min(n_fft_bins - 1));
        }

        // 三角フィルタを生成
        let mut filters = vec![vec![0.0f32; n_fft_bins]; num_filters];
        for m in 1..=num_filters {
            let f_m_minus = bins[m - 1];
            let f_m = bins[m];
            let f_m_plus = bins[m + 1];

            if f_m_minus == f_m || f_m == f_m_plus {
                continue;
            }

            // 上昇部分
            for k in f_m_minus..f_m {
                filters[m - 1][k] = (k - f_m_minus) as f32 / (f_m - f_m_minus) as f32;
            }
            // 下降部分
            for k in f_m..f_m_plus {
                filters[m - 1][k] = (f_m_plus - k) as f32 / (f_m_plus - f_m) as f32;
            }
        }

        filters
    }

    /// FFTを実行してパワースペクトルを計算
    ///
    /// # 引数
    /// - `frame`: 入力フレーム（窓関数適用済み）
    ///
    /// # 戻り値
    /// パワースペクトル（|FFT|^2）
    pub fn compute_power_spectrum(&self, frame: &[f32]) -> Result<Vec<f32>, String> {
        if frame.len() > self.n_fft {
            return Err(String::from("Frame length exceeds FFT size"));
        }

        // FFT バッファを準備（ゼロパディング）
        let mut buffer: Vec<Complex<f32>> = vec![Complex::new(0.0, 0.0); self.n_fft];
        for (i, &sample) in frame.iter().enumerate() {
            buffer[i] = Complex::new(sample, 0.0);
        }

        // FFT を実行
        let mut planner = FftPlanner::new();
        let fft = planner.plan_fft_forward(self.n_fft);
        fft.process(&mut buffer);

        // パワースペクトルを計算（|X[k]|^2 = Re^2 + Im^2）
        let n_fft_bins = self.n_fft / 2 + 1;
        let mut power_spectrum = Vec::with_capacity(n_fft_bins);
        for i in 0..n_fft_bins {
            let c = buffer[i];
            power_spectrum.push(c.re * c.re + c.im * c.im);
        }

        Ok(power_spectrum)
    }

    /// メルフィルタバンクをパワースペクトルに適用
    ///
    /// # 引数
    /// - `power_spectrum`: パワースペクトル
    ///
    /// # 戻り値
    /// 対数メルエネルギー（log Mel energies）
    pub fn apply_mel_filterbank(&self, power_spectrum: &[f32]) -> Vec<f32> {
        let mut mel_energies = Vec::with_capacity(self.num_filters);

        for filter in &self.mel_filterbank {
            let mut sum = 0.0f32;
            for (k, &weight) in filter.iter().enumerate() {
                if k < power_spectrum.len() {
                    sum += power_spectrum[k] * weight;
                }
            }
            // 対数圧縮（ゼロを避けるために小さな値を加算）
            mel_energies.push((sum.max(1.0e-10)).ln());
        }

        mel_energies
    }

    /// メルフィルタバンクへの参照を取得
    pub fn mel_filterbank(&self) -> &[Vec<f32>] {
        &self.mel_filterbank
    }

    /// FFTサイズを取得
    pub fn n_fft(&self) -> usize {
        self.n_fft
    }

    /// メルフィルタ数を取得
    pub fn num_filters(&self) -> usize {
        self.num_filters
    }
}

impl SpectralAnalyzer for MelSpectralAnalyzer {
    fn analyze(&self, frame: &[f32]) -> Result<Vec<f32>, String> {
        let power_spectrum = self.compute_power_spectrum(frame)?;
        Ok(self.apply_mel_filterbank(&power_spectrum))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hz_mel_conversion() {
        let hz = 1000.0;
        let mel = hz_to_mel(hz);
        let hz_back = mel_to_hz(mel);
        assert!((hz - hz_back).abs() < 0.01);
    }

    #[test]
    fn test_spectral_analyzer_creation() {
        let analyzer = MelSpectralAnalyzer::new(16000, 512, 40);
        assert_eq!(analyzer.n_fft(), 512);
        assert_eq!(analyzer.num_filters(), 40);
        assert_eq!(analyzer.mel_filterbank().len(), 40);
    }

    #[test]
    fn test_power_spectrum() {
        let analyzer = MelSpectralAnalyzer::new(16000, 256, 20);
        let frame = vec![0.1f32; 200];
        let energies = analyzer.analyze(&frame).unwrap();
        assert_eq!(energies.len(), 20);
    }
}
