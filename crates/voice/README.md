# Voice Feature Extraction Library

音声特徴量抽出ライブラリ - MFCC、VAD、スペクトル解析を提供

## モジュール構成

このライブラリは、各処理を独立したモジュールに分離し、オーケストレーターで統合する設計を採用しています。

### コアモジュール

- **`preprocessing`** - 前処理（モノラル変換、プリエンファシス、窓関数）
- **`spectral`** - スペクトル処理（FFT、パワースペクトル、メルフィルタバンク）
- **`mfcc_extractor`** - MFCC抽出（DCT）
- **`vad`** - 有音区間検出（Voice Activity Detection）
- **`extractor`** - オーケストレーター（全体統合）

## クイックスタート

### 基本的な使用方法

```rust
use voice::FeatureExtractor;

// 16kHz音声からMFCC特徴量を抽出
let extractor = FeatureExtractor::with_sample_rate(16000);
let result = extractor.extract(&pcm_samples, 1, true)?;

println!("フレーム数: {}", result.num_frames);
println!("MFCC係数数: {}", result.num_coeffs);
```

### VADと組み合わせ

```rust
use voice::{FeatureExtractor, VoiceActivityDetector};

let extractor = FeatureExtractor::with_sample_rate(16000);
let vad = VoiceActivityDetector::with_defaults();

let (result, vad_result) = extractor.extract_with_vad(&pcm_samples, 1, &vad, true)?;

if vad_result.has_voice() {
    println!("有音期間: {:.3}秒", vad_result.duration_ms / 1000.0);
}
```

### 個別モジュールの使用

```rust
use voice::{AudioPreprocessor, SpectralAnalyzer, MfccExtractor};

// 各処理を細かく制御
let preprocessor = AudioPreprocessor::default();
let spectral = SpectralAnalyzer::new(16000, 512, 40);
let mfcc = MfccExtractor::new(12, 40);

// 処理実行
let mono = preprocessor.to_mono(&pcm_samples, 1)?;
let pre_emphasized = preprocessor.pre_emphasis(&mono);
// ...
```

## 実行例

```bash
# 新しいAPIの使用例
cargo run -p voice --example feature_extraction_api

# VADの使用例
cargo run -p voice --example vad_example

# 視覚化ツール
cargo run -p voice --bin visualize_features -- samples/deborah_0080.wav
```

## テスト

```bash
# 全テスト実行
cargo test -p voice

# 特定のモジュールをテスト
cargo test -p voice --lib preprocessing
```

## ドキュメント

- [モジュール構成の詳細](docs/module_architecture.md)
- [VADモジュール](docs/vad_module.md)
- [特徴量抽出の基礎](docs/02_feature_extraction.md)

## 設計の利点

### 1. 保守性

各処理が独立しているため、変更の影響範囲が限定的です。

### 2. 再利用性

個別のモジュール（前処理、スペクトル解析など）を他のプロジェクトで再利用できます。

### 3. テスト性

各モジュールを独立してテストできます。

### 4. 理解しやすさ

処理の流れが明確で、学習目的にも適しています。

## 後方互換性

既存のコードとの互換性を保つため、古いAPIも引き続き使用できます：

```rust
use voice::{MfccConfig, mfcc_normalized};

let config = MfccConfig::for_sample_rate(16000);
let (mfcc_data, num_frames) = mfcc_normalized(&samples, 2, &config)?;
```

## ライセンス

このプロジェクトは学習目的で作成されています。
