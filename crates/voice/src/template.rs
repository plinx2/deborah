//! テンプレート（特徴量）の管理モジュール
//!
//! キーワード検出用の特徴量テンプレートをバイナリフォーマットで保存/読み込みします。

use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

/// 単一のテンプレート（キーワード音声の特徴量）
#[derive(Clone, Debug, PartialEq)]
pub struct Template {
    /// テンプレートのラベル（キーワード名など）
    pub label: String,
    /// フレーム数
    pub num_frames: u32,
    /// 係数の数
    pub coeffs: u32,
    /// 特徴量データ（num_frames × coeffs の要素数）
    pub data: Vec<f32>,
}

impl Template {
    /// 新しいテンプレートを作成
    pub fn new(
        label: String,
        num_frames: u32,
        coeffs: u32,
        data: Vec<f32>,
    ) -> Result<Self, String> {
        let expected_len = (num_frames as usize) * (coeffs as usize);
        if data.len() != expected_len {
            return Err(format!(
                "Data length mismatch: expected {}, got {}",
                expected_len,
                data.len()
            ));
        }
        Ok(Self {
            label,
            num_frames,
            coeffs,
            data,
        })
    }

    /// フレーム数を取得
    pub fn frame_count(&self) -> usize {
        self.num_frames as usize
    }

    /// 係数数を取得
    pub fn coeff_count(&self) -> usize {
        self.coeffs as usize
    }

    /// 特定のフレームのデータを取得
    pub fn frame_data(&self, frame_idx: usize) -> Option<&[f32]> {
        if frame_idx >= self.frame_count() {
            return None;
        }
        let coeffs = self.coeff_count();
        let start = frame_idx * coeffs;
        let end = start + coeffs;
        Some(&self.data[start..end])
    }
}

/// テンプレートセット（複数のテンプレートをまとめたもの）
#[derive(Clone, Debug)]
pub struct TemplateSet {
    /// サンプリングレート (Hz)
    pub sample_rate: u32,
    /// MFCC係数の数（全テンプレート共通）
    pub num_coeffs: u32,
    /// テンプレート一覧
    pub templates: Vec<Template>,
}

impl TemplateSet {
    /// 空のテンプレートセットを作成
    pub fn new(sample_rate: u32, num_coeffs: u32) -> Self {
        Self {
            sample_rate,
            num_coeffs,
            templates: Vec::new(),
        }
    }

    /// テンプレートを追加
    pub fn add(&mut self, template: Template) -> Result<(), String> {
        if template.coeffs != self.num_coeffs {
            return Err(format!(
                "Coefficient mismatch: template has {}, set has {}",
                template.coeffs, self.num_coeffs
            ));
        }
        self.templates.push(template);
        Ok(())
    }

    /// テンプレート数を取得
    pub fn len(&self) -> usize {
        self.templates.len()
    }

    /// 空かどうか
    pub fn is_empty(&self) -> bool {
        self.templates.is_empty()
    }

    /// ラベルでテンプレートをフィルタ
    pub fn filter_by_label(&self, label: &str) -> Vec<&Template> {
        self.templates.iter().filter(|t| t.label == label).collect()
    }
}

/// ファイル操作
impl TemplateSet {
    /// バイト列からテンプレートセットを読み込み
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 4 || &bytes[0..4] != b"TMPL" {
            return Err(String::from("Invalid template file header"));
        }

        let mut offset = 4usize;

        // バージョン確認
        let version = bytes::read_u32_le_offset(&bytes, &mut offset)?;
        if version != 1 {
            return Err(String::from("Unsupported template version"));
        }

        // メタデータ読み込み
        let sample_rate = bytes::read_u32_le_offset(&bytes, &mut offset)?;
        let num_coeffs = bytes::read_u32_le_offset(&bytes, &mut offset)?;
        let template_count = bytes::read_u32_le_offset(&bytes, &mut offset)? as usize;

        let mut set = TemplateSet::new(sample_rate, num_coeffs);

        // テンプレート読み込み
        for _ in 0..template_count {
            let label_len = bytes::read_u16_le_offset(&bytes, &mut offset)? as usize;
            let label_end = offset + label_len;
            if label_end > bytes.len() {
                return Err(String::from("Invalid label length"));
            }
            let label = String::from_utf8_lossy(&bytes[offset..label_end]).to_string();
            offset = label_end;

            let num_frames = bytes::read_u32_le_offset(&bytes, &mut offset)?;
            let coeffs = bytes::read_u32_le_offset(&bytes, &mut offset)?;
            let data_len = bytes::read_u32_le_offset(&bytes, &mut offset)? as usize;

            if coeffs != num_coeffs {
                return Err(String::from("Coefficient count mismatch in template"));
            }

            let mut data = Vec::with_capacity(data_len);
            for _ in 0..data_len {
                let value = bytes::read_f32_le_offset(&bytes, &mut offset)?;
                data.push(value);
            }

            let template = Template::new(label, num_frames, coeffs, data)?;
            set.add(template)?;
        }

