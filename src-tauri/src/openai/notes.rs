use serde::{Deserialize, Serialize};

use super::{
    openai_api_key, openai_client, should_retry_request_error, should_retry_status,
    sleep_before_retry, OPENAI_MAX_ATTEMPTS,
};

const NOTES_MODEL: &str = "gpt-4o-mini";

#[derive(Serialize)]
struct ChatCompletionRequest {
    model: &'static str,
    messages: Vec<ChatMessage>,
    temperature: f32,
}

#[derive(Serialize)]
struct ChatMessage {
    role: &'static str,
    content: String,
}

#[derive(Deserialize)]
struct ChatCompletionResponse {
    choices: Vec<ChatChoice>,
}

#[derive(Deserialize)]
struct ChatChoice {
    message: ChatChoiceMessage,
}

#[derive(Deserialize)]
struct ChatChoiceMessage {
    content: String,
}

pub async fn generate_notes(title: &str, transcript: &str) -> Result<String, String> {
    let api_key = openai_api_key()?;
    let clean_transcript = transcript.trim();

    if clean_transcript.is_empty() {
        return Err(
            "Transcript is empty; transcribe the meeting before generating notes".to_string(),
        );
    }

    let request = ChatCompletionRequest {
        model: NOTES_MODEL,
        temperature: 0.2,
        messages: vec![
            ChatMessage {
                role: "system",
                content: "You turn raw meeting transcripts into concise, useful markdown notes. Prefer concrete facts over generic phrasing. If something is unclear, say so briefly.".to_string(),
            },
            ChatMessage {
                role: "user",
                content: format!(
                    "Meeting title: {title}\n\nTranscript:\n{clean_transcript}\n\nCreate concise markdown notes with exactly these sections, in this order:\n\n## Summary\n- 3-5 bullets covering the main outcomes and status updates.\n\n## Key Decisions\n- Bullets for decisions made.\n- Use '- None captured.' if none are present.\n\n## Action Items\n- Checklist items only.\n- Use '- [ ] **Owner:** Task' when an owner is clear.\n- Use '- [ ] Task' when no owner is clear.\n- Use '- None captured.' if none are present.\n\n## Follow-Ups\n- Bullets for open questions, risks, or follow-ups.\n- Use '- None captured.' if none are present.\n\nFormatting rules:\n- Put one blank line between sections.\n- Keep each bullet to one sentence when possible.\n- Do not add an introduction or conclusion."
                ),
            },
        ],
    };

    let client = openai_client()?;
    let mut last_error = None;

    for attempt in 1..=OPENAI_MAX_ATTEMPTS {
        let response = match client
            .post("https://api.openai.com/v1/chat/completions")
            .bearer_auth(&api_key)
            .json(&request)
            .send()
            .await
        {
            Ok(response) => response,
            Err(error) => {
                let error_msg = format!("OpenAI notes request failed: {error}");

                if should_retry_request_error(&error) && attempt < OPENAI_MAX_ATTEMPTS {
                    last_error = Some(error_msg);
                    sleep_before_retry(attempt, None).await;
                    continue;
                }

                return Err(error_msg);
            }
        };

        let status = response.status();

        if status.is_success() || !should_retry_status(status) || attempt >= OPENAI_MAX_ATTEMPTS {
            return parse_notes_response(response).await;
        }

        last_error = Some(format!("OpenAI notes generation failed ({status})"));
        let headers = response.headers().clone();
        sleep_before_retry(attempt, Some(&headers)).await;
    }

    Err(last_error.unwrap_or_else(|| "OpenAI notes request did not run".to_string()))
}

async fn parse_notes_response(response: reqwest::Response) -> Result<String, String> {
    let status = response.status();

    if !status.is_success() {
        let body = response
            .text()
            .await
            .unwrap_or_else(|_| "Could not read OpenAI error response".to_string());
        return Err(format!("OpenAI notes generation failed ({status}): {body}"));
    }

    let completion = response
        .json::<ChatCompletionResponse>()
        .await
        .map_err(|error| format!("Could not parse OpenAI notes response: {error}"))?;

    completion
        .choices
        .into_iter()
        .next()
        .map(|choice| choice.message.content)
        .filter(|content| !content.trim().is_empty())
        .ok_or_else(|| "OpenAI returned empty notes".to_string())
}
