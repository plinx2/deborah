use crate::{Format, Reader};
use bytes::{read_u16_le, read_u32_le};
use std::fs::File;
use std::io::{Read, Write};

pub struct WAV {
    data: Vec<u8>,
    format: Format,
}

impl WAV {
    pub fn from_path(path: &str) -> Result<Self, String> {
        let mut file = File::open(path).map_err(|e| e.to_string())?;
        let mut data = Vec::new();
        file.read_to_end(&mut data).map_err(|e| e.to_string())?;

        if data.len() < 12 || &data[0..4] != b"RIFF" || &data[8..12] != b"WAVE" {
            return Err("Invalid WAV header".to_string());
        }

        let mut data_chunk: Option<&[u8]> = None;
        let mut fmt: Option<Format> = None;

        let mut offset = 12usize;
        while offset + 8 <= data.len() {
            let chunk_id = &data[offset..offset + 4];
            let chunk_size = read_u32_le(&data[offset + 4..offset + 8]) as usize;
            let chunk_start = offset + 8;
            let chunk_end = chunk_start.saturating_add(chunk_size).min(data.len());

            if chunk_id == b"fmt " && chunk_end >= chunk_start + 16 {
                let channels = read_u16_le(&data[chunk_start + 2..chunk_start + 4]) as u32;
                let sample_rate = read_u32_le(&data[chunk_start + 4..chunk_start + 8]);
                let bits_per_sample = read_u16_le(&data[chunk_start + 14..chunk_start + 16]) as u32;
                fmt = Some(Format {
                    sample_rate,
                    bits_per_sample,
                    channels,
                });
            } else if chunk_id == b"data" {
                data_chunk = Some(&data[chunk_start..chunk_end]);
            }

            let mut next = chunk_start + chunk_size;
            if next % 2 == 1 {
                next += 1;
            }
            offset = next;
        }

        if let Some(format) = fmt {
            Ok(Self {
                data: data_chunk
                    .ok_or_else(|| "Data chunk not found".to_string())?
                    .to_vec(),
                format,
            })
        } else {
            Err("WAV format chunk not found".to_string())
        }
    }

    pub fn from_pcm(format: &Format, pcm_data: &[i16]) -> Self {
        Self {
            data: pcm_data.iter().flat_map(|&s| s.to_le_bytes()).collect(),
            format: format.clone(),
        }
    }

    pub fn from_bytes(format: &Format, data: &[u8]) -> Self {
        Self {
            data: data.to_vec(),
            format: format.clone(),
        }
    }

    pub fn write_to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        let byte_rate =
            self.format.sample_rate * self.format.channels * (self.format.bits_per_sample / 8);
        let block_align = self.format.channels * (self.format.bits_per_sample / 8);
        let data_len = self.data.len() as u32;
        let riff_len = 36 + data_len;

        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&riff_len.to_le_bytes());
        bytes.extend_from_slice(b"WAVE");

        bytes.extend_from_slice(b"fmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&(self.format.channels as u16).to_le_bytes());
        bytes.extend_from_slice(&self.format.sample_rate.to_le_bytes());
        bytes.extend_from_slice(&byte_rate.to_le_bytes());
        bytes.extend_from_slice(&(block_align as u16).to_le_bytes());
        bytes.extend_from_slice(&(self.format.bits_per_sample as u16).to_le_bytes());

        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_len.to_le_bytes());
        bytes.extend_from_slice(&self.data);

        bytes
    }

    pub fn write_to_path(&self, path: &str) -> Result<(), String> {
        let mut file = File::create(path).map_err(|e| e.to_string())?;
        let bytes = self.write_to_bytes();
        file.write_all(&bytes).map_err(|e| e.to_string())?;
        Ok(())
    }
}

impl Reader for WAV {
    fn format(&self) -> Result<Format, String> {
        Ok(self.format.clone())
    }

    fn read(&self) -> Result<Vec<u8>, String> {
        Ok(self.data.to_vec())
    }
}
