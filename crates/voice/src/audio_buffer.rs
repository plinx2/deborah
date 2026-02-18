//! リアルタイム音声バッファモジュール
//!
//! マイクからの不定長音声データを管理し、固定長のウィンドウを提供します。

use audio::Format;
use std::collections::VecDeque;

/// リアルタイム音声バッファ
///
/// リングバッファ的に動作し、常に最新の指定フレーム数を保持します。
pub struct AudioBuffer {
    /// 音声データバッファ（サンプル単位）
    buffer: VecDeque<u8>,
    /// 最大容量（サンプル数）
    capacity_samples: usize,
    /// 前回処理以降に追加されたサンプル数
    new_samples_count: usize,
    /// 入力フォーマット（サンプリングレート、ビット深度など）
    audio_format: Format,
}

impl AudioBuffer {
    /// 新しいオーディオバッファを作成
    ///
    /// # 引数
    /// - `duration_secs`: バッファに保持する時間（秒）
    /// - `sample_rate`: サンプリングレート (Hz)
    /// - `channels`: チャンネル数
    pub fn new(duration_secs: f32, audio_format: &Format) -> Self {
        let capacity_frames = (audio_format.sample_rate as f32 * duration_secs) as usize;
        let capacity_samples = capacity_frames * audio_format.channels as usize;

        Self {
            buffer: VecDeque::with_capacity(capacity_samples),
            capacity_samples,
            new_samples_count: 0,
            audio_format: audio_format.clone(),
        }
    }

    /// フレーム数を指定してバッファを作成
    ///
    /// # 引数
    /// - `capacity_frames`: 保持するフレーム数
    /// - `audio_format`: オーディオフォーマット
    pub fn with_frames(capacity_frames: usize, audio_format: &Format) -> Self {
        let capacity_samples = capacity_frames * audio_format.channels as usize;

        Self {
            buffer: VecDeque::with_capacity(capacity_samples),
            capacity_samples,
            new_samples_count: 0,
            audio_format: *audio_format,
        }
    }

    /// 新しい音声データを追加
    ///
    /// バッファが容量を超える場合、古いデータを自動的に削除します。
    ///
    /// # 引数
    /// - `samples`: 追加する音声データ（PCM）
    pub fn push(&mut self, samples: &[u8]) {
        // 新しいサンプルを追加
        for &sample in samples {
            self.buffer.push_back(sample);
        }

        self.new_samples_count += samples.len();

        // 容量を超えた場合、古いデータを削除
        while self.buffer.len() > self.capacity_samples {
            self.buffer.pop_front();
        }
    }

    /// バッファの現在のサンプル数を取得
    pub fn len(&self) -> usize {
        self.buffer.len()
    }

    /// バッファが空かどうか
    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }

    /// バッファが満杯かどうか（容量に達しているか）
    pub fn is_full(&self) -> bool {
        self.buffer.len() >= self.capacity_samples
    }

    /// 現在のフレーム数を取得
    pub fn frame_count(&self) -> usize {
        self.buffer.len() / self.audio_format.channels as usize
    }

    /// 容量（フレーム数）を取得
    pub fn capacity_frames(&self) -> usize {
        self.capacity_samples / self.audio_format.channels as usize
    }

    /// 前回のリセット以降に追加されたサンプル数を取得
    pub fn new_samples_count(&self) -> usize {
        self.new_samples_count
    }

    /// 前回のリセット以降に追加されたフレーム数を取得
    pub fn new_frames_count(&self) -> usize {
        self.new_samples_count / self.audio_format.channels as usize
    }

    /// 新しいサンプルカウントをリセット
    ///
    /// 処理完了後に呼び出すことで、次回の処理対象を判定できます。
    pub fn reset_new_count(&mut self) {
        self.new_samples_count = 0;
    }

    /// バッファをクリア
    pub fn clear(&mut self) {
        self.buffer.clear();
        self.new_samples_count = 0;
    }

    /// チャンネル数を取得
    pub fn channels(&self) -> u32 {
        self.audio_format.channels
    }

    /// バッファの生データを取得
    pub fn data(&self) -> Vec<u8> {
        self.buffer.iter().copied().collect()
    }
}

/// audio::Reader trait を実装
impl audio::Reader for AudioBuffer {
    fn format(&self) -> Result<Format, String> {
        Ok(self.audio_format)
    }

    fn read(&self) -> Result<Vec<u8>, String> {
        Ok(self.data())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use audio::Reader;

    #[test]
    fn test_audio_buffer_creation() {
        let format = Format {
            sample_rate: 16000,
            bits_per_sample: 16,
            channels: 1,
        };
        let buffer = AudioBuffer::new(1.0, &format);
        assert_eq!(buffer.capacity_frames(), 16000);
        assert!(buffer.is_empty());
        assert!(!buffer.is_full());
    }

    #[test]
    fn test_push_and_overflow() {
        let format = Format {
            sample_rate: 16000,
            bits_per_sample: 16,
            channels: 1,
        };
        let mut buffer = AudioBuffer::with_frames(10, &format);

        // 5バイト追加
        buffer.push(&[1, 2, 3, 4, 5]);
        assert_eq!(buffer.len(), 5);
        assert!(!buffer.is_full());

        // さらに10バイト追加（合計15、容量は10なので5個削除される）
        buffer.push(&[6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
        assert_eq!(buffer.len(), 10);
        assert!(buffer.is_full());
    }

    #[test]
    fn test_new_samples_count() {
        let format = Format {
            sample_rate: 16000,
            bits_per_sample: 16,
            channels: 1,
        };
        let mut buffer = AudioBuffer::with_frames(100, &format);

        buffer.push(&[1, 2, 3]);
        assert_eq!(buffer.new_samples_count(), 3);

        buffer.push(&[4, 5]);
        assert_eq!(buffer.new_samples_count(), 5);

        buffer.reset_new_count();
        assert_eq!(buffer.new_samples_count(), 0);

        buffer.push(&[6]);
        assert_eq!(buffer.new_samples_count(), 1);
    }

    #[test]
    fn test_stereo_buffer() {
        let format = Format {
            sample_rate: 16000,
            bits_per_sample: 16,
            channels: 2,
        };
        let mut buffer = AudioBuffer::with_frames(10, &format);
        assert_eq!(buffer.capacity_frames(), 10);

        // 2チャンネル × 5フレーム = 10バイト
        buffer.push(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
        assert_eq!(buffer.frame_count(), 5);
        assert_eq!(buffer.len(), 10);
    }

    #[test]
    fn test_reader_trait() {
        let format = Format {
            sample_rate: 16000,
            bits_per_sample: 16,
            channels: 1,
        };
        let mut buffer = AudioBuffer::new(0.1, &format);
        buffer.push(&[1, 2, 3, 4, 5]);

        // Reader trait を使用
        assert!(buffer.format().is_ok());
        assert_eq!(buffer.format().unwrap().sample_rate, 16000);

        let data = buffer.read().unwrap();
        assert_eq!(data, vec![1, 2, 3, 4, 5]);
    }
}
