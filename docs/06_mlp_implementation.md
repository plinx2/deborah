# MLP実装の設計

## 1. 実装の全体像

必要なモジュール:

- `matrix.rs`: 行列演算
- `activations.rs`: 活性化関数
- `loss.rs`: 損失関数
- `mlp.rs`: ネットワーク本体
- `optimizer.rs`: Adam/SGD
- `dataset.rs`: データ管理

## 2. 行列演算（matrix.rs）

最低限必要な機能:

```rust
struct Matrix {
    rows: usize,
    cols: usize,
    data: Vec<f32>,
}

impl Matrix {
    // 生成
    fn zeros(rows: usize, cols: usize) -> Self;
    fn from_vec(rows: usize, cols: usize, data: Vec<f32>) -> Self;
    fn random(rows: usize, cols: usize) -> Self;

    // 演算
    fn matmul(&self, other: &Matrix) -> Matrix;
    fn transpose(&self) -> Matrix;
    fn add(&self, other: &Matrix) -> Matrix;
    fn sub(&self, other: &Matrix) -> Matrix;
    fn scale(&self, scalar: f32) -> Matrix;
    fn hadamard(&self, other: &Matrix) -> Matrix; // element-wise積

    // アクセス
    fn get(&self, row: usize, col: usize) -> f32;
    fn set(&mut self, row: usize, col: usize, value: f32);
}
```

実装ポイント:

- データは1次元配列で保持（row-major）
- インデックス = row \* cols + col
- matmul は3重ループ（最適化は後回し）

## 3. 活性化関数（activations.rs）

```rust
// ReLU
fn relu(x: &Matrix) -> Matrix {
    x.map(|v| v.max(0.0))
}

fn relu_grad(x: &Matrix) -> Matrix {
    x.map(|v| if v > 0.0 { 1.0 } else { 0.0 })
}

// Sigmoid
fn sigmoid(x: &Matrix) -> Matrix {
    x.map(|v| 1.0 / (1.0 + (-v).exp()))
}

fn sigmoid_grad(y: &Matrix) -> Matrix {
    // y = sigmoid(x) の勾配は y * (1 - y)
    y.hadamard(&y.map(|v| 1.0 - v))
}
```

## 4. 損失関数（loss.rs）

Binary Cross Entropy:

```rust
fn bce_loss(y_pred: &Matrix, y_true: &Matrix) -> f32 {
    let eps = 1e-7f32;
    let mut sum = 0.0;
    for i in 0..y_pred.len() {
        let y = y_pred.get_flat(i).clamp(eps, 1.0 - eps);
        let t = y_true.get_flat(i);
        sum += -(t * y.ln() + (1.0 - t) * (1.0 - y).ln());
    }
    sum / y_pred.len() as f32
}

fn bce_grad(y_pred: &Matrix, y_true: &Matrix) -> Matrix {
    // Sigmoid + BCE の組み合わせでは単純に y - t
    y_pred.sub(y_true)
}
```

## 5. ネットワーク（mlp.rs）

```rust
struct MLP {
    w1: Matrix,
    b1: Matrix,
    w2: Matrix,
    b2: Matrix,
    w3: Matrix,
    b3: Matrix,

    // 順伝播の中間値（逆伝播で使う）
    cache: Option<ForwardCache>,
}

struct ForwardCache {
    x: Matrix,
    z1: Matrix,
    h1: Matrix,
    z2: Matrix,
    h2: Matrix,
    z3: Matrix,
    y: Matrix,
}

impl MLP {
    fn new(input_dim: usize, hidden1: usize, hidden2: usize) -> Self {
        // He初期化
        let w1 = Matrix::random_he(hidden1, input_dim);
        let w2 = Matrix::random_he(hidden2, hidden1);
        let w3 = Matrix::random_he(1, hidden2);
        // ...
    }

    fn forward(&mut self, x: &Matrix) -> Matrix {
        let z1 = self.w1.matmul(x).add(&self.b1);
        let h1 = relu(&z1);
        let z2 = self.w2.matmul(&h1).add(&self.b2);
        let h2 = relu(&z2);
        let z3 = self.w3.matmul(&h2).add(&self.b3);
        let y = sigmoid(&z3);

        self.cache = Some(ForwardCache { x: x.clone(), z1, h1, z2, h2, z3, y: y.clone() });
        y
    }

    fn backward(&self, dy: &Matrix) -> Gradients {
        let cache = self.cache.as_ref().unwrap();

        // 出力層
        let dz3 = dy.clone(); // Sigmoid + BCE
        let dw3 = dz3.matmul(&cache.h2.transpose());
        let db3 = dz3.sum_axis(1);

        // 隠れ層2
        let dh2 = self.w3.transpose().matmul(&dz3);
        let dz2 = dh2.hadamard(&relu_grad(&cache.z2));
        let dw2 = dz2.matmul(&cache.h1.transpose());
        let db2 = dz2.sum_axis(1);

        // 隠れ層1
        let dh1 = self.w2.transpose().matmul(&dz2);
        let dz1 = dh1.hadamard(&relu_grad(&cache.z1));
        let dw1 = dz1.matmul(&cache.x.transpose());
        let db1 = dz1.sum_axis(1);

        Gradients { dw1, db1, dw2, db2, dw3, db3 }
    }

    fn update(&mut self, grads: &Gradients, lr: f32) {
        self.w1 = self.w1.sub(&grads.dw1.scale(lr));
        self.b1 = self.b1.sub(&grads.db1.scale(lr));
        // ...
    }
}
```

