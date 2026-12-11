use std::path::Path;

use aurea_core::CoreError;

/// Duration of a WAV file in milliseconds, from its RIFF header.
///
/// Supported encodings: PCM 16/24/32-bit and IEEE float32, any channel count.
pub fn wav_duration_ms(path: &Path) -> Result<i64, CoreError> {
    let bytes = std::fs::read(path)
        .map_err(|error| CoreError::Audio(format!("cannot read {}: {error}", path.display())))?;
    parse_duration(&bytes)
        .ok_or_else(|| CoreError::Audio(format!("{} is not a supported WAV file", path.display())))
}

fn parse_duration(bytes: &[u8]) -> Option<i64> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let mut offset = 12;
    let mut byte_rate: Option<u64> = None;
    let mut data_bytes: u64 = 0;
    while offset + 8 <= bytes.len() {
        let id = &bytes[offset..offset + 4];
        let size = u32::from_le_bytes(bytes[offset + 4..offset + 8].try_into().ok()?) as u64;
        let body_start = offset + 8;
        let body_end = body_start.checked_add(size as usize)?;
        if body_end > bytes.len() {
            return None;
        }
        match id {
            b"fmt " => {
                if size < 16 {
                    return None;
                }
                let body = &bytes[body_start..body_end];
                let format = u16::from_le_bytes([body[0], body[1]]);
                let bits = u16::from_le_bytes([body[14], body[15]]);
                let supported = match format {
                    1 => matches!(bits, 16 | 24 | 32),
                    3 => bits == 32,
                    _ => false,
                };
                if !supported {
                    return None;
                }
                byte_rate = Some(u32::from_le_bytes([body[8], body[9], body[10], body[11]]) as u64);
            }
            b"data" => data_bytes = data_bytes.saturating_add(size),
            _ => {}
        }
        offset = body_end + (size as usize % 2);
    }
    let byte_rate = byte_rate?;
    if byte_rate == 0 {
        return None;
    }
    Some((data_bytes as f64 * 1_000.0 / byte_rate as f64).round() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav(rate: u32, channels: u16, bits: u16, millis: u64) -> Vec<u8> {
        let block_align = channels * bits / 8;
        let data_bytes = (rate as u64 * millis / 1000) * block_align as u64;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&((36 + data_bytes) as u32).to_le_bytes());
        bytes.extend_from_slice(b"WAVE");
        bytes.extend_from_slice(b"fmt ");
        bytes.extend_from_slice(&16_u32.to_le_bytes());
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&channels.to_le_bytes());
        bytes.extend_from_slice(&rate.to_le_bytes());
        bytes.extend_from_slice(&(rate * block_align as u32).to_le_bytes());
        bytes.extend_from_slice(&block_align.to_le_bytes());
        bytes.extend_from_slice(&bits.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&(data_bytes as u32).to_le_bytes());
        bytes.resize(bytes.len() + data_bytes as usize, 0);
        bytes
    }

    #[test]
    fn reads_pcm_durations() {
        assert_eq!(parse_duration(&wav(22_050, 1, 16, 1000)), Some(1000));
        assert_eq!(parse_duration(&wav(22_050, 1, 16, 250)), Some(250));
        assert_eq!(parse_duration(&wav(44_100, 2, 24, 500)), Some(500));
    }

    #[test]
    fn rejects_unsupported_or_corrupt_wavs() {
        assert_eq!(parse_duration(b"not a wav"), None);
        assert_eq!(parse_duration(&wav(22_050, 1, 8, 100)), None);
        let mut broken = wav(22_050, 1, 16, 100);
        broken.truncate(30);
        assert_eq!(parse_duration(&broken), None);
    }
}
