pub mod features;
pub mod mfcc;
pub mod vad;

// 新しいモジュール構成
pub mod extractor;
pub mod mfcc_extractor;
pub mod preprocessing;
pub mod resampling;
pub mod spectral;
pub mod window;

// リアルタイム処理モジュール
pub mod audio_buffer;
pub mod keyword_detector;
pub mod stream_processor;

// テンプレート管理とDTW
pub mod dtw;
pub mod template;

// 新しいAPIのエクスポート
pub use extractor::{ExtractionResult, FeatureExtractor};
pub use mfcc_extractor::{MfccExtractor, SpectralFeatureExtractor, normalize_mfcc_sequence};
pub use preprocessing::{AudioPreprocessor, Preprocessor};
pub use resampling::{PCM16Mono, Resampler};
pub use spectral::{MelSpectralAnalyzer, SpectralAnalyzer};
pub use vad::{
    RmsVoiceActivityDetector, VADResult, VadConfig, VoiceActivityDetector, VoiceSegment,
};
pub use window::{HammingWindow, WindowFunction};

// リアルタイム処理API
pub use audio_buffer::AudioBuffer;
pub use keyword_detector::{
    DtwDetectorConfig, DtwKeywordDetector, KeywordDetectionResult, KeywordDetector,
};
pub use stream_processor::{ProcessorConfig, ProcessorState, RecordedCommand, StreamProcessor};

// テンプレートとDTW API
pub use dtw::{distance as dtw_distance, normalized_distance as dtw_normalized_distance};
pub use template::{Template, TemplateSet};

// 後方互換性のため既存のAPIも維持
pub use features::{
    FeatureExtractionSteps, MfccConfig, extract_steps, extract_steps_from_mono, mfcc,
    mfcc_normalized,
};
pub use mfcc::{Record, read, write};

// 依存性注入の初期化関数
mod inject;
pub use inject::init_extractor;
