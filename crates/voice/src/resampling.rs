use audio::{Format, Reader};

pub const DEFAULT_SAMPLING_RATE: u32 = 16_000;

pub trait Resampler {
    fn sample_rate(&self) -> u32;

    /// 任意のビット深度と形式の生のバイト列を、16000Hz モノラル i16 に変換
    fn resample(&self, input_data: &[u8], input_format: &Format) -> Result<Vec<i16>, String>;

    /// 任意のビット深度と形式の生のバイト列を、16000Hz モノラル 16-bit PCM を -1.0 〜 1.0 の範囲の f32 に変換
    fn normalize(&self, input_data: &[u8], input_format: &Format) -> Result<Vec<f32>, String>;

    /// Reader から直接リサンプリングするユーティリティ関数
    fn resample_from_reader(&self, reader: &impl Reader) -> Result<Vec<i16>, String>;

    /// Reader から直接正規化するユーティリティ関数
    fn normalize_from_reader(&self, reader: &impl Reader) -> Result<Vec<f32>, String>;
}

pub struct PCM16Mono {
    sample_rate: u32,
}

impl Default for PCM16Mono {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLING_RATE)
    }
}

impl PCM16Mono {
    pub fn new(sample_rate: u32) -> Self {
        Self { sample_rate }
    }
}

impl Resampler for PCM16Mono {
    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// 任意のビット深度と形式の生のバイト列を、16000Hz モノラル i16 に変換
    ///
    /// # 引数
    /// - `input`: 生のオーディオバイト列
    /// - `format`: オーディオフォーマット
    ///
    /// # 戻り値
    /// 16000Hz モノラル i16 に正規化されたPCMデータ
    ///
    /// # エラー
    /// 非対応のビット深度の場合はエラーを返す
    fn resample(&self, input_data: &[u8], input_format: &Format) -> Result<Vec<i16>, String> {
        if input_data.is_empty() {
            return Ok(Vec::new());
        }

        // ステップ1: ビット深度に応じて i16 に変換
        let pcm16 = match input_format.bits_per_sample {
            8 => {
                // 8-bit unsigned → i16
                bytes::u8_to_i16(input_data)
            }
            16 => {
                // 16-bit signed (既存のコード)
                bytes::bytes_to_i16(input_data)
            }
            24 => {
                // 24-bit signed → i16
                if input_data.len() % 3 != 0 {
                    return Err("24-bit PCM data length must be multiple of 3".to_string());
                }
                bytes::i24_to_i16(input_data)
            }
            _ => {
                return Err(format!(
                    "Unsupported bit depth: {} (supported: 8, 16, 24)",
                    input_format.bits_per_sample
                ));
            }
        };

        // ステップ2: チャンネル数とサンプリングレートを正規化
        let normalized = to_normalized_format(&pcm16, input_format, self.sample_rate);

        Ok(normalized)
    }

    /// 任意のビット深度と形式の生のバイト列を、16000Hz モノラル 16-bit PCM を -1.0 〜 1.0 の範囲の f32 に変換
    fn normalize(&self, input_data: &[u8], input_format: &Format) -> Result<Vec<f32>, String> {
        let pcm16 = self.resample(input_data, input_format)?;
        // i16 を -1.0 〜 1.0 の範囲の f32 に変換
        Ok(pcm16.iter().map(|&s| s as f32 / i16::MAX as f32).collect())
    }

    /// Reader から直接リサンプリングするユーティリティ関数
    fn resample_from_reader(&self, reader: &impl Reader) -> Result<Vec<i16>, String> {
        let format = reader.format()?;
        let data = reader.read()?;
        self.resample(&data, &format)
    }

    /// Reader から直接正規化するユーティリティ関数
    fn normalize_from_reader(&self, reader: &impl Reader) -> Result<Vec<f32>, String> {
        let pcm16 = self.resample_from_reader(reader)?;
        Ok(pcm16.iter().map(|&s| s as f32 / i16::MAX as f32).collect())
    }
}

/// 線形補間によるリサンプリング
///
/// # 引数
/// - `input`: 入力PCMデータ (i16)
/// - `input_sample_rate`: 入力のサンプリングレート (Hz)
/// - `output_sample_rate`: 出力のサンプリングレート (Hz)
///
/// # 戻り値
/// リサンプリング後のPCMデータ
///
/// # 例
/// ```ignore
/// let resampled = resample_pcm16(&pcm_data, 44100, SAMPLING_RATE);
/// ```
fn resample_pcm16(input: &[i16], input_sample_rate: u32, output_sample_rate: u32) -> Vec<i16> {
    if input_sample_rate == output_sample_rate {
        return input.to_vec();
    }

    if input.is_empty() {
        return Vec::new();
    }

    let ratio = input_sample_rate as f32 / output_sample_rate as f32;
    let output_len = ((input.len() as f32) / ratio).ceil() as usize;
    let mut output = Vec::with_capacity(output_len);

    // 線形補間によるリサンプリング
    for i in 0..output_len {
        let input_pos = i as f32 * ratio;
        let idx = input_pos.floor() as usize;
        let frac = input_pos - (idx as f32);

        if idx + 1 < input.len() {
            let y0 = input[idx] as f32;
            let y1 = input[idx + 1] as f32;
            let interpolated = y0 * (1.0 - frac) + y1 * frac;
            output.push(interpolated.round() as i16);
        } else if idx < input.len() {
            output.push(input[idx]);
        }
    }

    output
}

/// PCMデータをモノラルに変換（複数チャンネルを平均）
///
/// # 引数
/// - `input`: 入力PCMデータ (i16)
/// - `channels`: チャンネル数
///
/// # 戻り値
/// モノラル化されたPCMデータ
fn to_mono_pcm16(input: &[i16], channels: u32) -> Vec<i16> {
    if channels <= 1 {
        return input.to_vec();
    }

    let channels = channels as usize;
    let frame_count = input.len() / channels;
    let mut output = Vec::with_capacity(frame_count);

    for frame_idx in 0..frame_count {
        let mut sum: i32 = 0;
        for ch in 0..channels {
            sum += input[frame_idx * channels + ch] as i32;
        }
        let avg = (sum / channels as i32) as i16;
        output.push(avg);
    }

    output
}

/// 推奨フォーマット（16000Hz モノラル）に正規化
///
/// # 引数
/// - `input`: 入力PCMデータ (i16)
/// - `format`: 入力フォーマット
///
/// # 戻り値
/// 16000Hz モノラルに正規化されたPCMデータ
///
/// # 例
/// ```ignore
/// let normalized = self.to_normalized_format(&pcm_data, &format);
/// assert_eq!(normalized_duration_in_seconds, normalized.len() as f32 / SAMPLING_RATE as f32);
/// ```
fn to_normalized_format(input: &[i16], audio_format: &Format, target_sample_rate: u32) -> Vec<i16> {
    // ステップ1: チャンネル数を調整（ステレオ → モノラル）
    let mono = to_mono_pcm16(input, audio_format.channels);

    // ステップ2: サンプリングレートを調整
    let resampled = resample_pcm16(&mono, audio_format.sample_rate, target_sample_rate);

    resampled
}
