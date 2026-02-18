# テンプレートとDTW API

キーワード検出用の特徴量テンプレートをバイナリフォーマットで管理し、Dynamic Time Warpingで距離を計算するAPIです。

## 概要

- **Template**: 単一のMFCC特徴量テンプレート
- **TemplateSet**: 複数のテンプレートをまとめたセット
- **DTW**: 異なる速度の音声を比較するための距離計算アルゴリズム

## Template

### 基本的な使い方

```rust
use voice::Template;

// テンプレートを作成
let data = vec![1.0, 2.0, 3.0, 4.0];  // 2フレーム × 2係数
let template = Template::new(
    "deborah".to_string(),
    2,      // num_frames
    2,      // coeffs
    data
)?;

println!("Frames: {}", template.frame_count());    // 2
println!("Coeffs: {}", template.coeff_count());    // 2

// 特定フレームのデータを取得
if let Some(frame_data) = template.frame_data(0) {
    println!("Frame 0: {:?}", frame_data);  // [1.0, 2.0]
}
```

### 検証

データ長と指定されたフレーム数/係数数が一致していることを確認します：

```rust
// エラー: データ長が合わない
let data = vec![1.0, 2.0, 3.0];  // 3要素（2フレーム × 2係数 = 4必要）
let template = Template::new("test".to_string(), 2, 2, data);
assert!(template.is_err());
```

## TemplateSet

### 基本的な使い方

```rust
use voice::{Template, TemplateSet};

// テンプレートセットを作成（16kHz、13 MFCC係数）
let mut set = TemplateSet::new(16000, 13);

// テンプレートを追加
let data1 = vec![0.0; 5 * 13];  // 5フレーム × 13係数
let template1 = Template::new("deborah".to_string(), 5, 13, data1)?;
set.add(template1)?;

let data2 = vec![0.1; 6 * 13];  // 6フレーム × 13係数
let template2 = Template::new("deborah".to_string(), 6, 13, data2)?;
set.add(template2)?;

println!("Templates: {}", set.len());  // 2
```

### ファイル操作（バイナリフォーマット）

**保存:**

```rust
set.write("templates.tmpl")?;
```

**読み込み:**

```rust
let set = TemplateSet::read("templates.tmpl")?;

for template in &set.templates {
    println!("{}: {} frames", template.label, template.num_frames);
}
```

### フォーマット仕様

```
ヘッダー: "TMPL" (4 bytes)
  Version: u32
  SampleRate: u32
  NumCoeffs: u32
  TemplateCount: u32

各テンプレート:
  LabelLen: u16
  Label: [u8; LabelLen]
  NumFrames: u32
  Coeffs: u32
  DataLen: u32
  Data: [f32; DataLen]
```

### ラベルでのフィルタ

```rust
// "deborah"ラベルのテンプレートをすべて取得
let deborah_templates = set.filter_by_label("deborah");
println!("Deborah templates: {}", deborah_templates.len());

// DTW計算用に使用
for template in deborah_templates {
    let dist = dtw_distance(&test_data, test_frames, &template.data, template.frame_count(), 13);
    println!("Distance: {}", dist);
}
```

## DTW（Dynamic Time Warping）

### アルゴリズム

DTWは、異なる速度で話された音声などの時系列データ距離を計算します。

```
入力: seq1（フレーム数 n）, seq2（フレーム数 m）

コスト行列 dtw[i][j] を計算:
  dtw[0][0] = distance(seq1[0], seq2[0])

  for i in 1..n:
    dtw[i][0] = dtw[i-1][0] + distance(seq1[i], seq2[0])

  for j in 1..m:
    dtw[0][j] = dtw[0][j-1] + distance(seq1[0], seq2[j])

  for i in 1..n:
    for j in 1..m:
      cost = distance(seq1[i], seq2[j])
      dtw[i][j] = cost + min(dtw[i-1][j], dtw[i][j-1], dtw[i-1][j-1])

戻り値: dtw[n-1][m-1]
```

### 基本的な使い方

```rust
use voice::dtw_distance;

// テンプレート: 3フレーム × 2係数
let template = vec![1.0, 2.0, 1.5, 2.5, 1.0, 2.0];

// クエリ: 2フレーム × 2係数
let query = vec![1.0, 2.0, 1.0, 2.0];

// DTW距離を計算
let distance = dtw_distance(&template, 3, &query, 2, 2);
println!("DTW Distance: {}", distance);
```

### 距離の解釈

```rust
// 同一の系列
let seq = vec![1.0, 2.0, 3.0, 4.0];
let dist = dtw_distance(&seq, 2, &seq, 2, 2);
assert!(dist < 1e-6);  // ほぼ 0

// 異なる速度（DTWは時系列登録に対応）
let slow = vec![1.0, 2.0, 1.25, 2.25, 1.5, 2.5];
let fast = vec![1.0, 2.0, 1.5, 2.5];
let dist = dtw_distance(&slow, 3, &fast, 2, 2);
// distは小さい値（異なる速度でも認識される）

// 大きく異なる系列
let different = vec![5.0, 6.0, 7.0, 8.0];
let dist = dtw_distance(&seq, 2, &different, 2, 2);
// distは大きい値
```

