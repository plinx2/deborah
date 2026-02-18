//! Voice Activity Detection (VAD) モジュール
//!
//! RMSベースの有音区間検出を提供します。

/// 有音区間検出の設定
#[derive(Debug, Clone)]
pub struct VadConfig {
    /// RMS閾値（開始判定用）
    pub rms_threshold_start: f32,
    /// RMS閾値（終了判定用・ヒステリシス）
    pub rms_threshold_end: f32,
    /// 有音開始と判定する連続フレーム数
    pub consecutive_frames_start: usize,
    /// 有音終了と判定する連続フレーム数
    pub consecutive_frames_end: usize,
    /// 複数の有音区間を結合する最大ギャップ（フレーム数）
    pub max_gap_frames: usize,
    /// 有音区間の前後に追加するパディング（フレーム数）
    pub padding_frames: usize,
}

impl Default for VadConfig {
    fn default() -> Self {
        Self {
            rms_threshold_start: 0.03,
            rms_threshold_end: 0.02, // ヒステリシス
            consecutive_frames_start: 5,
            consecutive_frames_end: 5,
            max_gap_frames: 10,
            padding_frames: 3,
        }
    }
}

/// 有音区間（フレームインデックスの範囲）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoiceSegment {
    pub start_frame: usize,
    pub end_frame: usize,
}

impl VoiceSegment {
    /// 区間の長さ（フレーム数）
    pub fn len(&self) -> usize {
        self.end_frame.saturating_sub(self.start_frame)
    }

    /// セグメントが空かどうか
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// サンプル位置に変換
    pub fn to_sample_range(&self, hop_len: usize) -> (usize, usize) {
        let start_sample = self.start_frame * hop_len;
        let end_sample = self.end_frame * hop_len;
        (start_sample, end_sample)
    }

    /// 期間をミリ秒で取得
    pub fn duration_ms(&self, hop_len: usize, sample_rate: f32) -> f32 {
        let num_samples = self.len() * hop_len;
        (num_samples as f32 / sample_rate) * 1000.0
    }
}

/// VAD検出結果
#[derive(Debug, Clone)]
pub struct VADResult {
    /// 検出された有音区間（なければNone）
    pub segment: Option<VoiceSegment>,
    /// 有音区間が無音で終了したかどうか
    pub ended_with_silence: bool,
    /// 切り出された音声データ（有音区間のみ、区間がなければ空）
    pub trimmed_audio: Vec<f32>,
    /// 有音期間の長さ（フレーム数）
    pub duration_frames: usize,
    /// 有音期間の長さ（ミリ秒）
    pub duration_ms: f32,
    /// 全フレームのRMS値
    pub rms_values: Vec<f32>,
    /// 全フレームの最大振幅値
    pub frame_max_amplitudes: Vec<f32>,
}

impl VADResult {
    /// 有音区間が検出されたかどうか
    pub fn has_voice(&self) -> bool {
        self.segment.is_some()
    }
}

pub trait VoiceActivityDetector {
    fn detect(
        &self,
        audio: &[f32],
        sample_rate: f32,
        frame_len: usize,
        hop_len: usize,
    ) -> VADResult;
}

/// 有音区間検出器
pub struct RmsVoiceActivityDetector {
    config: VadConfig,
}

impl RmsVoiceActivityDetector {
    /// 指定された設定で新しいVAD検出器を作成
    pub fn new(config: VadConfig) -> Self {
        Self { config }
    }

    /// デフォルト設定でVAD検出器を作成
    pub fn with_defaults() -> Self {
        Self {
            config: VadConfig::default(),
        }
    }

    /// 設定への参照を取得
    pub fn config(&self) -> &VadConfig {
        &self.config
    }
}

impl VoiceActivityDetector for RmsVoiceActivityDetector {
    /// 音声データから有音区間を検出
    ///
    /// # 引数
    /// - `audio`: モノラル音声データ（-1.0 ～ 1.0の正規化済み）
    /// - `sample_rate`: サンプリングレート（Hz）
    /// - `frame_len`: フレーム長（サンプル数）
    /// - `hop_len`: ホップ長（サンプル数）
    ///
    /// # 戻り値
    /// VAD検出結果。有音区間が見つかった場合は切り出された音声データを含む
    fn detect(
        &self,
        audio: &[f32],
        sample_rate: f32,
        frame_len: usize,
        hop_len: usize,
    ) -> VADResult {
        // フレームごとの振幅情報を計算
        let (frame_max_amplitudes, rms_values) =
            compute_frame_amplitudes(audio, frame_len, hop_len);

        // 有音区間を検出
        let (segment, ended_with_silence) = detect_voice_segments(&rms_values, &self.config);

        // 有音区間が見つかった場合、音声を切り出す
        let (trimmed_audio, duration_frames, duration_ms) = if let Some(seg) = segment {
            let (start_sample, end_sample) = seg.to_sample_range(hop_len);
            let end_sample = end_sample.min(audio.len());

            if start_sample < audio.len() && start_sample < end_sample {
                let trimmed = audio[start_sample..end_sample].to_vec();
                let dur_frames = seg.len();
                let dur_ms = seg.duration_ms(hop_len, sample_rate);
                (trimmed, dur_frames, dur_ms)
            } else {
                (Vec::new(), 0, 0.0)
            }
        } else {
            (Vec::new(), 0, 0.0)
        };

        VADResult {
            segment,
            ended_with_silence,
            trimmed_audio,
            duration_frames,
            duration_ms,
            rms_values,
            frame_max_amplitudes,
        }
    }
}

