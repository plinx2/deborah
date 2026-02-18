# Deborah - AI Agent with Function Calling & Voice Input

学習用のシンプルな AI エージェント実装です。Gemini API を使用してツール実行（Function Calling）と音声入力をサポートします。

## 特徴

- **音声入力サポート**: WAV形式の音声データを直接送信可能
- **ツール登録機能**: カスタムツールを簡単に登録
- **会話履歴管理**: リングバッファー方式で古い履歴を自動削除（メモリ圧迫を防ぐ）
- **Function Calling**: Gemini API のネイティブ Function Calling を使用
- **非同期処理**: tokio による async/await サポート
- **最新モデル**: Gemini 3 Flash Preview をデフォルトで使用

## セットアップ

### 1. 依存関係

```toml
[dependencies]
deborah = { path = "../deborah" }
tokio = { version = "1", features = ["full"] }
serde_json = "1.0"
```

### 2. API キーの設定

```bash
# Windows PowerShell
$env:GEMINI_API_KEY = "your-api-key-here"

# Linux/Mac
export GEMINI_API_KEY="your-api-key-here"
```

## 基本的な使い方

### ツールの作成

```rust
use deborah::Tool;
use serde_json::json;

struct MyTool;

impl Tool for MyTool {
    fn name(&self) -> &str {
        "my_tool"
    }

    fn description(&self) -> &str {
        "ツールの説明をここに記述"
    }

    fn parameters_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "properties": {
                "param1": {
                    "type": "string",
                    "description": "パラメータの説明"
                }
            },
            "required": ["param1"]
        })
    }

    fn execute(&self, args: serde_json::Value) -> Result<String, String> {
        let param1 = args["param1"].as_str().ok_or("param1 is required")?;
        Ok(format!("結果: {}", param1))
    }
}
```

### エージェントの使用

```rust
use deborah::Deborah;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let api_key = std::env::var("GEMINI_API_KEY")?;
    
    // エージェントを作成
    let mut agent = Deborah::new(api_key)
        .with_model("gemini-3-flash-preview".to_string())
        .with_max_history_size(20); // 最大20メッセージまで保持
    
    // ツールを登録
    agent.register_tool(Box::new(MyTool));
    
    // テキストでの会話
    let response = agent.chat("こんにちは！".to_string()).await?;
    println!("{}", response);
    
    // 音声データでの会話
    let wav_data = std::fs::read("command.wav")?;
    let response = agent.chat_with_audio(wav_data, None).await?;
    println!("{}", response);
    
    Ok(())
}
```

## 音声入力

Deborah は WAV 形式の音声ファイルを直接処理できます。

### 基本的な使い方

```rust
// 音声データを読み込み
let wav_data = std::fs::read("command.wav")?;

// プロンプトなしで送信（Gemini が自動的に内容を理解）
let response = agent.chat_with_audio(wav_data, None).await?;

// プロンプト付きで送信
let response = agent.chat_with_audio(
    wav_data,
    Some("この音声を日本語で要約してください".to_string())
).await?;
```

### 音声入力の特徴

- **サポート形式**: WAV (audio/wav)
- **最大長**: 9.5時間
- **トークンレート**: 1秒 = 32トークン
- **コスト**: 非常に低コスト（STTサービスの40-170倍安い）
- **機能**: 
  - 自動文字起こし
  - 話者識別
  - 感情検出
  - タイムスタンプ付き転写

### 音声とツールの組み合わせ

音声入力でもツールの使用が可能です：

```rust
// 「23たす45はいくつですか？」という音声
let wav_data = std::fs::read("math_question.wav")?;

// Gemini が音声を理解し、必要に応じて calculator ツールを使用
let response = agent.chat_with_audio(wav_data, None).await?;
// → "68です。"
```

## 履歴管理

Deborah は **リングバッファー方式** で会話履歴を管理します：

- デフォルトで最新 **20 メッセージ** を保持
- `with_max_history_size()` でサイズ変更可能
- 古いメッセージは自動的に削除されるため、長時間の会話でもメモリを圧迫しない

```rust
let mut agent = Deborah::new(api_key)
    .with_max_history_size(50); // 50メッセージまで保持

// 履歴のクリア
agent.clear_history();

// 現在の履歴サイズを確認
let history = agent.get_history();
println!("現在の履歴: {} メッセージ", history.len());
```

## サンプルの実行

### テキスト対話サンプル

```bash
# 環境変数を設定
$env:GEMINI_API_KEY = "your-api-key"

# サンプルを実行
cargo run -p deborah --example simple_agent

# 使用例
You: 23 + 45 はいくつですか？
Deborah: [電卓ツールを使用して計算] 68です。

You: 東京の天気は？
Deborah: [天気ツールを使用] 東京の天気: 晴れ、気温20度

You: history
現在の履歴サイズ: 4

You: clear
履歴をクリアしました。

You: exit
さようなら！
```

### 音声入力サンプル

```bash
# 環境変数を設定
$env:GEMINI_API_KEY = "your-api-key"

# 音声ファイルを指定して実行
cargo run -p deborah --example voice_agent commands/command_001.wav

# 出力例:
# 音声ファイルを読み込み中: commands/command_001.wav
# 音声データサイズ: 44144 bytes
# 音声データをGemini APIに送信中...
#
# === Deborah の応答 ===
# 音声から「明日の天気を教えて」と聞こえました。申し訳ありませんが、
# 私は天気情報にアクセスできません...

# 対話モード（テキストのみ）
cargo run -p deborah --example voice_agent
```

## アーキテクチャ

```
┌─────────────┐
│   User      │
└──────┬──────┘
       │ chat()
       ▼
┌─────────────────────────────────┐
│   Deborah Agent                  │
│  - VecDeque<Message> (Ring)     │
│  - max_history_size = 20        │
└──────┬──────────────────────────┘
       │
       ▼
┌─────────────────────────────────┐
│   Gemini API                    │
│  + Function Calling             │
└──────┬──────────────────────────┘
       │
       ▼
┌─────────────────────────────────┐
│   Tool Execution                │
│  (Calculator, Weather, ...)     │
└─────────────────────────────────┘
```

## 仕組み

1. **ユーザーメッセージを履歴に追加**
2. **Gemini API を呼び出し** (ツール定義を含む)
3. **レスポンスをチェック**:
   - テキストレスポンス → ユーザーに返す
   - Function Call → ツールを実行 → 結果を履歴に追加 → 2に戻る
4. **履歴が max_history_size を超えたら古いものから削除**

## ライセンス

学習用プロジェクト
