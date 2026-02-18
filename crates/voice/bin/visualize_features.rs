use audio::Reader;
use audio::wav::WAV;
use plotters::prelude::*;
use std::env;
use voice::{
    FeatureExtractionSteps, MfccConfig, PCM16Mono, Resampler, RmsVoiceActivityDetector, VadConfig,
    VoiceActivityDetector, VoiceSegment, extract_steps, extract_steps_from_mono,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // コマンドライン引数からWAVファイルのパスを取得
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("使用方法: {} <wav_file_path>", args[0]);
        eprintln!("例: {} samples/deborah_0080.wav", args[0]);
        std::process::exit(1);
    }

    let wav_path = &args[1];
    println!("音声ファイルを読み込んでいます: {}", wav_path);

    // WAVファイルを読み込み
    let wav =
        WAV::from_path(wav_path).map_err(|e| format!("WAVファイルの読み込みエラー: {}", e))?;
    let format = wav
        .format()
        .map_err(|e| format!("フォーマット取得エラー: {}", e))?;

    println!("元のフォーマット:");
    println!("  サンプリングレート: {} Hz", format.sample_rate);
    println!("  ビット深度: {} bit", format.bits_per_sample);
    println!("  チャンネル数: {}", format.channels);

    // 正規化してリサンプリング
    let resampler = PCM16Mono::default();
    let pcm16 = resampler
        .resample_from_reader(&wav)
        .map_err(|e| format!("リサンプリングエラー: {}", e))?;
    let sample_rate = resampler.sample_rate();

    println!("\n正規化後 ({}Hz mono):", sample_rate);
    println!("  サンプル数: {}", pcm16.len());
    println!(
        "  再生時間: {:.2} 秒",
        pcm16.len() as f32 / sample_rate as f32
    );

    // MFCC設定
    let config = MfccConfig::for_sample_rate(sample_rate);
    println!("\nMFCC設定:");
    println!(
        "  フレーム長: {} サンプル ({:.1} ms)",
        config.frame_len,
        config.frame_len as f32 * 1000.0 / sample_rate as f32
    );
    println!(
        "  ホップ長: {} サンプル ({:.1} ms)",
        config.hop_len,
        config.hop_len as f32 * 1000.0 / sample_rate as f32
    );
    println!("  FFTサイズ: {}", config.n_fft);
    println!("  メルフィルタ数: {}", config.num_filters);
    println!("  MFCC係数数: {}", config.num_coeffs);

    // 特徴量抽出の各ステップを取得
    println!("\n特徴量抽出を実行しています...");
    let steps =
        extract_steps(&pcm16, 1, &config).map_err(|e| format!("特徴量抽出エラー: {}", e))?;

    // 出力ディレクトリを作成
    let output_dir = "charts";
    std::fs::create_dir_all(output_dir)?;
    println!("\nチャートを生成しています...");

    // 各ステップのチャートを生成
    plot_waveform(
        &steps.raw_samples,
        1,
        sample_rate,
        &format!("{}/01_raw_waveform.png", output_dir),
    )?;
    println!("  [1/7] 元の波形を出力しました");

    plot_mono_waveform(
        &steps.mono_samples,
        sample_rate,
        &format!("{}/02_mono_waveform.png", output_dir),
    )?;
    println!("  [2/7] モノラル変換後の波形を出力しました");

    plot_pre_emphasized(
        &steps.pre_emphasized,
        sample_rate,
        &format!("{}/03_pre_emphasized.png", output_dir),
    )?;
    println!("  [3/7] プリエンファシス適用後の波形を出力しました");

    plot_window(
        &steps.window,
        &format!("{}/04_window_function.png", output_dir),
    )?;
    println!("  [4/7] 窓関数（ハミング窓）を出力しました");

    plot_windowed_frame(
        &steps.windowed_frame,
        sample_rate,
        &format!("{}/05_windowed_frame.png", output_dir),
    )?;
    println!("  [5/7] 窓関数適用後のフレームを出力しました");

    plot_power_spectrum(
        &steps.power_spectrum,
        format.sample_rate,
        config.n_fft,
        &format!("{}/06_power_spectrum.png", output_dir),
    )?;
    println!("  [6/7] パワースペクトルを出力しました");

    plot_mel_filterbank_and_energies(
        &steps.mel_filters,
        &steps.mel_energies,
        format.sample_rate,
        config.n_fft,
        &format!("{}/07_mel_filterbank.png", output_dir),
    )?;
    println!("  [7/8] メルフィルタバンクとエネルギーを出力しました");

    plot_frame_amplitudes(
        &steps.frame_max_amplitudes,
        &steps.frame_rms,
        config.hop_len,
        format.sample_rate,
        &format!("{}/08_frame_amplitudes.png", output_dir),
    )?;
    println!("  [8/9] フレームごとの振幅を出力しました");

    // 有音区間検出
    let vad_detector = RmsVoiceActivityDetector::with_defaults();
    let vad_result = vad_detector.detect(
        &steps.mono_samples,
        format.sample_rate as f32,
        config.frame_len,
        config.hop_len,
    );

    plot_vad_result(
        &vad_result.rms_values,
        vad_result.segment.as_ref(),
        vad_detector.config(),
        config.hop_len,
        format.sample_rate,
        &format!("{}/09_vad_result.png", output_dir),
    )?;
    println!("  [9/9] 有音区間検出結果を出力しました");

    if vad_result.has_voice() {
        let segment = vad_result.segment.unwrap();
        let start_time =
            segment.start_frame as f32 * config.hop_len as f32 / format.sample_rate as f32;
        let end_time = segment.end_frame as f32 * config.hop_len as f32 / format.sample_rate as f32;
        println!("\n[有音区間検出]");
        println!(
            "  フレーム: {} ~ {} (長さ: {}フレーム)",
            segment.start_frame, segment.end_frame, vad_result.duration_frames
        );
        println!(
            "  時間: {:.3}秒 ~ {:.3}秒 (長さ: {:.3}秒)",
            start_time,
            end_time,
            vad_result.duration_ms / 1000.0
        );
        println!(
            "  RMS閾値: 開始={}, 終了={}",
            vad_detector.config().rms_threshold_start,
            vad_detector.config().rms_threshold_end
        );

        // VAD区間の音声データを切り出して特徴量抽出
        println!("\nVAD区間の特徴量を抽出しています...");

        if !vad_result.trimmed_audio.is_empty() {
            if let Ok(vad_steps) = extract_steps_from_mono(&vad_result.trimmed_audio, &config) {
                println!("  VAD区間のサンプル数: {}", vad_result.trimmed_audio.len());
                println!("  VAD区間のフレーム数: {}", vad_steps.frame_rms.len());

                // 比較チャートを生成
                plot_comparison(
                    &steps,
                    &vad_steps,
                    format.sample_rate as f32,
                    &config,
                    &format!("{}/10_vad_comparison.png", output_dir),
                )?;
                println!("  [10/10] VAD区間との比較チャートを出力しました");
            } else {
                println!("  注意: VAD区間が短すぎて特徴量を抽出できませんでした");
            }
        }
    } else {
        println!("\n[有音区間検出] 有音区間が検出されませんでした");
    }

    println!(
        "\n✓ すべてのチャートを {} ディレクトリに出力しました",
        output_dir
    );
    println!("\n各ステップの説明:");
    println!("1. 元の波形: WAVファイルから読み込んだ生のPCMデータ");
    println!("2. モノラル変換: ステレオの場合は平均化してモノラルに変換");
    println!("3. プリエンファシス: 高周波成分を強調（係数0.97）");
    println!("4. 窓関数: ハミング窓でフレームの境界をスムーズに");
    println!("5. 窓関数適用後: 最初のフレームに窓関数を適用");
    println!("6. パワースペクトル: FFTで周波数領域に変換し、パワーを計算");
    println!("7. メルフィルタバンク: 人間の聴覚特性に合わせたフィルタを適用");
    println!("8. フレームごとの振幅: 有音区間検出に使用できる振幅情報");
    println!("9. 有音区間検出: RMS閾値ベースで音声区間を自動検出");
    println!("10. VAD区間との比較: 全体とVAD区間の特徴量を比較");

    Ok(())
}

