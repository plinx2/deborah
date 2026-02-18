//! リアルタイム音声ストリーム処理モジュール
//!
//! マイクからの音声ストリームに対して、VAD、キーワード検出、コマンド録音を行います。

use crate::audio_buffer::AudioBuffer;
use crate::extractor::FeatureExtractor;
use crate::keyword_detector::{KeywordDetectionResult, KeywordDetector};
use crate::vad::{VadConfig, VoiceActivityDetector};
use crate::{Preprocessor, Resampler, SpectralAnalyzer, SpectralFeatureExtractor, WindowFunction};

/// ストリーム処理の状態
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProcessorState {
    /// 待機中（無音）
    Waiting,
    /// 音声検出中（キーワード判定中）
    Detecting,
    /// キーワード検出後、コマンド録音中
    Recording,
}

/// ストリーム処理の設定
pub struct ProcessorConfig {
    /// バッファ保持時間（秒）- キーワード検出用
    pub buffer_duration_secs: f32,
    /// 入力オーディオフォーマット
    pub format: audio::Format,
    /// VAD設定
    pub vad_config: VadConfig,
    /// コマンド録音: 無音が続いたら終了するフレーム数
    pub recording_silence_frames: usize,
    /// コマンド録音: 最小コマンド長（フレーム数）
    pub min_command_frames: usize,
    /// キーワード検出: 最小キーワード長（フレーム数）
    pub min_keyword_frames: usize,
}

impl Default for ProcessorConfig {
    fn default() -> Self {
        Self {
            buffer_duration_secs: 1.0,
            format: audio::Format {
                sample_rate: 16000,
                bits_per_sample: 16,
                channels: 1,
            },
            vad_config: VadConfig::default(),
            recording_silence_frames: 20, // ~1秒 @ 50ms hop
            min_command_frames: 10,       // ~0.5秒 @ 50ms hop
            min_keyword_frames: 8,        // ~0.4秒 @ 50ms hop
        }
    }
}

/// コマンド録音の結果
pub struct RecordedCommand {
    /// 録音されたPCMデータ (i16)
    pub pcm_data: Vec<i16>,
    /// 録音時間（秒）
    pub duration_secs: f32,
}

/// ストリームプロセッサ
///
/// マイクからのリアルタイム音声データを処理し、
/// VAD → キーワード検出 → コマンド録音の流れを管理します。
pub struct StreamProcessor<RS, VD, PP, WF, SA, FE, KD> {
    /// 音声バッファ（キーワード検出用）
    buffer: AudioBuffer,
    /// 特徴量抽出器
    extractor: FeatureExtractor<RS, VD, PP, WF, SA, FE>,
    /// キーワード検出器
    keyword_detector: KD,
    /// 現在の状態
    state: ProcessorState,
    /// 設定
    config: ProcessorConfig,
    /// 録音中のデータ
    recording_data: Vec<i16>,
    /// 録音中の無音フレーム数
    recording_silence_frames: usize,
    /// 録音中の音声フレーム数
    recording_voice_frames: usize,
    /// 直近のキーワード検出結果
    last_detection: Option<KeywordDetectionResult>,
}

