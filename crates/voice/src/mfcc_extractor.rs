//! MFCC抽出モジュール
//!
//! DCT（離散コサイン変換）を使用してMFCC係数を抽出します。

use std::f32::consts::PI;

pub trait SpectralFeatureExtractor {
    fn extract(&self, log_mel_energies: &[f32]) -> Result<Vec<f32>, String>;
    fn num_coeffs(&self) -> usize;
}

/// MFCC抽出を担当する構造体
pub struct MfccExtractor {
    num_coeffs: usize,
    num_filters: usize,
    dct_matrix: Vec<Vec<f32>>,
}

impl MfccExtractor {
    /// 新しいMFCC抽出器を作成
    ///
    /// # 引数
    /// - `num_coeffs`: 抽出するMFCC係数の数（通常12、C1-C12）
    /// - `num_filters`: メルフィルタの数（通常40）
    pub fn new(num_coeffs: usize, num_filters: usize) -> Self {
        // DCT行列は C0-C12 の13行を作成（C0は後で除外）
        let dct_matrix = Self::build_dct_matrix(num_coeffs + 1, num_filters);

        Self {
            num_coeffs,
            num_filters,
            dct_matrix,
        }
    }

    /// DCT行列を構築
    ///
    /// 式: `DCT[i][m] = cos(π * i * (m + 0.5) / M)`
    /// ここで i は係数インデックス、m はフィルタインデックス、M はフィルタ数
    fn build_dct_matrix(num_coeffs: usize, num_filters: usize) -> Vec<Vec<f32>> {
        let mut matrix = vec![vec![0.0f32; num_filters]; num_coeffs];

        for i in 0..num_coeffs {
            for m in 0..num_filters {
                matrix[i][m] = (PI * (i as f32) * (m as f32 + 0.5) / num_filters as f32).cos();
            }
        }

        matrix
    }

    /// 対数メルエネルギーからMFCC係数を抽出
    ///
    /// C0（エネルギー成分）を除いて C1-C12 を返す。
    ///
    /// # 引数
    /// - `log_mel_energies`: 対数メルエネルギー
    ///
    /// # 戻り値
    /// MFCC係数（C1-C12）
    pub fn extract_mfcc(&self, log_mel_energies: &[f32]) -> Result<Vec<f32>, String> {
        if log_mel_energies.len() != self.num_filters {
            return Err(format!(
                "Expected {} mel energies, got {}",
                self.num_filters,
                log_mel_energies.len()
            ));
        }

        let mut mfcc = Vec::with_capacity(self.num_coeffs);

        // C0をスキップして C1-C12 を計算
        for i in 1..=self.num_coeffs {
            let mut coeff = 0.0f32;
            for (m, &energy) in log_mel_energies.iter().enumerate() {
                coeff += energy * self.dct_matrix[i][m];
            }
            mfcc.push(coeff);
        }

        Ok(mfcc)
    }

    /// メルフィルタ数を取得
    pub fn num_filters(&self) -> usize {
        self.num_filters
    }
}

impl SpectralFeatureExtractor for MfccExtractor {
    fn extract(&self, spectrum_data: &[f32]) -> Result<Vec<f32>, String> {
        self.extract_mfcc(spectrum_data)
    }

    fn num_coeffs(&self) -> usize {
        self.num_coeffs
    }
}

/// MFCC系列の正規化
///
/// 全フレームに対してZ-score正規化（平均0、分散1）を適用。
///
/// # 引数
/// - `data`: MFCC系列（フレーム×係数の順に並んだ一次元配列）
pub fn normalize_mfcc_sequence(data: &mut [f32]) {
    if data.is_empty() {
        return;
    }

    // 平均を計算
    let mean = data.iter().sum::<f32>() / data.len() as f32;

    // 分散を計算
    let variance = data.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / data.len() as f32;
    let std = variance.sqrt().max(1e-6); // ゼロ除算を避ける

    // 正規化を適用
    for val in data.iter_mut() {
        *val = (*val - mean) / std;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mfcc_extractor_creation() {
        let extractor = MfccExtractor::new(12, 40);
        assert_eq!(extractor.num_coeffs(), 12);
        assert_eq!(extractor.num_filters(), 40);
    }

    #[test]
    fn test_extract_mfcc() {
        let extractor = MfccExtractor::new(12, 40);
        let log_mel = vec![0.1f32; 40];
        let mfcc = extractor.extract_mfcc(&log_mel).unwrap();
        assert_eq!(mfcc.len(), 12);
    }

    #[test]
    fn test_normalize_mfcc() {
        let mut data = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        normalize_mfcc_sequence(&mut data);

        // 正規化後の平均は約0
        let mean: f32 = data.iter().sum::<f32>() / data.len() as f32;
        assert!(mean.abs() < 1e-6);

        // 分散は約1
        let variance = data.iter().map(|x| x.powi(2)).sum::<f32>() / data.len() as f32;
        assert!((variance - 1.0).abs() < 1e-5);
    }
}
