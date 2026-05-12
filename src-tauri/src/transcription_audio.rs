use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::SystemTime,
};

use hound::{SampleFormat, WavReader, WavSpec, WavWriter};

pub const TRANSCRIPTION_SAMPLE_RATE: u32 = 16_000;
pub const TRANSCRIPTION_CHANNELS: u16 = 1;
pub const OPENAI_CHUNK_SECONDS: usize = 10 * 60;
pub const OPENAI_CHUNK_OVERLAP_SECONDS: usize = 5;

pub struct PreparedAudio {
    pub path: PathBuf,
    pub chunks: Vec<PreparedAudioChunk>,
    temp_files: Vec<PathBuf>,
}

pub struct PreparedAudioChunk {
    pub path: PathBuf,
    pub start_seconds: f64,
}

pub struct PreparedWhisperXAudio {
    pub path: PathBuf,
    temp_files: Vec<PathBuf>,
}

impl Drop for PreparedAudio {
    fn drop(&mut self) {
        for path in &self.temp_files {
            let _ = fs::remove_file(path);
        }
    }
}

impl Drop for PreparedWhisperXAudio {
    fn drop(&mut self) {
        for path in &self.temp_files {
            let _ = fs::remove_file(path);
        }
    }
}

pub fn prepare_for_transcription(path: &Path) -> Result<PreparedAudio, String> {
    let (source_path, temp_files) = normalized_audio_source(path);
    let samples = read_normalized_mono_samples(&source_path)?;

    if samples.is_empty() {
        return Err("Recording contains no audio samples".to_string());
    }

    let (chunks, temp_files) = prepare_openai_chunks(&source_path, &samples, temp_files)?;

    Ok(PreparedAudio {
        path: source_path,
        chunks,
        temp_files,
    })
}

pub fn prepare_for_whisperx(path: &Path) -> Result<PreparedWhisperXAudio, String> {
    let (source_path, temp_files) = normalized_audio_source(path);

    Ok(PreparedWhisperXAudio {
        path: source_path,
        temp_files,
    })
}

fn normalized_audio_source(path: &Path) -> (PathBuf, Vec<PathBuf>) {
    match normalize_with_ffmpeg(path) {
        Ok(normalized_path) => {
            eprintln!(
                "Prepared transcription audio with ffmpeg: {}",
                normalized_path.display()
            );
            (normalized_path.clone(), vec![normalized_path])
        }
        Err(error) => {
            eprintln!(
                "ffmpeg transcription preprocessing unavailable; using Rust WAV path: {error}"
            );
            (path.to_path_buf(), Vec::new())
        }
    }
}

