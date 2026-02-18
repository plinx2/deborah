# Microphone - リアルタイム音声キーワード検出システム

## プロジェクト概要

本プロジェクトは、Rustで実装されたリアルタイム音声キーワード検出システムです。Windows環境でマイクから入力された音声に対して、特定のキーワード（例："deborah"）を検出し、その音声コマンドを記録・処理します。

**主な特徴:**

- Windows Media Foundation (WMF) による低遅延オーディオキャプチャ
- MFCC（メル周波数ケプストラム係数）による特徴抽出
- DTW（Dynamic Time Warping）によるテンプレートマッチング
- 3段階ステートマシンによる検出状態管理
- ニューラルネットワーク（MLP）による分類（オプション）

---

## アーキテクチャ

### システムフロー

```
マイク入力 (24kHz, 16bit PCM)
    ↓
[リングバッファ管理]
    ↓
[RMS音声検出] → ステートマシン管理
    ↓
[MFCC特徴抽出]
    ↓
[DTW距離計算] → テンプレートマッチング
    ↓
[5連続ヒット判定] → キーワード検出
    ↓
[コマンド記録] → WAVファイル保存
```

### 3段階ステートマシン

検出状態は以下3つのステートで管理されます：

| State       | 説明                 | 遷移条件                                              |
| ----------- | -------------------- | ----------------------------------------------------- |
| **Silence** | 無音状態（初期状態） | RMS ≥ 0.05 で Voice へ                                |
| **Voice**   | 音声検出状態         | RMS < 0.05 で Silence へ<br/>5連続ヒットで Keyword へ |
| **Keyword** | キーワード検出状態   | 1.2秒間の無音で Silence へ                            |

各遷移時に以下フォーマットで状態変化を出力:

```
>>> State: <FROM> → <TO> (<reason>)
```

例:

```
>>> State: Silence → Voice (voice detected)
>>> State: Voice → Keyword (keyword detected)
>>> State: Keyword → Silence (command complete)
```

---

## 主要コンポーネント

### 1. **オーディオキャプチャ** (`src/win.rs`)

- Windows Media Foundation を使用した実時間音声入力
- デバイス選択・フォーマット自動検出
- PCM 16bit リトルエンディアン形式

### 2. **特徴抽出** (`src/features.rs`)

- **MFCC (Mel-Frequency Cepstral Coefficients)**
  - 13係数抽出
  - フレーム長: 512サンプル (21.3ms @24kHz)
  - ホップ長: 256サンプル (10.7ms @24kHz)
  - フィルタバンク: 40個のメルスケールフィルタ

### 3. **キーワード検出** (`src/main.rs` - detect_mode)

- **DTW距離計算**
  - テンプレートとのフレームレベルのダイナミックタイムワーピング
  - パス正規化による距離値 (path_len = a_frames + b_frames)

- **閾値判定ロジック**

  ```
  pos_threshold = P85(すべてのposサンプル) × 1.1
  ratio_threshold = 0.80

  検出条件:
    best_pos < pos_threshold  &&  best_pos < best_neg × 0.80
  ```

- **連続ヒット カウント**
  - 5フレーム連続で検出条件を満たしたときのみキーワード判定
  - 1フレームでも条件外になるとカウントリセット

### 4. **ニューラルネットワーク** (`src/mlp.rs`, `src/train.rs`)

- **アーキテクチャ**: 3層MLP
  - 入力層: 1040次元 (80フレーム × 13係数)
  - 隠れ層1: 16ユニット
  - 隠れ層2: 8ユニット
  - 出力層: 1ユニット (シグモイド)

- **学習パラメータ**
  - 最適化器: Adam
  - 学習率: 0.0005
  - バッチサイズ: 8
  - 早期停止: 検証精度が15エポック向上しない場合に中止

---

## ワークフロー

### Step 1: 音声サンプルの録音

```bash
cargo run -- record
```

**処理:**

1. デバイス一覧を表示
2. デバイス番号を選択
3. キーワードラベルを入力 (例: "deborah")
4. Enterで録音開始 → Enter で停止
5. `samples/deborah_0001.wav` などで保存

**サンプル要件:**

- "deborah": 25～50個の発話サンプル
- その他: 25～50個の負例サンプル (雑音、他の発話など)

