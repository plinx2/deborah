use crate::Resampler;
use crate::extractor::FeatureExtractor;
use crate::mfcc_extractor::MfccExtractor;
use crate::preprocessing::AudioPreprocessor;
use crate::resampling::PCM16Mono;
use crate::spectral::MelSpectralAnalyzer;
use crate::vad::RmsVoiceActivityDetector;
use crate::window::HammingWindow;

pub fn init_extractor() -> FeatureExtractor<
    PCM16Mono,
    RmsVoiceActivityDetector,
    AudioPreprocessor,
    HammingWindow,
    MelSpectralAnalyzer,
    MfccExtractor,
> {
    let sample_rate = 16000;
    let frame_len = ((sample_rate as f32) * 0.025).round() as usize;
    let n_fft = frame_len.next_power_of_two();
    let num_filters = 40;
    let num_coeffs = 12;
    let pre_emphasis_coeff = 0.97;

    let resampler = PCM16Mono::new(sample_rate);
    let vad = RmsVoiceActivityDetector::with_defaults();
    let preprocessor = AudioPreprocessor::new(pre_emphasis_coeff);
    let window = HammingWindow;
    let spectral_analyzer = MelSpectralAnalyzer::new(resampler.sample_rate(), n_fft, num_filters);
    let mfcc_extractor = MfccExtractor::new(num_coeffs, num_filters);

    FeatureExtractor::new(
        resampler,
        vad,
        preprocessor,
        window,
        spectral_analyzer,
        mfcc_extractor,
    )
}
