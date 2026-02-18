use crate::features::MfccConfig;
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

#[derive(Clone, PartialEq)]
pub struct Record {
    pub label: String,
    pub num_frames: u32,
    pub data: Vec<f32>,
}

pub fn read(path: &Path) -> Result<(MfccConfig, Vec<Record>), String> {
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).map_err(|e| e.to_string())?;

    if bytes.len() < 4 || &bytes[0..4] != b"MFC0" {
        return Err(String::from("Invalid mfcc.bin header"));
    }

    let mut offset = 4usize;
    let version = bytes::read_u32_le_offset(&bytes, &mut offset)?;
    if version != 1 {
        return Err(String::from("Unsupported mfcc.bin version"));
    }

    let sample_rate = bytes::read_u32_le_offset(&bytes, &mut offset)?;
    let frame_len = bytes::read_u32_le_offset(&bytes, &mut offset)? as usize;
    let hop_len = bytes::read_u32_le_offset(&bytes, &mut offset)? as usize;
    let n_fft = bytes::read_u32_le_offset(&bytes, &mut offset)? as usize;
    let num_filters = bytes::read_u32_le_offset(&bytes, &mut offset)? as usize;
    let num_coeffs = bytes::read_u32_le_offset(&bytes, &mut offset)? as usize;
    let record_count = bytes::read_u32_le_offset(&bytes, &mut offset)? as usize;

    let config = MfccConfig::from_params(
        sample_rate,
        frame_len,
        hop_len,
        n_fft,
        num_filters,
        num_coeffs,
    );

    let mut records: Vec<Record> = Vec::with_capacity(record_count);
    for _ in 0..record_count {
        let label_len = bytes::read_u16_le_offset(&bytes, &mut offset)? as usize;
        let label_end = offset + label_len;
        if label_end > bytes.len() {
            return Err(String::from("Invalid label length"));
        }
        let label = String::from_utf8_lossy(&bytes[offset..label_end]).to_string();
        offset = label_end;

        let num_frames = bytes::read_u32_le_offset(&bytes, &mut offset)?;
        let record_coeffs = bytes::read_u32_le_offset(&bytes, &mut offset)? as usize;
        let data_len = bytes::read_u32_le_offset(&bytes, &mut offset)? as usize;

        if record_coeffs != num_coeffs {
            return Err(String::from("Coeff count mismatch"));
        }

        let mut data = Vec::with_capacity(data_len);
        for _ in 0..data_len {
            let value = bytes::read_f32_le_offset(&bytes, &mut offset)?;
            data.push(value);
        }

        records.push(Record {
            label,
            num_frames,
            data,
        });
    }

    Ok((config, records))
}

pub fn write(path: &Path, config: &MfccConfig, records: &[Record]) -> Result<(), String> {
    let mut file = File::create(path).map_err(|e| e.to_string())?;

    file.write_all(b"MFC0").map_err(|e| e.to_string())?;
    bytes::write_u32_le(&mut file, 1).map_err(|e| e.to_string())?;
    bytes::write_u32_le(&mut file, config.sample_rate).map_err(|e| e.to_string())?;
    bytes::write_u32_le(&mut file, config.frame_len as u32).map_err(|e| e.to_string())?;
    bytes::write_u32_le(&mut file, config.hop_len as u32).map_err(|e| e.to_string())?;
    bytes::write_u32_le(&mut file, config.n_fft as u32).map_err(|e| e.to_string())?;
    bytes::write_u32_le(&mut file, config.num_filters as u32).map_err(|e| e.to_string())?;
    bytes::write_u32_le(&mut file, config.num_coeffs as u32).map_err(|e| e.to_string())?;
    bytes::write_u32_le(&mut file, records.len() as u32).map_err(|e| e.to_string())?;

    for record in records {
        let label_bytes = record.label.as_bytes();
        if label_bytes.len() > u16::MAX as usize {
            return Err(String::from("Label is too long"));
        }
        bytes::write_u16_le(&mut file, label_bytes.len() as u16).map_err(|e| e.to_string())?;
        file.write_all(label_bytes).map_err(|e| e.to_string())?;
        bytes::write_u32_le(&mut file, record.num_frames).map_err(|e| e.to_string())?;
        bytes::write_u32_le(&mut file, config.num_coeffs as u32).map_err(|e| e.to_string())?;
        bytes::write_u32_le(&mut file, record.data.len() as u32).map_err(|e| e.to_string())?;
        for value in &record.data {
            bytes::write_f32_le(&mut file, *value).map_err(|e| e.to_string())?;
        }
    }

    Ok(())
}