### Step 2: MFCC特徴抽出

```bash
cargo run -- mfcc
```

**処理:**

1. `samples/` ディレクトリ内のすべての .wav ファイルを処理
2. MFCC特徴を計算
3. `mfcc.bin` へ保存 (バイナリフォーマット)

**出力:**

```
Records: 52
Saved training data: samples/mfcc.bin
```

### Step 3: ニューラルネットワーク学習（オプション）

```bash
cargo run -- train
```

**処理:**

1. `mfcc.bin` から訓練データを読み込み
2. データセット分割: 訓練 60% / 検証 20% / テスト 20%
3. MLPモデルを学習
4. `model.bin` へ保存

**学習出力例:**

```
Epoch   1/100: loss = 0.692156 | val_acc = 52.0% (13/25)
...
Epoch  45/100: loss = 0.098234 | val_acc = 96.0% (24/25)
Early stopping triggered. Best validation accuracy: 96.0%

Test Set Accuracy: 24/25 (96.0%)
```

### Step 4: リアルタイムキーワード検出

```bash
cargo run -- detect
```

**処理:**

1. デバイス選択
2. 最初の25個の"deborah"サンプルをポジティブテンプレートに使用
3. その他の最初の25個をネガティブテンプレートに使用
4. リアルタイム音声入力を開始
5. キーワード検出時に `commands/command_<timestamp>.wav` へ保存

**出力例:**

```
=== DTW Detection Mode ===
Available audio capture devices:
  1. Microphone (Realtek Audio)
Please select a device by its number.
1

=== DTW Keyword Detection Parameters ===
Templates: 25 deborah, 25 non-deborah
Window: 0.60s (14400 samples), Hop: 0.10s (2400 samples)
RMS thresholds: detect=0.050, silence=0.020
Consecutive hits required: 5
DTW thresholds: pos=1495, pos/neg_ratio=0.80
Starting detection... Press Enter to stop.

>>> State: Silence → Voice (voice detected)
[  1] pos:    1200 neg:    2500 ratio:0.480 (limit:0.80) - ✓
[  2] hits: 1/5
[  3] hits: 2/5
[  4] hits: 3/5
[  5] hits: 4/5
[  6] hits: 5/5

★★★ Keyword DETECTED ★★★ (pos_dist: 1180, ratio: 0.472, hits: 5/5) ★★★

>>> State: Voice → Keyword (keyword detected)
>>> State: Keyword → Silence (command complete)
Command captured (2.34 sec). Saving...
Command WAV saved: samples/commands/command_1739604523456.wav
```

---

## 検出パラメータ詳細

### RMS閾値

| パラメータ              | 値   | 説明                            |
| ----------------------- | ---- | ------------------------------- |
| `detect_rms_threshold`  | 0.05 | 音声検出: RMS ≥ 0.05 で音声判定 |
| `silence_rms_threshold` | 0.02 | 無音判定用下限値                |

**調整方法:**

- 誤検出が多い場合: 値を上げる
- 検出漏れが多い場合: 値を下げる

### DTW パラメータ

| パラメータ                  | デフォルト | 説明                                   |
| --------------------------- | ---------- | -------------------------------------- |
| `pos_threshold`             | ~1495      | ポジティブテンプレートとの最大許容距離 |
| `ratio_threshold`           | 0.80       | pos/neg 比率上限 (厳密度)              |
| `required_consecutive_hits` | 5          | キーワード確定に必要な連続ヒット数     |

**精度調整:**

```
ratio_threshold = 0.80  // 厳密 (偽陽性少なく、検出漏れ多い)
ratio_threshold = 0.90  // バランス型 （推奨）
ratio_threshold = 1.00  // 緩厳 (検出漏れ少なく、偽陽性多い)
```

### タイミングパラメータ

| パラメータ              | 値   | 説明                             |
| ----------------------- | ---- | -------------------------------- |
| `window_secs`           | 0.60 | 検出用音声ウィンドウ長           |
| `hop_secs`              | 0.10 | ウィンドウホップ (重複率: 83%)   |
| `silence_duration_secs` | 1.2  | コマンド終了判定時の無音継続時間 |

---

## 技術仕様

