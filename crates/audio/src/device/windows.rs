use crate::{Format, InputDevice, Reader};
use std::slice;
use std::{collections::HashMap, sync::atomic::AtomicBool};
use windows::{
    Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eCapture, eConsole},
    Win32::Media::MediaFoundation::{
        IMFActivate, IMFAttributes, IMFMediaSource, IMFSample, IMFSourceReader,
        MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME, MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
        MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_AUDCAP_ENDPOINT_ID,
        MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_AUDCAP_GUID, MF_MT_AUDIO_BITS_PER_SAMPLE,
        MF_MT_AUDIO_NUM_CHANNELS, MF_MT_AUDIO_SAMPLES_PER_SECOND, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE,
        MF_SOURCE_READER_DISCONNECT_MEDIASOURCE_ON_SHUTDOWN, MF_SOURCE_READER_FIRST_AUDIO_STREAM,
        MF_SOURCE_READER_FLAG, MF_SOURCE_READERF_ENDOFSTREAM, MF_SOURCE_READERF_ERROR,
        MF_SOURCE_READERF_STREAMTICK, MFAudioFormat_PCM, MFCreateAttributes, MFCreateMediaType,
        MFCreateSample, MFCreateSourceReaderFromMediaSource, MFEnumDeviceSources,
    },
    Win32::System::Com::{CLSCTX_ALL, CoCreateInstance},
    core::PWSTR,
};

