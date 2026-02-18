pub mod deborah;
pub mod tools;
pub mod voice_handler;

pub use deborah::{Deborah, FunctionCall, FunctionResponse, InlineData, Message, Part, Role, Tool};
pub use tools::{NowTool, WebsiteTool};
pub use voice_handler::VoiceHandler;

// 便利なマクロや再エクスポート
pub use serde_json;

#[cfg(test)]
mod tests {

    #[test]
    fn it_works() {
        // テスト用
    }
}
