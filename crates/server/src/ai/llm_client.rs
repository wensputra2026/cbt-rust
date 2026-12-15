use crate::error::{AppError, AppResult};
use crate::state::AppState;
use cbt_shared::kurmer_ai::AiProviderStatus;
use serde_json::{json, Value};

/// Mengecek kesiapan konfigurasi AI dan status antrean `ai_grading_jobs`.
pub async fn get_ai_provider_status(state: &AppState) -> AppResult<AiProviderStatus> {
    let cfg = &state.config;
    let configured = match cfg.ai_provider.as_str() {
        "disabled" | "" => false,
        "ollama" => !cfg.ai_api_base_url.trim().is_empty(),
        _ => !cfg.ai_api_key.trim().is_empty(),
    };

    let (queued, running, failed): (i64, i64, i64) = sqlx::query_as(
        "SELECT
            COALESCE(SUM(CASE WHEN status = 'queued' THEN 1 ELSE 0 END), 0),
            COALESCE(SUM(CASE WHEN status = 'running' THEN 1 ELSE 0 END), 0),
            COALESCE(SUM(CASE WHEN status = 'failed' THEN 1 ELSE 0 END), 0)
         FROM ai_grading_jobs",
    )
    .fetch_one(&state.db)
    .await
    .unwrap_or((0, 0, 0));

    Ok(AiProviderStatus {
        provider: cfg.ai_provider.clone(),
        model_generator: cfg.ai_model_generator.clone(),
        model_grader: cfg.ai_model_grader.clone(),
        configured,
        confidence_threshold: cfg.ai_confidence_review_threshold,
        queued_jobs: queued,
        running_jobs: running,
        failed_jobs: failed,
    })
}

/// Menghapus pembungkus markdown code-fence (` ```json ... ``` `) jika LLM menambahkannya.
pub fn strip_json_fence(raw: &str) -> &str {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("```") {
        let after_lang = rest
            .split_once('\n')
            .map(|(_, body)| body)
            .unwrap_or(rest);
        if let Some(clean) = after_lang.strip_suffix("```") {
            return clean.trim();
        }
        return after_lang.trim();
    }
    trimmed
}