/// フレームごとの振幅情報を計算
/// 戻り値: (最大振幅のベクトル, RMSのベクトル)
pub fn compute_frame_amplitudes(
    samples: &[f32],
    frame_len: usize,
    hop_len: usize,
) -> (Vec<f32>, Vec<f32>) {
    let mut max_amps = Vec::new();
    let mut rms_values = Vec::new();

    let mut frame_start = 0;
    while frame_start + frame_len <= samples.len() {
        let frame = &samples[frame_start..frame_start + frame_len];

        // 最大振幅（絶対値）
        let max_amp = frame.iter().map(|&s| s.abs()).fold(0.0f32, f32::max);
        max_amps.push(max_amp);

        // RMS（二乗平均平方根）
        let sum_squares: f32 = frame.iter().map(|&s| s * s).sum();
        let rms = (sum_squares / frame_len as f32).sqrt();
        rms_values.push(rms);

        frame_start += hop_len;
    }

    (max_amps, rms_values)
}

/// RMSベースで有音区間を検出
///
/// # アルゴリズム
/// 1. RMS閾値を超えるフレームが連続で出現したら有音開始
/// 2. RMS閾値を下回るフレームが連続で出現したら有音終了
/// 3. 短いギャップで区切られた区間は結合
/// 4. 複数の区間がある場合、最長の区間を返す
fn detect_voice_segments(rms_values: &[f32], config: &VadConfig) -> (Option<VoiceSegment>, bool) {
    if rms_values.is_empty() {
        return (None, false);
    }

    let mut segments = Vec::new();
    let mut in_voice = false;
    let mut voice_start = 0;
    let mut consecutive_above = 0;
    let mut consecutive_below = 0;

    for (i, &rms) in rms_values.iter().enumerate() {
        if !in_voice {
            // 有音区間の開始を検出
            if rms >= config.rms_threshold_start {
                consecutive_above += 1;
                consecutive_below = 0;

                if consecutive_above >= config.consecutive_frames_start {
                    in_voice = true;
                    voice_start = i.saturating_sub(config.consecutive_frames_start - 1);
                }
            } else {
                consecutive_above = 0;
            }
        } else {
            // 有音区間の終了を検出
            if rms < config.rms_threshold_end {
                consecutive_below += 1;
                consecutive_above = 0;

                if consecutive_below >= config.consecutive_frames_end {
                    in_voice = false;
                    let voice_end = i - config.consecutive_frames_end + 1;
                    segments.push(VoiceSegment {
                        start_frame: voice_start,
                        end_frame: voice_end,
                    });
                }
            } else {
                consecutive_below = 0;
                consecutive_above += 1;
            }
        }
    }

    // 最後まで有音が続いていた場合
    if in_voice {
        segments.push(VoiceSegment {
            start_frame: voice_start,
            end_frame: rms_values.len(),
        });
    }

    if segments.is_empty() {
        return (None, false);
    }

    // 短いギャップで区切られた区間を結合
    let merged_segments = merge_close_segments(&segments, config.max_gap_frames);

    // 最長の区間を選択
    let longest = match merged_segments.into_iter().max_by_key(|seg| seg.len()) {
        Some(seg) => seg,
        None => return (None, false),
    };
    let ended_with_silence = longest.end_frame < rms_values.len();

    // パディングを追加
    let padded = VoiceSegment {
        start_frame: longest.start_frame.saturating_sub(config.padding_frames),
        end_frame: (longest.end_frame + config.padding_frames).min(rms_values.len()),
    };

    (Some(padded), ended_with_silence)
}

/// 短いギャップで区切られた区間を結合
fn merge_close_segments(segments: &[VoiceSegment], max_gap: usize) -> Vec<VoiceSegment> {
    if segments.is_empty() {
        return Vec::new();
    }

    let mut merged = Vec::new();
    let mut current = segments[0];

    for &next in segments.iter().skip(1) {
        let gap = next.start_frame.saturating_sub(current.end_frame);

        if gap <= max_gap {
            // ギャップが小さい場合は結合
            current.end_frame = next.end_frame;
        } else {
            // ギャップが大きい場合は現在の区間を保存して次へ
            merged.push(current);
            current = next;
        }
    }

    merged.push(current);
    merged
}