### 正規化距離

異なる長さの系列を比較する場合、正規化によってスケールを調整できます：

```rust
use voice::dtw_normalized_distance;

let template = vec![...];  // 10フレーム
let query1 = vec![...];    // 8フレーム
let query2 = vec![...];    // 12フレーム

let dist1 = dtw_normalized_distance(&template, 10, &query1, 8, 13);
let dist2 = dtw_normalized_distance(&template, 10, &query2, 12, 13);
// dist1とdist2は正規化されているため、比較可能
```

## キーワード検出の実装例

```rust
use voice::{TemplateSet, dtw_distance, StreamProcessor, ProcessorState};

// テンプレートセットを読み込み
let templates = TemplateSet::read("templates.tmpl")?;

// Deborahテンプレートをフィルタ
let deborah_templates = templates.filter_by_label("deborah");
let other_templates = templates.filter_by_label("other");

let mut processor = StreamProcessor::new(config);

device::start_live_capture(&mut reader, &stop, move |bytes| {
    let result = processor.process(&bytes);

    // Detectingモードの時にキーワード判定
    if processor.state() == ProcessorState::Detecting {
        let buffer_data = processor.buffer_data();

        // MFCC抽出
        let (mfcc, num_frames) = features::mfcc_normalized(&buffer_data, ...)?;

        // DTW距離を計算
        let mut best_deborah = f32::INFINITY;
        for template in &deborah_templates {
            let dist = dtw_distance(
                &mfcc, num_frames as usize,
                &template.data, template.frame_count(),
                13
            );
            best_deborah = best_deborah.min(dist);
        }

        let mut best_other = f32::INFINITY;
        for template in &other_templates {
            let dist = dtw_distance(
                &mfcc, num_frames as usize,
                &template.data, template.frame_count(),
                13
            );
            best_other = best_other.min(dist);
        }

        // キーワード判定
        let ratio = best_deborah / best_other.max(0.001);
        if best_deborah < DEBORAH_THRESHOLD && ratio < RATIO_THRESHOLD {
            println!("Deborah detected!");
            processor.start_recording();
        }
    }

    // 録音完了
    if let Some(command) = result {
        save_command(&command.pcm_data);
    }
})?;
```

## パフォーマンス

### メモリ効率

- **DTW**: O(フレーム数）の追加メモリを使用（2行のコスト行列のみ保持）
- **TemplateSet**: O(テンプレート数 × フレーム数）

### 計算量

- **DTW**: O(num_frames1 × num_frames2 × coeffs)
- **フレーム間距離**: ユークリッド距離（O(coeffs)）

### 最適化のヒント

1. **テンプレート数を削減**
   - 同じキーワードの複数テンプレートから、代表的なものだけを選択

2. **係数数を削減**
   - MFCCの最初の13係数のうち、上位の方が重要
   - 必要に応じて9-12係数に削減

3. **並列計算**
   ```rust
   // 複数のテンプレートとの距離を並列計算
   let distances: Vec<f32> = templates
       .par_iter()
       .map(|t| dtw_distance(...))
       .collect();
   ```

## テスト

```bash
# 単体テスト
cargo test -p voice --lib

# 例
cargo run -p voice --example template_dtw_example
```

## 既存の detect.rs からの移行

### Before (detect.rs)

```rust
// deborah/src/commands/dtw.rs の独立実装
pub fn distance(...) -> f32 { ... }

// detect.rs
for tmpl in templates.pos.iter() {
    let dist = dtw::distance(&mfcc_data, num_frames, &tmpl.data, ...);
    best_pos = best_pos.min(dist);
}
```

### After (voice crate)

```rust
use voice::{TemplateSet, dtw_distance};

// テンプレートセットを読み込み
let templates = TemplateSet::read("templates.tmpl")?;
let deborah_templates = templates.filter_by_label("deborah");

// DTW計算
for template in &deborah_templates {
    let dist = dtw_distance(
        &mfcc_data, num_frames as usize,
        &template.data, template.frame_count(),
        13
    );
    best_pos = best_pos.min(dist);
}
```

## 利点

| 項目                 | Before      | After          |
| -------------------- | ----------- | -------------- |
| テンプレート管理     | 複雑        | 統一されたAPI  |
| ファイルフォーマット | 独自        | 標準化（TMPL） |
| DTW実装              | deborah固有 | voiceクレート  |
| ポータビリティ       | 低い        | 高い           |
| 再利用性             | 低い        | 高い           |
| テスト性             | 低い        | 高い           |
