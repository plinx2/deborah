pub struct Format {
    pub sample_rate: u32,     // e.g., 44100Hz, 48000Hz, etc.
    pub bits_per_sample: u32, // 8 for 8-bit PCM, 16 for 16-bit PCM, etc.
    pub channels: u32,        // 1: mono, 2: stereo, etc.
}

impl Clone for Format {
    fn clone(&self) -> Self {
        Self {
            sample_rate: self.sample_rate,
            bits_per_sample: self.bits_per_sample,
            channels: self.channels,
        }
    }
}
impl Copy for Format {}

pub trait Reader {
    fn format(&self) -> Result<Format, String>;
    fn read(&self) -> Result<Vec<u8>, String>;
}

pub trait InputDevice {
    fn list() -> Result<Vec<Self>, String>
    where
        Self: Sized;

    fn default() -> Result<Self, String>
    where
        Self: Sized;

    fn id(&self) -> Result<String, String>;
    fn name(&self) -> Result<String, String>;
    fn reader(&self) -> Result<impl Reader, String>;
}
