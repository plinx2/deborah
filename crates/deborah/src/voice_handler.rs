use audio::{Format, InputDevice, Reader, device, wav::WAV};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::thread;
use voice::{
    DtwDetectorConfig, DtwKeywordDetector, ProcessorConfig, ProcessorState, StreamProcessor,
    TemplateSet, init_extractor,
};

/// キーワード検出時のコールバック
pub type KeywordCallback = Box<dyn FnMut(Vec<u8>, Format) + Send + 'static>;

/// Deborah の音声処理ハンドラ
pub struct VoiceHandler {
    templates: TemplateSet,
    detector_config: DtwDetectorConfig,
    processor_config: ProcessorConfig,
}

impl VoiceHandler {
    /// テンプレートを静的に埋め込んで初期化
    pub fn new() -> Result<Self, String> {
        // deborah_templates.tmpl を静的に埋め込み
        const TEMPLATE_DATA: &[u8] = include_bytes!("deborah_templates.tmpl");

        let templates = TemplateSet::from_bytes(TEMPLATE_DATA)?;

        if templates.is_empty() {
            return Err("Template set is empty".to_string());
        }

        println!(
            "Loaded {} templates with sample rate {} Hz and {} coefficients",
            templates.len(),
            templates.sample_rate,
            templates.num_coeffs
        );

        // デフォルト設定
        let distance_threshold = f32::INFINITY;
        let normalized_distance_threshold = 1.1;
        let detector_config =
            DtwDetectorConfig::new(distance_threshold, normalized_distance_threshold);

        let processor_config = ProcessorConfig::default();

        Ok(Self {
            templates,
            detector_config,
            processor_config,
        })
    }

    /// カスタム設定で初期化
    pub fn with_config(
        mut self,
        normalized_distance_threshold: f32,
        processor_config: ProcessorConfig,
    ) -> Self {
        self.detector_config.normalized_distance_threshold = normalized_distance_threshold;
        self.processor_config = processor_config;
        self
    }

    /// マイクからリアルタイムでキーワードを検出し、コマンドを録音
    pub fn start_listening<F>(&self, stop: Arc<AtomicBool>, on_command: F) -> Result<(), String>
    where
        F: FnMut(Vec<u8>, Format) + Send + 'static,
    {
        device::initialize()?;

        let mic = device::default_mic()?;
        let reader = mic.reader()?;
        let format = reader.format()?;

        // ProcessorConfigを新しく作成
        let processor_config = ProcessorConfig {
            buffer_duration_secs: self.processor_config.buffer_duration_secs,
            format: format.clone(),
            vad_config: self.processor_config.vad_config.clone(),
            recording_silence_frames: self.processor_config.recording_silence_frames,
            min_command_frames: self.processor_config.min_command_frames,
            min_keyword_frames: self.processor_config.min_keyword_frames,
        };

        // StreamProcessorを作成
        let keyword_detector =
            DtwKeywordDetector::new(self.templates.clone(), self.detector_config.clone());
        let extractor = init_extractor();
        let processor = StreamProcessor::new(processor_config, extractor, keyword_detector);
        let processor = Arc::new(Mutex::new(processor));

        println!("\n=== Deborah Voice Agent Listening ===");
        println!("Say 'Deborah' to activate...\n");

        let processor_cb = Arc::clone(&processor);
        let format_cb = format.clone();
        let on_command = Arc::new(Mutex::new(on_command));
        let on_command_cb = Arc::clone(&on_command);

        let result = device::start_live_capture(&reader, &stop, move |data| {
            let mut guard = match processor_cb.lock() {
                Ok(guard) => guard,
                Err(_) => return,
            };

            let prev_state = guard.state();
            if let Some(command) = guard.process(&data) {
                // WAVバイト列を生成
                let wav = WAV::from_pcm(&format_cb, &command.pcm_data);
                let wav_bytes = wav.write_to_bytes();

                println!("[Command End] Duration: {:.1}s", command.duration_secs);

                // コールバックを呼び出す
                if let Ok(mut callback) = on_command_cb.lock() {
                    callback(wav_bytes, format_cb.clone());
                }
            }

            let current_state = guard.state();
            if prev_state != current_state {
                println!("[State Change] {:?} -> {:?}", prev_state, current_state);
                match current_state {
                    ProcessorState::Detecting => {}
                    ProcessorState::Recording => {
                        if let Some(detection) = guard.last_detection() {
                            let label = detection.best_label.as_deref().unwrap_or("-");
                            println!("\n*** KEYWORD DETECTED: {} ***", label);
                        }
                    }
                    ProcessorState::Waiting => {}
                }
            }
        });

        device::finalize();

        result
    }

    /// 停止シグナルを監視するスレッドを開始
    pub fn start_stop_listener(stop: Arc<AtomicBool>) {
        thread::spawn(move || {
            use std::io;
            let mut input = String::new();
            println!("Press Enter to stop listening...\n");
            let _ = io::stdin().read_line(&mut input);
            stop.store(true, Ordering::Relaxed);
            println!("Stopped listening.");
        });
    }
}

impl Default for VoiceHandler {
    fn default() -> Self {
        Self::new().expect("Failed to initialize VoiceHandler")
    }
}
