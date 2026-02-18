# Template and DTW CLI Tools

voiceクレートに3つの便利なコマンドラインツールを追加しました。

## 1. build_templates

複数の音声ファイル（glob パターン対応）から MFCC 特徴量テンプレートセットを作成し保存します。

### 使用方法

```bash
cargo run -p voice --bin build_templates -- <pattern> [-o output_file]
```

### 引数

- `<pattern>`: ファイルパターン（glob形式対応）
  - 例: `samples/deborah_*.wav`, `samples/*.wav`
- `-o <output>`: 出力ファイル名（デフォルト: `mfcc.bin`）

### 例

```bash
# Deborahの音声から テンプレートを作成
cargo run -p voice --bin build_templates -- samples/deborah_*.wav

# カスタム出力ファイルで保存
cargo run -p voice --bin build_templates -- samples/deborah_*.wav -o templates.tmpl

# すべての音声ファイルから作成
cargo run -p voice --bin build_templates -- 'samples/*.wav' -o all_templates.tmpl
```

### 処理内容

1. 指定されたパターンにマッチするWAVファイルを検索
2. 各ファイルから MFCC 特徴量を抽出
3. テンプレートセットにまとめる
4. バイナリフォーマット（TMPL）で保存
5. 処理結果とファイルサイズを表示

### 出力例

```
Pattern: samples/deborah_*.wav
Output: mfcc.bin
Found 10 files
[1/10] Processing: samples/deborah_0001.wav
  -> Added: deborah_0001 (152 frames)
[2/10] Processing: samples/deborah_0002.wav
  -> Added: deborah_0002 (148 frames)
...
Saving 10 templates to mfcc.bin
File size: 45821 bytes
Success!
```

## 2. compare_distance

単一の音声ファイルに対して、テンプレートセット内の各テンプレートとのDTW距離を計算し表示します。

### 使用方法

```bash
cargo run -p voice --bin compare_distance -- <audio_file> -t <template_file>
```

### 引数

- `<audio_file>`: 比較対象の音声ファイル（WAV形式）
- `-t <template>`: テンプレートファイル（デフォルト: `mfcc.bin`）

### 例

```bash
# デフォルトのmfcc.binを使用
cargo run -p voice --bin compare_distance -- samples/deborah_0050.wav

# カスタムテンプレートファイルを指定
cargo run -p voice --bin compare_distance -- test.wav -t templates.tmpl

# 未知の音声ファイルをテスト
cargo run -p voice --bin compare_distance -- unknown_audio.wav -t templates.tmpl
```

### 処理内容

1. テンプレートセットを読み込み
2. 音声ファイルから MFCC 特徴量を抽出
3. 各テンプレートとの DTW 距離を計算
4. 距離でソートして表示
5. 統計情報を表示

### 出力例

```
Audio file: samples/deborah_0050.wav
Template file: mfcc.bin

Loaded 10 templates
  Sample rate: 16000 Hz
  MFCC coefficients: 13

Audio file info:
  Sample rate: 16000 Hz
  Channels: 1
  Samples: 19200

Extracting MFCC features...
  Frames: 160
  Duration: 1.60s

DTW Distance Calculation:
Template                              Distance Normalized
----------------------------------------------------------------------
deborah_0003                           456.3452         0.013981
deborah_0007                           467.2341         0.014294
deborah_0001                           478.1256         0.014601
...

Summary:
  Closest: deborah_0003 (456.3452 / 0.013981)
  Farthest: unknown_0010 (1234.5678)

Statistics by Label:
  deborah (8 templates):
    Min: 456.3452, Max: 512.1234, Avg: 481.2345
  unknown (2 templates):
    Min: 1100.5234, Max: 1234.5678, Avg: 1167.5456

Done!
```

## 3. inspect_templates

テンプレートセットバイナリファイルの内容を読み込んでメタデータとテンプレート一覧を表示します。

### 使用方法

```bash
cargo run -p voice --bin inspect_templates -- <template_file> [options]
```

### 引数

- `<template_file>`: 検査対象のテンプレートファイル（TMPL形式）

### オプション

- `-v, --verbose`: 詳細情報を表示（データサイズなど）
- `-l, --label TEXT`: 指定されたラベルのテンプレートのみ表示

### 例

