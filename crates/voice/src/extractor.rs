//! 特徴量抽出オーケストレーター
//!
//! 各処理モジュールを統合して、音声からMFCC特徴量を抽出します。

use crate::VADResult;
use crate::mfcc_extractor::{SpectralFeatureExtractor, normalize_mfcc_sequence};
use crate::preprocessing::Preprocessor;
use crate::resampling::Resampler;
use crate::spectral::SpectralAnalyzer;
use crate::vad::VoiceActivityDetector;
use crate::window::WindowFunction;
use audio::{Format, Reader};

/// MFCC抽出結果
#[derive(Debug, Clone)]
pub struct ExtractionResult {
    /// 特徴量データ（フレームごとに連結されたベクトル）
    pub feature_data: Vec<f32>,
    /// フレーム数
    pub num_frames: usize,
    /// 係数数
    pub num_coeffs: usize,
}

/// 特徴量抽出器（オーケストレーター）
pub struct FeatureExtractor<RS, VD, PP, WF, SA, FE> {
    resampler: RS,
    vad: VD,
    preprocessor: PP,
    window: WF,
    spectral_analyzer: SA,
    mfcc_extractor: FE,
}

impl<RS, VD, PP, WF, SA, FE> FeatureExtractor<RS, VD, PP, WF, SA, FE>
where
    RS: Resampler,
    VD: VoiceActivityDetector,
    PP: Preprocessor,
    WF: WindowFunction,
    SA: SpectralAnalyzer,
    FE: SpectralFeatureExtractor,
{
    /// 新しい特徴量抽出器を作成（依存性注入）
    ///
    /// # 引数
    /// - `resampler`: リサンプラー
    /// - `vad`: 音声区間検出器
    /// - `preprocessor`: 前処理モジュール
    /// - `window`: 窓関数
    /// - `spectral_analyzer`: スペクトル解析モジュール
    /// - `mfcc_extractor`: MFCC抽出モジュール
    pub fn new(
        resampler: RS,
        vad: VD,
        preprocessor: PP,
        window: WF,
        spectral_analyzer: SA,
        mfcc_extractor: FE,
    ) -> Self {
        Self {
            resampler,
            vad,
            preprocessor,
            window,
            spectral_analyzer,
            mfcc_extractor,
        }
    }

    /// リサンプラーへの参照を取得
    pub fn resampler(&self) -> &RS {
        &self.resampler
    }

    /// VADへの参照を取得
    pub fn vad(&self) -> &VD {
        &self.vad
    }

    /// 前処理器への参照を取得
    pub fn preprocessor(&self) -> &PP {
        &self.preprocessor
    }

    /// 窓関数への参照を取得
    pub fn window(&self) -> &WF {
        &self.window
    }

    /// スペクトル解析器への参照を取得
    pub fn spectral_analyzer(&self) -> &SA {
        &self.spectral_analyzer
    }

    /// MFCC抽出器への参照を取得
    pub fn mfcc_extractor(&self) -> &FE {
        &self.mfcc_extractor
    }

    fn frame_len(&self) -> usize {
        ((self.resampler.sample_rate() as f32) * 0.025).round() as usize
    }

    fn hop_len(&self) -> usize {
        ((self.resampler.sample_rate() as f32) * 0.010).round() as usize
    }

    /// 生のバイト列から有音区間を検出
    ///
    /// - リサンプリングして正規化（-1.0 ～ 1.0 の f32 モノラル）
    /// - VADを実行
    ///
    /// - 有音区間が見つかった場合は切り出された音声データを含むVADResultを返す
    /// - 有音区間が見つからない場合はNoneを返す
    pub fn detect_voice(&self, data: &[u8], format: &Format) -> Result<Option<VADResult>, String> {
        // ステップ1: リサンプリングして正規化（-1.0 ～ 1.0 の f32 モノラル）
        let mono_f32 = self.resampler.normalize(data, format)?;

        // ステップ2: VAD実行
        let vad_result = self.vad.detect(
            &mono_f32,
            self.resampler.sample_rate() as f32,
            self.frame_len(),
            self.hop_len(),
        );

        if vad_result.has_voice() {
            Ok(Some(vad_result))
        } else {
            Ok(None)
        }
    }

    /// audio::Reader から有音区間を検出
    ///
    /// - `reader`: audio::Reader を実装した型
    ///
    /// - 戻り値: VAD検出結果。有音区間が見つかった場合は切り出された音声データを含む。見つからない場合はNone。
    pub fn detect_voice_from_reader(
        &self,
        reader: &impl Reader,
    ) -> Result<Option<VADResult>, String> {
        let format = reader.format()?;
        let data = reader.read()?;
        self.detect_voice(&data, &format)
    }

    /// 生のバイト列からMFCC特徴量を抽出
    ///
    /// リサンプリング、VAD、MFCC抽出を自動的に実行します。
    ///
    /// # 引数
    /// - `data`: 生のオーディオバイト列
    /// - `format`: オーディオフォーマット
    ///
    /// # 戻り値
    /// MFCC特徴量
    pub fn extract(&self, data: &[u8], format: &Format) -> Result<ExtractionResult, String> {
        let detected_voice = self.detect_voice(data, format)?;

        // ステップ3: 有音区間から特徴量抽出（正規化あり）
        if let Some(voice) = detected_voice {
            self.extract_from_normalized(&voice.trimmed_audio, true)
        } else {
            Ok(ExtractionResult {
                feature_data: Vec::new(),
                num_frames: 0,
                num_coeffs: self.mfcc_extractor.num_coeffs(),
            })
        }
    }

    /// audio::Reader からMFCC特徴量を抽出
    ///
    /// # 引数
    /// - `reader`: audio::Reader を実装した型
    ///
    /// # 戻り値
    /// MFCC特徴量
    pub fn extract_from_reader(&self, reader: &impl Reader) -> Result<ExtractionResult, String> {
        let format = reader.format()?;
        let data = reader.read()?;
        self.extract(&data, &format)
    }

    /// 正規化されたモノラル音声データからMFCC特徴量を抽出
    ///
    /// # 引数
    /// - `mono_samples`: モノラル音声データ（-1.0 ～ 1.0）
    /// - `normalize`: 正規化を適用するかどうか
    ///
    /// # 戻り値
    /// MFCC特徴量
    pub fn extract_from_normalized(
        &self,
        mono_samples: &[f32],
        normalize: bool,
    ) -> Result<ExtractionResult, String> {
        let frame_len = self.frame_len();
        let hop_len = self.hop_len();

        if mono_samples.len() < frame_len {
            return Ok(ExtractionResult {
                feature_data: Vec::new(),
                num_frames: 0,
                num_coeffs: self.mfcc_extractor.num_coeffs(),
            });
        }

        // ステップ2: プリエンファシス
        let pre_emphasized = self.preprocessor.process(mono_samples);

        // ステップ3: 窓関数の生成
        let window = self.window.generate(frame_len);

        // ステップ4-7: フレームごとにMFCC抽出
        let mut mfcc_data = Vec::new();
        let mut frame_start = 0;
        let mut num_frames = 0;

        while frame_start + frame_len <= pre_emphasized.len() {
            // フレームを切り出し
            let frame = &pre_emphasized[frame_start..frame_start + frame_len];

            // 窓関数を適用
            let windowed = self.window.apply(frame, &window)?;

            // パワースペクトルを計算
            let log_mel_energies = self.spectral_analyzer.analyze(&windowed)?;

            // MFCC係数を抽出
            let mfcc = self.mfcc_extractor.extract(&log_mel_energies)?;

            mfcc_data.extend_from_slice(&mfcc);
            num_frames += 1;
            frame_start += hop_len;
        }

        // ステップ8: 正規化（オプション）
        if normalize {
            normalize_mfcc_sequence(&mut mfcc_data);
        }

        Ok(ExtractionResult {
            feature_data: mfcc_data,
            num_frames,
            num_coeffs: self.mfcc_extractor.num_coeffs(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_feature_extractor() {
        // 特徴量抽出器を作成（依存性注入）
        let extractor = crate::inject::init_extractor();

        let sample_rate = 16000;

        // サイン波を生成（i16形式）
        let duration = 0.5; // 0.5秒
        let num_samples = (sample_rate as f32 * duration) as usize;

        let mut samples_i16 = Vec::new();
        for i in 0..num_samples {
            let t = i as f32 / sample_rate as f32;
            let value = (0.3 * (2.0 * std::f32::consts::PI * 440.0 * t).sin() * 32767.0) as i16;
            samples_i16.push(value);
        }

        // i16をバイト列に変換
        let bytes = bytes::i16_to_bytes(&samples_i16);

        let format = Format {
            sample_rate: 16000,
            channels: 1,
            bits_per_sample: 16,
        };

        let result = extractor.extract(&bytes, &format).unwrap();
        assert!(result.num_frames > 0);
        assert_eq!(result.num_coeffs, 12);
        assert_eq!(
            result.feature_data.len(),
            result.num_frames * result.num_coeffs
        );
    }
}