/// 元の波形をプロット（チャンネル別に分けて表示）
fn plot_waveform(
    samples: &[i16],
    channels: u32,
    sample_rate: u32,
    path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let max_samples = 10000; // 表示するサンプル数の上限
    let step = if samples.len() > max_samples {
        samples.len() / max_samples
    } else {
        1
    };

    let duration = samples.len() as f32 / channels as f32 / sample_rate as f32;

    // チャンネル数に応じて高さを調整
    let height = if channels == 1 { 400 } else { 300 * channels };
    let root = BitMapBackend::new(path, (1200, height)).into_drawing_area();
    root.fill(&WHITE)?;

    if channels == 1 {
        // モノラル: 1つのチャート
        let mut chart = ChartBuilder::on(&root)
            .caption("ステップ1: 元の波形（Raw Waveform）", ("sans-serif", 30))
            .margin(10)
            .x_label_area_size(40)
            .y_label_area_size(50)
            .build_cartesian_2d(0f32..duration, -32768f32..32767f32)?;

        chart
            .configure_mesh()
            .x_desc("Time (seconds)")
            .y_desc("Amplitude")
            .draw()?;

        let data: Vec<(f32, f32)> = samples
            .iter()
            .enumerate()
            .filter(|(i, _)| i % step == 0)
            .map(|(i, &s)| {
                let time = i as f32 / sample_rate as f32;
                (time, s as f32)
            })
            .collect();

        chart.draw_series(LineSeries::new(data, &BLUE))?;
    } else {
        // ステレオ以上: チャンネルごとに分割
        let areas = root.split_evenly((channels as usize, 1));
        let colors = [&RED, &BLUE, &GREEN, &MAGENTA];

        for ch in 0..channels as usize {
            let caption = if ch == 0 {
                "ステップ1: 元の波形（Raw Waveform）".to_string()
            } else {
                String::new()
            };

            let mut chart = ChartBuilder::on(&areas[ch])
                .caption(caption, ("sans-serif", 30))
                .margin(10)
                .x_label_area_size(40)
                .y_label_area_size(50)
                .build_cartesian_2d(0f32..duration, -32768f32..32767f32)?;

            chart
                .configure_mesh()
                .x_desc(if ch == channels as usize - 1 {
                    "Time (seconds)"
                } else {
                    ""
                })
                .y_desc(format!("Ch{} Amplitude", ch + 1))
                .draw()?;

            let data: Vec<(f32, f32)> = samples
                .iter()
                .enumerate()
                .filter(|(i, _)| {
                    // チャンネルフィルタ: インタリーブされたデータから特定のチャンネルを抽出
                    let is_channel = i % channels as usize == ch;
                    // ステップフィルタ: フレーム単位で間引き
                    let frame_index = i / channels as usize;
                    let is_step = frame_index % step == 0;
                    is_channel && is_step
                })
                .map(|(i, &s)| {
                    let frame_index = i / channels as usize;
                    let time = frame_index as f32 / sample_rate as f32;
                    (time, s as f32)
                })
                .collect();

            chart.draw_series(LineSeries::new(data, colors[ch % colors.len()]))?;
        }
    }

    root.present()?;
    Ok(())
}

