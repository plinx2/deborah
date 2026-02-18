# Deborah Voice Agent Integration

## 全体アーキテクチャ

```
┌─────────────────────────────────────────────┐
│   マイク入力 (Microphone)                    │
│   - リアルタイム音声キャプチャ                │
└──────────────┬──────────────────────────────┘
               │
               ▼
┌─────────────────────────────────────────────┐
│   音声処理 (Voice Crate)                     │
│   - VAD (Voice Activity Detection)          │
│   - キーワード検出 (DTW)                     │
│   - "Deborah" を検知                         │
└──────────────┬──────────────────────────────┘
               │
               ▼
┌─────────────────────────────────────────────┐
│   コマンド録音 (CLI)                         │
│   - キーワード検出後、自動録音開始            │
│   - 無音検出で録音終了                       │
│   - WAVファイル保存                          │
└──────────────┬──────────────────────────────┘
               │
               ▼
┌─────────────────────────────────────────────┐
│   Deborah AI Agent                          │
│   - 音声データを Gemini API に送信           │
│   - 音声内容を理解・処理                     │
│   - 必要に応じてツール実行                   │
│   - テキストレスポンス生成                   │
└──────────────┬──────────────────────────────┘
               │
               ▼
┌─────────────────────────────────────────────┐
│   出力 (TTS or Text)                        │
│   - テキスト表示                             │
│   - (将来) 音声合成                          │
└─────────────────────────────────────────────┘
```

## 統合方法

### 1. CLI に Deborah を統合

`crates/cli/Cargo.toml` に追加:

```toml
[dependencies]
deborah = { path = "../deborah" }
```

### 2. コマンド検出時に Deborah を呼び出す

`crates/cli/src/main.rs` を修正:

```rust
use deborah::Deborah;

// グローバルまたはスレッドセーフな Deborah インスタンス
// (Arc<Mutex<Deborah>> など)

// コマンド保存後に Deborah を呼び出す
fn save_command(command_dir: &Path, format: &audio::Format, pcm: &[i16], duration_secs: f32) {
    // ... 既存のWAV保存処理 ...
    
    // Deborahに音声データを送信
    if let Ok(wav_data) = std::fs::read(&output_path) {
        tokio::spawn(async move {
            if let Ok(mut agent) = get_deborah_instance().await {
                match agent.chat_with_audio(wav_data, None).await {
                    Ok(response) => {
                        println!("\n=== Deborah の応答 ===");
                        println!("{}", response);
                    }
                    Err(e) => {
                        eprintln!("Deborah エラー: {}", e);
                    }
                }
            }
        });
    }
}
```

### 3. 使用フロー

```
1. プログラム起動
   $ cargo run -p cli -- -t samples/deborah_templates.tmpl

2. 「Deborah」と呼びかける
   [Listening...] 
   → キーワード検出
   *** KEYWORD DETECTED ***

3. コマンドを話す
   [Recording...] "明日の天気を教えて"
   → 無音検出で録音終了

4. 自動処理
   - WAVファイル保存: commands/command_001.wav
   - Gemini APIに送信
   - Deborahが応答

5. 応答表示
   === Deborah の応答 ===
   申し訳ありません、天気情報にアクセスできませんが、
   天気予報ウェブサイトを確認することをお勧めします...
```

## 推奨ツール

Deborahにこれらのツールを登録すると便利です：

### 1. システム時刻ツール

```rust
struct SystemTimeTool;

impl Tool for SystemTimeTool {
    fn name(&self) -> &str { "get_current_time" }
    fn description(&self) -> &str {
        "現在の日時を取得します。"
    }
    fn parameters_schema(&self) -> serde_json::Value {
        json!({ "type": "object", "properties": {} })
    }
    fn execute(&self, _args: serde_json::Value) -> Result<String, String> {
        let now = chrono::Local::now();
        Ok(now.format("%Y年%m月%d日 %H時%M分%S秒").to_string())
    }
}
```

### 2. リマインダーツール

```rust
struct ReminderTool;

impl Tool for ReminderTool {
    fn name(&self) -> &str { "set_reminder" }
    fn description(&self) -> &str {
        "指定時間後にリマインダーを設定します。"
    }
    fn parameters_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "properties": {
                "message": { "type": "string", "description": "リマインダーメッセージ" },
                "minutes": { "type": "number", "description": "何分後に通知するか" }
            },
            "required": ["message", "minutes"]
        })
    }
    fn execute(&self, args: serde_json::Value) -> Result<String, String> {
        let message = args["message"].as_str().unwrap();
        let minutes = args["minutes"].as_f64().unwrap();
        // リマインダー設定処理...
        Ok(format!("{}分後に「{}」をリマインドします", minutes, message))
    }
}
```

### 3. ファイル操作ツール

```rust
struct FileListTool;

impl Tool for FileListTool {
    fn name(&self) -> &str { "list_files" }
    fn description(&self) -> &str {
        "指定ディレクトリのファイル一覧を取得します。"
    }
    fn parameters_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "properties": {
                "path": { "type": "string", "description": "ディレクトリパス" }
            },
            "required": ["path"]
        })
    }
    fn execute(&self, args: serde_json::Value) -> Result<String, String> {
        let path = args["path"].as_str().unwrap();
        // ファイル一覧取得...
        Ok(format!("{}のファイル一覧: ...", path))
    }
}
```

## コスト最適化

### 音声入力のコスト

- **5秒の音声**: 約160トークン ≈ $0.000012
- **30秒の音声**: 約960トークン ≈ $0.000072
- **1分の音声**: 約1920トークン ≈ $0.000144

### 比較: 従来のSTT + LLM

- **OpenAI Whisper**: $0.0005 + テキスト処理 ≈ $0.0005
- **Google STT**: $0.002 + テキスト処理 ≈ $0.002

**結論**: Gemini直接送信は **3-17倍安い** ✅

## パフォーマンス

### レイテンシー

1. **キーワード検出**: ~50-200ms (ローカル、DTW)
2. **音声録音**: リアルタイム（話している時間）
3. **Gemini API**: ~500-2000ms
4. **合計**: 1-3秒程度（ユーザー体験は良好）

### 改善案

- Context Caching を使用して頻繁な履歴共有のコストを削減
- ストリーミングレスポンスで体感速度を向上
- ローカルTTSで音声応答を追加

## 将来の拡張

1. **音声出力 (TTS)**
   - Gemini 2.5 Pro TTS を使用
   - または Windows SAPI を使用

2. **マルチモーダル**
   - カメラ入力をサポート
   - 「これは何？」など画像との組み合わせ

3. **Live API 対応**
   - WebSocket ベースのリアルタイム会話
   - より自然な対話体験

4. **オフライン機能**
   - ローカル Whisper.cpp でSTT
   - 軽量ローカルLLM（Gemma など）
   - プライバシー重視モード

## トラブルシューティング

### API エラー

```
Error: 400 Bad Request
```

→ base64エンコードが正しいか確認、APIキーを確認

### 音声が認識されない

- WAVフォーマットを確認（16kHz推奨）
- ファイルサイズが20MB以下か確認
- 音声が明瞭か確認

### レスポンスが遅い

- モデルを gemini-3-flash-preview に変更
- 音声を短く（30秒以内推奨）
- ネットワーク接続を確認

## 参考リンク

- [Gemini API Audio Documentation](https://ai.google.dev/gemini-api/docs/audio)
- [Gemini API Reference](https://ai.google.dev/api)
- [Function Calling Guide](https://ai.google.dev/gemini-api/docs/function-calling)