### オーディオフォーマット

- **サンプルレート**: 24kHz (自動検出)
- **ビット深度**: 16bit signed integer
- **チャネル**: 1-2 (自動対応)
- **エンコード**: PCM リトルエンディアン

### ファイル形式

#### mfcc.bin フォーマット

```
Header (4 bytes):   "MFC0"
Version (4):        0
Sample Rate (4):    24000
Frame Length (4):   512
Hop Length (4):     256
N_FFT (4):          1024
Num Filters (4):    40
Num Coeffs (4):     13
Record Count (4):   N

[Record 1..N]:
  Label Length (2): L
  Label (L bytes):  "deborah"
  Num Frames (4):   F
  Coeffs (4):       13
  Data Len (4):     F*13
  Data (F*13*4):    [f32; F*13]
```

#### model.bin フォーマット

```
MLPモデルの層重み・バイアスをシリアライズした形式
```

---

## ソースコード構成

| ファイル         | 用途                                           |
| ---------------- | ---------------------------------------------- |
| `main.rs`        | メイン処理 (record/mfcc/detect/train コマンド) |
| `win.rs`         | Windows Media Foundation ラッパー              |
| `features.rs`    | MFCC特徴抽出                                   |
| `mlp.rs`         | ニューラルネットワーク実装                     |
| `train.rs`       | 学習ループ・最適化                             |
| `optimizer.rs`   | Adam最適化器                                   |
| `activations.rs` | 活性化関数 (ReLU, Sigmoid)                     |
| `loss.rs`        | 損失関数 (BCE)                                 |
| `matrix.rs`      | 行列演算ユーティリティ                         |
| `wav.rs`         | WAV ファイルI/O                                |
| `dataset.rs`     | データセット管理                               |
| `error.rs`       | エラー型定義                                   |

---

## 使用例

### シナリオ: "deborah" キーワード検出システムの構築

```bash
# 1. "deborah" と "その他の音声" サンプルを30個ずつ録音
cargo run -- record

# 2. MFCC特徴を抽出
cargo run -- mfcc

# 3. モデル学習 (オプション)
cargo run -- train

# 4. リアルタイム検出開始
cargo run -- detect

# → ユーザーが "deborah" と話す
# → キーワード検出 → 音声コマンド記録
```

---

## トラブルシューティング

### 1. 「デバイスが見つからない」

```
No audio capture devices found.
```

**対応:** Windowsの音声設定を確認。デバイスドライバを更新。

### 2. 「キーワード検出されない」

- **原因:** DTW閾値が厳しすぎる
- **対応:** `ratio_threshold` を 0.90 や 1.00 に上げてテスト

### 3. 「誤検出が多い」

- **原因:** ネガティブテンプレートとの区別不十分
- **対応:** 環境ノイズを含むネガティブサンプルを追加

### 4. 「音声入力が遅い」

- **原因:** ウィンドウサイズが大きい
- **対応:** `window_secs` を 0.40s に減らす （精度は低下）

---

## パフォーマンス特性

### 遅延

- **検出遅延**: ウィンドウ長分 + MFCC計算時間 ≈ 700ms
- **リアルタイム性**: 非十分 (音声コマンド記録に用途)

### CPU使用率

- **CPU**: 1-2コア使用 (i7 4790K想定)
- **メモリ**: ~50MB

### 精度

- **テンプレート数**: 25個 (最小20推奨)
- **精度**: 80-95% (環境・話者依存)

---

## 参考資料

詳細な技術説明は以下のドキュメントを参照:

- [01_audio_basics.md](01_audio_basics.md) - オーディオ基礎
- [02_feature_extraction.md](02_feature_extraction.md) - MFCC特徴抽出
- [03_detection_methods.md](03_detection_methods.md) - 検出手法
- [04_neural_network_basics.md](04_neural_network_basics.md) - ニューラルネットワーク基礎
- [05_backpropagation.md](05_backpropagation.md) - 逆伝播
- [06_mlp_implementation.md](06_mlp_implementation.md) - MLP実装詳細
- [07_dtw_optimization.md](07_dtw_optimization.md) - DTW最適化

---

## ライセンス

Rust (Apache License 2.0 / MIT)

---

**最終更新**: 2026年2月15日