/// モノラル変換後の波形をプロット
fn plot_mono_waveform(
    samples: &[f32],
    sample_rate: u32,
    path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let root = BitMapBackend::new(path, (1200, 400)).into_drawing_area();
    root.fill(&WHITE)?;

    let max_samples = 10000;
    let step = if samples.len() > max_samples {
        samples.len() / max_samples
    } else {
        1
    };

    let duration = samples.len() as f32 / sample_rate as f32;

    let mut chart = ChartBuilder::on(&root)
        .caption(
            "ステップ2: モノラル変換後（Mono, Normalized to [-1, 1]）",
            ("sans-serif", 30),
        )
        .margin(10)
        .x_label_area_size(40)
        .y_label_area_size(50)
        .build_cartesian_2d(0f32..duration, -1.0f32..1.0f32)?;

    chart
        .configure_mesh()
        .x_desc("Time (seconds)")
        .y_desc("Amplitude (normalized)")
        .draw()?;

    let data: Vec<(f32, f32)> = samples
        .iter()
        .enumerate()
        .filter(|(i, _)| i % step == 0)
        .map(|(i, &s)| {
            let time = i as f32 / sample_rate as f32;
            (time, s)
        })
        .collect();

    chart.draw_series(LineSeries::new(data, &BLUE))?;

    root.present()?;
    Ok(())
}

