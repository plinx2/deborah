use rustfft::FftPlanner;
use rustfft::num_complex::Complex;
use std::f32::consts::PI;

use crate::vad;

/// 特徴量抽出プロセスの各ステップのデータを保持する構造体
/// 学習目的で各ステップの変換結果を視覚化するために使用
pub struct FeatureExtractionSteps {
    /// 元のPCMデータ (i16)
    pub raw_samples: Vec<i16>,
    /// モノラル変換後の正規化されたサンプル (-1.0 ~ 1.0)
    pub mono_samples: Vec<f32>,
    /// プリエンファシス適用後
    pub pre_emphasized: Vec<f32>,
    /// 窓関数（ハミング窓）
    pub window: Vec<f32>,
    /// 最初のフレームに窓関数を適用した結果
    pub windowed_frame: Vec<f32>,
    /// FFT適用後のパワースペクトル（最初のフレーム）
    pub power_spectrum: Vec<f32>,
    /// メルフィルタバンク
    pub mel_filters: Vec<Vec<f32>>,
    /// メルフィルタ適用後のエネルギー（最初のフレーム）
    pub mel_energies: Vec<f32>,
    /// フレームごとの最大振幅（絶対値）
    pub frame_max_amplitudes: Vec<f32>,
    /// フレームごとのRMS（二乗平均平方根）
    pub frame_rms: Vec<f32>,
}

pub struct MfccConfig {
    pub sample_rate: u32,
    pub num_filters: usize,
    pub num_coeffs: usize,
    pub frame_len: usize,
    pub hop_len: usize,
    pub n_fft: usize,
}

impl MfccConfig {
    pub fn for_sample_rate(sample_rate: u32) -> Self {
        let frame_len = ((sample_rate as f32) * 0.025).round() as usize;
        let hop_len = ((sample_rate as f32) * 0.010).round() as usize;
        let n_fft = frame_len.next_power_of_two();
        Self {
            sample_rate,
            num_filters: 40,
            num_coeffs: 12, // C0 (energy) removed, keeping C1-C12
            frame_len,
            hop_len,
            n_fft,
        }
    }

    pub fn from_params(
        sample_rate: u32,
        frame_len: usize,
        hop_len: usize,
        n_fft: usize,
        num_filters: usize,
        num_coeffs: usize,
    ) -> Self {
        Self {
            sample_rate,
            num_filters,
            num_coeffs,
            frame_len,
            hop_len,
            n_fft,
        }
    }
}

pub fn mfcc(
    samples: &[i16],
    channels: u32,
    config: &MfccConfig,
) -> Result<(Vec<f32>, u32), String> {
    if channels == 0 {
        return Err(String::from("Invalid channel count"));
    }

    let mono = to_mono(samples, channels)?;
    if mono.len() < config.frame_len {
        return Ok((Vec::new(), 0));
    }

    let pre_emphasized = pre_emphasis(&mono, 0.97);
    let window: Vec<f32> = hamming_window(config.frame_len);
    let mel_filters = mel_filterbank(config.sample_rate, config.n_fft, config.num_filters);
    // DCT matrix must have 13 rows (C0-C12) even though we only keep C1-C12
    let dct = dct_matrix(13, config.num_filters);

    let mut planner = FftPlanner::new();
    let fft = planner.plan_fft_forward(config.n_fft);

    let mut frame_start = 0usize;
    let mut out: Vec<f32> = Vec::new();
    let mut num_frames = 0u32;
    let n_fft_bins = config.n_fft / 2 + 1;

    while frame_start + config.frame_len <= pre_emphasized.len() {
        let mut buffer: Vec<Complex<f32>> = vec![Complex::new(0.0, 0.0); config.n_fft];
        for i in 0..config.frame_len {
            let value = pre_emphasized[frame_start + i] * window[i];
            buffer[i] = Complex::new(value, 0.0);
        }

        fft.process(&mut buffer);

        let mut power: Vec<f32> = vec![0.0; n_fft_bins];
        for (i, bin) in power.iter_mut().enumerate() {
            let c = buffer[i];
            *bin = c.re * c.re + c.im * c.im;
        }

        let mut energies: Vec<f32> = vec![0.0; config.num_filters];
        for (m, filter) in mel_filters.iter().enumerate() {
            let mut sum = 0.0f32;
            for (k, weight) in filter.iter().enumerate() {
                sum += power[k] * weight;
            }
            energies[m] = (sum.max(1.0e-10)).ln();
        }

        // Extract MFCC coefficients: skip C0, keep C1-C12 (12 coeffs total)
        for i in 1..=config.num_coeffs {
            // Start from i=1 to skip C0
            let mut coeff = 0.0f32;
            for m in 0..config.num_filters {
                coeff += energies[m] * dct[i][m];
            }
            out.push(coeff);
        }

        num_frames += 1;
        frame_start += config.hop_len;
    }

    Ok((out, num_frames))
}

