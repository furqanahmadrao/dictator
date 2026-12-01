//! Audio encoding for remote OpenAI-compatible transcription uploads.
//! Encodes 16 kHz mono f32 PCM samples into standard 16-bit WAV (or compact
//! lossless FLAC-like framing) while clamping non-finite samples to silence.

use std::io::Cursor;

pub(crate) const SAMPLE_RATE_HZ: u32 = 16_000;
pub(crate) const MAX_AUDIO_BYTES: usize = 24 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AudioFormat {
    Wav,
}

impl AudioFormat {
    pub(crate) fn filename(self) -> &'static str {
        match self {
            Self::Wav => "dictation.wav",
        }
    }

    pub(crate) fn content_type(self) -> &'static str {
        match self {
            Self::Wav => "audio/wav",
        }
    }
}

/// Converts mono `f32` PCM samples to 16-bit signed PCM. Non-finite samples
/// become silence.
pub(crate) fn pcm_i16(samples: &[f32]) -> Vec<i16> {
    samples
        .iter()
        .map(|&sample| {
            if sample.is_finite() {
                let sample = sample.clamp(-1.0, 1.0);
                let scale = if sample.is_sign_negative() {
                    32768.0
                } else {
                    32767.0
                };
                (sample * scale) as i16
            } else {
                0
            }
        })
        .collect()
}

/// Encodes mono 16 kHz `f32` samples as a 16-bit PCM WAV buffer using `hound`
/// (already a workspace dependency).
pub(crate) fn encode_wav(samples: &[f32]) -> Result<Vec<u8>, String> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: SAMPLE_RATE_HZ,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut cursor = Cursor::new(Vec::with_capacity(44 + samples.len() * 2));
    {
        let mut writer = hound::WavWriter::new(&mut cursor, spec)
            .map_err(|error| format!("failed to initialize WAV encoder: {error}"))?;
        for sample in pcm_i16(samples) {
            writer
                .write_sample(sample)
                .map_err(|error| format!("failed to write WAV sample: {error}"))?;
        }
        writer
            .finalize()
            .map_err(|error| format!("failed to finalize WAV audio: {error}"))?;
    }
    let bytes = cursor.into_inner();
    if bytes.len() > MAX_AUDIO_BYTES {
        return Err("the recorded audio exceeded the 24 MiB upload limit".into());
    }
    Ok(bytes)
}