/// プリエンファシス適用後の波形をプロット
fn plot_pre_emphasized(
    samples: &[f32],
    sample_rate: u32,
    path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let root = BitMapBackend::new(path, (1200, 400)).into_drawing_area();
    root.fill(&WHITE)?;

    let max_samples = 10000;
    let step = if samples.len() > max_samples {
        samples.len() / max_samples
    } else {
        1
    };

    let duration = samples.len() as f32 / sample_rate as f32;

    // y軸の範囲を計算
    let min_val = samples
        .iter()
        .step_by(step)
        .cloned()
        .fold(f32::INFINITY, f32::min);
    let max_val = samples
        .iter()
        .step_by(step)
        .cloned()
        .fold(f32::NEG_INFINITY, f32::max);
    let margin = (max_val - min_val) * 0.1;

    let mut chart = ChartBuilder::on(&root)
        .caption(
            "ステップ3: プリエンファシス適用後（Pre-emphasis, α=0.97）",
            ("sans-serif", 30),
        )
        .margin(10)
        .x_label_area_size(40)
        .y_label_area_size(50)
        .build_cartesian_2d(0f32..duration, (min_val - margin)..(max_val + margin))?;

    chart
        .configure_mesh()
        .x_desc("Time (seconds)")
        .y_desc("Amplitude")
        .draw()?;

    let data: Vec<(f32, f32)> = samples
        .iter()
        .enumerate()
        .filter(|(i, _)| i % step == 0)
        .map(|(i, &s)| {
            let time = i as f32 / sample_rate as f32;
            (time, s)
        })
        .collect();

    chart.draw_series(LineSeries::new(data, &RED))?;

    root.present()?;
    Ok(())
}

/// 窓関数をプロット
fn plot_window(window: &[f32], path: &str) -> Result<(), Box<dyn std::error::Error>> {
    let root = BitMapBackend::new(path, (1200, 400)).into_drawing_area();
    root.fill(&WHITE)?;

    let mut chart = ChartBuilder::on(&root)
        .caption("ステップ4: 窓関数（Hamming Window）", ("sans-serif", 30))
        .margin(10)
        .x_label_area_size(40)
        .y_label_area_size(50)
        .build_cartesian_2d(0..window.len(), 0f32..1.0f32)?;

    chart
        .configure_mesh()
        .x_desc("Sample Index")
        .y_desc("Window Value")
        .draw()?;

    let data: Vec<(usize, f32)> = window.iter().enumerate().map(|(i, &w)| (i, w)).collect();

    chart.draw_series(LineSeries::new(data, &GREEN))?;

    root.present()?;
    Ok(())
}

/// 窓関数適用後のフレームをプロット
fn plot_windowed_frame(
    frame: &[f32],
    sample_rate: u32,
    path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let root = BitMapBackend::new(path, (1200, 400)).into_drawing_area();
    root.fill(&WHITE)?;

    let duration_ms = frame.len() as f32 / sample_rate as f32 * 1000.0;

    // y軸の範囲を計算
    let min_val = frame.iter().cloned().fold(f32::INFINITY, f32::min);
    let max_val = frame.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
    let margin = (max_val - min_val) * 0.1;

    let mut chart = ChartBuilder::on(&root)
        .caption(
            "ステップ5: 窓関数適用後の最初のフレーム",
            ("sans-serif", 30),
        )
        .margin(10)
        .x_label_area_size(40)
        .y_label_area_size(50)
        .build_cartesian_2d(0f32..duration_ms, (min_val - margin)..(max_val + margin))?;

    chart
        .configure_mesh()
        .x_desc("Time (milliseconds)")
        .y_desc("Amplitude")
        .draw()?;

    let data: Vec<(f32, f32)> = frame
        .iter()
        .enumerate()
        .map(|(i, &s)| {
            let time = i as f32 / sample_rate as f32 * 1000.0;
            (time, s)
        })
        .collect();

    chart.draw_series(LineSeries::new(data, &MAGENTA))?;

    root.present()?;
    Ok(())
}

/// パワースペクトルをプロット
fn plot_power_spectrum(
    spectrum: &[f32],
    sample_rate: u32,
    n_fft: usize,
    path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let root = BitMapBackend::new(path, (1200, 400)).into_drawing_area();
    root.fill(&WHITE)?;

    let max_freq = sample_rate as f32 / 2.0;

    // dB スケールに変換
    let spectrum_db: Vec<f32> = spectrum
        .iter()
        .map(|&p| 10.0 * (p.max(1e-10)).log10())
        .collect();

    let min_db = spectrum_db.iter().cloned().fold(f32::INFINITY, f32::min);
    let max_db = spectrum_db
        .iter()
        .cloned()
        .fold(f32::NEG_INFINITY, f32::max);

    let mut chart = ChartBuilder::on(&root)
        .caption(
            "ステップ6: パワースペクトル（Power Spectrum）",
            ("sans-serif", 30),
        )
        .margin(10)
        .x_label_area_size(40)
        .y_label_area_size(50)
        .build_cartesian_2d(0f32..max_freq, (min_db - 5.0)..(max_db + 5.0))?;

    chart
        .configure_mesh()
        .x_desc("Frequency (Hz)")
        .y_desc("Power (dB)")
        .draw()?;

    let data: Vec<(f32, f32)> = spectrum_db
        .iter()
        .enumerate()
        .map(|(i, &db)| {
            let freq = i as f32 * sample_rate as f32 / n_fft as f32;
            (freq, db)
        })
        .collect();

    chart.draw_series(LineSeries::new(data, &CYAN))?;

    root.present()?;
    Ok(())
}