impl<RS, VD, PP, WF, SA, FE, KD> StreamProcessor<RS, VD, PP, WF, SA, FE, KD>
where
    RS: Resampler,
    VD: VoiceActivityDetector,
    PP: Preprocessor,
    WF: WindowFunction,
    SA: SpectralAnalyzer,
    FE: SpectralFeatureExtractor,
    KD: KeywordDetector,
{
    /// 新しいストリームプロセッサを作成
    pub fn new(
        config: ProcessorConfig,
        extractor: FeatureExtractor<RS, VD, PP, WF, SA, FE>,
        keyword_detector: KD,
    ) -> Self {
        let buffer = AudioBuffer::new(config.buffer_duration_secs, &config.format);

        Self {
            buffer,
            extractor,
            keyword_detector,
            state: ProcessorState::Waiting,
            config,
            recording_data: Vec::new(),
            recording_silence_frames: 0,
            recording_voice_frames: 0,
            last_detection: None,
        }
    }

    /// 現在の状態を取得
    pub fn state(&self) -> ProcessorState {
        self.state
    }

    /// 新しい音声データを処理
    ///
    /// # 引数
    /// - `bytes`: マイクから取得したバイトデータ
    ///
    /// # 戻り値
    /// コマンド録音が完了した場合、`Some(RecordedCommand)`を返します。
    pub fn process(&mut self, bytes: &[u8]) -> Option<RecordedCommand> {
        self.buffer.push(bytes);

        match self.state {
            ProcessorState::Waiting | ProcessorState::Detecting => self.process_detection(),
            ProcessorState::Recording => self.process_recording(bytes),
        }
    }

    /// キーワード検出処理
    fn process_detection(&mut self) -> Option<RecordedCommand> {
        // バッファが満杯になるまで待つ
        if !self.buffer.is_full() {
            return None;
        }
        let vad_result = match self.extractor.detect_voice_from_reader(&self.buffer) {
            Ok(result) => result,
            Err(e) => {
                eprintln!("VAD error: {}", e);
                return None;
            }
        };
        if vad_result.is_none() {
            // 無音
            self.state = ProcessorState::Waiting;
            return None;
        }
        let vad_result = vad_result.unwrap();
        if !vad_result.ended_with_silence {
            self.state = ProcessorState::Waiting;
            return None;
        }
        if vad_result.duration_frames < self.config.min_keyword_frames {
            self.state = ProcessorState::Waiting;
            return None;
        }

        let extraction = match self
            .extractor
            .extract_from_normalized(&vad_result.trimmed_audio, true)
        {
            Ok(result) => result,
            Err(e) => {
                eprintln!("Feature extraction error: {}", e);
                return None;
            }
        };

        if extraction.num_frames == 0 {
            self.state = ProcessorState::Waiting;
            self.last_detection = None;
            return None;
        }

        self.state = ProcessorState::Detecting;
        let detection = self.keyword_detector.detect(
            &extraction.feature_data,
            extraction.num_frames,
            extraction.num_coeffs,
        );
        self.last_detection = Some(detection.clone());

        if detection.detected {
            self.start_recording();
        }

        None
    }

    /// コマンド録音処理
    fn process_recording(&mut self, bytes: &[u8]) -> Option<RecordedCommand> {
        // 新しいデータを録音バッファに追加
        let samples = bytes::bytes_to_i16(bytes);
        self.recording_data.extend_from_slice(&samples);

        // 現在のフレームのVAD判定
        let frame_size = (self.config.format.sample_rate as f32 * 0.05) as usize
            * self.config.format.channels as usize;
        if self.recording_data.len() >= frame_size {
            let last_frame = &self.recording_data[self.recording_data.len() - frame_size..];
            let rms = calculate_rms(last_frame, self.config.format.channels as usize);

            if rms > self.config.vad_config.rms_threshold_start {
                // 音声フレーム
                self.recording_voice_frames += 1;
                self.recording_silence_frames = 0;
            } else {
                // 無音フレーム
                self.recording_silence_frames += 1;
            }

            // 無音が一定時間続いたら録音終了
            if self.recording_silence_frames >= self.config.recording_silence_frames {
                return self.finish_recording();
            }
        }

        None
    }

    /// キーワード検出時に呼び出す（外部から）
    ///
    /// この呼び出し以降、コマンド録音モードに移行します。
    pub fn start_recording(&mut self) {
        self.state = ProcessorState::Recording;
        self.recording_data.clear();
        self.recording_silence_frames = 0;
        self.recording_voice_frames = 0;

        // バッファをクリアして、キーワード部分が含まれないようにする
        self.buffer.clear();
    }

    /// 録音を終了して結果を返す
    fn finish_recording(&mut self) -> Option<RecordedCommand> {
        let hop_secs = 0.05; // 仮の値
        let duration_secs = self.recording_voice_frames as f32 * hop_secs;

        // 最小長チェック
        if self.recording_voice_frames < self.config.min_command_frames {
            self.state = ProcessorState::Waiting;
            return None;
        }

        let command = RecordedCommand {
            pcm_data: self.recording_data.clone(),
            duration_secs,
        };

        // リセット
        self.state = ProcessorState::Waiting;
        self.recording_data.clear();
        self.recording_silence_frames = 0;
        self.recording_voice_frames = 0;

        Some(command)
    }

    /// バッファの現在のデータを取得（キーワード判定用）
    pub fn buffer_data(&self) -> Vec<i16> {
        let bytes = self.buffer.data();
        bytes::bytes_to_i16(&bytes)
    }

    /// 特徴量抽出器への参照を取得
    pub fn extractor(&self) -> &FeatureExtractor<RS, VD, PP, WF, SA, FE> {
        &self.extractor
    }

    /// キーワード検出器への参照を取得
    pub fn keyword_detector(&self) -> &KD {
        &self.keyword_detector
    }

    /// 直近のキーワード検出結果を取得
    pub fn last_detection(&self) -> Option<&KeywordDetectionResult> {
        self.last_detection.as_ref()
    }
}

/// RMSを計算
fn calculate_rms(samples: &[i16], channels: usize) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }

    let sum: f64 = samples
        .iter()
        .map(|&s| {
            let v = s as f64 / 32768.0;
            v * v
        })
        .sum();

    let num_frames = samples.len() / channels;
    (sum / num_frames as f64).sqrt() as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keyword_detector::KeywordDetectionResult;

    struct NoopKeywordDetector;

    impl KeywordDetector for NoopKeywordDetector {
        fn detect(
            &self,
            _features: &[f32],
            _num_frames: usize,
            _num_coeffs: usize,
        ) -> KeywordDetectionResult {
            KeywordDetectionResult::no_match()
        }
    }

    #[test]
    fn test_processor_creation() {
        let config = ProcessorConfig::default();

        // 特徴量抽出器の初期化
        let extractor = crate::inject::init_extractor();

        let detector = NoopKeywordDetector;
        let processor = StreamProcessor::new(config, extractor, detector);
        assert_eq!(processor.state(), ProcessorState::Waiting);
    }

    #[test]
    fn test_bytes_to_i16() {
        let bytes = vec![0x01, 0x00, 0xFF, 0xFF];
        let samples = bytes::bytes_to_i16(&bytes);
        assert_eq!(samples, vec![1, -1]);
    }

    #[test]
    fn test_calculate_rms() {
        let samples = vec![0i16, 16384, 0, -16384]; // 2チャンネル, 2フレーム
        let rms = calculate_rms(&samples, 2);
        assert!(rms > 0.0);
        assert!(rms < 1.0);
    }
}