pub fn initialize() -> Result<(), String> {
    unsafe {
        let hr = windows::Win32::System::Com::CoInitialize(None);
        if hr.is_err() {
            return Err(format!("Failed to initialize COM library: {:?}", hr));
        }
        windows::Win32::Media::MediaFoundation::MFStartup(
            windows::Win32::Media::MediaFoundation::MF_VERSION,
            windows::Win32::Media::MediaFoundation::MFSTARTUP_FULL,
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn finalize() {
    unsafe {
        windows::Win32::Media::MediaFoundation::MFShutdown().ok();
        windows::Win32::System::Com::CoUninitialize();
    }
}

pub fn default_mic() -> Result<Mic, String> {
    Mic::default()
}

pub fn select_mic() -> Result<Mic, String> {
    let devices = Mic::list()?;
    if devices.is_empty() {
        return Err("No audio input devices found".to_string());
    }

    println!("Available audio input devices:");
    for (i, device) in devices.iter().enumerate() {
        println!("{}: {}({})", i, device.name()?, device.id()?);
    }

    println!("Select a device by number:");
    let mut input = String::new();
    std::io::stdin()
        .read_line(&mut input)
        .map_err(|e| e.to_string())?;
    let index: usize = input
        .trim()
        .parse()
        .map_err(|e: std::num::ParseIntError| e.to_string())?;
    if index >= devices.len() {
        return Err("Invalid device number".to_string());
    }
    let device = devices[index].clone();
    Ok(device)
}

pub fn start_live_capture(
    reader: &impl Reader,
    stop: &AtomicBool,
    callback: impl Fn(Vec<u8>) + Send + 'static,
) -> Result<(), String> {
    while !stop.load(std::sync::atomic::Ordering::SeqCst) {
        match reader.read() {
            Ok(data) => {
                if !data.is_empty() {
                    callback(data);
                }
            }
            Err(err) => {
                if is_eos(err.as_ref()) {
                    println!("End of stream reached. Stopping reading.");
                    // No need to explicitly stop since the loop condition will handle it, but we can log it here.
                    break;
                } else if is_error(err.as_ref()) {
                    eprintln!("Error reading from microphone. Stopping reading.");
                    return Err("Error reading from microphone".to_string());
                } else {
                    eprintln!("Unexpected error: {}. Stopping reading.", err);
                    return Err(format!("Unexpected error: {}", err));
                }
            }
        }
    }
    Ok(())
}

struct IMFAttributesBuilder {
    kv_guid: HashMap<windows::core::GUID, windows::core::GUID>,
    kv_u32: HashMap<windows::core::GUID, u32>,
}

impl IMFAttributesBuilder {
    pub fn new() -> Self {
        Self {
            kv_guid: HashMap::new(),
            kv_u32: HashMap::new(),
        }
    }

    pub fn set_guid(&mut self, key: windows::core::GUID, value: windows::core::GUID) -> &mut Self {
        self.kv_guid.insert(key, value);
        self
    }

    pub fn set_u32(&mut self, key: windows::core::GUID, value: u32) -> &mut Self {
        self.kv_u32.insert(key, value);
        self
    }

    pub fn len(&self) -> usize {
        self.kv_guid.len() + self.kv_u32.len()
    }

    pub fn build(&self) -> Result<IMFAttributes, String> {
        let attributes = unsafe {
            let mut attributes: Option<IMFAttributes> = None;
            MFCreateAttributes(&mut attributes, self.len() as u32).map_err(|e| e.to_string())?;
            let attributes = attributes.as_ref().unwrap();
            for (key, value) in &self.kv_guid {
                attributes.SetGUID(key, value).map_err(|e| e.to_string())?;
            }
            for (key, value) in &self.kv_u32 {
                attributes
                    .SetUINT32(key, *value)
                    .map_err(|e| e.to_string())?;
            }
            attributes.clone()
        };
        Ok(attributes)
    }
}

pub struct Mic {
    device: IMFActivate,
}

pub const AUDIO_STREAM_INDEX: u32 = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;

impl Mic {
    pub fn activates() -> Result<Vec<IMFActivate>, String> {
        unsafe {
            let attributes = IMFAttributesBuilder::new()
                .set_guid(
                    MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
                    MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_AUDCAP_GUID,
                )
                .build()?;

            let mut activates: *mut Option<IMFActivate> = std::ptr::null_mut();
            let mut count: u32 = 0;

            MFEnumDeviceSources(&attributes, &mut activates, &mut count)
                .map_err(|e| e.to_string())?;

            let activates = slice::from_raw_parts(activates, count as usize)
                .iter()
                .map(|a| a.as_ref().unwrap().clone())
                .collect::<Vec<_>>();

            Ok(activates)
        }
    }

    pub fn new(device: IMFActivate) -> Self {
        Self { device }
    }

    pub fn source(&self) -> Result<IMFMediaSource, String> {
        unsafe { self.device.ActivateObject().map_err(|e| e.to_string()) }
    }

    pub fn shutdown(&self) -> Result<(), String> {
        unsafe { self.device.ShutdownObject().map_err(|e| e.to_string()) }
    }
}

impl InputDevice for Mic {
    fn list() -> Result<Vec<Self>, String> {
        let devices = Self::activates()?
            .into_iter()
            .map(|activate| Self::new(activate))
            .collect();

        Ok(devices)
    }

    fn default() -> Result<Self, String> {
        let default_device_id = get_default_input_device_id()?;
        let devices = Self::list()?;
        for device in devices {
            if let Ok(id) = device.id() {
                if id == default_device_id {
                    return Ok(device);
                }
            }
        }
        Err("Default audio input device not found".to_string())
    }

    fn id(&self) -> Result<String, String> {
        unsafe {
            let mut s: PWSTR = PWSTR::default();
            let mut l: u32 = 0;
            let s = self
                .device
                .GetAllocatedString(
                    &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_AUDCAP_ENDPOINT_ID,
                    &mut s,
                    &mut l,
                )
                .and_then(|_| {
                    if l == 0 {
                        Ok(String::from("Unnamed Device"))
                    } else {
                        let buffer = slice::from_raw_parts(s.0, l as usize);
                        Ok(String::from_utf16_lossy(buffer))
                    }
                })
                .map_err(|e| e.to_string())?;
            Ok(s)
        }
    }

    fn name(&self) -> Result<String, String> {
        unsafe {
            let mut s: PWSTR = PWSTR::default();
            let mut l: u32 = 0;
            let s = self
                .device
                .GetAllocatedString(&MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME, &mut s, &mut l)
                .and_then(|_| {
                    if l == 0 {
                        Ok(String::from("Unnamed Device"))
                    } else {
                        let buffer = slice::from_raw_parts(s.0, l as usize);
                        Ok(String::from_utf16_lossy(buffer))
                    }
                })
                .map_err(|e| e.to_string())?;
            Ok(s)
        }
    }

    fn reader(&self) -> Result<impl Reader, String> {
        let source = self.source()?;
        let reader = MicReader::new(source)?;
        Ok(reader)
    }
}

impl Drop for Mic {
    fn drop(&mut self) {
        println!("Dropping Device...");
        self.shutdown().ok();
    }
}
impl Clone for Mic {
    fn clone(&self) -> Self {
        Self {
            device: self.device.clone(),
        }
    }
}

pub const EOS: &str = "EOS";
pub const ERROR: &str = "ERROR";

pub fn is_eos(err: &str) -> bool {
    err == EOS
}

pub fn is_error(err: &str) -> bool {
    err == ERROR
}

pub struct MicReader {
    source: IMFMediaSource,
    reader: IMFSourceReader,
    format: Format,
}

impl MicReader {
    pub fn new(source: IMFMediaSource) -> Result<Self, String> {
        let reader = create_source_reader(&source)?;
        let format = get_format(&reader)?;

        Ok(Self {
            source,
            reader,
            format,
        })
    }

    pub fn shutdown(&mut self) -> Result<(), String> {
        unsafe {
            self.source.Shutdown().map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

impl Drop for MicReader {
    #[cfg(target_os = "windows")]
    fn drop(&mut self) {
        println!("Dropping MicReader...");
        self.shutdown().ok();
    }
}

impl Reader for MicReader {
    fn format(&self) -> Result<Format, String> {
        Ok(self.format.clone())
    }

    fn read(&self) -> Result<Vec<u8>, String> {
        unsafe {
            let mut actual_index: u32 = 0;
            let p_actual_index: *mut u32 = std::ptr::from_mut(&mut actual_index);

            let mut stream_flags: u32 = 0;
            let p_stream_flags: *mut u32 = std::ptr::from_mut(&mut stream_flags);

            // 100ns units
            let mut timestamp: i64 = 0;
            let p_timestamp: *mut i64 = std::ptr::from_mut(&mut timestamp);

            let mut p_sample: Option<IMFSample> =
                Some(MFCreateSample().map_err(|e| e.to_string())?);
            let pp_sample: *mut Option<IMFSample> = std::ptr::from_mut(&mut p_sample);

            self.reader
                .ReadSample(
                    AUDIO_STREAM_INDEX,
                    0,
                    Some(p_actual_index),
                    Some(p_stream_flags),
                    Some(p_timestamp),
                    Some(pp_sample),
                )
                .map_err(|e| e.to_string())?;

            let stream_flags = MF_SOURCE_READER_FLAG(stream_flags as i32);
            if stream_flags.contains(MF_SOURCE_READERF_ENDOFSTREAM) {
                println!("End of stream reached.");
                return Err(EOS.to_string());
            } else if stream_flags.contains(MF_SOURCE_READERF_STREAMTICK) {
                println!("Stream tick.");
                return Ok(Vec::new());
            } else if stream_flags.contains(MF_SOURCE_READERF_ERROR) {
                eprintln!("Error reading sample.");
                return Err(ERROR.to_string());
            } else if p_sample.is_none() {
                return Err(ERROR.to_string());
            }

            let sample = p_sample.unwrap();
            let media_buf = sample
                .ConvertToContiguousBuffer()
                .map_err(|e| e.to_string())?;
            let mut buf: *mut u8 = std::ptr::null_mut();
            let max_length: *mut u32 = std::ptr::from_mut(&mut 0);
            *max_length = media_buf.GetMaxLength().map_err(|e| e.to_string())?;
            let current_length: *mut u32 = std::ptr::from_mut(&mut 0);
            *current_length = media_buf.GetCurrentLength().map_err(|e| e.to_string())?;

            media_buf
                .Lock(&mut buf, Some(max_length), Some(current_length))
                .map_err(|e| e.to_string())?;

            let data = slice::from_raw_parts(buf, *current_length as usize);
            media_buf.Unlock().map_err(|e| e.to_string())?;
            Ok(data.to_vec())
        }
    }
}

fn create_source_reader(source: &IMFMediaSource) -> Result<IMFSourceReader, String> {
    let attributes = IMFAttributesBuilder::new()
        .set_u32(MF_SOURCE_READER_DISCONNECT_MEDIASOURCE_ON_SHUTDOWN, 1)
        .build()
        .map_err(|e| e.to_string())?;

    unsafe {
        let reader =
            MFCreateSourceReaderFromMediaSource(source, &attributes).map_err(|e| e.to_string())?;

        let index = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
        reader
            .SetStreamSelection(index, true)
            .map_err(|e| e.to_string())?;

        let mt = reader
            .GetNativeMediaType(AUDIO_STREAM_INDEX, 0)
            .map_err(|e| e.to_string())?;
        let major_type = mt.GetGUID(&MF_MT_MAJOR_TYPE).map_err(|e| e.to_string())?;

        let media_type = MFCreateMediaType().map_err(|e| e.to_string())?;
        media_type
            .SetGUID(&MF_MT_MAJOR_TYPE, &major_type)
            .map_err(|e| e.to_string())?;
        media_type
            .SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)
            .map_err(|e| e.to_string())?;

        reader
            .SetCurrentMediaType(AUDIO_STREAM_INDEX, None, &media_type)
            .map_err(|e| e.to_string())?;

        Ok(reader)
    }
}

fn get_format(reader: &IMFSourceReader) -> Result<Format, String> {
    unsafe {
        let media_type = reader
            .GetCurrentMediaType(AUDIO_STREAM_INDEX)
            .map_err(|e| e.to_string())?;

        let sample_per_sec = media_type
            .GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)
            .map_err(|e| e.to_string())?;
        let bits_per_sample = media_type
            .GetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE)
            .map_err(|e| e.to_string())?;
        let num_channels = media_type
            .GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)
            .map_err(|e| e.to_string())?;

        Ok(Format {
            sample_rate: sample_per_sec,
            bits_per_sample,
            channels: num_channels,
        })
    }
}

/// システムデフォルトの入力オーディオデバイスIDを取得する
pub fn get_default_input_device_id() -> Result<String, String> {
    unsafe {
        // IMMDeviceEnumerator を作成
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|e| format!("Failed to create device enumerator: {}", e))?;

        // デフォルト入力デバイスを取得
        let device = enumerator
            .GetDefaultAudioEndpoint(eCapture, eConsole)
            .map_err(|e| format!("Failed to get default audio device: {}", e))?;

        // デバイスIDを取得
        let id = device
            .GetId()
            .map_err(|e| format!("Failed to get device ID: {}", e))?;

        // PWSTR を String に変換
        let device_id = id
            .to_string()
            .map_err(|e| format!("Failed to convert device ID: {}", e))?;

        Ok(device_id)
    }
}
