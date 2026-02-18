use base64::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// ツールの trait
pub trait Tool: Send + Sync {
    /// ツール名
    fn name(&self) -> &str;
    /// ツールの説明
    fn description(&self) -> &str;
    /// パラメータのJSON Schema
    fn parameters_schema(&self) -> serde_json::Value;
    /// ツールを実行
    fn execute(&self, args: serde_json::Value) -> Result<String, String>;
}

/// メッセージの役割
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    User,
    Model,
}

/// 会話履歴のメッセージ
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub role: Role,
    pub parts: Vec<Part>,
}

/// メッセージの部品
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Part {
    Text {
        text: String,
    },
    InlineData {
        #[serde(rename = "inlineData")]
        inline_data: InlineData,
    },
    FunctionCall {
        #[serde(rename = "functionCall")]
        function_call: FunctionCall,
        #[serde(
            rename = "thoughtSignature",
            default,
            skip_serializing_if = "Option::is_none"
        )]
        thought_signature: Option<String>,
    },
    FunctionResponse {
        #[serde(rename = "functionResponse")]
        function_response: FunctionResponse,
    },
}

/// Inline Data (音声、画像などのバイナリデータ)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InlineData {
    #[serde(rename = "mimeType")]
    pub mime_type: String,
    pub data: String, // base64エンコード済み
}

/// Function Call
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FunctionCall {
    pub name: String,
    pub args: serde_json::Value,
}

/// Function Response
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FunctionResponse {
    pub name: String,
    pub response: serde_json::Value,
}

/// Gemini API のリクエスト
#[derive(Debug, Serialize)]
struct GeminiRequest {
    contents: Vec<Message>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tools: Option<Vec<ToolDeclaration>>,
}

/// ツール宣言
#[derive(Debug, Serialize)]
struct ToolDeclaration {
    function_declarations: Vec<FunctionDeclaration>,
}

/// Function Declaration
#[derive(Debug, Serialize)]
struct FunctionDeclaration {
    name: String,
    description: String,
    parameters: serde_json::Value,
}

/// Gemini API のレスポンス
#[derive(Debug, Deserialize)]
struct GeminiResponse {
    candidates: Vec<Candidate>,
}

#[derive(Debug, Deserialize)]
struct Candidate {
    content: Message,
}

/// Deborah AI Agent
pub struct Deborah {
    api_key: String,
    model: String,
    tools: Vec<Box<dyn Tool>>,
    conversation_history: VecDeque<Message>,
    max_history_size: usize,
    client: reqwest::Client,
}

impl Deborah {
    /// 新しい Deborah インスタンスを作成
    pub fn new(api_key: String) -> Self {
        Self {
            api_key,
            model: "gemini-3-flash-preview".to_string(),
            tools: Vec::new(),
            conversation_history: VecDeque::new(),
            max_history_size: 20, // デフォルトで最新20メッセージを保持
            client: reqwest::Client::new(),
        }
    }

    /// モデルを設定
    pub fn with_model(mut self, model: String) -> Self {
        self.model = model;
        self
    }

    /// 履歴の最大サイズを設定（メッセージ数）
    pub fn with_max_history_size(mut self, max_size: usize) -> Self {
        self.max_history_size = max_size;
        self
    }

    /// ツールを登録
    pub fn register_tool(&mut self, tool: Box<dyn Tool>) {
        self.tools.push(tool);
    }

    /// 会話履歴をクリア
    pub fn clear_history(&mut self) {
        self.conversation_history.clear();
    }

    /// 会話履歴を取得
    pub fn get_history(&self) -> &VecDeque<Message> {
        &self.conversation_history
    }

    /// メッセージを履歴に追加（古いものを自動削除）
    fn add_to_history(&mut self, message: Message) {
        self.conversation_history.push_back(message);

        // 最大サイズを超えたら古いものから削除
        while self.conversation_history.len() > self.max_history_size {
            self.conversation_history.pop_front();
        }
    }

    /// ユーザーメッセージを送信して応答を取得
    pub async fn chat(
        &mut self,
        user_message: String,
    ) -> Result<String, Box<dyn std::error::Error>> {
        // ユーザーメッセージを履歴に追加
        self.add_to_history(Message {
            role: Role::User,
            parts: vec![Part::Text { text: user_message }],
        });

        self.process_conversation().await
    }

