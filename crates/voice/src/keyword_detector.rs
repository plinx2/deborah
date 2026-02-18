//! キーワード検出モジュール
//!
//! DTWを用いたキーワード検出器を提供します。

use crate::dtw::{distance as dtw_distance, normalized_distance as dtw_normalized_distance};
use crate::template::TemplateSet;

/// キーワード検出結果
#[derive(Debug, Clone)]
pub struct KeywordDetectionResult {
    /// 検出されたかどうか
    pub detected: bool,
    /// 最も近かったテンプレートのラベル
    pub best_label: Option<String>,
    /// 最小のDTW距離
    pub best_distance: f32,
    /// 正規化DTW距離
    pub best_normalized_distance: f32,
}

impl KeywordDetectionResult {
    pub fn no_match() -> Self {
        Self {
            detected: false,
            best_label: None,
            best_distance: f32::INFINITY,
            best_normalized_distance: f32::INFINITY,
        }
    }
}

/// キーワード検出器の共通インターフェース
pub trait KeywordDetector {
    /// 特徴量を入力としてキーワードを検出
    fn detect(
        &self,
        features: &[f32],
        num_frames: usize,
        num_coeffs: usize,
    ) -> KeywordDetectionResult;
}

/// DTWベースの検出設定
#[derive(Debug, Clone)]
pub struct DtwDetectorConfig {
    /// DTW距離の閾値（この値以下であれば検出とみなす）
    pub distance_threshold: f32,
    /// 正規化DTW距離の閾値（この値以下であれば検出とみなす）
    pub normalized_distance_threshold: f32,
}

impl DtwDetectorConfig {
    pub fn new(distance_threshold: f32, normalized_distance_threshold: f32) -> Self {
        Self {
            distance_threshold,
            normalized_distance_threshold,
        }
    }
}

/// DTWベースのキーワード検出器
pub struct DtwKeywordDetector {
    templates: TemplateSet,
    config: DtwDetectorConfig,
}

impl DtwKeywordDetector {
    pub fn new(templates: TemplateSet, config: DtwDetectorConfig) -> Self {
        Self { templates, config }
    }

    pub fn templates(&self) -> &TemplateSet {
        &self.templates
    }

    pub fn config(&self) -> &DtwDetectorConfig {
        &self.config
    }
}

impl KeywordDetector for DtwKeywordDetector {
    fn detect(
        &self,
        features: &[f32],
        num_frames: usize,
        num_coeffs: usize,
    ) -> KeywordDetectionResult {
        if features.is_empty() || num_frames == 0 {
            return KeywordDetectionResult::no_match();
        }

        if self.templates.templates.is_empty() {
            return KeywordDetectionResult::no_match();
        }

        if self.templates.num_coeffs as usize != num_coeffs {
            return KeywordDetectionResult::no_match();
        }

        let mut best_label: Option<String> = None;
        let mut best_distance = f32::INFINITY;
        let mut best_normalized_distance = f32::INFINITY;

        for template in &self.templates.templates {
            let template_frames = template.frame_count();
            let dist = dtw_distance(
                features,
                num_frames,
                &template.data,
                template_frames,
                num_coeffs,
            );
            let normalized = dtw_normalized_distance(
                features,
                num_frames,
                &template.data,
                template_frames,
                num_coeffs,
            );

            if normalized < best_normalized_distance {
                best_normalized_distance = normalized;
                best_distance = dist;
                best_label = Some(template.label.clone());
            }
        }

        let detected = best_distance <= self.config.distance_threshold
            && best_normalized_distance <= self.config.normalized_distance_threshold;

        KeywordDetectionResult {
            detected,
            best_label,
            best_distance,
            best_normalized_distance,
        }
    }
}
