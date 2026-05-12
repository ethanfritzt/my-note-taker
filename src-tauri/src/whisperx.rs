use std::{
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::SystemTime,
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

const DEFAULT_WHISPERX_COMMAND: &str = "whisperx";
const DEFAULT_WHISPERX_MODEL: &str = "small";
const DEFAULT_WHISPERX_DEVICE: &str = "cpu";
const DEFAULT_WHISPERX_COMPUTE_TYPE: &str = "int8";
const DEFAULT_WHISPERX_BATCH_SIZE: &str = "8";
const DEFAULT_WHISPERX_PYTHON_VERSION: &str = "3.12";
const WHISPERX_PACKAGE: &str = "whisperx";
const WHISPERX_DEPENDENCY_CONSTRAINTS: [&str; 2] = ["torch==2.8.*", "torchaudio==2.8.*"];
const MANAGED_WHISPERX_DIR: &str = "whisperx";
const MANAGED_VENV_DIR: &str = "venv";
pub const WHISPERX_SETUP_PROGRESS_EVENT: &str = "whisperx-setup-progress";

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WhisperXStatus {
    pub installed: bool,
    pub managed_command: String,
    pub active_command: String,
    pub version: Option<String>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WhisperXSetupProgressEvent {
    pub phase: String,
    pub message: String,
    pub done: bool,
    pub success: bool,
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct TranscriptSegment {
    pub start: f64,
    pub end: f64,
    pub text: String,
    pub speaker: Option<String>,
}

#[derive(Clone, Debug)]
pub struct TranscriptWord {
    pub word: String,
    pub start: f64,
    pub end: f64,
    pub score: Option<f64>,
    pub speaker: Option<String>,
}

#[derive(Clone, Debug)]
pub struct TranscriptResult {
    pub text: String,
    pub segments: Vec<TranscriptSegment>,
    pub words: Vec<TranscriptWord>,
}

#[derive(Clone, Debug, Default)]
pub struct WhisperXOptions {
    pub device: Option<String>,
}

#[derive(Deserialize)]
struct WhisperXOutput {
    #[serde(default)]
    text: String,
    #[serde(default)]
    segments: Vec<WhisperXSegment>,
    #[serde(default)]
    word_segments: Vec<WhisperXWord>,
}

#[derive(Deserialize)]
struct WhisperXSegment {
    start: f64,
    end: f64,
    text: String,
    speaker: Option<String>,
}

#[derive(Deserialize)]
struct WhisperXWord {
    word: String,
    start: f64,
    end: f64,
    score: Option<f64>,
    speaker: Option<String>,
}

pub async fn transcribe_audio(
    audio_path: &str,
    prompt: Option<&str>,
    command_override: Option<String>,
    options: WhisperXOptions,
) -> Result<TranscriptResult, String> {
    let audio_path = Path::new(audio_path).to_path_buf();
    let prompt = prompt.map(str::to_string);

    if !audio_path.exists() {
        return Err(format!(
            "Recording file does not exist: {}",
            audio_path.display()
        ));
    }

    tauri::async_runtime::spawn_blocking(move || {
        transcribe_audio_blocking(
            &audio_path,
            prompt.as_deref(),
            command_override.as_deref(),
            &options,
        )
    })
    .await
    .map_err(|error| format!("WhisperX transcription task failed: {error}"))?
}

pub async fn check_status(app: AppHandle) -> Result<WhisperXStatus, String> {
    tauri::async_runtime::spawn_blocking(move || check_status_blocking(&app))
        .await
        .map_err(|error| format!("WhisperX status task failed: {error}"))?
}

pub async fn setup(app: AppHandle) -> Result<WhisperXStatus, String> {
    tauri::async_runtime::spawn_blocking(move || setup_blocking(&app))
        .await
        .map_err(|error| format!("WhisperX setup task failed: {error}"))?
}

pub fn managed_command(app: &AppHandle) -> Result<Option<String>, String> {
    let command = managed_whisperx_command(app)?;

    Ok(command
        .exists()
        .then(|| command.to_string_lossy().to_string()))
}

fn transcribe_audio_blocking(
    audio_path: &Path,
    prompt: Option<&str>,
    command_override: Option<&str>,
    options: &WhisperXOptions,
) -> Result<TranscriptResult, String> {
    let prepared_audio = crate::transcription_audio::prepare_for_whisperx(audio_path)?;
    let output_dir = whisperx_output_dir(audio_path)?;
    let result = run_whisperx(
        &prepared_audio.path,
        &output_dir,
        prompt,
        command_override,
        options,
    )
    .and_then(|()| parse_whisperx_output(&output_dir));

    let _ = fs::remove_dir_all(&output_dir);
    result
}

fn run_whisperx(
    audio_path: &Path,
    output_dir: &Path,
    prompt: Option<&str>,
    command_override: Option<&str>,
    options: &WhisperXOptions,
) -> Result<(), String> {
    fs::create_dir_all(output_dir)
        .map_err(|error| format!("Could not create WhisperX output directory: {error}"))?;

    let command = env_value("WHISPERX_COMMAND")
        .or_else(|| command_override.map(str::to_string))
        .unwrap_or_else(|| DEFAULT_WHISPERX_COMMAND.to_string());
    let model = env_value("WHISPERX_MODEL").unwrap_or_else(|| DEFAULT_WHISPERX_MODEL.to_string());
    let device = options
        .device
        .as_deref()
        .and_then(normalize_device)
        .or_else(|| env_value("WHISPERX_DEVICE").and_then(|value| normalize_device(&value)))
        .unwrap_or_else(|| DEFAULT_WHISPERX_DEVICE.to_string());
    let compute_type = env_value("WHISPERX_COMPUTE_TYPE")
        .unwrap_or_else(|| default_compute_type(&device).to_string());
    let batch_size =
        env_value("WHISPERX_BATCH_SIZE").unwrap_or_else(|| DEFAULT_WHISPERX_BATCH_SIZE.to_string());

    let mut process = Command::new(&command);
    process
        .arg(audio_path)
        .arg("--output_dir")
        .arg(output_dir)
        .arg("--output_format")
        .arg("json")
        .arg("--model")
        .arg(&model)
        .arg("--device")
        .arg(&device)
        .arg("--compute_type")
        .arg(&compute_type)
        .arg("--batch_size")
        .arg(&batch_size)
        .arg("--verbose")
        .arg("False")
        .arg("--print_progress")
        .arg("False");

    if let Some(language) = env_value("WHISPERX_LANGUAGE")
        .or_else(crate::openai::transcription_language)
        .filter(|value| value != "auto")
    {
        process.arg("--language").arg(language);
    }

    if let Some(prompt) = prompt.map(str::trim).filter(|value| !value.is_empty()) {
        process.arg("--initial_prompt").arg(prompt);
    }

    if let Some(vad_method) = env_value("WHISPERX_VAD_METHOD") {
        process.arg("--vad_method").arg(vad_method);
    }
    if let Some(vad_onset) = env_value("WHISPERX_VAD_ONSET") {
        process.arg("--vad_onset").arg(vad_onset);
    }
    if let Some(vad_offset) = env_value("WHISPERX_VAD_OFFSET") {
        process.arg("--vad_offset").arg(vad_offset);
    }

    if env_flag("WHISPERX_DIARIZE") {
        process.arg("--diarize");
        if let Some(model) = env_value("WHISPERX_DIARIZE_MODEL") {
            process.arg("--diarize_model").arg(model);
        }
        if let Some(min_speakers) = env_value("WHISPERX_MIN_SPEAKERS") {
            process.arg("--min_speakers").arg(min_speakers);
        }
        if let Some(max_speakers) = env_value("WHISPERX_MAX_SPEAKERS") {
            process.arg("--max_speakers").arg(max_speakers);
        }
        if let Some(hf_token) = env_value("HF_TOKEN").or_else(|| env_value("WHISPERX_HF_TOKEN")) {
            process.arg("--hf_token").arg(hf_token);
        }
    }

    eprintln!(
        "Running WhisperX: command={command}, model={model}, device={device}, compute_type={compute_type}, batch_size={batch_size}"
    );

    let output = process
        .output()
        .map_err(|error| format!("Could not start WhisperX command '{command}': {error}"))?;

    if !output.status.success() {
        return Err(format!(
            "WhisperX failed with status {}\nstdout:\n{}\nstderr:\n{}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    Ok(())
}

fn normalize_device(device: &str) -> Option<String> {
    match device.trim().to_ascii_lowercase().as_str() {
        "cpu" => Some("cpu".to_string()),
        "cuda" => Some("cuda".to_string()),
        _ => None,
    }
}

fn default_compute_type(device: &str) -> &'static str {
    if device == "cuda" {
        "float16"
    } else {
        DEFAULT_WHISPERX_COMPUTE_TYPE
    }
}

fn check_status_blocking(app: &AppHandle) -> Result<WhisperXStatus, String> {
    let managed_command = managed_whisperx_command(app)?;
    let active_command = env_value("WHISPERX_COMMAND")
        .unwrap_or_else(|| managed_command.to_string_lossy().to_string());

    Ok(command_status(active_command, managed_command))
}

fn setup_blocking(app: &AppHandle) -> Result<WhisperXStatus, String> {
    emit_setup_progress(
        app,
        "starting",
        "Preparing WhisperX setup",
        false,
        false,
        None,
    );

    let managed_dir = managed_whisperx_dir(app)?;
    let venv_dir = managed_dir.join(MANAGED_VENV_DIR);
    let managed_command = managed_whisperx_command(app)?;
    let python_version = managed_python_version();

    emit_setup_progress(
        app,
        "directories",
        "Creating WhisperX install directory",
        false,
        false,
        None,
    );
    fs::create_dir_all(&managed_dir)
        .map_err(|error| format!("Could not create WhisperX install directory: {error}"))?;

    if venv_dir.exists() && !managed_venv_uses_supported_python(&venv_dir, &python_version) {
        emit_setup_progress(
            app,
            "venv",
            &format!("Replacing WhisperX virtual environment with Python {python_version}"),
            false,
            false,
            None,
        );
        fs::remove_dir_all(&venv_dir)
            .map_err(|error| format!("Could not replace WhisperX virtual environment: {error}"))?;
    }

    if !venv_dir.exists() {
        emit_setup_progress(
            app,
            "venv",
            &format!("Creating WhisperX virtual environment with Python {python_version}"),
            false,
            false,
            None,
        );
        let mut command = Command::new(uv_command());
        command
            .arg("venv")
            .arg("--python")
            .arg(&python_version)
            .arg(&venv_dir);
        run_setup_command(app, command, "create WhisperX virtual environment")?;
    } else {
        emit_setup_progress(
            app,
            "venv",
            "Using existing WhisperX virtual environment",
            false,
            false,
            None,
        );
    }

    emit_setup_progress(
        app,
        "installing",
        "Installing WhisperX dependencies. This can take several minutes.",
        false,
        false,
        None,
    );
    let mut command = Command::new(uv_command());
    command
        .arg("pip")
        .arg("install")
        .arg("--python")
        .arg(managed_python(&venv_dir))
        .arg(WHISPERX_PACKAGE)
        .args(WHISPERX_DEPENDENCY_CONSTRAINTS);
    run_setup_command(app, command, "install WhisperX")?;

    emit_setup_progress(
        app,
        "verifying",
        "Verifying WhisperX install",
        false,
        false,
        None,
    );
    let status = command_status(
        managed_command.to_string_lossy().to_string(),
        managed_command,
    );

    emit_setup_progress(
        app,
        "complete",
        if status.installed {
            "WhisperX setup complete"
        } else {
            "WhisperX setup finished but verification failed"
        },
        true,
        status.installed,
        status.error.as_deref(),
    );

    Ok(status)
}

fn run_setup_command(app: &AppHandle, mut command: Command, action: &str) -> Result<(), String> {
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().map_err(|error| {
        format!("Could not {action}: {error}. Install uv first from https://docs.astral.sh/uv/")
    })?;

    let stdout_handle = child.stdout.take().map(|stdout| {
        let app = app.clone();
        let action = action.to_string();
        thread::spawn(move || stream_setup_output(app, action, "stdout", stdout))
    });
    let stderr_handle = child.stderr.take().map(|stderr| {
        let app = app.clone();
        let action = action.to_string();
        thread::spawn(move || stream_setup_output(app, action, "stderr", stderr))
    });

    let status = child
        .wait()
        .map_err(|error| format!("Could not wait for {action}: {error}"))?;

    if let Some(handle) = stdout_handle {
        let _ = handle.join();
    }
    if let Some(handle) = stderr_handle {
        let _ = handle.join();
    }

    if !status.success() {
        let error = format!("Could not {action} ({status})");
        emit_setup_progress(app, "failed", &error, true, false, Some(&error));
        return Err(error);
    }

    Ok(())
}

fn stream_setup_output<R: std::io::Read + Send + 'static>(
    app: AppHandle,
    action: String,
    stream_name: &'static str,
    stream: R,
) {
    let reader = BufReader::new(stream);

    for line in reader.lines().map_while(Result::ok) {
        let line = line.trim();
        if !line.is_empty() {
            emit_setup_progress(
                &app,
                "installing",
                &format!("{action} {stream_name}: {line}"),
                false,
                false,
                None,
            );
        }
    }
}

fn emit_setup_progress(
    app: &AppHandle,
    phase: &str,
    message: &str,
    done: bool,
    success: bool,
    error: Option<&str>,
) {
    let _ = app.emit(
        WHISPERX_SETUP_PROGRESS_EVENT,
        WhisperXSetupProgressEvent {
            phase: phase.to_string(),
            message: message.to_string(),
            done,
            success,
            error: error.map(str::to_string),
        },
    );
}

fn command_status(active_command: String, managed_command: PathBuf) -> WhisperXStatus {
    let output = Command::new(&active_command).arg("--help").output();

    match output {
        Ok(output) if output.status.success() => WhisperXStatus {
            installed: true,
            managed_command: managed_command.to_string_lossy().to_string(),
            active_command,
            version: first_output_line(&output.stdout)
                .or_else(|| first_output_line(&output.stderr)),
            error: None,
        },
        Ok(output) => WhisperXStatus {
            installed: false,
            managed_command: managed_command.to_string_lossy().to_string(),
            active_command,
            version: None,
            error: Some(format!(
                "WhisperX command failed ({}): {}",
                output.status,
                String::from_utf8_lossy(&output.stderr).trim()
            )),
        },
        Err(error) => WhisperXStatus {
            installed: false,
            managed_command: managed_command.to_string_lossy().to_string(),
            active_command,
            version: None,
            error: Some(error.to_string()),
        },
    }
}

fn first_output_line(bytes: &[u8]) -> Option<String> {
    String::from_utf8_lossy(bytes)
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(str::to_string)
}

fn managed_whisperx_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map_err(|error| format!("Could not resolve app data directory: {error}"))
        .map(|path| path.join(MANAGED_WHISPERX_DIR))
}

fn managed_whisperx_command(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(managed_bin_dir(&managed_whisperx_dir(app)?.join(MANAGED_VENV_DIR)).join("whisperx"))
}

fn managed_python(venv_dir: &Path) -> PathBuf {
    managed_bin_dir(venv_dir).join("python")
}

fn managed_bin_dir(venv_dir: &Path) -> PathBuf {
    if cfg!(windows) {
        venv_dir.join("Scripts")
    } else {
        venv_dir.join("bin")
    }
}

fn uv_command() -> String {
    env_value("UV_COMMAND").unwrap_or_else(|| "uv".to_string())
}

fn managed_python_version() -> String {
    env_value("WHISPERX_PYTHON_VERSION")
        .unwrap_or_else(|| DEFAULT_WHISPERX_PYTHON_VERSION.to_string())
}

fn managed_venv_uses_supported_python(venv_dir: &Path, supported_version: &str) -> bool {
    let output = Command::new(managed_python(venv_dir))
        .arg("--version")
        .output();
    let Ok(output) = output else {
        return false;
    };
    if !output.status.success() {
        return false;
    }

    let version_output = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    version_output
        .split_whitespace()
        .find(|part| {
            part.chars()
                .next()
                .is_some_and(|character| character.is_ascii_digit())
        })
        .is_some_and(|version| {
            version == supported_version || version.starts_with(&format!("{supported_version}."))
        })
}

fn parse_whisperx_output(output_dir: &Path) -> Result<TranscriptResult, String> {
    let mut json_files = fs::read_dir(output_dir)
        .map_err(|error| format!("Could not read WhisperX output directory: {error}"))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|value| value.to_str()) == Some("json"))
        .collect::<Vec<_>>();

    json_files.sort();

    let result_path = json_files.first().ok_or_else(|| {
        format!(
            "WhisperX did not produce a JSON result in {}",
            output_dir.display()
        )
    })?;
    let content = fs::read_to_string(result_path)
        .map_err(|error| format!("Could not read WhisperX JSON result: {error}"))?;
    let output = serde_json::from_str::<WhisperXOutput>(&content)
        .map_err(|error| format!("Could not parse WhisperX JSON result: {error}"))?;

    let segments = output
        .segments
        .into_iter()
        .map(|segment| TranscriptSegment {
            start: segment.start,
            end: segment.end,
            text: segment.text.trim().to_string(),
            speaker: segment.speaker,
        })
        .filter(|segment| !segment.text.is_empty())
        .collect::<Vec<_>>();
    let text = if output.text.trim().is_empty() {
        segments
            .iter()
            .map(|segment| segment.text.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        output.text.trim().to_string()
    };

    if text.is_empty() {
        return Err("WhisperX returned an empty transcript".to_string());
    }

    let words = output
        .word_segments
        .into_iter()
        .map(|word| TranscriptWord {
            word: word.word.trim().to_string(),
            start: word.start,
            end: word.end,
            score: word.score,
            speaker: word.speaker,
        })
        .filter(|word| !word.word.is_empty())
        .collect::<Vec<_>>();

    Ok(TranscriptResult {
        text,
        segments,
        words,
    })
}

fn whisperx_output_dir(audio_path: &Path) -> Result<PathBuf, String> {
    let timestamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_err(|error| format!("System clock is before UNIX epoch: {error}"))?
        .as_nanos();
    let stem = audio_path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("recording")
        .chars()
        .filter(|character| character.is_ascii_alphanumeric() || *character == '-')
        .collect::<String>();

    Ok(std::env::temp_dir().join(format!(
        "my-note-taker-whisperx-{}-{timestamp}",
        if stem.is_empty() { "recording" } else { &stem }
    )))
}

fn env_value(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn env_flag(name: &str) -> bool {
    env_value(name)
        .map(|value| {
            matches!(
                value.to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            )
        })
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_whisperx_json_segments() {
        let output_dir = whisperx_output_dir(Path::new("meeting.wav")).expect("dir path");
        fs::create_dir_all(&output_dir).expect("create output dir");
        fs::write(
            output_dir.join("meeting.json"),
            r#"{"text":"Hello world.","segments":[{"start":0.0,"end":1.2,"text":" Hello world. ","speaker":"SPEAKER_00"}],"word_segments":[{"word":"Hello","start":0.0,"end":0.5,"score":0.9,"speaker":"SPEAKER_00"}]}"#,
        )
        .expect("write json");

        let result = parse_whisperx_output(&output_dir).expect("parse result");

        assert_eq!(result.text, "Hello world.");
        assert_eq!(result.segments.len(), 1);
        assert_eq!(result.segments[0].text, "Hello world.");
        assert_eq!(result.segments[0].speaker.as_deref(), Some("SPEAKER_00"));
        assert_eq!(result.words.len(), 1);
        assert_eq!(result.words[0].word, "Hello");
        let _ = fs::remove_dir_all(output_dir);
    }
}