## 6. Adam オプティマイザ（optimizer.rs）

```rust
struct AdamOptimizer {
    lr: f32,
    beta1: f32,
    beta2: f32,
    epsilon: f32,
    t: usize,

    // 1次モーメント
    m_w1: Matrix,
    m_b1: Matrix,
    // ...

    // 2次モーメント
    v_w1: Matrix,
    v_b1: Matrix,
    // ...
}

impl AdamOptimizer {
    fn new(lr: f32, shapes: &[(usize, usize)]) -> Self {
        // m, v を zeros で初期化
    }

    fn step(&mut self, model: &mut MLP, grads: &Gradients) {
        self.t += 1;

        // w1 の更新例
        self.m_w1 = self.m_w1.scale(self.beta1).add(&grads.dw1.scale(1.0 - self.beta1));
        self.v_w1 = self.v_w1.scale(self.beta2).add(&grads.dw1.hadamard(&grads.dw1).scale(1.0 - self.beta2));

        let m_hat = self.m_w1.scale(1.0 / (1.0 - self.beta1.powi(self.t as i32)));
        let v_hat = self.v_w1.scale(1.0 / (1.0 - self.beta2.powi(self.t as i32)));

        let update = m_hat.hadamard(&v_hat.map(|v| 1.0 / (v.sqrt() + self.epsilon)));
        model.w1 = model.w1.sub(&update.scale(self.lr));

        // 他の重みも同様
    }
}
```

## 7. データセット（dataset.rs）

```rust
struct Dataset {
    x: Vec<Matrix>, // 入力
    y: Vec<f32>,    // ラベル（0 or 1）
}

impl Dataset {
    fn from_train_bin(path: &Path, label: &str, max_frames: usize) -> Result<Self> {
        let (config, records) = train::read_train_bin(path)?;

        let mut x = Vec::new();
        let mut y = Vec::new();

        for record in records {
            let features = pad_or_truncate(&record.data, max_frames, config.num_coeffs);
            x.push(Matrix::from_vec(features.len(), 1, features));
            y.push(if record.label == label { 1.0 } else { 0.0 });
        }

        Ok(Dataset { x, y })
    }

    fn shuffle(&mut self) {
        // x と y をペアで shuffle
    }

    fn batches(&self, batch_size: usize) -> Vec<Batch> {
        // バッチに分割
    }
}
```

## 8. 学習ループ（train_mlp.rs または main.rs）

```rust
fn train_mlp_mode() -> Result<(), Error> {
    let dataset = Dataset::from_train_bin("samples/train.bin", "deborah", 80)?;

    let input_dim = 80 * 13; // フレーム数 × 係数数
    let mut model = MLP::new(input_dim, 64, 32);
    let mut optimizer = AdamOptimizer::new(0.001, &model.shapes());

    for epoch in 1..=50 {
        dataset.shuffle();
        let mut total_loss = 0.0;

        for batch in dataset.batches(16) {
            let y_pred = model.forward(&batch.x);
            let loss = bce_loss(&y_pred, &batch.y);
            total_loss += loss;

            let dy = bce_grad(&y_pred, &batch.y);
            let grads = model.backward(&dy);
            optimizer.step(&mut model, &grads);
        }

        println!("Epoch {}: loss = {:.4}", epoch, total_loss / dataset.len() as f32);
    }

    model.save("model.bin")?;
    Ok(())
}
```

## 9. 推論（detect モード）

```rust
fn detect_with_mlp(model: &MLP, mfcc: &[f32]) -> f32 {
    let x = Matrix::from_vec(mfcc.len(), 1, mfcc.to_vec());
    let y = model.forward(&x);
    y.get(0, 0)
}
```

## 10. 実装の優先順位

1. **Matrix + activations + loss**: 基本演算を確認
2. **MLP forward**: 順伝播だけ動かして形状を確認
3. **MLP backward**: 勾配計算を実装
4. **学習ループ**: データを使って学習してみる
5. **Adam**: 学習を安定化
6. **検出統合**: detect モードで推論を実行

## 11. モデルの保存・読み込み（model.bin）

学習した重みをバイナリファイルに保存して、detectモードで読み込めるようにします。

### フォーマット設計

train.binと同様のシンプルなバイナリ形式:

```
[ヘッダー]
magic: [u8; 4] = "MLP0" (4バイト)
version: u32 = 1 (4バイト)
input_dim: u32 (4バイト)
hidden1_dim: u32 (4バイト)
hidden2_dim: u32 (4バイト)
output_dim: u32 (4バイト = 常に1)

[重み・バイアス]
w1: [f32; hidden1_dim * input_dim]
b1: [f32; hidden1_dim]
w2: [f32; hidden2_dim * hidden1_dim]
b2: [f32; hidden2_dim]
w3: [f32; output_dim * hidden2_dim]
b3: [f32; output_dim]
```

