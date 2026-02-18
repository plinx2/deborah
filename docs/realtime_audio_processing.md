# リアルタイム音声処理API

リアルタイムのマイク入力に対して、バッファリング、VAD、キーワード検出、コマンド録音を行うためのAPIです。

## 概要

マイクからの音声データは不定長で、数ミリ秒ごとにコールバックで渡されます。このAPIは以下の課題を解決します：

1. **バッファ管理**: 一定時間分の音声データを保持し、古いデータを自動削除
2. **状態管理**: 待機→検出→録音の状態遷移を管理
3. **処理の軽量化**: コールバック内で重い処理を避ける設計

## モジュール構成

### AudioBuffer

リングバッファ的に動作する音声データ管理。

```rust
use voice::AudioBuffer;

// 1秒分のモノラル音声をバッファリング
let mut buffer = AudioBuffer::new(1.0, 16000, 1);

// マイクからのデータを追加
buffer.push_bytes(&audio_bytes);

// バッファが満杯かチェック
if buffer.is_full() {
    let data = buffer.as_slice();
    // 処理...
}
```

**主な機能:**

- 固定容量のリングバッファ
- 自動的に古いデータを削除
- 新規追加データの追跡（`new_samples_count()`）
- マルチチャンネル対応

### StreamProcessor

音声ストリーム処理のオーケストレーター。

```rust
use voice::{ProcessorConfig, StreamProcessor, ProcessorState};

let config = ProcessorConfig {
    buffer_duration_secs: 1.0,
    sample_rate: 16000,
    channels: 1,
    ..Default::default()
};

let mut processor = StreamProcessor::new(config);

// マイクコールバック内で
device::start_live_capture(&mut reader, &stop, move |bytes| {
    let result = processor.process(&bytes);

    // 状態に応じた処理
    match processor.state() {
        ProcessorState::Waiting => { /* 待機中 */ },
        ProcessorState::Detecting => { /* キーワード検出 */ },
        ProcessorState::Recording => { /* コマンド録音中 */ },
    }

    // 録音完了時
    if let Some(command) = result {
        save_command(&command.pcm_data);
    }
});
```

**状態遷移:**

```
Waiting (無音) → Detecting (音声検出、キーワード判定中)
                      ↓
                Recording (キーワード検出後、コマンド録音)
                      ↓
                  Waiting (無音検出で録音終了)
```

## 使用パターン

### パターン1: 基本的なバッファリング

```rust
let mut buffer = AudioBuffer::new(1.0, 16000, 1);

// コールバック内
buffer.push_bytes(&bytes);

if buffer.is_full() {
    // 1秒分のデータが揃った
    process_audio(buffer.as_slice());
}
```

### パターン2: キーワード検出とコマンド録音

```rust
let mut processor = StreamProcessor::new(config);

// コールバック内
let result = processor.process(&bytes);

// Detectingモードでキーワード判定
if processor.state() == ProcessorState::Detecting {
    let buffer_data = processor.buffer_data();

    // MFCCを抽出してDTW判定
    let mfcc = extract_mfcc(&buffer_data);
    let is_keyword = check_keyword_dtw(&mfcc, &templates);

    if is_keyword {
        println!("Keyword detected!");
        processor.start_recording();  // 録音モードへ
    }
}

// 録音完了
if let Some(command) = result {
    save_to_file(&command.pcm_data, &command.duration_secs);
}
```

### パターン3: detect.rsの移行例

従来の`detect.rs`の処理を`StreamProcessor`に移行:

**Before (detect.rs):**

```rust
struct DetectContext {
    buffer: Vec<i16>,
    since_last_check: usize,
    state: DetectState,
    // ... 多くの状態変数
}

fn handle_stream_chunk(...) {
    // 手動でバッファ管理
    ctx.buffer.extend_from_slice(&new_samples);
    while ctx.since_last_check >= hop_frames { ... }

    // 手動で状態管理
    match &mut ctx.state {
        DetectState::Waiting => { ... },
        DetectState::Voice => { ... },
        DetectState::Recording { ... } => { ... },
    }
}
```

**After (StreamProcessor):**

