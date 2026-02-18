# 音声特徴量抽出 - モジュール構成

このドキュメントは、voice クレートの新しいモジュール構成とAPIについて説明します。

## 設計思想

各処理を独立したモジュールに分離し、最後にオーケストレーターで統合する設計を採用しています。
これにより以下のメリットがあります：

- **保守性**: 各処理が独立しているため、変更時の影響範囲が限定的
- **再利用性**: 個別の処理モジュールを他のプロジェクトで再利用可能
- **テスト性**: 各モジュールを独立してテスト可能
- **理解しやすさ**: 処理の流れが明確

## モジュール構成

```
voice/
├── preprocessing.rs      前処理（モノラル変換、プリエンファシス、窓関数）
├── spectral.rs          スペクトル処理（FFT、メルフィルタバンク）
├── mfcc_extractor.rs    MFCC抽出（DCT）
├── vad.rs               有音区間検出
├── extractor.rs         オーケストレーター（全体統合）
├── features.rs          （後方互換性のため残存）
└── mfcc.rs              （バイナリファイルI/O）
```

### 1. preprocessing.rs - 前処理モジュール

音声データの前処理を担当します。

#### `AudioPreprocessor` 構造体

**役割**: モノラル変換、プリエンファシス、窓関数生成

**主なメソッド**:

- `new(pre_emphasis_coeff: f32) -> Self` - 指定係数で作成
- `default() -> Self` - デフォルト（0.97）で作成
- `to_mono(&self, samples: &[i16], channels: u32) -> Result<Vec<f32>, String>` - モノラル変換
- `pre_emphasis(&self, samples: &[f32]) -> Vec<f32>` - プリエンファシス適用
- `hamming_window(&self, len: usize) -> Vec<f32>` - ハミング窓生成
- `apply_window(&self, frame: &[f32], window: &[f32]) -> Result<Vec<f32>, String>` - 窓関数適用

**使用例**:

```rust
use voice::AudioPreprocessor;

let preprocessor = AudioPreprocessor::default();
let mono = preprocessor.to_mono(&pcm_samples, 2)?;
let pre_emphasized = preprocessor.pre_emphasis(&mono);
let window = preprocessor.hamming_window(400);
```

### 2. spectral.rs - スペクトル処理モジュール

周波数領域の解析を担当します。

#### `SpectralAnalyzer` 構造体

**役割**: FFT実行、パワースペクトル計算、メルフィルタバンク適用

**主なメソッド**:

- `new(sample_rate: u32, n_fft: usize, num_filters: usize) -> Self` - 新規作成
- `compute_power_spectrum(&self, frame: &[f32]) -> Result<Vec<f32>, String>` - パワースペクトル計算
- `apply_mel_filterbank(&self, power_spectrum: &[f32]) -> Vec<f32>` - メルフィルタ適用
- `mel_filterbank(&self) -> &[Vec<f32>]` - フィルタバンクへの参照取得

**使用例**:

```rust
use voice::SpectralAnalyzer;

let analyzer = SpectralAnalyzer::new(16000, 512, 40);
let power_spectrum = analyzer.compute_power_spectrum(&windowed_frame)?;
let mel_energies = analyzer.apply_mel_filterbank(&power_spectrum);
```

### 3. mfcc_extractor.rs - MFCC抽出モジュール

MFCC係数の抽出を担当します。

#### `MfccExtractor` 構造体

**役割**: DCT（離散コサイン変換）でMFCC係数を抽出

**主なメソッド**:

- `new(num_coeffs: usize, num_filters: usize) -> Self` - 新規作成
- `extract_mfcc(&self, log_mel_energies: &[f32]) -> Result<Vec<f32>, String>` - MFCC抽出

**関数**:

- `normalize_mfcc_sequence(data: &mut [f32])` - MFCC系列の正規化

**使用例**:

```rust
use voice::{MfccExtractor, normalize_mfcc_sequence};

let extractor = MfccExtractor::new(12, 40);
let mfcc = extractor.extract_mfcc(&log_mel_energies)?;

// 全フレームのMFCCを正規化
normalize_mfcc_sequence(&mut all_mfcc_data);
```

### 4. vad.rs - VADモジュール

有音区間検出を担当します。

#### `VoiceActivityDetector` 構造体

**役割**: RMSベースで有音区間を自動検出

**主なメソッド**:

- `new(config: VadConfig) -> Self` - カスタム設定で作成
- `with_defaults() -> Self` - デフォルト設定で作成
- `detect(&self, audio: &[f32], sample_rate: f32, frame_len: usize, hop_len: usize) -> VADResult` - VAD実行

#### `VADResult` 構造体

**フィールド**:

- `segment: Option<VoiceSegment>` - 検出された有音区間
- `trimmed_audio: Vec<f32>` - 切り出された音声データ
- `duration_frames: usize` - 有音期間（フレーム数）
- `duration_ms: f32` - 有音期間（ミリ秒）

**使用例**:

```rust
use voice::{VoiceActivityDetector, VadConfig};

let vad = VoiceActivityDetector::with_defaults();
let result = vad.detect(&mono_audio, 16000.0, 400, 160);

if result.has_voice() {
    println!("有音期間: {:.3}秒", result.duration_ms / 1000.0);
    let voice_audio = &result.trimmed_audio;
}
```

詳細は [docs/vad_module.md](vad_module.md) を参照してください。

### 5. extractor.rs - オーケストレーターモジュール

