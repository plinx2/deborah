// 使用例:
//   cargo run -p deborah --example main_agent

use deborah::{Deborah, NowTool, VoiceHandler, WebsiteTool};
use std::sync::{Arc, atomic::AtomicBool, mpsc};
use std::thread;

fn main() -> Result<(), String> {
    dotenv::dotenv().ok();

    let (handle_tx, handle_rx) = mpsc::channel();
    thread::spawn(move || {
        let runtime = match tokio::runtime::Runtime::new() {
            Ok(runtime) => runtime,
            Err(e) => {
                eprintln!("Failed to create runtime: {}", e);
                return;
            }
        };

        if handle_tx.send(runtime.handle().clone()).is_err() {
            return;
        }

        runtime.block_on(std::future::pending::<()>());
    });

    let handle = handle_rx
        .recv()
        .map_err(|_| "Failed to receive runtime handle".to_string())?;

    println!("=== Deborah AI Voice Agent (CLI) ===\n");

    // 環境変数から API キーを取得
    let api_key = match std::env::var("GEMINI_API_KEY") {
        Ok(key) => key,
        Err(_) => {
            eprintln!("Error: GEMINI_API_KEY environment variable not set");
            eprintln!("\nSet it with:");
            eprintln!("  PowerShell: $env:GEMINI_API_KEY = \"your-key\"");
            eprintln!("  Linux/Mac:  export GEMINI_API_KEY=\"your-key\"");
            return Err("Missing API key".to_string());
        }
    };

    // Deborah AI Agent を作成
    let mut agent = Deborah::new(api_key)
        .with_model("gemini-3-flash-preview".to_string())
        .with_max_history_size(20);

    // ツールを登録
    agent.register_tool(Box::new(NowTool));
    agent.register_tool(Box::new(WebsiteTool::new()));

    println!("Deborah initialized with tools:");
    println!("  - now: Get current date and time");
    println!("  - website: Fetch HTML content from URLs\n");

    // VoiceHandler を作成
    let voice_handler = VoiceHandler::new()?;

    // Deborah を Arc<Mutex> でラップして複数スレッドから使用可能にする
    let agent = Arc::new(tokio::sync::Mutex::new(agent));
    let agent_clone = Arc::clone(&agent);

    let stop = Arc::new(AtomicBool::new(false));
    VoiceHandler::start_stop_listener(Arc::clone(&stop));

    // 音声検出開始
    voice_handler.start_listening(stop, move |wav_bytes, _format| {
        println!("\n[Processing audio with Gemini...]");

        // 非同期ランタイムでエージェントを実行
        let agent = Arc::clone(&agent_clone);
        let handle = handle.clone();
        handle.spawn(async move {
            let mut agent = agent.lock().await;

            match agent.chat_with_audio(wav_bytes, None).await {
                Ok(response) => {
                    println!("\n> Deborah's Response");
                    println!("{}", response);
                }
                Err(e) => {
                    eprintln!("\n[Error] Failed to process: {}", e);
                }
            }
        });
    })?;

    Ok(())
}
