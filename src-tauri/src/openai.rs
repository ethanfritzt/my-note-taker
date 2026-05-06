mod audio_quality;
mod notes;

use std::{
    fs,
    path::Path,
    time::{Duration, SystemTime},
};

use futures::{stream, StreamExt};
use reqwest::header::HeaderMap;
use reqwest::multipart;
use serde::Deserialize;

use audio_quality::validate_audio_quality;

pub use notes::generate_notes;

const OPENAI_TIMEOUT_SECONDS: u64 = 120;
pub(super) const OPENAI_MAX_ATTEMPTS: usize = 3;
const MAX_TRANSCRIPTION_CONCURRENCY: usize = 3;
const RETRY_BASE_DELAY_MS: u64 = 500;
const RETRY_MAX_DELAY_MS: u64 = 8_000;
const SUPPORTED_TRANSCRIPTION_MODELS: &[&str] = &[
    "gpt-4o-transcribe",
    "gpt-4o-transcribe-diarize",
    "whisper-1",
];

#[derive(Deserialize)]
struct TranscriptionResponse {
    text: String,
}

#[derive(Deserialize)]
struct DiarizedTranscriptionResponse {
    #[serde(rename = "text")]
    _text: String,
    segments: Vec<DiarizedSegment>,
}

#[derive(Deserialize)]
struct DiarizedSegment {
    #[serde(rename = "type")]
    _segment_type: String,
    #[serde(rename = "id")]
    _id: String,
    start: f64,
    #[serde(rename = "end")]
    _end: f64,
    text: String,
    speaker: String,
}

pub fn transcription_language() -> Option<String> {
    clean_env_value("OPENAI_TRANSCRIPTION_LANGUAGE")
}

pub fn transcription_prompt() -> Option<String> {
    clean_env_value("OPENAI_TRANSCRIPTION_PROMPT")
}

fn clean_env_value(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty() && value != "auto")
}

fn is_diarize_model(model: &str) -> bool {
    model == "gpt-4o-transcribe-diarize"
}

fn validate_transcription_model(model: &str) -> Result<&str, String> {
    let model = model.trim();

    if SUPPORTED_TRANSCRIPTION_MODELS.contains(&model) {
        Ok(model)
    } else {
        Err(format!(
            "Unsupported transcription model '{model}'. Choose one of: {}",
            SUPPORTED_TRANSCRIPTION_MODELS.join(", ")
        ))
    }
}

fn format_timestamp(seconds: f64) -> String {
    let total_seconds = seconds as u64;
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let secs = total_seconds % 60;
    if hours > 0 {
        format!("{:02}:{:02}:{:02}", hours, minutes, secs)
    } else {
        format!("{:02}:{:02}", minutes, secs)
    }
}