全体の処理を統合して、簡単に特徴量を抽出できるようにします。

#### `FeatureExtractor` 構造体

**役割**: 各モジュールを組み合わせて、PCM音声からMFCC特徴量を抽出

**主なメソッド**:

- `new(config: ExtractorConfig) -> Self` - カスタム設定で作成
- `with_sample_rate(sample_rate: u32) -> Self` - 推奨設定で作成
- `extract(&self, samples: &[i16], channels: u32, normalize: bool) -> Result<ExtractionResult, String>` - MFCC抽出
- `extract_from_mono(&self, mono_samples: &[f32], normalize: bool) -> Result<ExtractionResult, String>` - モノラル音声から抽出
- `extract_with_vad(&self, samples: &[i16], channels: u32, vad_detector: &VoiceActivityDetector, normalize: bool) -> Result<(ExtractionResult, VADResult), String>` - VAD併用で抽出

#### `ExtractionResult` 構造体

**フィールド**:

- `mfcc_data: Vec<f32>` - MFCC係数（フレーム×係数の順）
- `num_frames: usize` - フレーム数
- `num_coeffs: usize` - 係数数

**使用例**:

```rust
use voice::FeatureExtractor;

// 基本的な使用方法
let extractor = FeatureExtractor::with_sample_rate(16000);
let result = extractor.extract(&pcm_samples, 1, true)?;

println!("抽出されたフレーム数: {}", result.num_frames);
println!("MFCCデータサイズ: {}", result.mfcc_data.len());
```

## 使用パターン

### パターン1: 簡単な特徴量抽出

最もシンプルな使い方です。

```rust
use voice::FeatureExtractor;

let extractor = FeatureExtractor::with_sample_rate(16000);
let result = extractor.extract(&pcm_samples, 1, true)?;

// result.mfcc_data を使用
```

### パターン2: VADと組み合わせ

無音区間を自動的に除去します。

```rust
use voice::{FeatureExtractor, VoiceActivityDetector};

let extractor = FeatureExtractor::with_sample_rate(16000);
let vad = VoiceActivityDetector::with_defaults();

let (result, vad_result) = extractor.extract_with_vad(&pcm_samples, 1, &vad, true)?;

if vad_result.has_voice() {
    println!("有音期間: {:.3}秒", vad_result.duration_ms / 1000.0);
    // result.mfcc_data を使用
}
```

### パターン3: カスタム設定

処理パラメータを細かく調整します。

```rust
use voice::{ExtractorConfig, FeatureExtractor};

let config = ExtractorConfig::new(
    16000,  // サンプリングレート
    512,    // フレーム長
    160,    // ホップ長
    512,    // FFTサイズ
    40,     // メルフィルタ数
    13,     // MFCC係数数
);

let extractor = FeatureExtractor::new(config);
let result = extractor.extract(&pcm_samples, 1, false)?;
```

### パターン4: 個別処理モジュールの使用

各処理を細かく制御したい場合に使用します。

```rust
use voice::{AudioPreprocessor, SpectralAnalyzer, MfccExtractor};

// 各モジュールを作成
let preprocessor = AudioPreprocessor::default();
let spectral = SpectralAnalyzer::new(16000, 512, 40);
let mfcc_extractor = MfccExtractor::new(12, 40);

// 処理を実行
let mono = preprocessor.to_mono(&pcm_samples, 1)?;
let pre_emphasized = preprocessor.pre_emphasis(&mono);
let window = preprocessor.hamming_window(400);

// フレームごとに処理...
let windowed = preprocessor.apply_window(&frame, &window)?;
let power = spectral.compute_power_spectrum(&windowed)?;
let mel = spectral.apply_mel_filterbank(&power);
let mfcc = mfcc_extractor.extract_mfcc(&mel)?;
```

## 実行例

```bash
# 新しいAPIの使用例を実行
cargo run -p voice --example feature_extraction_api

# VADの使用例を実行
cargo run -p voice --example vad_example

# 視覚化ツール（既存のコードも動作）
cargo run -p voice --bin visualize_features -- samples/deborah_0080.wav
```

## 後方互換性

既存のコードとの互換性を保つため、`features.rs` の古いAPIも引き続き使用できます：

```rust
use voice::{MfccConfig, mfcc, mfcc_normalized};

let config = MfccConfig::for_sample_rate(16000);
let (mfcc_data, num_frames) = mfcc_normalized(&samples, 2, &config)?;
```

## 移行ガイド

古いAPIから新しいAPIへの移行：

**旧API**:

```rust
use voice::{MfccConfig, mfcc_normalized};

let config = MfccConfig::for_sample_rate(16000);
let (mfcc_data, num_frames) = mfcc_normalized(&samples, 2, &config)?;
```

**新API**:

```rust
use voice::FeatureExtractor;

let extractor = FeatureExtractor::with_sample_rate(16000);
let result = extractor.extract(&samples, 2, true)?;
// result.mfcc_data, result.num_frames
```

## テスト

各モジュールには単体テストが含まれています：

```bash
# 全テストを実行
cargo test -p voice

# 特定のモジュールのテストを実行
cargo test -p voice --lib preprocessing
cargo test -p voice --lib spectral
cargo test -p voice --lib mfcc_extractor
cargo test -p voice --lib extractor
```

## 関連ドキュメント

- [VADモジュール詳細](vad_module.md)
- [特徴量抽出の基礎](02_feature_extraction.md)
- [プロジェクト概要](00_project_overview.md)