    /// 音声データを送信して応答を取得
    pub async fn chat_with_audio(
        &mut self,
        wav_data: Vec<u8>,
        prompt: Option<String>,
    ) -> Result<String, Box<dyn std::error::Error>> {
        // WAVデータをbase64エンコード
        let encoded_audio = base64::prelude::BASE64_STANDARD.encode(&wav_data);

        // 音声データとプロンプトを含むメッセージを作成
        let mut parts = vec![Part::InlineData {
            inline_data: InlineData {
                mime_type: "audio/wav".to_string(),
                data: encoded_audio,
            },
        }];

        // プロンプトがあれば追加
        if let Some(text) = prompt {
            parts.push(Part::Text { text });
        }

        // ユーザーメッセージを履歴に追加
        self.add_to_history(Message {
            role: Role::User,
            parts,
        });

        self.process_conversation().await
    }

    /// 会話処理のメインループ（chatとchat_with_audioで共通）
    async fn process_conversation(&mut self) -> Result<String, Box<dyn std::error::Error>> {
        let mut tool_error_count = 0;
        // ツール実行ループ
        loop {
            let response = self.call_gemini_api().await?;

            // レスポンスを履歴に追加
            let response_message = response.candidates[0].content.clone();
            self.add_to_history(response_message.clone());

            // Function Call があるかチェック
            let has_function_call = response_message
                .parts
                .iter()
                .any(|part| matches!(part, Part::FunctionCall { .. }));

            if has_function_call {
                // Function Call を実行
                let mut function_responses = Vec::new();

                for part in &response_message.parts {
                    if let Part::FunctionCall { function_call, .. } = part {
                        match self.execute_tool(&function_call.name, &function_call.args) {
                            Ok(result) => {
                                println!(
                                    "\n[Tool Executed] {}: args {}",
                                    function_call.name, function_call.args
                                );
                                function_responses.push(Part::FunctionResponse {
                                    function_response: FunctionResponse {
                                        name: function_call.name.clone(),
                                        response: serde_json::json!({ "result": result }),
                                    },
                                });
                                tool_error_count = 0; // 成功したらエラーカウントリセット
                            }
                            Err(e) => {
                                eprintln!(
                                    "\n[Tool Execution Error] {}: args {}",
                                    function_call.name, function_call.args
                                );
                                function_responses.push(Part::FunctionResponse {
                                    function_response: FunctionResponse {
                                        name: function_call.name.clone(),
                                        response: serde_json::json!({ "error": e.to_string() }),
                                    },
                                });
                                tool_error_count += 1; // エラーが発生したらカウント
                            }
                        };
                    }
                }

                // Function Response を履歴に追加
                self.add_to_history(Message {
                    role: Role::User,
                    parts: function_responses,
                });
                if tool_error_count >= 3 {
                    return Err("Too many tool execution errors. Aborting.".into());
                }
            } else {
                // テキストレスポンスを返す
                for part in &response_message.parts {
                    if let Part::Text { text } = part {
                        return Ok(text.clone());
                    }
                }
                return Err("No text response found".into());
            }
        }
    }

    /// Gemini API を呼び出し
    async fn call_gemini_api(&self) -> Result<GeminiResponse, Box<dyn std::error::Error>> {
        let url = format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent?key={}",
            self.model, self.api_key
        );

        // ツール宣言を作成
        let tools = if !self.tools.is_empty() {
            Some(vec![ToolDeclaration {
                function_declarations: self
                    .tools
                    .iter()
                    .map(|tool| FunctionDeclaration {
                        name: tool.name().to_string(),
                        description: tool.description().to_string(),
                        parameters: tool.parameters_schema(),
                    })
                    .collect(),
            }])
        } else {
            None
        };

        let request = GeminiRequest {
            contents: self.conversation_history.iter().cloned().collect(),
            tools,
        };

        let response = self.client.post(&url).json(&request).send().await?;

        let status = response.status();
        let body = response.text().await?;

        if !status.is_success() {
            return Err(format!("Gemini API error {}: {}", status, body).into());
        }

        let parsed: GeminiResponse = serde_json::from_str(&body)
            .map_err(|e| format!("Failed to decode response body: {}. Body: {}", e, body))?;

        Ok(parsed)
    }

    /// ツールを実行
    fn execute_tool(
        &self,
        name: &str,
        args: &serde_json::Value,
    ) -> Result<String, Box<dyn std::error::Error>> {
        for tool in &self.tools {
            if tool.name() == name {
                return tool.execute(args.clone()).map_err(|e| e.into());
            }
        }
        Err(format!("Tool '{}' not found", name).into())
    }
}