```bash
# 基本的な表示
cargo run -p voice --bin inspect_templates -- mfcc.bin

# 詳細情報表示
cargo run -p voice --bin inspect_templates -- templates.tmpl --verbose

# ラベルでフィルタ
cargo run -p voice --bin inspect_templates -- templates.tmpl --label deborah
```

### 処理内容

1. テンプレートセットを読み込み
2. メタデータ（サンプルレート、係数数、テンプレート数）を表示
3. テンプレート一覧を表示（フレーム数、時間など）
4. 統計情報を表示（最小/最大/平均フレーム数、データサイズ）
5. ラベル別の集計情報を表示

### 出力例

**基本表示:**

```
=== Template File: mfcc.bin ===

Metadata:
  Sample rate: 16000 Hz
  MFCC coefficients: 13
  Total templates: 10

Templates:

Label                               Frames        Duration
------------------------------------------------------------
[1] deborah_0001                       152         1.52 s
[2] deborah_0002                       148         1.48 s
[3] deborah_0003                       155         1.55 s
...

Statistics:
  Frame count:
    Min: 145 frames (1.45s)
    Max: 165 frames (1.65s)
    Avg: 153.2 frames (1.53s)

  Data size: 0.53 MB
    Per template: 0.053 MB avg

Label Summary:
  deborah: 8 template(s)
  other: 2 template(s)
```

**詳細表示 (`--verbose`):**

```
Label                               Frames Data Size     Duration
-----------------------------------------------------------------
[1] deborah_0001                       152    0.19 KB      1.52 s
[2] deborah_0002                       148    0.19 KB      1.48 s
[3] deborah_0003                       155    0.20 KB      1.55 s
...
```

**ラベルでフィルタ (`--label deborah`):**

```
Filtered by label: 'deborah'
  Matching templates: 8

Templates:

Label                               Frames        Duration
------------------------------------------------------------
[1] deborah_0001                       152         1.52 s
[2] deborah_0002                       148         1.48 s
...
```

## 実装の詳細

### build_templates

- **glob実装**: 簡易的な `*` パターン対応
  - `pattern*` - パターンで始まるファイル
  - `*pattern` - パターンで終わるファイル
  - `prefix*suffix` - 前後のパターン
- **エラーハンドリング**: ファイル読み込みエラーをスキップして継続
- **ラベル生成**: ファイル名（拡張子なし）をラベルとする

### compare_distance

- **距離計算**: 標準的な DTW (Dynamic Time Warping)
- **正規化距離**: フレーム数の差を考慮
- **統計情報**: ラベル別の最小/最大/平均距離
- **ソート**: 距離が小さい順に表示

### inspect_templates

- **メタデータ表示**: サンプルレート、係数数、テンプレート数
- **テンプレート一覧**: ラベル、フレーム数、時間を表示
- **詳細表示**: `--verbose` でデータサイズ（KB）も表示
- **ラベルフィルタ**: `--label` で特定のラベルのテンプレートのみを表示
- **統計情報**: フレーム数とデータサイズの統計値を計算表示
- **ラベル集計**: テンプレート数をラベルごとに集計

## インテグレーション

これらのツールは voiceクレートを直接使用しているため、以下の利点があります：

1. **統一されたAPI**: Template/TemplateSet/DTWがすべて voiceクレートで定義
2. **ポータビリティ**: バイナリフォーマットは標準化
3. **拡張性**: voiceクレートの機能向上が自動的に反映
4. **テスト性**: 各コンポーネントが独立してテスト可能

## Deborahクレートとの連携

voiceクレートのこれらのツールは、既存の deborah/src/commands の実装と協調します：

- `build_templates` → deborah の MFCCテンプレート作成機能を補完
- `compare_distance` → DTW距離計算をvoiceクレートで統一
- `inspect_templates` → テンプレートセット内容の確認・検証
- テンプレートセット形式の標準化により、クレーム間でのデータ交換が容易

## パフォーマンス

- **build_templates**: ファイル数に依存（1ファイル 0.1-0.2秒程度）
- **compare_distance**: テンプレート数と長さに依存（10テンプレート ~100ms）
- **inspect_templates**: テンプレート数のみ依存（10テンプレート ~1ms）

ボトルネック：

- I/O処理（ファイル読み込み）
- MFCC抽出（FFT処理）
- DTW距離計算（O(n × m)）
