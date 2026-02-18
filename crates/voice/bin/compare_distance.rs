//! DTW距離の計算ツール
//!
//! 指定された音声ファイルのMFCC特徴量に対して、
//! テンプレートセット内の各テンプレートとのDTW距離を計算・表示します。
//!
//! 使用例:
//!   cargo run -p voice --bin compare_distance -- samples/deborah_0001.wav -t mfcc.bin
//!   cargo run -p voice --bin compare_distance -- test_audio.wav -t templates.tmpl

use audio::{Reader, wav::WAV};
use std::path::Path;
use voice::{TemplateSet, dtw_distance, init_extractor};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();

    if args.len() < 2 {
        print_usage(&args[0]);
        std::process::exit(1);
    }

    let audio_file = &args[1];
    let mut template_file = "mfcc.bin".to_string();

    // -t オプションをパース
    for i in 2..args.len() {
        if args[i] == "-t" && i + 1 < args.len() {
            template_file = args[i + 1].clone();
            break;
        }
    }

    println!("Audio file: {}", audio_file);
    println!("Template file: {}", template_file);
    println!();

    // テンプレートセットを読み込み
    let templates = TemplateSet::read(Path::new(&template_file))?;
    if templates.is_empty() {
        eprintln!("No templates in {}", template_file);
        std::process::exit(1);
    }

    println!("Loaded {} templates", templates.len());
    println!("  Sample rate: {} Hz", templates.sample_rate);
    println!("  MFCC coefficients: {}", templates.num_coeffs);
    println!();

    // 音声ファイルを読み込み
    let wav = WAV::from_path(audio_file)?;
    let format = wav.format()?;

    println!("Audio file info:");
    println!("  Sample rate: {} Hz", format.sample_rate);
    println!("  Channels: {}", format.channels);
    println!();

    // 特徴量抽出器を初期化
    let extractor = init_extractor();

    println!("Extracting MFCC features...");
    let result = extractor.extract_from_reader(&wav)?;

    if result.num_frames == 0 {
        eprintln!("No frames extracted from audio (no voice activity detected)");
        std::process::exit(1);
    }

    println!("  Frames: {}", result.num_frames);
    println!("  Coefficients: {}", result.num_coeffs);
    println!("  Duration: {:.2}s", result.num_frames as f32 * 0.01);
    println!();

    // 各テンプレートとのDTW距離を計算
    println!("DTW Distance Calculation:");
    println!("{:<40} {:>15} {:>15}", "Template", "Distance", "Normalized");
    println!("{}", "-".repeat(70));

    let mut distances: Vec<_> = templates
        .templates
        .iter()
        .map(|template| {
            let dist = dtw_distance(
                &result.feature_data,
                result.num_frames,
                &template.data,
                template.frame_count(),
                result.num_coeffs,
            );

            // 正規化距離も計算（フレーム数の差を考慮）
            let normalized = dist / ((result.num_frames + template.frame_count()) as f32);

            (template.label.clone(), dist, normalized)
        })
        .collect();

    // 距離でソート
    distances.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());

    for (label, dist, normalized) in &distances {
        println!("{:<40} {:>15.4} {:>15.6}", label, dist, normalized);
    }

    println!();
    println!("Summary:");
    if let Some((min_label, min_dist, min_norm)) = distances.first() {
        println!(
            "  Closest: {} ({:.4} / {:.6})",
            min_label, min_dist, min_norm
        );
    }
    if let Some((max_label, max_dist, _)) = distances.last() {
        println!("  Farthest: {} ({:.4})", max_label, max_dist);
    }

    // ラベル別の統計
    println!();
    println!("Statistics by Label:");

    let mut label_groups: std::collections::HashMap<String, Vec<f32>> =
        std::collections::HashMap::new();
    for (label, dist, _) in &distances {
        label_groups
            .entry(label.clone())
            .or_insert_with(Vec::new)
            .push(*dist);
    }

    let mut label_stats: Vec<_> = label_groups.into_iter().collect();
    label_stats.sort_by_key(|a| a.0.clone());

    for (label, dists) in label_stats {
        let min = dists.iter().copied().fold(f32::INFINITY, f32::min);
        let max = dists.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let avg = dists.iter().sum::<f32>() / dists.len() as f32;

        println!("  {} ({} templates):", label, dists.len());
        println!("    Min: {:.4}, Max: {:.4}, Avg: {:.4}", min, max, avg);
    }

    println!();
    println!("Done!");
    Ok(())
}

fn print_usage(program: &str) {
    println!("Usage: {} <audio_file> -t <template_file>", program);
    println!();
    println!("Calculate DTW distance between audio and templates.");
    println!();
    println!("Arguments:");
    println!("  <audio_file>   WAV file to analyze");
    println!("  -t <template>  Template file (default: mfcc.bin)");
    println!();
    println!("Examples:");
    println!("  {} samples/deborah_0001.wav -t mfcc.bin", program);
    println!("  {} test.wav -t templates.tmpl", program);
}