```rust
let mut processor = StreamProcessor::new(config);

// コールバック内
let result = processor.process(&bytes);  // 自動でバッファ/状態管理

if processor.state() == ProcessorState::Detecting {
    // キーワード判定のみ実装
    if check_keyword() {
        processor.start_recording();
    }
}

if let Some(command) = result {
    save_command(&command);
}
```

## 設定

### ProcessorConfig

```rust
pub struct ProcessorConfig {
    /// バッファ保持時間（秒）
    pub buffer_duration_secs: f32,

    /// サンプリングレート (Hz)
    pub sample_rate: u32,

    /// チャンネル数
    pub channels: usize,

    /// VAD設定
    pub vad_config: VadConfig,

    /// 特徴量抽出設定
    pub extractor_config: ExtractorConfig,

    /// コマンド録音: 無音が続いたら終了するフレーム数
    pub recording_silence_frames: usize,

    /// コマンド録音: 最小コマンド長（フレーム数）
    pub min_command_frames: usize,
}
```

**推奨設定 (16kHz):**

```rust
ProcessorConfig {
    buffer_duration_secs: 1.0,        // キーワード検出用に1秒分
    sample_rate: 16000,
    channels: 1,
    vad_config: VadConfig {
        rms_threshold_start: 0.03,    // 音声開始閾値
        rms_threshold_end: 0.02,      // ヒステリシス
        consecutive_frames_start: 3,   // 開始判定フレーム数
        consecutive_frames_end: 5,     // 終了判定フレーム数
        ..Default::default()
    },
    extractor_config: ExtractorConfig::for_sample_rate(16000),
    recording_silence_frames: 20,      // ~1秒 @ 50ms hop
    min_command_frames: 10,            // ~0.5秒 @ 50ms hop
}
```

## パフォーマンス考慮事項

### コールバック内の処理時間

マイクのコールバックは数msごとに呼ばれるため、処理時間に注意:

**軽量な処理（OK）:**

- `processor.process(&bytes)` - O(n) でバッファに追加
- 状態チェック - O(1)
- RMS計算 - O(n)

**重い処理（要注意）:**

- MFCC抽出 - フレーム数に応じて
- DTW距離計算 - テンプレート数 × フレーム数に比例
- ファイルI/O - ブロッキング

**推奨パターン:**

```rust
// コールバック内
let result = processor.process(&bytes);

if processor.state() == ProcessorState::Detecting {
    // DetectingモードはVADで音声区間が限定されているので
    // この時点での処理は比較的安全
    let is_keyword = quick_check(&processor);

    if is_keyword {
        processor.start_recording();
    }
}

// 重い処理は別スレッドで
if let Some(command) = result {
    let command_data = command.pcm_data.clone();
    thread::spawn(move || {
        // ファイル保存などの重い処理
        save_to_file(&command_data);
    });
}
```

## テスト

```bash
# 単体テスト
cargo test -p voice --lib

# 例の実行
cargo run -p voice --example stream_processor_example

# 実際のキーワード検出（AudioBuffer/StreamProcessorを使用）
cargo run -p voice --example stream_processor_detect
```

## 利点

### 従来の実装（detect.rs）との比較

| 項目         | 従来 (detect.rs) | StreamProcessor      |
| ------------ | ---------------- | -------------------- |
| バッファ管理 | 手動             | 自動                 |
| 状態管理     | 複雑な手動実装   | 明確な状態遷移       |
| コード量     | ~400行           | ~100行（使用側）     |
| テスト可性   | 低い             | 高い（モジュール化） |
| 再利用性     | 低い             | 高い                 |
| エラー発生率 | 高い（複雑性）   | 低い（抽象化）       |

### 主な改善点

1. **関心の分離**: バッファ管理とビジネスロジック（キーワード判定）が分離
2. **状態の明確化**: `ProcessorState`で現在の状態が明確
3. **テスト容易性**: 各コンポーネントが独立してテスト可能
4. **コードの簡潔性**: 使用側のコードが大幅に削減
5. **保守性**: 修正の影響範囲が限定的

## まとめ

`AudioBuffer`と`StreamProcessor`を使用することで、リアルタイム音声処理の複雑さを隠蔽し、使用側は「キーワード判定」などのコアロジックに集中できます。

コールバック内では軽量な処理のみを行い、重い処理は別スレッドに委譲することでリアルタイム性を維持します。