fn to_mono(samples: &[i16], channels: u32) -> Result<Vec<f32>, String> {
    let channels = channels as usize;
    if channels == 0 {
        return Err(String::from("Invalid channel count"));
    }
    let frame_count = samples.len() / channels;
    let mut mono: Vec<f32> = Vec::with_capacity(frame_count);

    for frame in 0..frame_count {
        let mut acc: i32 = 0;
        let base = frame * channels;
        for c in 0..channels {
            acc += samples[base + c] as i32;
        }
        let avg = acc as f32 / channels as f32;
        mono.push(avg / 32768.0);
    }

    Ok(mono)
}

fn pre_emphasis(samples: &[f32], coeff: f32) -> Vec<f32> {
    let mut out = Vec::with_capacity(samples.len());
    if samples.is_empty() {
        return out;
    }
    out.push(samples[0]);
    for i in 1..samples.len() {
        out.push(samples[i] - coeff * samples[i - 1]);
    }
    out
}

fn hamming_window(len: usize) -> Vec<f32> {
    if len == 0 {
        return Vec::new();
    }
    let mut window = Vec::with_capacity(len);
    let denom = (len - 1) as f32;
    for i in 0..len {
        let value = 0.54 - 0.46 * (2.0 * PI * (i as f32) / denom).cos();
        window.push(value);
    }
    window
}

fn hz_to_mel(hz: f32) -> f32 {
    2595.0 * (1.0 + hz / 700.0).log10()
}

fn mel_to_hz(mel: f32) -> f32 {
    700.0 * (10.0f32.powf(mel / 2595.0) - 1.0)
}

fn mel_filterbank(sample_rate: u32, n_fft: usize, num_filters: usize) -> Vec<Vec<f32>> {
    let n_fft_bins = n_fft / 2 + 1;
    let mel_min = hz_to_mel(0.0);
    let mel_max = hz_to_mel(sample_rate as f32 / 2.0);

    let mut mel_points = Vec::with_capacity(num_filters + 2);
    for i in 0..(num_filters + 2) {
        let mel = mel_min + (mel_max - mel_min) * (i as f32) / (num_filters + 1) as f32;
        mel_points.push(mel_to_hz(mel));
    }

    let mut bins = Vec::with_capacity(num_filters + 2);
    for hz in mel_points {
        let bin = ((n_fft as f32 + 1.0) * hz / sample_rate as f32).floor() as usize;
        bins.push(bin.min(n_fft_bins - 1));
    }

    let mut filters = vec![vec![0.0f32; n_fft_bins]; num_filters];
    for m in 1..=num_filters {
        let f_m_minus = bins[m - 1];
        let f_m = bins[m];
        let f_m_plus = bins[m + 1];

        if f_m_minus == f_m || f_m == f_m_plus {
            continue;
        }

        for k in f_m_minus..f_m {
            filters[m - 1][k] = (k - f_m_minus) as f32 / (f_m - f_m_minus) as f32;
        }
        for k in f_m..f_m_plus {
            filters[m - 1][k] = (f_m_plus - k) as f32 / (f_m_plus - f_m) as f32;
        }
    }

    filters
}

fn dct_matrix(num_coeffs: usize, num_filters: usize) -> Vec<Vec<f32>> {
    let mut matrix = vec![vec![0.0f32; num_filters]; num_coeffs];
    for i in 0..num_coeffs {
        for m in 0..num_filters {
            matrix[i][m] = (PI * (i as f32) * (m as f32 + 0.5) / num_filters as f32).cos();
        }
    }
    matrix
}

/// Normalize MFCC sequence: Z-score normalization across all frames
/// Modifies data in-place
pub fn normalize_mfcc_sequence(data: &mut [f32]) {
    if data.is_empty() {
        return;
    }

    // Compute global mean and std across all coefficients
    let mean = data.iter().sum::<f32>() / data.len() as f32;
    let variance = data.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / data.len() as f32;
    let std = variance.sqrt().max(1e-6);

    // Apply normalization
    for val in data.iter_mut() {
        *val = (*val - mean) / std;
    }
}

/// Extract MFCC features from PCM samples and apply normalization
/// This is the recommended function to use for consistent processing
pub fn mfcc_normalized(
    samples: &[i16],
    channels: u32,
    config: &MfccConfig,
) -> Result<(Vec<f32>, u32), String> {
    let (mut data, num_frames) = mfcc(samples, channels, config)?;
    normalize_mfcc_sequence(&mut data);
    Ok((data, num_frames))
}

