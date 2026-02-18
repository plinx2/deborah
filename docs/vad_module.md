# Voice Activity Detection (VAD) モジュール

このモジュールは、RMSベースの有音区間検出機能を提供します。

## 概要

Voice Activity Detection (VAD) は、音声信号から有音区間（音声が含まれる部分）を自動的に検出する技術です。
このモジュールでは、以下の機能を提供します：

- RMSベースの有音区間検出
- ヒステリシス（異なる開始/終了閾値）によるフラッタリング防止
- 短いギャップの許容
- 検出された区間の自動パディング
- 検出区間の音声データ切り出し

## 基本的な使い方

```rust
use voice::{VoiceActivityDetector, VadConfig};

// デフォルト設定で検出器を作成
let vad_detector = VoiceActivityDetector::with_defaults();

// 音声データから有音区間を検出
let result = vad_detector.detect(
    &audio_samples,  // モノラル音声データ（f32スライス）
    48000.0,         // サンプリングレート (Hz)
    1200,            // フレーム長（サンプル数）
    480,             // ホップ長（サンプル数）
);

// 結果を確認
if result.has_voice() {
    let segment = result.segment.unwrap();
    println!("有音区間: {}フレーム～{}フレーム",
             segment.start_frame, segment.end_frame);
    println!("長さ: {:.3}秒", result.duration_ms / 1000.0);

    // 切り出された音声データを使用
    let trimmed_audio = &result.trimmed_audio;
    // ... 後続処理へ
}
```

## カスタム設定

```rust
use voice::{VoiceActivityDetector, VadConfig};

// カスタム設定を作成
let config = VadConfig {
    rms_threshold_start: 0.05,      // 開始閾値（高め）
    rms_threshold_end: 0.03,        // 終了閾値（低め）
    consecutive_frames_start: 3,    // 開始判定に必要な連続フレーム数
    consecutive_frames_end: 3,      // 終了判定に必要な連続フレーム数
    max_gap_frames: 5,              // 結合する最大ギャップ
    padding_frames: 2,              // 前後のパディング
};

let vad_detector = VoiceActivityDetector::new(config);
```

## 主な型とメソッド

### `VoiceActivityDetector`

有音区間検出器の本体です。

#### メソッド

- `new(config: VadConfig) -> Self`
  - 指定された設定で検出器を作成

- `with_defaults() -> Self`
  - デフォルト設定で検出器を作成

- `config(&self) -> &VadConfig`
  - 設定への参照を取得

- `detect(&self, audio: &[f32], sample_rate: f32, frame_len: usize, hop_len: usize) -> VADResult`
  - 音声データから有音区間を検出

### `VADResult`

VAD検出の結果を保持します。

#### フィールド

- `segment: Option<VoiceSegment>` - 検出された有音区間
- `trimmed_audio: Vec<f32>` - 切り出された音声データ
- `duration_frames: usize` - 有音期間の長さ（フレーム数）
- `duration_ms: f32` - 有音期間の長さ（ミリ秒）
- `rms_values: Vec<f32>` - 全フレームのRMS値
- `frame_max_amplitudes: Vec<f32>` - 全フレームの最大振幅値

#### メソッド

- `has_voice(&self) -> bool` - 有音区間が検出されたかどうか

### `VoiceSegment`

有音区間のフレームインデックス範囲を表します。

#### フィールド

- `start_frame: usize` - 開始フレーム
- `end_frame: usize` - 終了フレーム

#### メソッド

- `len(&self) -> usize` - 区間の長さ（フレーム数）
- `is_empty(&self) -> bool` - 区間が空かどうか
- `to_sample_range(&self, hop_len: usize) -> (usize, usize)` - サンプル位置に変換
- `duration_ms(&self, hop_len: usize, sample_rate: f32) -> f32` - 期間をミリ秒で取得

### `VadConfig`

VAD検出の設定を保持します。

#### フィールド

- `rms_threshold_start: f32` - 有音開始のRMS閾値（デフォルト: 0.03）
- `rms_threshold_end: f32` - 有音終了のRMS閾値（デフォルト: 0.02）
- `consecutive_frames_start: usize` - 開始判定に必要な連続フレーム数（デフォルト: 5）
- `consecutive_frames_end: usize` - 終了判定に必要な連続フレーム数（デフォルト: 5）
- `max_gap_frames: usize` - 結合する最大ギャップ（デフォルト: 10）
- `padding_frames: usize` - 前後のパディング（デフォルト: 3）

## アルゴリズムの詳細

### ヒステリシス

開始閾値と終了閾値を分けることで、短時間の音量変動による検出の断続（フラッタリング）を防ぎます。

- 有音区間の開始: RMS > `rms_threshold_start` が `consecutive_frames_start` フレーム連続
- 有音区間の終了: RMS < `rms_threshold_end` が `consecutive_frames_end` フレーム連続

### ギャップ結合

短い無音区間（`max_gap_frames` フレーム以下）で区切られた複数の有音区間は、1つの区間として結合されます。

### パディング

検出された有音区間の前後に `padding_frames` フレームを追加して、音声の立ち上がり/立ち下がりを確実に含めます。

## 実行例

```bash
# VAD の使用例を実行
cargo run -p voice --example vad_example

# 視覚化ツールでVADの動作を確認
cargo run -p voice --bin visualize_features -- samples/deborah_0080.wav
```

視覚化ツールでは、以下のチャートが生成されます：

- `09_vad_result.png`: RMS値と検出された有音区間
- `10_vad_comparison.png`: 全体音声とVAD切り出し音声の特徴量比較

## 設定のチューニング

### 閾値の調整

- **高すぎる閾値**: 小さな音声を検出できない
- **低すぎる閾値**: ノイズを音声として検出してしまう

推奨: まずデフォルト値を試し、必要に応じて±0.01ずつ調整

### 連続フレーム数の調整

- **多すぎる**: 短い音声を検出できない
- **少なすぎる**: ノイズで誤検出しやすい

推奨: 3～10フレーム

### ギャップとパディング

- **max_gap_frames**: 単語間の短い無音を考慮（5～15フレーム）
- **padding_frames**: 音声の立ち上がり/立ち下がりを確保（2～5フレーム）

## 関連ファイル

- `crates/voice/src/vad.rs` - VADモジュールの実装
- `crates/voice/examples/vad_example.rs` - 使用例
- `crates/voice/bin/visualize_features.rs` - 視覚化ツール