/// メルフィルタバンクとエネルギーをプロット
fn plot_mel_filterbank_and_energies(
    filters: &[Vec<f32>],
    energies: &[f32],
    sample_rate: u32,
    n_fft: usize,
    path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let root = BitMapBackend::new(path, (1200, 800)).into_drawing_area();
    root.fill(&WHITE)?;

    let (upper, lower) = root.split_vertically(400);

    // 上部: メルフィルタバンク
    {
        let max_freq = sample_rate as f32 / 2.0;

        let mut chart = ChartBuilder::on(&upper)
            .caption(
                "ステップ7a: メルフィルタバンク（Mel Filterbank）",
                ("sans-serif", 30),
            )
            .margin(10)
            .x_label_area_size(40)
            .y_label_area_size(50)
            .build_cartesian_2d(0f32..max_freq, 0f32..1.0f32)?;

        chart
            .configure_mesh()
            .x_desc("Frequency (Hz)")
            .y_desc("Filter Weight")
            .draw()?;

        // 最初の10個のフィルタのみを表示（多すぎると見づらいため）
        let num_to_plot = filters.len().min(10);
        for (m, filter) in filters.iter().take(num_to_plot).enumerate() {
            let data: Vec<(f32, f32)> = filter
                .iter()
                .enumerate()
                .filter(|(_, w)| **w > 0.0)
                .map(|(k, w)| {
                    let freq = k as f32 * sample_rate as f32 / n_fft as f32;
                    (freq, *w)
                })
                .collect();

            let color = Palette99::pick(m);
            chart.draw_series(LineSeries::new(data, &color))?;
        }

        upper.present()?;
    }

    // 下部: メルエネルギー
    {
        let mut chart = ChartBuilder::on(&lower)
            .caption(
                "ステップ7b: メルフィルタバンクのエネルギー（log scale）",
                ("sans-serif", 30),
            )
            .margin(10)
            .x_label_area_size(40)
            .y_label_area_size(50)
            .build_cartesian_2d(
                0..energies.len(),
                energies.iter().cloned().fold(f32::INFINITY, f32::min) - 0.5
                    ..energies.iter().cloned().fold(f32::NEG_INFINITY, f32::max) + 0.5,
            )?;

        chart
            .configure_mesh()
            .x_desc("Mel Filter Index")
            .y_desc("Log Energy")
            .draw()?;

        let data: Vec<(usize, f32)> = energies.iter().enumerate().map(|(i, &e)| (i, e)).collect();

        chart.draw_series(LineSeries::new(data.clone(), &BLUE))?;
        chart.draw_series(
            data.iter()
                .map(|&(x, y)| Circle::new((x, y), 3, BLUE.filled())),
        )?;

        lower.present()?;
    }

    Ok(())
}

