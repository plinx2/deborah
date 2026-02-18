use crate::Tool;
use scraper::{Html, Selector};
use serde_json::json;

/// 現在の日時を取得するツール
pub struct NowTool;

impl Tool for NowTool {
    fn name(&self) -> &str {
        "now"
    }

    fn description(&self) -> &str {
        "現在の日時を取得します。日時はISO 8601形式で返されます。"
    }

    fn parameters_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "properties": {}
        })
    }

    fn execute(&self, _args: serde_json::Value) -> Result<String, String> {
        let now: chrono::DateTime<chrono::Local> = chrono::Local::now();
        Ok(now.to_rfc3339())
    }
}

/// WebサイトのHTMLを取得するツール
pub struct WebsiteTool {
    agent: ureq::Agent,
}

impl WebsiteTool {
    pub fn new() -> Self {
        Self {
            agent: ureq::AgentBuilder::new()
                .timeout(std::time::Duration::from_secs(10))
                .build(),
        }
    }
}

impl WebsiteTool {
    /// HTMLから重要なコンテンツを抽出
    fn extract_content(&self, html: &str) -> Result<String, String> {
        let document = Html::parse_document(html);
        let mut result = String::new();

        // titleタグを抽出
        if let Ok(title_selector) = Selector::parse("title") {
            if let Some(title) = document.select(&title_selector).next() {
                let title_text = title.text().collect::<String>();
                if !title_text.trim().is_empty() {
                    result.push_str("Title: ");
                    result.push_str(title_text.trim());
                    result.push_str("\n\n");
                }
            }
        }

        // metaタグ（description）を抽出
        if let Ok(meta_selector) = Selector::parse("meta[name='description']") {
            if let Some(meta) = document.select(&meta_selector).next() {
                if let Some(content) = meta.value().attr("content") {
                    if !content.trim().is_empty() {
                        result.push_str("Description: ");
                        result.push_str(content.trim());
                        result.push_str("\n\n");
                    }
                }
            }
        }

        // bodyタグ内のテキストコンテンツを抽出（script, style, navを除外）
        if let Ok(body_selector) = Selector::parse("body") {
            if let Some(body) = document.select(&body_selector).next() {
                result.push_str("Content:\n");
                self.extract_text_from_element(body, &mut result, 0);
            }
        } else {
            return Err("Failed to parse body selector".to_string());
        }

        if result.is_empty() {
            Ok("(No meaningful content extracted)".to_string())
        } else {
            Ok(result)
        }
    }

    /// 要素からテキストを再帰的に抽出（script, style, nav除外）
    fn extract_text_from_element(
        &self,
        element: scraper::ElementRef,
        result: &mut String,
        depth: usize,
    ) {
        // 除外するタグ
        let tag_name = element.value().name();
        if matches!(tag_name, "script" | "style" | "noscript" | "iframe" | "svg") {
            return;
        }

        // ナビゲーションやフッターは簡易的にスキップ
        if matches!(tag_name, "nav" | "footer") {
            return;
        }

        // テキストノードを収集
        for child in element.children() {
            if let Some(text) = child.value().as_text() {
                let text_content = text.trim();
                if !text_content.is_empty() {
                    result.push_str(text_content);
                    result.push(' ');
                }
            } else if let Some(elem) = child.value().as_element() {
                // 再帰的に子要素を処理
                if let Some(child_ref) = scraper::ElementRef::wrap(child) {
                    self.extract_text_from_element(child_ref, result, depth + 1);
                }
            }
        }
    }
}

impl Tool for WebsiteTool {
    fn name(&self) -> &str {
        "website"
    }

    fn description(&self) -> &str {
        "指定されたURLのウェブサイトにアクセスし、HTMLコンテンツを取得します。Google検索などにも使用できます（例: https://www.google.com/search?q=天気）。"
    }

    fn parameters_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "properties": {
                "url": {
                    "type": "string",
                    "description": "アクセスするURL。HTTPSまたはHTTPで始まる完全なURLを指定してください。"
                }
            },
            "required": ["url"]
        })
    }

    fn execute(&self, args: serde_json::Value) -> Result<String, String> {
        let url = args["url"].as_str().ok_or("url parameter is required")?;
        let response = self
            .agent
            .get(url)
            .set(
                "User-Agent",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36",
            )
            .call()
            .map_err(|e| format!("Failed to fetch URL: {}", e))?;

        let status = response.status();
        if status < 200 || status >= 300 {
            return Err(format!("HTTP error: {}", status));
        }

        let html = response
            .into_string()
            .map_err(|e| format!("Failed to read response: {}", e))?;

        // HTMLから重要な情報を抽出
        let extracted = self.extract_content(&html)?;

        // 抽出後も長すぎる場合は先頭部分のみ返す（LLMのコンテキスト制限対策）
        if extracted.len() > 50000 {
            Ok(format!(
                "{}... (truncated, total {} chars)",
                &extracted[..50000],
                extracted.len()
            ))
        } else {
            Ok(extracted)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_now_tool() {
        let tool = NowTool;
        let result = tool.execute(json!({}));
        assert!(result.is_ok());
        println!("Now: {}", result.unwrap());
    }

    #[test]
    fn test_website_tool() {
        let tool = WebsiteTool::new();
        let result = tool.execute(json!({
            "url": "https://www.example.com"
        }));
        assert!(result.is_ok());
        let html = result.unwrap();
        assert!(html.contains("Example Domain") || html.contains("example"));
    }
}
