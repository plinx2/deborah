# 損失関数と逆伝播

## 1. 学習の目的

ニューラルネットの学習とは、「正解ラベルに近い出力をするように重みを調整する」ことです。

流れ:

1. 順伝播で予測値を計算
2. 損失関数で「予測と正解のズレ」を数値化
3. 逆伝播で「どの重みをどう変えればズレが減るか」を計算
4. 勾配降下法で重みを更新

## 2. 損失関数（Loss Function）

損失関数は「予測のズレ」を数値で表します。

### Binary Cross Entropy (BCE)

二値分類（0 or 1）の定番です。

```
L(y, t) = -[t log(y) + (1 - t) log(1 - y)]
```

- `y`: モデルの予測値（0〜1）
- `t`: 正解ラベル（0 or 1）

直感:

- 正解が 1 のとき、y が 1 に近いほど損失は小さい
- 正解が 0 のとき、y が 0 に近いほど損失は小さい

バッチ全体の損失:

```
L_total = (1/N) Σ L(yᵢ, tᵢ)
```

## 3. 逆伝播（Backpropagation）の考え方

損失を減らすには、重みをどう変えればいいか？
→ 損失の重みに対する**微分（勾配）**を計算します。

```
∂L/∂W
```

これは「Wを少し増やしたら、Lがどれだけ増えるか」を表します。

逆伝播の手順:

1. 順伝播で各層の出力を保存
2. 出力層から逆向きに勾配を伝播
3. 各層で ∂L/∂W と ∂L/∂b を計算

## 4. 連鎖律（Chain Rule）

多層ネットワークでは「連鎖律」を使って勾配を伝播します。

例: y = f(g(x)) のとき

```
dy/dx = (dy/dg) × (dg/dx)
```

3層 MLP の例:

```
x → W₁ → z₁ → ReLU → h₁ → W₂ → z₂ → ReLU → h₂ → W₃ → z₃ → Sigmoid → y
```

∂L/∂W₃ を求めるには:

```
∂L/∂W₃ = (∂L/∂y) × (∂y/∂z₃) × (∂z₃/∂W₃)
```

∂L/∂W₂ を求めるには:

```
∂L/∂W₂ = (∂L/∂y) × (∂y/∂z₃) × (∂z₃/∂h₂) × (∂h₂/∂z₂) × (∂z₂/∂W₂)
```

## 5. 各層の勾配計算

### 出力層（Sigmoid + BCE）

```
z₃ = W₃・h₂ + b₃
y = Sigmoid(z₃)
L = BCE(y, t)
```

勾配:

```
∂L/∂z₃ = y - t
∂L/∂W₃ = ∂L/∂z₃ × h₂ᵀ
∂L/∂b₃ = ∂L/∂z₃
```

（Sigmoid + BCE の組み合わせは勾配がシンプルになります）

### 隠れ層（ReLU）

```
z = W・x + b
h = ReLU(z)
```

勾配:

```
∂L/∂z = ∂L/∂h ⊙ ReLU'(z)
∂L/∂W = ∂L/∂z × xᵀ
∂L/∂b = ∂L/∂z
∂L/∂x = Wᵀ × ∂L/∂z  (前の層へ伝播)
```

ReLU の微分:

```
ReLU'(z) = 1 if z > 0 else 0
```

## 6. 勾配降下法（Gradient Descent）

勾配を使って重みを更新します。

```
W_new = W_old - η × ∂L/∂W
```

- `η`: 学習率（Learning Rate）。典型的には 0.001〜0.1

学習率が大きすぎる → 発散
学習率が小さすぎる → 収束が遅い

## 7. ミニバッチ学習

全データで一度に計算するのは重いので、小さなバッチに分けて学習します。

```
for epoch in 1..N:
    shuffle(data)
    for batch in data.chunks(batch_size):
        forward(batch)
        compute_loss(batch)
        backward(batch)
        update_weights()
```

バッチサイズ: 16〜64 が典型的

## 8. オプティマイザ（Optimizer）

SGD（確率的勾配降下法）以外にも、学習を加速する手法があります。

### Momentum

```
v = β × v + (1 - β) × ∂L/∂W
W_new = W_old - η × v
```

過去の勾配方向を考慮して、振動を抑える。

### Adam（推奨）

```
m = β₁ × m + (1 - β₁) × ∂L/∂W
v = β₂ × v + (1 - β₂) × (∂L/∂W)²
W_new = W_old - η × m / (√v + ε)
```

学習率を適応的に調整。β₁=0.9, β₂=0.999, η=0.001 が典型値。

## 9. 学習ループ全体

疑似コード:

```rust
for epoch in 1..epochs {
    for batch in batches {
        // 順伝播
        let (h1, h2, y) = forward(batch.x, W1, W2, W3, b1, b2, b3);

        // 損失
        let loss = bce_loss(y, batch.t);

        // 逆伝播
        let dz3 = y - batch.t;
        let dW3 = matmul(dz3, h2.T);
        let db3 = dz3.sum();

        let dh2 = matmul(W3.T, dz3);
        let dz2 = dh2 * relu_grad(z2);
        let dW2 = matmul(dz2, h1.T);
        let db2 = dz2.sum();

        let dh1 = matmul(W2.T, dz2);
        let dz1 = dh1 * relu_grad(z1);
        let dW1 = matmul(dz1, batch.x.T);
        let db1 = dz1.sum();

        // 更新
        W1 -= lr * dW1;
        W2 -= lr * dW2;
        W3 -= lr * dW3;
        b1 -= lr * db1;
        b2 -= lr * db2;
        b3 -= lr * db3;
    }
}
```

## 10. まとめ

- 損失関数 = 予測と正解のズレを数値化（BCE）
- 逆伝播 = 連鎖律を使って勾配を計算
- 勾配降下法 = 勾配を使って重みを更新
- ミニバッチ = データを小分けにして効率化
- オプティマイザ = 学習を安定化・高速化（Adam推奨）

次は「実装の具体設計」で、Rustでどう書くかを説明します。