/// フレームごとの振幅（最大値とRMS）をプロット
fn plot_frame_amplitudes(
    max_amplitudes: &[f32],
    rms_values: &[f32],
    hop_len: usize,
    sample_rate: u32,
    path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let root = BitMapBackend::new(path, (1200, 800)).into_drawing_area();
    root.fill(&WHITE)?;

    let (upper, lower) = root.split_vertically(400);

    // 上部: 最大振幅
    {
        let duration = max_amplitudes.len() as f32 * hop_len as f32 / sample_rate as f32;

        let max_val = max_amplitudes
            .iter()
            .cloned()
            .fold(f32::NEG_INFINITY, f32::max);
        let y_max = (max_val * 1.1).max(0.1);

        let mut chart = ChartBuilder::on(&upper)
            .caption(
                "ステップ8a: フレームごとの最大振幅（Max Amplitude per Frame）",
                ("sans-serif", 30),
            )
            .margin(10)
            .x_label_area_size(40)
            .y_label_area_size(50)
            .build_cartesian_2d(0f32..duration, 0f32..y_max)?;

        chart
            .configure_mesh()
            .x_desc("Time (seconds)")
            .y_desc("Max Amplitude")
            .draw()?;

        let data: Vec<(f32, f32)> = max_amplitudes
            .iter()
            .enumerate()
            .map(|(i, &amp)| {
                let time = i as f32 * hop_len as f32 / sample_rate as f32;
                (time, amp)
            })
            .collect();

        chart.draw_series(LineSeries::new(data.clone(), &RED))?;
        chart.draw_series(AreaSeries::new(
            data.iter().cloned(),
            0.0,
            RED.mix(0.3).filled(),
        ))?;

        upper.present()?;
    }

    // 下部: RMS
    {
        let duration = rms_values.len() as f32 * hop_len as f32 / sample_rate as f32;

        let max_val = rms_values.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
        let y_max = (max_val * 1.1).max(0.1);

        let mut chart = ChartBuilder::on(&lower)
            .caption(
                "ステップ8b: フレームごとのRMS（Root Mean Square）",
                ("sans-serif", 30),
            )
            .margin(10)
            .x_label_area_size(40)
            .y_label_area_size(50)
            .build_cartesian_2d(0f32..duration, 0f32..y_max)?;

        chart
            .configure_mesh()
            .x_desc("Time (seconds)")
            .y_desc("RMS")
            .draw()?;

        let data: Vec<(f32, f32)> = rms_values
            .iter()
            .enumerate()
            .map(|(i, &rms)| {
                let time = i as f32 * hop_len as f32 / sample_rate as f32;
                (time, rms)
            })
            .collect();

        chart.draw_series(LineSeries::new(data.clone(), &BLUE))?;
        chart.draw_series(AreaSeries::new(
            data.iter().cloned(),
            0.0,
            BLUE.mix(0.3).filled(),
        ))?;

        lower.present()?;
    }

    Ok(())
}

/// 有音区間検出結果をプロット
fn plot_vad_result(
    rms_values: &[f32],
    voice_segment: Option<&VoiceSegment>,
    vad_config: &VadConfig,
    hop_len: usize,
    sample_rate: u32,
    path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let root = BitMapBackend::new(path, (1200, 500)).into_drawing_area();
    root.fill(&WHITE)?;

    let duration = rms_values.len() as f32 * hop_len as f32 / sample_rate as f32;

    let max_val = rms_values.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
    let y_max = (max_val * 1.2).max(0.1);

    let mut chart = ChartBuilder::on(&root)
        .caption(
            "ステップ9: 有音区間検出（Voice Activity Detection）",
            ("sans-serif", 30),
        )
        .margin(10)
        .x_label_area_size(40)
        .y_label_area_size(60)
        .build_cartesian_2d(0f32..duration, 0f32..y_max)?;

    chart
        .configure_mesh()
        .x_desc("Time (seconds)")
        .y_desc("RMS")
        .draw()?;

    // RMSをプロット
    let rms_data: Vec<(f32, f32)> = rms_values
        .iter()
        .enumerate()
        .map(|(i, &rms)| {
            let time = i as f32 * hop_len as f32 / sample_rate as f32;
            (time, rms)
        })
        .collect();

    chart
        .draw_series(LineSeries::new(rms_data.clone(), &BLUE))?
        .label("RMS")
        .legend(|(x, y)| PathElement::new(vec![(x, y), (x + 20, y)], &BLUE));

    // 開始閾値のライン
    chart
        .draw_series(LineSeries::new(
            vec![
                (0.0, vad_config.rms_threshold_start),
                (duration, vad_config.rms_threshold_start),
            ],
            &RED.mix(0.5),
        ))?
        .label(format!(
            "Start Threshold: {:.3}",
            vad_config.rms_threshold_start
        ))
        .legend(|(x, y)| PathElement::new(vec![(x, y), (x + 20, y)], &RED.mix(0.5)));

    // 終了閾値のライン（異なる場合のみ）
    if (vad_config.rms_threshold_start - vad_config.rms_threshold_end).abs() > 0.001 {
        chart
            .draw_series(LineSeries::new(
                vec![
                    (0.0, vad_config.rms_threshold_end),
                    (duration, vad_config.rms_threshold_end),
                ],
                &MAGENTA.mix(0.5),
            ))?
            .label(format!(
                "End Threshold: {:.3}",
                vad_config.rms_threshold_end
            ))
            .legend(|(x, y)| PathElement::new(vec![(x, y), (x + 20, y)], &MAGENTA.mix(0.5)));
    }

    // 検出された有音区間をハイライト
    if let Some(segment) = voice_segment {
        let start_time = segment.start_frame as f32 * hop_len as f32 / sample_rate as f32;
        let end_time = segment.end_frame as f32 * hop_len as f32 / sample_rate as f32;

        // 有音区間を緑色で塗りつぶし
        chart
            .draw_series(std::iter::once(Rectangle::new(
                [(start_time, 0.0), (end_time, y_max)],
                GREEN.mix(0.2).filled(),
            )))?
            .label("Voice Segment")
            .legend(|(x, y)| Rectangle::new([(x, y), (x + 20, y + 10)], GREEN.mix(0.2).filled()));

        // 区間の境界線
        chart.draw_series(LineSeries::new(
            vec![(start_time, 0.0), (start_time, y_max)],
            &GREEN,
        ))?;
        chart.draw_series(LineSeries::new(
            vec![(end_time, 0.0), (end_time, y_max)],
            &GREEN,
        ))?;
    }

    chart
        .configure_series_labels()
        .background_style(&WHITE.mix(0.9))
        .border_style(&BLACK)
        .draw()?;

    root.present()?;
    Ok(())
}

