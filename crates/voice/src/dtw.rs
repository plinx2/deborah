//! Dynamic Time Warpingアルゴリズム
//!
//! 2つのMFCC特徴量系列間の距離（非線形な時系列登録コスト）を計算します。

/// Dynamic Time Warping（DTW）の距離を計算
///
/// DTWは、異なる速度で話された音声などの時系列データの距離を計算するアルゴリズムです。
///
/// # 引数
/// - `seq1`: 最初の特徴量系列（フレーム数 × 係数数）
/// - `num_frames1`: seq1のフレーム数
/// - `seq2`: 2番目の特徴量系列（フレーム数 × 係数数）
/// - `num_frames2`: seq2のフレーム数
/// - `coeffs`: MFCC係数の数（両系列で同じ）
///
/// # 戻り値
/// DTW距離（正規化なし）
pub fn distance(
    seq1: &[f32],
    num_frames1: usize,
    seq2: &[f32],
    num_frames2: usize,
    coeffs: usize,
) -> f32 {
    if num_frames1 == 0 || num_frames2 == 0 {
        return f32::INFINITY;
    }

    // メモリ効率化: 2行のみ保持（前の行と現在の行）
    let mut prev_row = vec![f32::INFINITY; num_frames2];
    let mut curr_row = vec![f32::INFINITY; num_frames2];

    // 初期化
    let dist = frame_distance(&seq1[0..coeffs], &seq2[0..coeffs]);
    prev_row[0] = dist;

    for j in 1..num_frames2 {
        let dist = frame_distance(&seq1[0..coeffs], &seq2[j * coeffs..(j + 1) * coeffs]);
        prev_row[j] = prev_row[j - 1] + dist;
    }

    // 動的計画法で埋める
    for i in 1..num_frames1 {
        let frame1 = &seq1[i * coeffs..(i + 1) * coeffs];

        // 最初の列
        let dist = frame_distance(frame1, &seq2[0..coeffs]);
        curr_row[0] = prev_row[0] + dist;

        // 残りの列
        for j in 1..num_frames2 {
            let frame2 = &seq2[j * coeffs..(j + 1) * coeffs];
            let dist = frame_distance(frame1, frame2);

            // 最小コストを選択（3方向）
            let min_cost = prev_row[j].min(prev_row[j - 1]).min(curr_row[j - 1]);

            curr_row[j] = dist + min_cost;
        }

        // 行をスワップ
        std::mem::swap(&mut prev_row, &mut curr_row);
    }

    prev_row[num_frames2 - 1]
}

/// 正規化されたDTW距離を計算
///
/// 異なる長さの系列を比較する際に、フレーム数の差を考慮する場合に使用します。
pub fn normalized_distance(
    seq1: &[f32],
    num_frames1: usize,
    seq2: &[f32],
    num_frames2: usize,
    coeffs: usize,
) -> f32 {
    if num_frames1 == 0 || num_frames2 == 0 {
        return f32::INFINITY;
    }

    let dtw_dist = distance(seq1, num_frames1, seq2, num_frames2, coeffs);
    // Manhattan距離の上限で正規化
    let max_dist = (num_frames1 + num_frames2) as f32;
    dtw_dist / max_dist
}

/// 2つのフレーム間のユークリッド距離を計算
#[inline]
fn frame_distance(frame1: &[f32], frame2: &[f32]) -> f32 {
    debug_assert_eq!(frame1.len(), frame2.len());

    let sum: f32 = frame1
        .iter()
        .zip(frame2.iter())
        .map(|(a, b)| {
            let diff = a - b;
            diff * diff
        })
        .sum();

    sum.sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_frame_distance() {
        let f1 = [1.0, 2.0, 3.0];
        let f2 = [1.0, 2.0, 3.0];
        let dist = frame_distance(&f1, &f2);
        assert!((dist - 0.0).abs() < 1e-6);

        let f1 = [0.0, 0.0, 0.0];
        let f2 = [3.0, 4.0, 0.0];
        let dist = frame_distance(&f1, &f2);
        assert!((dist - 5.0).abs() < 1e-6); // 3-4-5 triangle
    }

    #[test]
    fn test_dtw_identical() {
        let seq = vec![1.0, 2.0, 3.0, 4.0];
        let dist = distance(&seq, 2, &seq, 2, 2);
        assert!(dist < 1e-6);
    }

    #[test]
    fn test_dtw_empty() {
        let seq1 = [1.0, 2.0];
        let seq2 = [1.0, 2.0];
        let dist = distance(&seq1, 0, &seq2, 1, 2);
        assert!(dist.is_infinite());
    }

    #[test]
    fn test_normalized_distance() {
        let seq1 = vec![1.0, 2.0, 3.0, 4.0];
        let seq2 = vec![1.0, 2.0, 3.0, 4.0];

        let normalized = normalized_distance(&seq1, 2, &seq2, 2, 2);
        assert!(normalized < 1e-6); // identical sequences
        assert!(normalized >= 0.0);
    }

    #[test]
    fn test_dtw_different_lengths() {
        // seq1: 3フレーム
        let seq1 = vec![1.0, 2.0, 1.0, 2.0, 1.0, 2.0];
        // seq2: 2フレーム
        let seq2 = vec![1.0, 2.0, 1.0, 2.0];

        let dist = distance(&seq1, 3, &seq2, 2, 2);
        assert!(dist >= 0.0);
        assert!(!dist.is_infinite());
    }

    #[test]
    fn test_dtw_symmetry() {
        let seq1 = vec![1.0, 2.0, 0.5, 1.5];
        let seq2 = vec![1.0, 2.0, 1.0, 2.0];

        let dist1 = distance(&seq1, 2, &seq2, 2, 2);
        let dist2 = distance(&seq2, 2, &seq1, 2, 2);
        assert!((dist1 - dist2).abs() < 1e-6); // Should be symmetric
    }
}
