//! TemplateSetを作成し保存するツール
//!
//! 指定されたWAVファイルパターン（glob）からMFCC特徴量を抽出し、
//! TemplateSet として保存します。
//!
//! 使用例:
//!   cargo run -p voice --bin build_templates -- samples/deborah_*.wav
//!   cargo run -p voice --bin build_templates -- samples/deborah_*.wav -o my_templates.tmpl
//!   cargo run -p voice --bin build_templates -- "samples/*.wav" -o templates.tmpl

use audio::wav::WAV;
use std::fs;
use std::path::{Path, PathBuf};
use voice::{
    FeatureExtractor, Preprocessor, Resampler, SpectralAnalyzer, SpectralFeatureExtractor,
    Template, TemplateSet, VoiceActivityDetector, WindowFunction, init_extractor,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();

    if args.len() < 2 {
        print_usage(&args[0]);
        std::process::exit(1);
    }

    let pattern = &args[1];
    let mut output_path = PathBuf::from("mfcc.bin");

    // -o オプションをパース
    for i in 2..args.len() {
        if args[i] == "-o" && i + 1 < args.len() {
            output_path = PathBuf::from(&args[i + 1]);
            break;
        }
    }

    println!("Pattern: {}", pattern);
    println!("Output: {}", output_path.display());

    // glob パターンでファイルを取得
    let files = glob_files(pattern)?;
    if files.is_empty() {
        eprintln!("No files matched pattern: {}", pattern);
        std::process::exit(1);
    }

    println!("Found {} files", files.len());

    let extractor = init_extractor();

    // TemplateSetを作成（係数数を取得）
    let sample_rate = 16000;
    let num_coeffs = 12;
    let mut set = TemplateSet::new(sample_rate, num_coeffs as u32);

    for (idx, file_path) in files.iter().enumerate() {
        println!(
            "[{}/{}] Processing: {}",
            idx + 1,
            files.len(),
            file_path.display()
        );

        // エラーが出たら次のファイルへ
        if let Err(e) = process_file(file_path, &extractor, &mut set) {
            eprintln!("  -> Error: {}", e);
            continue;
        }
    }

    if set.is_empty() {
        eprintln!("No templates were created");
        std::process::exit(1);
    }

    // ファイルに保存
    println!(
        "\nSaving {} templates to {}",
        set.len(),
        output_path.display()
    );
    set.write(&output_path)?;

    // ファイルサイズを表示
    if let Ok(metadata) = fs::metadata(&output_path) {
        println!("File size: {} bytes", metadata.len());
    }

    println!("Success!");
    Ok(())
}

fn process_file<RS, VD, PP, WF, SA, FE>(
    file_path: &Path,
    extractor: &FeatureExtractor<RS, VD, PP, WF, SA, FE>,
    set: &mut TemplateSet,
) -> Result<(), Box<dyn std::error::Error>>
where
    RS: Resampler,
    VD: VoiceActivityDetector,
    PP: Preprocessor,
    WF: WindowFunction,
    SA: SpectralAnalyzer,
    FE: SpectralFeatureExtractor,
{
    // WAVファイルを読み込んで特徴量抽出
    let wav_reader = WAV::from_path(file_path.to_str().unwrap())?;

    // MFCC抽出（内部でリサンプリング、VAD、特徴量抽出を実行）
    let extraction_result = extractor.extract_from_reader(&wav_reader)?;

    if extraction_result.num_frames == 0 {
        eprintln!("  -> Skipped (no voice activity detected)");
        return Ok(());
    }

    // ラベルを生成（ファイル名から）
    let label = file_path
        .file_stem()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown")
        .to_string();

    // テンプレート作成と追加
    let template = Template::new(
        label.clone(),
        extraction_result.num_frames as u32,
        extraction_result.num_coeffs as u32,
        extraction_result.feature_data,
    )?;

    set.add(template)?;

    println!(
        "  -> Added: {} ({} frames)",
        label, extraction_result.num_frames
    );

    Ok(())
}

/// glob パターンにマッチするファイル一覧を取得
fn glob_files(pattern: &str) -> Result<Vec<PathBuf>, Box<dyn std::error::Error>> {
    let mut files = Vec::new();

    // 簡易的なglob実装
    // パターン例: "samples/deborah_*.wav"
    if pattern.contains('*') {
        // ディレクトリとファイルパターンに分割
        if let Some(last_slash) = pattern.rfind('/') {
            let dir_part = &pattern[..last_slash];
            let file_part = &pattern[last_slash + 1..];

            if let Ok(entries) = fs::read_dir(dir_part) {
                for entry in entries {
                    if let Ok(entry) = entry {
                        let path = entry.path();
                        if let Some(file_name) = path.file_name() {
                            if let Some(name_str) = file_name.to_str() {
                                if simple_glob_match(name_str, file_part) {
                                    files.push(path);
                                }
                            }
                        }
                    }
                }
            }
        }
    } else {
        // ワイルドカードなし、直接ファイル指定
        let path = Path::new(pattern);
        if path.exists() {
            files.push(path.to_path_buf());
        }
    }

    // ファイルをソート
    files.sort();
    Ok(files)
}

/// 簡易的なglobマッチング
fn simple_glob_match(name: &str, pattern: &str) -> bool {
    if pattern == "*" {
        return true;
    }

    let pattern_parts: Vec<&str> = pattern.split('*').collect();
    if pattern_parts.len() == 1 {
        return name == pattern;
    }

    // パターンが * で始まる場合
    if pattern.starts_with('*') {
        let suffix = pattern_parts[pattern_parts.len() - 1];
        return name.ends_with(suffix);
    }

    // パターンが * で終わる場合
    if pattern.ends_with('*') {
        let prefix = pattern_parts[0];
        return name.starts_with(prefix);
    }

    // パターンが middle*end の場合
    if pattern_parts.len() == 2 {
        let prefix = pattern_parts[0];
        let suffix = pattern_parts[1];
        return name.starts_with(prefix) && name.ends_with(suffix);
    }

    false
}

fn print_usage(program: &str) {
    println!("Usage: {} <pattern> [-o output_file]", program);
    println!();
    println!("Create a TemplateSet from WAV files and save it as binary.");
    println!();
    println!("Arguments:");
    println!("  <pattern>      File pattern (glob-style, e.g. 'samples/deborah_*.wav')");
    println!("  -o <output>    Output file (default: mfcc.bin)");
    println!();
    println!("Examples:");
    println!("  {} samples/deborah_*.wav", program);
    println!("  {} 'samples/*.wav' -o templates.tmpl", program);
}