/// 特徴量抽出の各ステップのデータを取得（視覚化用）
/// 最初のフレームの処理過程を返す
pub fn extract_steps(
    samples: &[i16],
    channels: u32,
    config: &MfccConfig,
) -> Result<FeatureExtractionSteps, String> {
    if channels == 0 {
        return Err(String::from("Invalid channel count"));
    }

    // ステップ1: モノラル変換
    let mono = to_mono(samples, channels)?;
    if mono.len() < config.frame_len {
        return Err(String::from("Audio is too short"));
    }

    // ステップ2: プリエンファシス
    let pre_emphasized = pre_emphasis(&mono, 0.97);

    // ステップ3: 窓関数の生成
    let window = hamming_window(config.frame_len);

    // ステップ4: 最初のフレームに窓関数を適用
    let mut windowed_frame = vec![0.0f32; config.frame_len];
    for i in 0..config.frame_len {
        windowed_frame[i] = pre_emphasized[i] * window[i];
    }

    // ステップ5: FFTでパワースペクトルを計算
    let mut buffer: Vec<Complex<f32>> = vec![Complex::new(0.0, 0.0); config.n_fft];
    for i in 0..config.frame_len {
        buffer[i] = Complex::new(windowed_frame[i], 0.0);
    }

    let mut planner = FftPlanner::new();
    let fft = planner.plan_fft_forward(config.n_fft);
    fft.process(&mut buffer);

    let n_fft_bins = config.n_fft / 2 + 1;
    let mut power_spectrum = vec![0.0f32; n_fft_bins];
    for (i, bin) in power_spectrum.iter_mut().enumerate() {
        let c = buffer[i];
        *bin = c.re * c.re + c.im * c.im;
    }

    // ステップ6: メルフィルタバンクの生成と適用
    let mel_filters = mel_filterbank(config.sample_rate, config.n_fft, config.num_filters);
    let mut mel_energies = vec![0.0f32; config.num_filters];
    for (m, filter) in mel_filters.iter().enumerate() {
        let mut sum = 0.0f32;
        for (k, weight) in filter.iter().enumerate() {
            sum += power_spectrum[k] * weight;
        }
        mel_energies[m] = (sum.max(1.0e-10)).ln();
    }

    // ステップ7: フレームごとの振幅情報を計算（VAD用）
    let (frame_max_amplitudes, frame_rms) =
        vad::compute_frame_amplitudes(&mono, config.frame_len, config.hop_len);

    Ok(FeatureExtractionSteps {
        raw_samples: samples.to_vec(),
        mono_samples: mono,
        pre_emphasized,
        window,
        windowed_frame,
        power_spectrum,
        mel_filters,
        mel_energies,
        frame_max_amplitudes,
        frame_rms,
    })
}

/// VAD区間のモノラル音声に対して特徴量抽出を実行
/// 全体の処理結果と比較するために使用
pub fn extract_steps_from_mono(
    mono_samples: &[f32],
    config: &MfccConfig,
) -> Result<FeatureExtractionSteps, String> {
    if mono_samples.len() < config.frame_len {
        return Err(String::from("Audio is too short"));
    }

    // ステップ2: プリエンファシス
    let pre_emphasized = pre_emphasis(mono_samples, 0.97);

    // ステップ3: 窓関数の生成
    let window = hamming_window(config.frame_len);

    // ステップ4: 最初のフレームに窓関数を適用
    let mut windowed_frame = vec![0.0f32; config.frame_len];
    for i in 0..config.frame_len {
        windowed_frame[i] = pre_emphasized[i] * window[i];
    }

    // ステップ5: FFTでパワースペクトルを計算
    let mut buffer: Vec<Complex<f32>> = vec![Complex::new(0.0, 0.0); config.n_fft];
    for i in 0..config.frame_len {
        buffer[i] = Complex::new(windowed_frame[i], 0.0);
    }

    let mut planner = FftPlanner::new();
    let fft = planner.plan_fft_forward(config.n_fft);
    fft.process(&mut buffer);

    let n_fft_bins = config.n_fft / 2 + 1;
    let mut power_spectrum = vec![0.0f32; n_fft_bins];
    for (i, bin) in power_spectrum.iter_mut().enumerate() {
        let c = buffer[i];
        *bin = c.re * c.re + c.im * c.im;
    }

    // ステップ6: メルフィルタバンクの生成と適用
    let mel_filters = mel_filterbank(config.sample_rate, config.n_fft, config.num_filters);
    let mut mel_energies = vec![0.0f32; config.num_filters];
    for (m, filter) in mel_filters.iter().enumerate() {
        let mut sum = 0.0f32;
        for (k, weight) in filter.iter().enumerate() {
            sum += power_spectrum[k] * weight;
        }
        mel_energies[m] = (sum.max(1.0e-10)).ln();
    }

    // ステップ7: フレームごとの振幅情報を計算（VAD用）
    let (frame_max_amplitudes, frame_rms) =
        vad::compute_frame_amplitudes(mono_samples, config.frame_len, config.hop_len);

    Ok(FeatureExtractionSteps {
        raw_samples: Vec::new(), // VAD区間には元のPCMは不要
        mono_samples: mono_samples.to_vec(),
        pre_emphasized,
        window,
        windowed_frame,
        power_spectrum,
        mel_filters,
        mel_energies,
        frame_max_amplitudes,
        frame_rms,
    })
}