fn format_diarized_segments(segments: &[DiarizedSegment], offset_seconds: f64) -> String {
    segments
        .iter()
        .map(|segment| {
            let adjusted_start = segment.start + offset_seconds;
            format!(
                "[{}] {}: {}",
                format_timestamp(adjusted_start),
                segment.speaker,
                segment.text.trim()
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub async fn transcribe_audio(audio_path: &str, model: &str) -> Result<String, String> {
    let api_key = openai_api_key()?;
    let model = validate_transcription_model(model)?.to_string();

    let path = Path::new(audio_path).to_path_buf();

    if !path.exists() {
        return Err(format!("Recording file does not exist: {audio_path}"));
    }

    let (quality, prepared_audio) = tauri::async_runtime::spawn_blocking(move || {
        let quality = validate_audio_quality(&path)?;
        let prepared_audio = crate::transcription_audio::prepare_for_transcription(&path)?;

        Ok::<_, String>((quality, prepared_audio))
    })
    .await
    .map_err(|error| format!("Transcription audio preparation task failed: {error}"))??;

    eprintln!(
        "Transcription audio quality: duration={:.2}s, peak={}, rms={:.4}, speech_frame_ratio={:.3}, chunks={}",
        quality.duration_seconds,
        quality.peak_amplitude,
        quality.normalized_rms,
        quality.speech_frame_ratio,
        prepared_audio.chunks.len()
    );

    for (index, chunk) in prepared_audio.chunks.iter().enumerate() {
        if let Ok(metadata) = fs::metadata(&chunk.path) {
            let audio_bytes = metadata.len().saturating_sub(44);
            let duration_seconds = audio_bytes as f64
                / crate::transcription_audio::TRANSCRIPTION_SAMPLE_RATE as f64
                / 2.0;
            eprintln!(
                "Transcription chunk {}/{}: duration={:.2}s, size={:.2}MB",
                index + 1,
                prepared_audio.chunks.len(),
                duration_seconds,
                metadata.len() as f64 / 1024.0 / 1024.0
            );
        }
    }

    let client = openai_client()?;

    let chunk_count = prepared_audio.chunks.len();
    let upload_inputs = prepared_audio
        .chunks
        .iter()
        .enumerate()
        .map(|(index, chunk)| (index + 1, chunk.path.clone(), chunk.offset_seconds))
        .collect::<Vec<_>>();

    let results = stream::iter(upload_inputs.into_iter().map(
        |(chunk_index, chunk_path, offset_seconds)| {
            let client = client.clone();
            let api_key = api_key.clone();
            let model = model.clone();

            async move {
                transcribe_audio_chunk(
                    &client,
                    &api_key,
                    &model,
                    &chunk_path,
                    chunk_index,
                    chunk_count,
                    offset_seconds,
                )
                .await
            }
        },
    ))
    .buffered(MAX_TRANSCRIPTION_CONCURRENCY)
    .collect::<Vec<_>>()
    .await;

    let mut transcripts = Vec::new();
    for result in results {
        let transcript = result?;
        if !transcript.trim().is_empty() {
            transcripts.push(transcript.trim().to_string());
        }
    }

    if transcripts.is_empty() {
        return Err("OpenAI returned an empty transcript for all audio chunks".to_string());
    }

    Ok(transcripts.join("\n"))
}

async fn transcribe_audio_chunk(
    client: &reqwest::Client,
    api_key: &str,
    model: &str,
    path: &Path,
    chunk_index: usize,
    chunk_count: usize,
    offset_seconds: f64,
) -> Result<String, String> {
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("recording.wav")
        .to_string();

    // Read audio bytes once, outside the retry loop.
    let audio = fs::read(path).map_err(|error| {
        format!("Could not read normalized recording chunk {chunk_index}/{chunk_count}: {error}")
    })?;

    let mut last_error = None;

    for attempt in 1..=OPENAI_MAX_ATTEMPTS {
        let file_part = multipart::Part::bytes(audio.clone())
            .file_name(file_name.clone())
            .mime_str("audio/wav")
            .map_err(|error| {
                format!(
                    "Could not prepare recording chunk {chunk_index}/{chunk_count} upload: {error}"
                )
            })?;

        let mut form = multipart::Form::new()
            .text("model", model.to_string())
            .text("temperature", "0")
            .part("file", file_part);

        if let Some(language) = transcription_language() {
            form = form.text("language", language);
        }

        // Diarize model does not support the prompt parameter.
        if !is_diarize_model(model) {
            if let Some(prompt) = transcription_prompt() {
                form = form.text("prompt", prompt);
            }
        }

        // Diarize model requires chunking_strategy for audio longer than 30 seconds
        // and must use diarized_json to receive speaker annotations.
        if is_diarize_model(model) {
            form = form.text("chunking_strategy", "auto");
            form = form.text("response_format", "diarized_json");
        } else {
            form = form.text("response_format", "json");
        }

        let response = client
            .post("https://api.openai.com/v1/audio/transcriptions")
            .bearer_auth(api_key)
            .multipart(form)
            .send()
            .await;

        let response = match response {
            Ok(response) => response,
            Err(error) => {
                let error_msg = format!(
                    "OpenAI transcription request failed for chunk {chunk_index}/{chunk_count}: {error}"
                );
                eprintln!("{error_msg}");
                if should_retry_request_error(&error) && attempt < OPENAI_MAX_ATTEMPTS {
                    last_error = Some(error_msg);
                    sleep_before_retry(attempt, None).await;
                    continue;
                }
                return Err(error_msg);
            }
        };

        let status = response.status();

        if !status.is_success() {
            let headers = response.headers().clone();
            let body = response
                .text()
                .await
                .unwrap_or_else(|_| "Could not read OpenAI error response".to_string());
            let error = format!(
                "OpenAI transcription failed for chunk {chunk_index}/{chunk_count} ({status}): {body}"
            );

            if should_retry_status(status) && attempt < OPENAI_MAX_ATTEMPTS {
                last_error = Some(error);
                sleep_before_retry(attempt, Some(&headers)).await;
                continue;
            }

            return Err(error);
        }

        // Parse response based on model type.
        if is_diarize_model(model) {
            let diarized = response
                .json::<DiarizedTranscriptionResponse>()
                .await
                .map_err(|error| {
                    format!(
                        "Could not parse OpenAI diarized transcription response for chunk {chunk_index}/{chunk_count}: {error}"
                    )
                })?;

            let formatted = format_diarized_segments(&diarized.segments, offset_seconds);
            return Ok(formatted);
        } else {
            let transcription = response
                .json::<TranscriptionResponse>()
                .await
                .map_err(|error| {
                    format!(
                        "Could not parse OpenAI transcription response for chunk {chunk_index}/{chunk_count}: {error}"
                    )
                })?;

            return Ok(transcription.text);
        }
    }

    Err(last_error.unwrap_or_else(|| {
        format!("OpenAI transcription failed for chunk {chunk_index}/{chunk_count}")
    }))
}

pub(super) fn should_retry_request_error(error: &reqwest::Error) -> bool {
    error.is_timeout() || error.is_connect()
}

pub fn openai_api_key() -> Result<String, String> {
    let api_key = std::env::var("OPENAI_API_KEY")
        .map_err(|_| "OPENAI_API_KEY is not configured in .env".to_string())?;

    if api_key.trim().is_empty() {
        return Err("OPENAI_API_KEY is empty".to_string());
    }

    Ok(api_key)
}

pub(super) fn openai_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(OPENAI_TIMEOUT_SECONDS))
        .build()
        .map_err(|error| format!("Could not create OpenAI HTTP client: {error}"))
}

pub(super) fn should_retry_status(status: reqwest::StatusCode) -> bool {
    status == reqwest::StatusCode::TOO_MANY_REQUESTS || status.is_server_error()
}

pub(super) async fn sleep_before_retry(attempt: usize, headers: Option<&HeaderMap>) {
    let delay = retry_after_delay(headers).unwrap_or_else(|| retry_backoff_delay(attempt));

    tokio::time::sleep(delay).await;
}

fn retry_after_delay(headers: Option<&HeaderMap>) -> Option<Duration> {
    headers?
        .get(reqwest::header::RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse::<u64>()
        .ok()
        .map(Duration::from_secs)
}

fn retry_backoff_delay(attempt: usize) -> Duration {
    let exponent = attempt.saturating_sub(1).min(6) as u32;
    let base = RETRY_BASE_DELAY_MS.saturating_mul(2u64.saturating_pow(exponent));
    let capped = base.min(RETRY_MAX_DELAY_MS);
    let jitter = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|duration| duration.subsec_millis() as u64 % 250)
        .unwrap_or(0);

    Duration::from_millis((capped + jitter).min(RETRY_MAX_DELAY_MS))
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
    fn test_diarize_api_with_real_openai() {
        let api_key = std::env::var("OPENAI_API_KEY").unwrap_or_default();
        if api_key.trim().is_empty() {
            eprintln!("Skipping diarize API test: OPENAI_API_KEY not set");
            return;
        }

        let path = create_test_wav();
        let runtime = tokio::runtime::Runtime::new().expect("tokio runtime");
        let result = runtime.block_on(async {
            transcribe_audio(path.to_str().unwrap(), "gpt-4o-transcribe-diarize").await
        });

        match result {
            Ok(transcript) => {
                eprintln!("DIARIZE TEST SUCCESS:\n{transcript}");
                assert!(!transcript.is_empty());
            }
            Err(error) => {
                eprintln!("DIARIZE TEST FAILED:\n{error}");
                panic!("Diarize API test failed. See stderr for full error.");
            }
        }

        let _ = fs::remove_file(path);
    }

    fn create_test_wav() -> std::path::PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time should be valid")
            .as_nanos();
        let path = std::env::temp_dir().join(format!("my-note-taker-diarize-test-{unique}.wav"));

        let spec = WavSpec {
            channels: 1,
            sample_rate: 16_000,
            bits_per_sample: 16,
            sample_format: SampleFormat::Int,
        };
        let mut writer = WavWriter::create(&path, spec).expect("test wav should be writable");

        // Generate ~1.5 seconds of audible square wave to pass quality checks.
        for index in 0..24_000 {
            let sample = if index % 80 < 40 { 6_000i16 } else { -6_000i16 };
            writer
                .write_sample(sample)
                .expect("test sample should be writable");
        }

        writer.finalize().expect("test wav should finalize");
        path
    }
}
