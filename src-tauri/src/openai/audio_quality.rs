use std::path::Path;

use hound::{SampleFormat, WavReader};

const MIN_TRANSCRIPTION_DURATION_SECONDS: f32 = 1.0;
const MIN_PEAK_AMPLITUDE: i16 = 512;
const MIN_NORMALIZED_RMS: f32 = 0.003;
const SPEECH_FRAME_RMS_THRESHOLD: f32 = 0.01;
const MIN_SPEECH_FRAME_RATIO: f32 = 0.02;
const AUDIO_ANALYSIS_FRAME_MS: u32 = 30;

#[derive(Debug)]
pub struct AudioQuality {
    pub duration_seconds: f32,
    pub peak_amplitude: i16,
    pub normalized_rms: f32,
    pub speech_frame_ratio: f32,
}

pub fn validate_audio_quality(path: &Path) -> Result<AudioQuality, String> {
    let mut reader = WavReader::open(path)
        .map_err(|error| format!("Could not inspect recording audio: {error}"))?;
    let spec = reader.spec();

    if spec.channels == 0 || spec.sample_rate == 0 {
        return Err("Recording has an invalid audio format".to_string());
    }

    if spec.sample_format != SampleFormat::Int || spec.bits_per_sample != 16 {
        return Err(format!(
            "Recording must be 16-bit PCM WAV for reliable transcription checks; found {:?} with {} bits per sample",
            spec.sample_format, spec.bits_per_sample
        ));
    }

    let samples = reader
        .samples::<i16>()
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("Could not read recording samples: {error}"))?;

    if samples.is_empty() {
        return Err("Recording contains no audio samples".to_string());
    }

    let channel_count = spec.channels as usize;
    let frame_count = samples.len() / channel_count;
    let duration_seconds = frame_count as f32 / spec.sample_rate as f32;

    if duration_seconds < MIN_TRANSCRIPTION_DURATION_SECONDS {
        return Err(format!(
            "Recording is too short to transcribe reliably ({duration_seconds:.1}s). Record at least {MIN_TRANSCRIPTION_DURATION_SECONDS:.0}s of microphone audio."
        ));
    }

    let mut peak_amplitude = 0i16;
    let mut sum_squares = 0.0f64;

    for sample in &samples {
        let amplitude = sample.saturating_abs();
        peak_amplitude = peak_amplitude.max(amplitude);
        let normalized = *sample as f64 / i16::MAX as f64;
        sum_squares += normalized * normalized;
    }

    let normalized_rms = (sum_squares / samples.len() as f64).sqrt() as f32;
    let frame_samples =
        ((spec.sample_rate as u64 * spec.channels as u64 * AUDIO_ANALYSIS_FRAME_MS as u64) / 1000)
            .max(1) as usize;
    let analyzed_frames = samples
        .chunks(frame_samples)
        .filter(|frame| !frame.is_empty());
    let mut speech_like_frames = 0usize;
    let mut total_frames = 0usize;

    for frame in analyzed_frames {
        let frame_rms = (frame
            .iter()
            .map(|sample| {
                let normalized = *sample as f32 / i16::MAX as f32;
                normalized * normalized
            })
            .sum::<f32>()
            / frame.len() as f32)
            .sqrt();

        if frame_rms >= SPEECH_FRAME_RMS_THRESHOLD {
            speech_like_frames += 1;
        }
        total_frames += 1;
    }

    let speech_frame_ratio = if total_frames == 0 {
        0.0
    } else {
        speech_like_frames as f32 / total_frames as f32
    };

    if peak_amplitude < MIN_PEAK_AMPLITUDE {
        return Err(format!(
            "Recording appears silent or muted. Peak microphone level was {peak_amplitude}; check the selected microphone and input gain."
        ));
    }

    if normalized_rms < MIN_NORMALIZED_RMS {
        return Err(format!(
            "Recording is too quiet to transcribe reliably (RMS {normalized_rms:.4}). Move closer to the microphone or increase input gain."
        ));
    }

    if speech_frame_ratio < MIN_SPEECH_FRAME_RATIO {
        return Err(format!(
            "Recording does not contain enough speech-like microphone audio ({:.1}% of frames). Check the selected microphone before transcribing.",
            speech_frame_ratio * 100.0
        ));
    }

    Ok(AudioQuality {
        duration_seconds,
        peak_amplitude,
        normalized_rms,
        speech_frame_ratio,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use hound::{SampleFormat, WavSpec, WavWriter};
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    #[test]
    fn validate_audio_quality_rejects_silent_recording() {
        let path = write_test_wav("silent", &[0; 16_000]);

        let error = validate_audio_quality(&path).expect_err("silent audio should be rejected");

        assert!(error.contains("appears silent"));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn validate_audio_quality_rejects_short_recording() {
        let path = write_test_wav("short", &[4_000; 8_000]);

        let error = validate_audio_quality(&path).expect_err("short audio should be rejected");

        assert!(error.contains("too short"));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn validate_audio_quality_accepts_audible_recording() {
        let samples = (0..16_000)
            .map(|index| if index % 80 < 40 { 6_000 } else { -6_000 })
            .collect::<Vec<_>>();
        let path = write_test_wav("audible", &samples);

        let quality = validate_audio_quality(&path).expect("audible audio should pass");

        assert_eq!(quality.peak_amplitude, 6_000);
        assert!(quality.normalized_rms > MIN_NORMALIZED_RMS);
        assert!(quality.speech_frame_ratio > MIN_SPEECH_FRAME_RATIO);
        let _ = fs::remove_file(path);
    }

    fn write_test_wav(name: &str, samples: &[i16]) -> std::path::PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time should be valid")
            .as_nanos();
        let path = std::env::temp_dir().join(format!("my-note-taker-{name}-{unique}.wav"));
        let spec = WavSpec {
            channels: 1,
            sample_rate: 16_000,
            bits_per_sample: 16,
            sample_format: SampleFormat::Int,
        };
        let mut writer = WavWriter::create(&path, spec).expect("test wav should be writable");

        for sample in samples {
            writer
                .write_sample(*sample)
                .expect("test sample should be writable");
        }
        writer.finalize().expect("test wav should finalize");

        path
    }
}
