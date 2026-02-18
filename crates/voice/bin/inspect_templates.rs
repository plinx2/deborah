//! テンプレートセットバイナリの内容を表示するツール
//!
//! テンプレートセットファイル（TMPL形式）を読み込んで、
//! メタデータとテンプレート一覧を表示します。
//!
//! 使用例:
//!   cargo run -p voice --bin inspect_templates -- mfcc.bin
//!   cargo run -p voice --bin inspect_templates -- templates.tmpl --verbose
//!   cargo run -p voice --bin inspect_templates -- templates.tmpl -l deborah

use std::path::Path;
use voice::TemplateSet;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();

    if args.len() < 2 {
        print_usage(&args[0]);
        std::process::exit(1);
    }

    let template_file = &args[1];
    let mut verbose = false;
    let mut filter_label: Option<String> = None;

    // オプションをパース
    for i in 2..args.len() {
        match args[i].as_str() {
            "-v" | "--verbose" => verbose = true,
            "-l" | "--label" if i + 1 < args.len() => {
                filter_label = Some(args[i + 1].clone());
            }
            _ => {}
        }
    }

    // テンプレートセットを読み込み
    let templates = TemplateSet::read(Path::new(template_file))?;

    // メタデータを表示
    println!("=== Template File: {} ===\n", template_file);
    println!("Metadata:");
    println!("  Sample rate: {} Hz", templates.sample_rate);
    println!("  MFCC coefficients: {}", templates.num_coeffs);
    println!("  Total templates: {}\n", templates.len());

    // テンプレートを表示
    let mut templates_to_show: Vec<_> = templates.templates.iter().collect();

    // ラベルでフィルタ
    if let Some(ref label) = filter_label {
        templates_to_show.retain(|t| t.label == *label);
        println!("Filtered by label: '{}'", label);
        println!("  Matching templates: {}\n", templates_to_show.len());
    }

    println!("Templates:");
    println!();

    if verbose {
        // 詳細出力
        println!(
            "{:<35} {:>10} {:>15} {:>15}",
            "Label", "Frames", "Data Size", "Duration"
        );
        println!("-{}", "-".repeat(74));

        for (idx, template) in templates_to_show.iter().enumerate() {
            let duration_sec = (template.frame_count() as f32 * 0.01).round();
            let data_size_kb = (template.data.len() * std::mem::size_of::<f32>()) as f32 / 1024.0;

            println!(
                "{:<35} {:>10} {:>12.2} KB {:>12.2} s",
                format!("[{}] {}", idx + 1, template.label),
                template.frame_count(),
                data_size_kb,
                duration_sec
            );
        }
    } else {
        // 通常出力
        println!("{:<35} {:>10} {:>15}", "Label", "Frames", "Duration");
        println!("-{}", "-".repeat(60));

        for (idx, template) in templates_to_show.iter().enumerate() {
            let duration_sec = (template.frame_count() as f32 * 0.01).round();

            println!(
                "{:<35} {:>10} {:>12.2} s",
                format!("[{}] {}", idx + 1, template.label),
                template.frame_count(),
                duration_sec
            );
        }
    }

    println!();

    // 統計情報を表示
    if !templates_to_show.is_empty() {
        let min_frames = templates_to_show
            .iter()
            .map(|t| t.frame_count())
            .min()
            .unwrap_or(0);
        let max_frames = templates_to_show
            .iter()
            .map(|t| t.frame_count())
            .max()
            .unwrap_or(0);
        let avg_frames = templates_to_show
            .iter()
            .map(|t| t.frame_count() as f32)
            .sum::<f32>()
            / templates_to_show.len() as f32;

        let total_data_size: usize = templates_to_show
            .iter()
            .map(|t| t.data.len() * std::mem::size_of::<f32>())
            .sum();
        let total_data_size_mb = total_data_size as f32 / (1024.0 * 1024.0);

        println!("Statistics:");
        println!("  Frame count:");
        println!(
            "    Min: {} frames ({:.2}s)",
            min_frames,
            min_frames as f32 * 0.01
        );
        println!(
            "    Max: {} frames ({:.2}s)",
            max_frames,
            max_frames as f32 * 0.01
        );
        println!(
            "    Avg: {:.1} frames ({:.2}s)",
            avg_frames,
            avg_frames * 0.01
        );
        println!();
        println!("  Data size: {:.2} MB", total_data_size_mb);
        println!(
            "    Per template: {:.2} KB avg",
            total_data_size as f32 / templates_to_show.len() as f32 / 1024.0
        );
    }

    // ラベル別のサマリ
    if !verbose && filter_label.is_none() && templates.len() > 1 {
        println!();
        println!("Label Summary:");

        let mut label_groups: std::collections::HashMap<String, usize> =
            std::collections::HashMap::new();
        for template in &templates.templates {
            *label_groups.entry(template.label.clone()).or_insert(0) += 1;
        }

        let mut sorted_labels: Vec<_> = label_groups.into_iter().collect();
        sorted_labels.sort_by_key(|a| a.0.clone());

        for (label, count) in sorted_labels {
            println!("  {}: {} template(s)", label, count);
        }
    }

    println!();
    Ok(())
}

fn print_usage(program: &str) {
    println!("Usage: {} <template_file> [options]", program);
    println!();
    println!("Display the contents of a template set binary file.");
    println!();
    println!("Arguments:");
    println!("  <template_file>   Template file to inspect (TMPL format)");
    println!();
    println!("Options:");
    println!("  -v, --verbose     Show detailed information (data size, etc)");
    println!("  -l, --label TEXT  Filter templates by label");
    println!();
    println!("Examples:");
    println!("  {} mfcc.bin", program);
    println!("  {} templates.tmpl --verbose", program);
    println!("  {} templates.tmpl --label deborah", program);
}