        Ok(set)
    }

    /// ファイルからテンプレートセットを読み込み
    pub fn read(path: &Path) -> Result<Self, String> {
        let mut file = File::open(path).map_err(|e| e.to_string())?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).map_err(|e| e.to_string())?;

        Self::from_bytes(&bytes)
    }

    /// ファイルにテンプレートセットを保存
    pub fn write(&self, path: &Path) -> Result<(), String> {
        let mut file = File::create(path).map_err(|e| e.to_string())?;

        // ヘッダーとメタデータ
        file.write_all(b"TMPL").map_err(|e| e.to_string())?;
        bytes::write_u32_le(&mut file, 1).map_err(|e| e.to_string())?; // version
        bytes::write_u32_le(&mut file, self.sample_rate).map_err(|e| e.to_string())?;
        bytes::write_u32_le(&mut file, self.num_coeffs).map_err(|e| e.to_string())?;
        bytes::write_u32_le(&mut file, self.templates.len() as u32).map_err(|e| e.to_string())?;

        // テンプレート一覧
        for template in &self.templates {
            let label_bytes = template.label.as_bytes();
            if label_bytes.len() > u16::MAX as usize {
                return Err(String::from("Label is too long"));
            }
            bytes::write_u16_le(&mut file, label_bytes.len() as u16).map_err(|e| e.to_string())?;
            file.write_all(label_bytes).map_err(|e| e.to_string())?;

            bytes::write_u32_le(&mut file, template.num_frames).map_err(|e| e.to_string())?;
            bytes::write_u32_le(&mut file, template.coeffs).map_err(|e| e.to_string())?;
            bytes::write_u32_le(&mut file, template.data.len() as u32)
                .map_err(|e| e.to_string())?;

            for &value in &template.data {
                bytes::write_f32_le(&mut file, value).map_err(|e| e.to_string())?;
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_template_creation() {
        let data = vec![1.0, 2.0, 3.0, 4.0];
        let template = Template::new("test".to_string(), 2, 2, data).unwrap();
        assert_eq!(template.frame_count(), 2);
        assert_eq!(template.coeff_count(), 2);
    }

    #[test]
    fn test_template_data_length_mismatch() {
        let data = vec![1.0, 2.0, 3.0]; // should be 2*2=4
        let result = Template::new("test".to_string(), 2, 2, data);
        assert!(result.is_err());
    }

    #[test]
    fn test_template_frame_data() {
        let data = vec![1.0, 2.0, 3.0, 4.0];
        let template = Template::new("test".to_string(), 2, 2, data).unwrap();
        assert_eq!(template.frame_data(0), Some(&[1.0, 2.0][..]));
        assert_eq!(template.frame_data(1), Some(&[3.0, 4.0][..]));
        assert_eq!(template.frame_data(2), None);
    }

    #[test]
    fn test_template_set_add() {
        let mut set = TemplateSet::new(16000, 13);
        let data = vec![0.0; 2 * 13];
        let template = Template::new("test".to_string(), 2, 13, data).unwrap();
        assert!(set.add(template).is_ok());
        assert_eq!(set.len(), 1);
    }

    #[test]
    fn test_template_set_coefficient_mismatch() {
        let mut set = TemplateSet::new(16000, 13);
        let data = vec![0.0; 2 * 12];
        let template = Template::new("test".to_string(), 2, 12, data).unwrap();
        assert!(set.add(template).is_err());
    }

    #[test]
    fn test_template_set_filter_by_label() {
        let mut set = TemplateSet::new(16000, 2);
        let t1 = Template::new("keyword".to_string(), 2, 2, vec![0.0; 4]).unwrap();
        let t2 = Template::new("keyword".to_string(), 2, 2, vec![1.0; 4]).unwrap();
        let t3 = Template::new("other".to_string(), 2, 2, vec![2.0; 4]).unwrap();

        set.add(t1).unwrap();
        set.add(t2).unwrap();
        set.add(t3).unwrap();

        let filtered = set.filter_by_label("keyword");
        assert_eq!(filtered.len(), 2);
    }
}
