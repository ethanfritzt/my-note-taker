use std::{fs, path::PathBuf, time::SystemTime};

use hound::{SampleFormat, WavReader, WavSpec, WavWriter};

pub const TRANSCRIPTION_SAMPLE_RATE: u32 = 16_000;
pub const TRANSCRIPTION_CHANNELS: u16 = 1;
pub const MAX_TRANSCRIPTION_CHUNK_BYTES: u64 = 20 * 1024 * 1024;
pub const MAX_TRANSCRIPTION_CHUNK_SECONDS: u64 = 5 * 60;

const WAV_HEADER_BYTES: u64 = 44;
const BYTES_PER_SAMPLE: u64 = 2;

pub struct PreparedAudio {
    pub chunks: Vec<PreparedAudioChunk>,
}

pub struct PreparedAudioChunk {
    pub path: PathBuf,
    pub offset_seconds: f64,
}

impl Drop for PreparedAudio {
    fn drop(&mut self) {
        for chunk in &self.chunks {
            let _ = fs::remove_file(&chunk.path);
        }
    }
}

pub fn prepare_for_transcription(path: &std::path::Path) -> Result<PreparedAudio, String> {
    let samples = read_normalized_mono_samples(path)?;

    if samples.is_empty() {
        return Err("Recording contains no audio samples".to_string());
    }

    let chunk_samples = max_samples_per_chunk()?;
    let output_dir = std::env::temp_dir().join("my-note-taker-transcription");
    fs::create_dir_all(&output_dir)
        .map_err(|error| format!("Could not create transcription temp directory: {error}"))?;

    let mut chunks = Vec::new();
    for (index, chunk) in samples.chunks(chunk_samples).enumerate() {
        let chunk_path =
            output_dir.join(format!("{}-{}.wav", unique_chunk_prefix(path), index + 1));
        write_mono_wav(&chunk_path, chunk)?;
        chunks.push(PreparedAudioChunk {
            path: chunk_path,
            offset_seconds: (index * chunk_samples) as f64 / TRANSCRIPTION_SAMPLE_RATE as f64,
        });
    }

    Ok(PreparedAudio { chunks })
}

fn read_normalized_mono_samples(path: &std::path::Path) -> Result<Vec<i16>, String> {
    let mut reader = WavReader::open(path)
        .map_err(|error| format!("Could not read recording for transcription: {error}"))?;
    let spec = reader.spec();

    if spec.channels == 0 || spec.sample_rate == 0 {
        return Err("Recording has an invalid audio format".to_string());
    }

    if spec.sample_format != SampleFormat::Int || spec.bits_per_sample != 16 {
        return Err(format!(
            "Recording must be 16-bit PCM WAV before transcription preprocessing; found {:?} with {} bits per sample",
            spec.sample_format, spec.bits_per_sample
        ));
    }

    let raw_samples = reader
        .samples::<i16>()
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("Could not read recording samples: {error}"))?;

    let mono_samples = downmix_to_mono(&raw_samples, spec.channels as usize);

    if spec.sample_rate == TRANSCRIPTION_SAMPLE_RATE {
        Ok(mono_samples)
    } else {
        Ok(resample_linear(
            &mono_samples,
            spec.sample_rate,
            TRANSCRIPTION_SAMPLE_RATE,
        ))
    }
}

fn downmix_to_mono(samples: &[i16], channels: usize) -> Vec<i16> {
    samples
        .chunks_exact(channels)
        .map(|frame| {
            let sum = frame.iter().map(|sample| *sample as i32).sum::<i32>();
            (sum / channels as i32).clamp(i16::MIN as i32, i16::MAX as i32) as i16
        })
        .collect()
}

fn resample_linear(samples: &[i16], input_rate: u32, output_rate: u32) -> Vec<i16> {
    if samples.is_empty() || input_rate == 0 || output_rate == 0 {
        return Vec::new();
    }

    if input_rate == output_rate {
        return samples.to_vec();
    }

    if samples.len() == 1 {
        return samples.to_vec();
    }

    let output_len =
        (samples.len() as u64 * output_rate as u64 / input_rate as u64).max(1) as usize;

    (0..output_len)
        .map(|index| {
            let source_position = index as f64 * input_rate as f64 / output_rate as f64;
            let left_index = source_position.floor() as usize;
            let right_index = (left_index + 1).min(samples.len() - 1);
            let fraction = source_position - left_index as f64;
            let left = samples[left_index] as f64;
            let right = samples[right_index] as f64;

            (left + (right - left) * fraction)
                .round()
                .clamp(i16::MIN as f64, i16::MAX as f64) as i16
        })
        .collect()
}

