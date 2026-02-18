use std::io::Write;

// ========== Write functions ==========

pub fn write_u16_le(writer: &mut impl Write, value: u16) -> Result<(), std::io::Error> {
    writer.write_all(&value.to_le_bytes())?;
    Ok(())
}

pub fn write_u32_le(writer: &mut impl Write, value: u32) -> Result<(), std::io::Error> {
    writer.write_all(&value.to_le_bytes())?;
    Ok(())
}

pub fn write_i16_le(writer: &mut impl Write, value: i16) -> Result<(), std::io::Error> {
    writer.write_all(&value.to_le_bytes())?;
    Ok(())
}

pub fn write_f32_le(writer: &mut impl Write, value: f32) -> Result<(), std::io::Error> {
    writer.write_all(&value.to_le_bytes())?;
    Ok(())
}

// ========== Read functions (simple, no offset) ==========

pub fn read_u16_le(data: &[u8]) -> u16 {
    u16::from_le_bytes([data[0], data[1]])
}

pub fn read_u32_le(data: &[u8]) -> u32 {
    u32::from_le_bytes([data[0], data[1], data[2], data[3]])
}

pub fn read_i16_le(data: &[u8]) -> i16 {
    i16::from_le_bytes([data[0], data[1]])
}

pub fn read_f32_le(data: &[u8]) -> f32 {
    f32::from_le_bytes([data[0], data[1], data[2], data[3]])
}

// ========== Read functions (with offset advancement) ==========

pub fn read_u16_le_offset(data: &[u8], offset: &mut usize) -> Result<u16, String> {
    if *offset + 2 > data.len() {
        return Err(String::from("Unexpected end of file"));
    }
    let value = u16::from_le_bytes([data[*offset], data[*offset + 1]]);
    *offset += 2;
    Ok(value)
}

pub fn read_u32_le_offset(data: &[u8], offset: &mut usize) -> Result<u32, String> {
    if *offset + 4 > data.len() {
        return Err(String::from("Unexpected end of file"));
    }
    let value = u32::from_le_bytes([
        data[*offset],
        data[*offset + 1],
        data[*offset + 2],
        data[*offset + 3],
    ]);
    *offset += 4;
    Ok(value)
}

pub fn read_i16_le_offset(data: &[u8], offset: &mut usize) -> Result<i16, String> {
    if *offset + 2 > data.len() {
        return Err(String::from("Unexpected end of file"));
    }
    let value = i16::from_le_bytes([data[*offset], data[*offset + 1]]);
    *offset += 2;
    Ok(value)
}

pub fn read_f32_le_offset(data: &[u8], offset: &mut usize) -> Result<f32, String> {
    if *offset + 4 > data.len() {
        return Err(String::from("Unexpected end of file"));
    }
    let value = f32::from_le_bytes([
        data[*offset],
        data[*offset + 1],
        data[*offset + 2],
        data[*offset + 3],
    ]);
    *offset += 4;
    Ok(value)
}

// ========== Conversion functions ==========

/// バイト列を i16 サンプル配列に変換（リトルエンディアン）
pub fn bytes_to_i16(bytes: &[u8]) -> Vec<i16> {
    bytes.chunks_exact(2).map(read_i16_le).collect()
}

/// i16 サンプル配列をバイト列に変換（リトルエンディアン）
pub fn i16_to_bytes(samples: &[i16]) -> Vec<u8> {
    samples.iter().flat_map(|&s| s.to_le_bytes()).collect()
}

/// バイト列を i16 配列に変換（リトル））エンディアン）
pub fn u8_to_i16(samples_8bit: &[u8]) -> Vec<i16> {
    samples_8bit
        .iter()
        .map(|&b| ((b as i16) - 128) << 8)
        .collect()
}

/// バイト列をi24配列として解釈し、i16配列に変換（リトルエンディアン）
/// 損失のある変換であることに注意（下位8ビットを切り捨て）
pub fn i24_to_i16(bytes: &[u8]) -> Vec<i16> {
    let mut samples = Vec::with_capacity(bytes.len() / 3);

    for chunk in bytes.chunks_exact(3) {
        // リトルエンディアン: [LSB, mid, MSB]
        let sample_24bit = i32::from_le_bytes([chunk[0], chunk[1], chunk[2], 0]);
        // MSB が sign bit となるように調整
        let sample_24bit = if sample_24bit & 0x00_80_00_00 != 0 {
            // 負数: 下位24ビットから i32 を復元
            sample_24bit | (0xFF_00_00_00u32 as i32)
        } else {
            sample_24bit & 0x00_FF_FF_FF
        };
        // 上位16ビットを取得
        let sample_i16 = (sample_24bit >> 8) as i16;
        samples.push(sample_i16);
    }

    samples
}