/// ステップ10: VAD切り出し前後の比較チャート
fn plot_comparison(
    full_steps: &FeatureExtractionSteps,
    vad_steps: &FeatureExtractionSteps,
    _sample_rate: f32,
    config: &MfccConfig,
    output_path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let root = BitMapBackend::new(output_path, (1200, 1600)).into_drawing_area();
    root.fill(&WHITE)?;

    let areas = root.split_evenly((4, 1));

    // パネル1: Pre-emphasis waveform comparison (最初の10フレーム分)
    {
        let area = &areas[0];
        let samples_to_show = (config.frame_len * 10).min(full_steps.pre_emphasized.len());

        let full_slice = &full_steps.pre_emphasized[..samples_to_show];
        let vad_slice =
            &vad_steps.pre_emphasized[..(samples_to_show.min(vad_steps.pre_emphasized.len()))];

        let y_max = full_slice
            .iter()
            .chain(vad_slice.iter())
            .map(|&v: &f32| v.abs())
            .fold(0.0f32, f32::max)
            .max(0.01);

        let mut chart = ChartBuilder::on(&area)
            .caption("Pre-emphasized Waveform Comparison", ("sans-serif", 30))
            .margin(15)
            .x_label_area_size(40)
            .y_label_area_size(60)
            .build_cartesian_2d(0..samples_to_show, -y_max..y_max)?;

        chart
            .configure_mesh()
            .x_desc("Sample")
            .y_desc("Amplitude")
            .draw()?;

        // 元の音声（青色）
        chart
            .draw_series(LineSeries::new(
                full_slice.iter().enumerate().map(|(i, &v)| (i, v)),
                &BLUE,
            ))?
            .label("Full Audio")
            .legend(|(x, y)| PathElement::new(vec![(x, y), (x + 20, y)], &BLUE));

        // VAD切り出し音声（オレンジ色）
        chart
            .draw_series(LineSeries::new(
                vad_slice.iter().enumerate().map(|(i, &v)| (i, v)),
                &RGBColor(255, 140, 0),
            ))?
            .label("VAD Trimmed")
            .legend(|(x, y)| PathElement::new(vec![(x, y), (x + 20, y)], &RGBColor(255, 140, 0)));

        chart
            .configure_series_labels()
            .background_style(&WHITE.mix(0.9))
            .border_style(&BLACK)
            .draw()?;
    }

    // パネル2: Power spectrum comparison (最初のフレーム)
    {
        let area = &areas[1];
        let spectrum_size = config.n_fft / 2;

        let full_spectrum =
            &full_steps.power_spectrum[..spectrum_size.min(full_steps.power_spectrum.len())];
        let vad_spectrum =
            &vad_steps.power_spectrum[..spectrum_size.min(vad_steps.power_spectrum.len())];

        let y_max = full_spectrum
            .iter()
            .chain(vad_spectrum.iter())
            .map(|&v| v)
            .fold(0.0f32, f32::max)
            .max(0.01);

        let mut chart = ChartBuilder::on(&area)
            .caption(
                "Power Spectrum Comparison (First Frame)",
                ("sans-serif", 30),
            )
            .margin(15)
            .x_label_area_size(40)
            .y_label_area_size(60)
            .build_cartesian_2d(0..spectrum_size, 0.0..y_max)?;

        chart
            .configure_mesh()
            .x_desc("Frequency Bin")
            .y_desc("Power")
            .draw()?;

        // 元の音声（青色）
        chart
            .draw_series(LineSeries::new(
                full_spectrum.iter().enumerate().map(|(i, &v)| (i, v)),
                &BLUE,
            ))?
            .label("Full Audio")
            .legend(|(x, y)| PathElement::new(vec![(x, y), (x + 20, y)], &BLUE));

        // VAD切り出し音声（オレンジ色）
        chart
            .draw_series(LineSeries::new(
                vad_spectrum.iter().enumerate().map(|(i, &v)| (i, v)),
                &RGBColor(255, 140, 0),
            ))?
            .label("VAD Trimmed")
            .legend(|(x, y)| PathElement::new(vec![(x, y), (x + 20, y)], &RGBColor(255, 140, 0)));

        chart
            .configure_series_labels()
            .background_style(&WHITE.mix(0.9))
            .border_style(&BLACK)
            .draw()?;
    }

    // パネル3: Mel energies comparison (最初のフレーム)
    {
        let area = &areas[2];
        let num_filters = config.num_filters;

        let full_mel = &full_steps.mel_energies[..num_filters.min(full_steps.mel_energies.len())];
        let vad_mel = &vad_steps.mel_energies[..num_filters.min(vad_steps.mel_energies.len())];

        let y_max = full_mel
            .iter()
            .chain(vad_mel.iter())
            .map(|&v| v)
            .fold(0.0f32, f32::max)
            .max(0.01);

        let mut chart = ChartBuilder::on(&area)
            .caption(
                "Mel Filter Energies Comparison (First Frame)",
                ("sans-serif", 30),
            )
            .margin(15)
            .x_label_area_size(40)
            .y_label_area_size(60)
            .build_cartesian_2d(0..num_filters, 0.0..y_max)?;

        chart
            .configure_mesh()
            .x_desc("Mel Filter Index")
            .y_desc("Energy")
            .draw()?;

        // 元の音声（青色、棒グラフ）
        chart
            .draw_series(
                full_mel
                    .iter()
                    .enumerate()
                    .map(|(i, &v)| Rectangle::new([(i, 0.0), (i, v)], BLUE.mix(0.5).filled())),
            )?
            .label("Full Audio")
            .legend(|(x, y)| Rectangle::new([(x, y), (x + 20, y + 10)], BLUE.mix(0.5).filled()));

        // VAD切り出し音声（オレンジ色、棒グラフ）
        chart
            .draw_series(vad_mel.iter().enumerate().map(|(i, &v)| {
                Rectangle::new([(i, 0.0), (i, v)], RGBColor(255, 140, 0).mix(0.5).filled())
            }))?
            .label("VAD Trimmed")
            .legend(|(x, y)| {
                Rectangle::new(
                    [(x, y), (x + 20, y + 10)],
                    RGBColor(255, 140, 0).mix(0.5).filled(),
                )
            });

        chart
            .configure_series_labels()
            .background_style(&WHITE.mix(0.9))
            .border_style(&BLACK)
            .draw()?;
    }

    // パネル4: Frame RMS comparison
    {
        let area = &areas[3];
        let full_num_frames = full_steps.frame_rms.len();
        let vad_num_frames = vad_steps.frame_rms.len();

        let y_max = full_steps
            .frame_rms
            .iter()
            .chain(vad_steps.frame_rms.iter())
            .map(|&v| v)
            .fold(0.0f32, f32::max)
            .max(0.01);

        let mut chart = ChartBuilder::on(&area)
            .caption("Frame RMS Comparison", ("sans-serif", 30))
            .margin(15)
            .x_label_area_size(40)
            .y_label_area_size(60)
            .build_cartesian_2d(0..full_num_frames.max(vad_num_frames), 0.0..y_max)?;

        chart
            .configure_mesh()
            .x_desc("Frame Index")
            .y_desc("RMS")
            .draw()?;

        // 元の音声（青色）
        chart
            .draw_series(LineSeries::new(
                full_steps
                    .frame_rms
                    .iter()
                    .enumerate()
                    .map(|(i, &v)| (i, v)),
                &BLUE,
            ))?
            .label("Full Audio")
            .legend(|(x, y)| PathElement::new(vec![(x, y), (x + 20, y)], &BLUE));

        // VAD切り出し音声（オレンジ色）
        chart
            .draw_series(LineSeries::new(
                vad_steps.frame_rms.iter().enumerate().map(|(i, &v)| (i, v)),
                &RGBColor(255, 140, 0),
            ))?
            .label("VAD Trimmed")
            .legend(|(x, y)| PathElement::new(vec![(x, y), (x + 20, y)], &RGBColor(255, 140, 0)));

        chart
            .configure_series_labels()
            .background_style(&WHITE.mix(0.9))
            .border_style(&BLACK)
            .draw()?;
    }

    root.present()?;
    Ok(())
}