fn write_mono_wav(path: &std::path::Path, samples: &[i16]) -> Result<(), String> {
    let spec = WavSpec {
        channels: TRANSCRIPTION_CHANNELS,
        sample_rate: TRANSCRIPTION_SAMPLE_RATE,
        bits_per_sample: 16,
        sample_format: SampleFormat::Int,
    };
    let mut writer = WavWriter::create(path, spec)
        .map_err(|error| format!("Could not create transcription audio chunk: {error}"))?;

    for sample in samples {
        writer
            .write_sample(*sample)
            .map_err(|error| format!("Could not write transcription audio chunk: {error}"))?;
    }

    writer
        .finalize()
        .map_err(|error| format!("Could not finalize transcription audio chunk: {error}"))
}

pub fn max_samples_per_chunk() -> Result<usize, String> {
    let audio_bytes = MAX_TRANSCRIPTION_CHUNK_BYTES
        .checked_sub(WAV_HEADER_BYTES)
        .ok_or_else(|| "Transcription chunk size is too small".to_string())?;
    let max_samples_by_bytes = (audio_bytes / BYTES_PER_SAMPLE).max(1);
    let max_samples_by_duration =
        (MAX_TRANSCRIPTION_CHUNK_SECONDS * TRANSCRIPTION_SAMPLE_RATE as u64).max(1);

    Ok(max_samples_by_bytes.min(max_samples_by_duration) as usize)
}

fn unique_chunk_prefix(path: &std::path::Path) -> String {
    let timestamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("recording")
        .chars()
        .filter(|character| character.is_ascii_alphanumeric() || *character == '-')
        .collect::<String>();

    format!(
        "{}-{timestamp}",
        if stem.is_empty() { "recording" } else { &stem }
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use hound::{WavReader, WavSpec, WavWriter};

    #[test]
    fn prepare_for_transcription_downmixes_and_resamples() {
        let path = write_test_wav(
            "stereo-24k",
            2,
            24_000,
            &(0..48_000)
                .flat_map(|index| {
                    let left = if index % 80 < 40 { 8_000 } else { -8_000 };
                    let right = if index % 80 < 40 { 4_000 } else { -4_000 };
                    [left, right]
                })
                .collect::<Vec<_>>(),
        );

        let prepared = prepare_for_transcription(&path).expect("audio should normalize");

        assert_eq!(prepared.chunks.len(), 1);
        let reader = WavReader::open(&prepared.chunks[0].path).expect("normalized wav should open");
        let spec = reader.spec();
        assert_eq!(spec.channels, 1);
        assert_eq!(spec.sample_rate, TRANSCRIPTION_SAMPLE_RATE);
        assert_eq!(spec.bits_per_sample, 16);
        let samples = reader
            .into_samples::<i16>()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(samples.len(), 32_000);
        assert!(samples.iter().any(|sample| sample.saturating_abs() > 0));

        let _ = fs::remove_file(path);
    }

    #[test]
    fn prepare_for_transcription_splits_large_audio() {
        let chunk_samples = max_samples_per_chunk().expect("chunk size should be valid");
        let samples = vec![1_000; chunk_samples + 1_000];
        let path = write_test_wav("large", 1, TRANSCRIPTION_SAMPLE_RATE, &samples);

        let prepared = prepare_for_transcription(&path).expect("large audio should split");

        assert_eq!(prepared.chunks.len(), 2);
        for chunk in &prepared.chunks {
            let size = fs::metadata(&chunk.path).expect("chunk should exist").len();
            assert!(size <= MAX_TRANSCRIPTION_CHUNK_BYTES);
        }

        let _ = fs::remove_file(path);
    }

    #[test]
    fn max_samples_per_chunk_uses_duration_cap() {
        let chunk_samples = max_samples_per_chunk().expect("chunk size should be valid");

        assert_eq!(
            chunk_samples,
            (MAX_TRANSCRIPTION_CHUNK_SECONDS * TRANSCRIPTION_SAMPLE_RATE as u64) as usize
        );
    }

    fn write_test_wav(name: &str, channels: u16, sample_rate: u32, samples: &[i16]) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "my-note-taker-preprocess-{name}-{}.wav",
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .expect("system time should be valid")
                .as_nanos()
        ));
        let spec = WavSpec {
            channels,
            sample_rate,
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