すべてリトルエンディアン（Rustのデフォルト）

### 保存の実装

```rust
use std::fs::File;
use std::io::{Write, BufWriter};

impl MLP {
    fn save(&self, path: &str) -> Result<(), Error> {
        let file = File::create(path)?;
        let mut writer = BufWriter::new(file);

        // ヘッダー
        writer.write_all(b"MLP0")?;
        writer.write_all(&1u32.to_le_bytes())?; // version
        writer.write_all(&(self.w1.cols as u32).to_le_bytes())?; // input_dim
        writer.write_all(&(self.w1.rows as u32).to_le_bytes())?; // hidden1_dim
        writer.write_all(&(self.w2.rows as u32).to_le_bytes())?; // hidden2_dim
        writer.write_all(&(self.w3.rows as u32).to_le_bytes())?; // output_dim

        // 重み・バイアス
        self.write_matrix(&mut writer, &self.w1)?;
        self.write_matrix(&mut writer, &self.b1)?;
        self.write_matrix(&mut writer, &self.w2)?;
        self.write_matrix(&mut writer, &self.b2)?;
        self.write_matrix(&mut writer, &self.w3)?;
        self.write_matrix(&mut writer, &self.b3)?;

        Ok(())
    }

    fn write_matrix<W: Write>(&self, writer: &mut W, mat: &Matrix) -> Result<(), Error> {
        for i in 0..mat.data.len() {
            writer.write_all(&mat.data[i].to_le_bytes())?;
        }
        Ok(())
    }
}
```

### 読み込みの実装

```rust
use std::io::{Read, BufReader};

impl MLP {
    fn load(path: &str) -> Result<Self, Error> {
        let file = File::open(path)?;
        let mut reader = BufReader::new(file);

        // ヘッダー
        let mut magic = [0u8; 4];
        reader.read_exact(&mut magic)?;
        if &magic != b"MLP0" {
            return Err(Error::InvalidFormat);
        }

        let version = read_u32(&mut reader)?;
        if version != 1 {
            return Err(Error::UnsupportedVersion);
        }

        let input_dim = read_u32(&mut reader)? as usize;
        let hidden1_dim = read_u32(&mut reader)? as usize;
        let hidden2_dim = read_u32(&mut reader)? as usize;
        let output_dim = read_u32(&mut reader)? as usize;

        // 重み・バイアス
        let w1 = read_matrix(&mut reader, hidden1_dim, input_dim)?;
        let b1 = read_matrix(&mut reader, hidden1_dim, 1)?;
        let w2 = read_matrix(&mut reader, hidden2_dim, hidden1_dim)?;
        let b2 = read_matrix(&mut reader, hidden2_dim, 1)?;
        let w3 = read_matrix(&mut reader, output_dim, hidden2_dim)?;
        let b3 = read_matrix(&mut reader, output_dim, 1)?;

        Ok(MLP {
            w1, b1, w2, b2, w3, b3,
            cache: None,
        })
    }
}

fn read_u32<R: Read>(reader: &mut R) -> Result<u32, Error> {
    let mut buf = [0u8; 4];
    reader.read_exact(&mut buf)?;
    Ok(u32::from_le_bytes(buf))
}

fn read_matrix<R: Read>(reader: &mut R, rows: usize, cols: usize) -> Result<Matrix, Error> {
    let len = rows * cols;
    let mut data = Vec::with_capacity(len);

    for _ in 0..len {
        let mut buf = [0u8; 4];
        reader.read_exact(&mut buf)?;
        data.push(f32::from_le_bytes(buf));
    }

    Ok(Matrix { rows, cols, data })
}
```

### 使用例

学習時:

```rust
let mut model = MLP::new(1040, 64, 32);
// 学習処理...
model.save("samples/model.bin")?;
println!("Model saved to samples/model.bin");
```

推論時:

```rust
let model = MLP::load("samples/model.bin")?;
let score = detect_with_mlp(&model, &mfcc_features);
if score > 0.5 {
    println!("Keyword detected! (score={:.3})", score);
}
```

### ファイルサイズの目安

例: input=1040, hidden1=64, hidden2=32, output=1

```
ヘッダー: 24バイト
w1: 1040 × 64 × 4 = 266,240バイト
b1: 64 × 4 = 256バイト
w2: 64 × 32 × 4 = 8,192バイト
b2: 32 × 4 = 128バイト
w3: 32 × 1 × 4 = 128バイト
b3: 1 × 4 = 4バイト
合計: 約 275KB
```

train.bin（数十サンプル）よりは大きいですが、十分小さいサイズです。

## 12. デバッグのコツ

- 小さなデータで勾配チェック（数値微分と比較）
- 過学習できるか確認（訓練データで100%に近づくか）
- 学習率を変えて挙動を観察
- 保存・読み込み後の重みが一致するか確認

これで基礎は理解できたはずです。次は実装に進みましょう！
