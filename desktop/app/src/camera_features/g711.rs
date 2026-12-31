// SPDX-License-Identifier: GPL-3.0-or-later
//! G.711 A-law and mu-law, the camera's sound both ways: its RTSP audio
//! track decodes to the 16-bit PCM the platform player speaks, and the
//! PC microphone encodes to the A-law bytes the camera's talk endpoint
//! (`audio.cgi?action=postAudio`, `Audio/G.711A`) expects. The textbook
//! segment tables, no dependency.

/// One A-law byte as a 16-bit sample.
pub fn alaw_decode(byte: u8) -> i16 {
    let byte = byte ^ 0x55;
    let sign = byte & 0x80;
    let exponent = (byte >> 4) & 0x07;
    let mantissa = i32::from(byte & 0x0F);
    let mut sample =
        if exponent == 0 { (mantissa << 4) + 8 } else { ((mantissa << 4) + 0x108) << (exponent - 1) };
    if sign == 0 {
        sample = -sample;
    }
    sample as i16
}

/// One mu-law byte as a 16-bit sample.
pub fn ulaw_decode(byte: u8) -> i16 {
    let byte = !byte;
    let sign = byte & 0x80;
    let exponent = (byte >> 4) & 0x07;
    let mantissa = i32::from(byte & 0x0F);
    let mut sample = (((mantissa << 3) + 0x84) << exponent) - 0x84;
    if sign != 0 {
        sample = -sample;
    }
    sample as i16
}

/// One 16-bit sample as an A-law byte.
#[cfg(any(windows, target_os = "macos", test))]
pub fn alaw_encode(sample: i16) -> u8 {
    // Segment end points, the standard table.
    const SEG_ENDS: [i32; 8] = [0xFF, 0x1FF, 0x3FF, 0x7FF, 0xFFF, 0x1FFF, 0x3FFF, 0x7FFF];
    let mut value = i32::from(sample);
    let sign = if value >= 0 {
        0x80
    } else {
        value = -value;
        0x00
    };
    let segment = SEG_ENDS.iter().position(|&end| value <= end).unwrap_or(7);
    let mantissa = if segment == 0 { (value >> 4) & 0x0F } else { (value >> (segment + 3)) & 0x0F };
    ((sign | ((segment as i32) << 4) | mantissa) as u8) ^ 0x55
}

/// A run of A-law bytes as little-endian 16-bit PCM, the shape the
/// platform player takes.
pub fn alaw_to_pcm(bytes: &[u8]) -> Vec<u8> {
    bytes.iter().flat_map(|&byte| alaw_decode(byte).to_le_bytes()).collect()
}

/// A run of mu-law bytes as little-endian 16-bit PCM.
pub fn ulaw_to_pcm(bytes: &[u8]) -> Vec<u8> {
    bytes.iter().flat_map(|&byte| ulaw_decode(byte).to_le_bytes()).collect()
}

/// Little-endian 16-bit PCM (the microphone's shape) as A-law bytes.
/// A trailing odd byte is dropped: half a sample is no sample.
#[cfg(any(windows, target_os = "macos", test))]
pub fn pcm_to_alaw(pcm: &[u8]) -> Vec<u8> {
    pcm.as_chunks::<2>().0.iter().map(|pair| alaw_encode(i16::from_le_bytes(*pair))).collect()
}

/// The loudness of a PCM run, 0.0 (silence) to 1.0 (full scale), as
/// root-mean-square: what a level meter would show, and the proof in
/// the status that sound is really arriving.
pub fn pcm_level(pcm: &[u8]) -> f32 {
    let samples = pcm.len() / 2;
    if samples == 0 {
        return 0.0;
    }
    let sum: f64 = pcm
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            let sample = f64::from(i16::from_le_bytes(*pair)) / 32768.0;
            sample * sample
        })
        .sum();
    (sum / samples as f64).sqrt() as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alaw_round_trips_within_quantization() {
        // G.711 is lossy by design; what must hold is sign, rough size,
        // and silence staying near silence.
        assert!(alaw_decode(alaw_encode(0)).abs() <= 8);
        for sample in [100i16, 1_000, 8_000, 30_000, -100, -1_000, -8_000, -30_000] {
            let back = alaw_decode(alaw_encode(sample));
            assert_eq!(back.signum(), sample.signum(), "{sample} -> {back}");
            let error = (i32::from(back) - i32::from(sample)).abs();
            assert!(error <= i32::from(sample).abs() / 8 + 16, "{sample} -> {back}");
        }
        // The known anchor: A-law 0xD5 is +8 (digital silence's neighbour),
        // 0x55 is -8.
        assert_eq!(alaw_decode(0xD5), 8);
        assert_eq!(alaw_decode(0x55), -8);
    }

    #[test]
    fn ulaw_decodes_the_known_anchors() {
        assert_eq!(ulaw_decode(0xFF), 0);
        assert_eq!(ulaw_decode(0x7F), 0);
        assert!(ulaw_decode(0x80) > 30_000);
        assert!(ulaw_decode(0x00) < -30_000);
    }

    #[test]
    fn pcm_conversions_keep_their_lengths() {
        assert_eq!(alaw_to_pcm(&[0xD5, 0x55]).len(), 4);
        assert_eq!(ulaw_to_pcm(&[0xFF]).len(), 2);
        assert_eq!(pcm_to_alaw(&[0, 0, 0]).len(), 1);
        assert_eq!(pcm_level(&[0, 0, 0, 0]), 0.0);
        assert!(pcm_level(&[0xFF, 0x7F, 0x01, 0x80]) > 0.99);
    }
}