fn normalize_with_ffmpeg(path: &Path) -> Result<PathBuf, String> {
    let output_dir = std::env::temp_dir().join("my-note-taker-transcription");
    fs::create_dir_all(&output_dir)
        .map_err(|error| format!("Could not create transcription temp directory: {error}"))?;
    let output_path = output_dir.join(format!("{}-normalized.wav", unique_chunk_prefix(path)));

    let output = Command::new("ffmpeg")
        .arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-y")
        .arg("-i")
        .arg(path)
        .arg("-ar")
        .arg(TRANSCRIPTION_SAMPLE_RATE.to_string())
        .arg("-ac")
        .arg(TRANSCRIPTION_CHANNELS.to_string())
        .arg("-c:a")
        .arg("pcm_s16le")
        .arg(&output_path)
        .output()
        .map_err(|error| format!("Could not run ffmpeg: {error}"))?;

    if !output.status.success() {
        let _ = fs::remove_file(&output_path);
        return Err(format!(
            "ffmpeg failed ({}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    Ok(output_path)
}

fn prepare_openai_chunks(
    source_path: &Path,
    samples: &[i16],
    mut temp_files: Vec<PathBuf>,
) -> Result<(Vec<PreparedAudioChunk>, Vec<PathBuf>), String> {
    let chunk_samples = OPENAI_CHUNK_SECONDS * TRANSCRIPTION_SAMPLE_RATE as usize;

    if samples.len() <= chunk_samples {
        return Ok((
            vec![PreparedAudioChunk {
                path: source_path.to_path_buf(),
                start_seconds: 0.0,
            }],
            temp_files,
        ));
    }

    let overlap_samples = OPENAI_CHUNK_OVERLAP_SECONDS * TRANSCRIPTION_SAMPLE_RATE as usize;
    let step_samples = chunk_samples.saturating_sub(overlap_samples).max(1);
    let output_dir = source_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(std::env::temp_dir);
    let prefix = unique_chunk_prefix(source_path);
    let mut chunks = Vec::new();
    let mut start = 0usize;

    while start < samples.len() {
        let end = (start + chunk_samples).min(samples.len());
        let chunk_path = output_dir.join(format!("{prefix}-chunk-{:03}.wav", chunks.len() + 1));
        write_mono_wav(&chunk_path, &samples[start..end])?;
        temp_files.push(chunk_path.clone());
        chunks.push(PreparedAudioChunk {
            path: chunk_path,
            start_seconds: start as f64 / TRANSCRIPTION_SAMPLE_RATE as f64,
        });

        if end == samples.len() {
            break;
        }

        start = start.saturating_add(step_samples);
    }

    Ok((chunks, temp_files))
}

fn write_mono_wav(path: &Path, samples: &[i16]) -> Result<(), String> {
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

fn read_normalized_mono_samples(path: &Path) -> Result<Vec<i16>, String> {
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

fn unique_chunk_prefix(path: &Path) -> String {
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

        let reader = WavReader::open(&prepared.path).expect("normalized wav should open");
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
        assert_eq!(prepared.chunks.len(), 1);
        assert_eq!(prepared.chunks[0].start_seconds, 0.0);

        let _ = fs::remove_file(path);
    }

    #[test]
    fn prepare_for_transcription_keeps_short_audio_together() {
        let samples = vec![1_000; TRANSCRIPTION_SAMPLE_RATE as usize * 6 * 60];
        let path = write_test_wav("large", 1, TRANSCRIPTION_SAMPLE_RATE, &samples);

        let prepared = prepare_for_transcription(&path).expect("large audio should normalize");

        let reader = WavReader::open(&prepared.path).expect("normalized wav should open");
        let prepared_samples = reader
            .into_samples::<i16>()
            .collect::<Result<Vec<_>, _>>()
            .expect("normalized samples should read");
        assert_eq!(prepared_samples.len(), samples.len());
        assert_eq!(prepared.chunks.len(), 1);
        assert_eq!(prepared.chunks[0].start_seconds, 0.0);

        let _ = fs::remove_file(path);
    }

    #[test]
    fn prepare_for_transcription_chunks_long_audio() {
        let samples = vec![1_000; TRANSCRIPTION_SAMPLE_RATE as usize * 12 * 60];
        let path = write_test_wav("chunked", 1, TRANSCRIPTION_SAMPLE_RATE, &samples);

        let prepared = prepare_for_transcription(&path).expect("long audio should chunk");

        assert_eq!(prepared.chunks.len(), 2);
        assert_eq!(prepared.chunks[0].start_seconds, 0.0);
        assert_eq!(prepared.chunks[1].start_seconds, 595.0);

        let first_chunk =
            WavReader::open(&prepared.chunks[0].path).expect("first chunk should open");
        assert_eq!(
            first_chunk.duration(),
            TRANSCRIPTION_SAMPLE_RATE * OPENAI_CHUNK_SECONDS as u32
        );
        let second_chunk =
            WavReader::open(&prepared.chunks[1].path).expect("second chunk should open");
        assert_eq!(second_chunk.duration(), TRANSCRIPTION_SAMPLE_RATE * 125);

        let _ = fs::remove_file(path);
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