/// Memanggil LLM dengan Structured Output (JSON Schema) menggunakan provider yang dikonfigurasi di `.env`:
/// - `gemini` (default): Google Gemini API (`generateContent` dengan `responseMimeType: "application/json"` + `responseSchema`)
/// - `openai_compat`: OpenAI / Groq / DeepSeek / OpenRouter / vLLM (`/chat/completions`)
/// - `ollama`: Ollama lokal di LAN sekolah (`/api/chat` dengan `format: json_schema`)
pub async fn call_structured_llm(
    state: &AppState,
    model: &str,
    system_prompt: &str,
    user_prompt: &str,
    json_schema: &Value,
    schema_name: &str,
) -> AppResult<Value> {
    let cfg = &state.config;
    let provider = cfg.ai_provider.as_str();
    let base = cfg.ai_api_base_url.trim_end_matches('/');

    match provider {
        "disabled" | "" => Err(AppError::BadRequest(
            "Layanan AI dinonaktifkan (AI_PROVIDER=disabled). Aktifkan AI_PROVIDER=gemini, openai_compat, atau ollama di file .env."
                .into(),
        )),
        "gemini" => {
            if cfg.ai_api_key.trim().is_empty() {
                return Err(AppError::BadRequest(
                    "AI_API_KEY belum diisi pada file .env. Silakan tambahkan kunci API Gemini (https://aistudio.google.com/apikey) atau ubah AI_PROVIDER=ollama untuk mode offline LAN sekolah."
                        .into(),
                ));
            }
            let url = format!("{base}/models/{model}:generateContent");
            let mut gen_cfg = json!({
                "temperature": 0.35,
                "responseMimeType": "application/json",
                "responseSchema": json_schema
            });
            // Batasi thinkingBudget pada model reasoning Gemini 2.5/3.x/4.x agar tidak timeout (>90s)
            let ml = model.to_ascii_lowercase();
            if !ml.contains("lite")
                && (ml.contains("2.5") || ml.contains("gemini-3") || ml.contains("gemini-4"))
            {
                if let Some(obj) = gen_cfg.as_object_mut() {
                    obj.insert("thinkingConfig".into(), json!({ "thinkingBudget": 1024 }));
                }
            }
            let payload = json!({
                "systemInstruction": {
                    "parts": [{ "text": system_prompt }]
                },
                "contents": [{
                    "role": "user",
                    "parts": [{ "text": user_prompt }]
                }],
                "generationConfig": gen_cfg
            });

            let resp = state
                .http_client
                .post(&url)
                .header("x-goog-api-key", cfg.ai_api_key.trim())
                .json(&payload)
                .send()
                .await
                .map_err(|e| {
                    AppError::BadRequest(format!("Gagal menghubungi Gemini API ({model}): {e}"))
                })?;

            let status = resp.status();
            let body_txt = resp.text().await.unwrap_or_default();
            if !status.is_success() {
                let snippet: String = body_txt.chars().take(320).collect();
                return Err(AppError::BadRequest(format!(
                    "Gemini API mengembalikan HTTP {}: {}",
                    status.as_u16(),
                    snippet
                )));
            }

            let root: Value = serde_json::from_str(&body_txt).map_err(|e| {
                AppError::Internal(format!("Respon Gemini bukan JSON valid: {e}"))
            })?;
            let text = root
                .pointer("/candidates/0/content/parts/0/text")
                .and_then(|v| v.as_str())
                .ok_or_else(|| {
                    AppError::Internal(
                        "Gemini API tidak mengembalikan teks JSON pada candidates[0].".into(),
                    )
                })?;
            let clean = strip_json_fence(text);
            serde_json::from_str::<Value>(clean).map_err(|e| {
                AppError::Internal(format!(
                    "Gagal mem-parse JSON terstruktur dari Gemini: {e}"
                ))
            })
        }
        "openai_compat" => {
            if cfg.ai_api_key.trim().is_empty() {
                return Err(AppError::BadRequest(
                    "AI_API_KEY belum diisi pada file .env untuk provider openai_compat.".into(),
                ));
            }
            let url = format!("{base}/chat/completions");
            let payload = json!({
                "model": model,
                "temperature": 0.35,
                "messages": [
                    { "role": "system", "content": system_prompt },
                    { "role": "user", "content": user_prompt }
                ],
                "response_format": {
                    "type": "json_schema",
                    "json_schema": {
                        "name": schema_name,
                        "strict": false,
                        "schema": json_schema
                    }
                }
            });

            let resp = state
                .http_client
                .post(&url)
                .bearer_auth(cfg.ai_api_key.trim())
                .json(&payload)
                .send()
                .await
                .map_err(|e| {
                    AppError::Internal(format!(
                        "Gagal menghubungi OpenAI-compatible API ({model}): {e}"
                    ))
                })?;

            let status = resp.status();
            let body_txt = resp.text().await.unwrap_or_default();
            if !status.is_success() {
                let snippet: String = body_txt.chars().take(320).collect();
                return Err(AppError::Internal(format!(
                    "OpenAI-compatible API mengembalikan HTTP {}: {}",
                    status.as_u16(),
                    snippet
                )));
            }

            let root: Value = serde_json::from_str(&body_txt).map_err(|e| {
                AppError::Internal(format!("Respon OpenAI-compatible bukan JSON valid: {e}"))
            })?;
            let text = root
                .pointer("/choices/0/message/content")
                .and_then(|v| v.as_str())
                .ok_or_else(|| {
                    AppError::Internal(
                        "Provider OpenAI-compatible tidak mengembalikan choices[0].message.content."
                            .into(),
                    )
                })?;
            let clean = strip_json_fence(text);
            serde_json::from_str::<Value>(clean).map_err(|e| {
                AppError::Internal(format!(
                    "Gagal mem-parse JSON terstruktur dari OpenAI-compatible API: {e}"
                ))
            })
        }
        "ollama" => {
            let url = format!("{base}/api/chat");
            let payload = json!({
                "model": model,
                "stream": false,
                "format": json_schema,
                "options": { "temperature": 0.35 },
                "messages": [
                    { "role": "system", "content": system_prompt },
                    { "role": "user", "content": user_prompt }
                ]
            });

            let resp = state
                .http_client
                .post(&url)
                .json(&payload)
                .send()
                .await
                .map_err(|e| {
                    AppError::Internal(format!(
                        "Gagal menghubungi Ollama lokal ({url}, model {model}): {e}"
                    ))
                })?;

            let status = resp.status();
            let body_txt = resp.text().await.unwrap_or_default();
            if !status.is_success() {
                let snippet: String = body_txt.chars().take(320).collect();
                return Err(AppError::Internal(format!(
                    "Ollama mengembalikan HTTP {}: {}",
                    status.as_u16(),
                    snippet
                )));
            }

            let root: Value = serde_json::from_str(&body_txt).map_err(|e| {
                AppError::Internal(format!("Respon Ollama bukan JSON valid: {e}"))
            })?;
            let text = root
                .pointer("/message/content")
                .and_then(|v| v.as_str())
                .ok_or_else(|| {
                    AppError::Internal("Ollama tidak mengembalikan message.content.".into())
                })?;
            let clean = strip_json_fence(text);
            serde_json::from_str::<Value>(clean).map_err(|e| {
                AppError::Internal(format!("Gagal mem-parse JSON terstruktur dari Ollama: {e}"))
            })
        }
        other => Err(AppError::BadRequest(format!(
            "AI_PROVIDER '{other}' tidak dikenali. Gunakan 'gemini', 'openai_compat', 'ollama', atau 'disabled'."
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::strip_json_fence;

    #[test]
    fn strips_markdown_json_fence() {
        let fenced = "```json\n{\"skor_diperoleh\": 8.5}\n```";
        assert_eq!(strip_json_fence(fenced), "{\"skor_diperoleh\": 8.5}");
        assert_eq!(strip_json_fence("{\"a\":1}"), "{\"a\":1}");
    }
}
