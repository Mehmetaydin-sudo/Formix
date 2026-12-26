//! Blocking AI LLM HTTP clients (Ollama, Gemini, OpenAI) for Formix background worker.

use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn generate_ai_form_blocking(
    prompt: &str,
    form_name: &str,
    provider: AiProvider,
    endpoint: &str,
    model: &str,
    api_key: &str,
    base_design: Option<&FormDesign>,
    reference_image: Option<&std::path::Path>,
    lang: UiLanguage,
) -> (FormDesign, String) {
    let offline_fallback = || match base_design {
        Some(existing) => refine_form_from_prompt(existing, prompt),
        None => generate_form_from_prompt(prompt, form_name),
    };

    if provider == AiProvider::Offline {
        let design = offline_fallback();
        let note = if base_design.is_some() {
            lang.t(
                "Refined current form offline! Review changes or press Undo (Ctrl+Z).",
                "Mevcut form çevrimdışı güncellendi! Değişiklikleri inceleyin veya Geri Al (Ctrl+Z) yapın.",
            )
            .to_string()
        } else {
            lang.t(
                "Generated visual form offline! Save or press Generate Code to export.",
                "Çevrimdışı görsel form oluşturuldu! Kodu üretmek için kaydedin veya Kod Üret'e basın.",
            )
            .to_string()
        };
        return (design, note);
    }

    match call_llm_for_form_blocking(
        prompt,
        form_name,
        provider,
        endpoint,
        model,
        api_key,
        base_design,
        reference_image,
    ) {
        Ok(design) => {
            let note = match lang {
                UiLanguage::English => {
                    format!("Generated visual form via {}!", provider.display_name())
                }
                UiLanguage::Turkish => {
                    format!("{} ile görsel form oluşturuldu!", provider.display_name())
                }
            };
            (design, note)
        }
        Err(err) => {
            warn!(
                "AI provider {:?} failed ({err}); falling back to offline form generator",
                provider
            );
            let design = offline_fallback();
            let note = match lang {
                UiLanguage::English => {
                    format!("LLM unavailable ({err}); applied built-in offline engine.")
                }
                UiLanguage::Turkish => {
                    format!("LLM kullanılamadı ({err}); yerleşik çevrimdışı motor uygulandı.")
                }
            };
            (design, note)
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn call_llm_for_form_blocking(
    prompt: &str,
    form_name: &str,
    provider: AiProvider,
    endpoint: &str,
    model: &str,
    api_key: &str,
    base_design: Option<&FormDesign>,
    reference_image: Option<&std::path::Path>,
) -> Result<FormDesign, String> {
    let curl = if cfg!(target_os = "windows") {
        "curl.exe"
    } else {
        "curl"
    };
    let effective_model = if model.trim().is_empty() {
        provider.default_model()
    } else {
        model.trim()
    };
    let effective_endpoint = if endpoint.trim().is_empty() {
        provider.default_endpoint()
    } else {
        endpoint.trim()
    };

    let encoded_img: Option<(String, String)> = reference_image.and_then(|img_path| {
        let bytes = std::fs::read(img_path).ok()?;
        if bytes.is_empty() || bytes.len() > 8 * 1024 * 1024 {
            return None;
        }
        let mime = match img_path
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.to_ascii_lowercase())
            .as_deref()
        {
            Some("jpg") | Some("jpeg") => "image/jpeg",
            Some("webp") => "image/webp",
            _ => "image/png",
        };
        Some((mime.to_string(), encode_base64(&bytes)))
    });

    let system_prompt = if encoded_img.is_some() {
        AI_FORM_VISION_SYSTEM_PROMPT
    } else if base_design.is_some() {
        AI_FORM_REFINE_SYSTEM_PROMPT
    } else {
        AI_FORM_SYSTEM_PROMPT
    };

    let user_prompt = if let Some(existing) = base_design {
        build_refine_user_prompt(existing, prompt)
    } else {
        format!("Create a Formix FormDesign JSON named \"{form_name}\" for this request: {prompt}")
    };

    let (url, body_json, auth_header) = match provider {
        AiProvider::Ollama => {
            let mut body = serde_json::json!({
                "model": effective_model,
                "system": system_prompt,
                "prompt": user_prompt,
                "format": "json",
                "stream": false
            });
            if let Some((_, b64)) = &encoded_img {
                body["images"] = serde_json::json!([b64]);
            }
            (effective_endpoint.to_string(), body.to_string(), None)
        }
        AiProvider::Gemini => {
            let key = if !api_key.trim().is_empty() {
                api_key.trim().to_string()
            } else {
                std::env::var("GEMINI_API_KEY").map_err(|_| {
                    "Missing Gemini API key (set in Settings or GEMINI_API_KEY)".to_string()
                })?
            };
            let base = effective_endpoint.trim_end_matches('/');
            let url = format!("{base}/{effective_model}:generateContent?key={key}");
            let mut parts = vec![serde_json::json!({ "text": user_prompt })];
            if let Some((mime, b64)) = &encoded_img {
                parts.push(serde_json::json!({
                    "inlineData": { "mimeType": mime, "data": b64 }
                }));
            }
            let body = serde_json::json!({
                "systemInstruction": { "parts": [{ "text": system_prompt }] },
                "contents": [{ "parts": parts }],
                "generationConfig": { "responseMimeType": "application/json" }
            });
            (url, body.to_string(), None)
        }
        AiProvider::OpenAi => {
            let key = if !api_key.trim().is_empty() {
                api_key.trim().to_string()
            } else {
                std::env::var("OPENAI_API_KEY").map_err(|_| {
                    "Missing OpenAI API key (set in Settings or OPENAI_API_KEY)".to_string()
                })?
            };
            let user_content = if let Some((mime, b64)) = &encoded_img {
                serde_json::json!([
                    { "type": "text", "text": user_prompt },
                    { "type": "image_url", "image_url": { "url": format!("data:{mime};base64,{b64}") } }
                ])
            } else {
                serde_json::json!(user_prompt)
            };
            let body = serde_json::json!({
                "model": effective_model,
                "response_format": { "type": "json_object" },
                "messages": [
                    { "role": "system", "content": system_prompt },
                    { "role": "user", "content": user_content }
                ]
            });
            (
                effective_endpoint.to_string(),
                body.to_string(),
                Some(format!("Authorization: Bearer {key}")),
            )
        }
        AiProvider::Offline => return Err("offline".to_string()),
    };

    #[allow(unused_mut)]
    let mut cmd = std::process::Command::new(curl);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.args([
        "-fsSL",
        "--connect-timeout",
        "10",
        "--max-time",
        "45",
        "-X",
        "POST",
        "-H",
        "Content-Type: application/json",
    ]);
    if let Some(auth) = auth_header {
        cmd.arg("-H").arg(auth);
    }
    cmd.arg("-d").arg(&body_json).arg(&url);

    let output = cmd.output().map_err(|e| format!("curl failed: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("HTTP error: {}", stderr.trim()));
    }

    let raw_resp = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value =
        serde_json::from_str(&raw_resp).map_err(|e| format!("Invalid API JSON: {e}"))?;

    let content_text = match provider {
        AiProvider::Ollama => parsed
            .get("response")
            .and_then(|v| v.as_str())
            .unwrap_or_default(),
        AiProvider::Gemini => parsed
            .pointer("/candidates/0/content/parts/0/text")
            .and_then(|v| v.as_str())
            .unwrap_or_default(),
        AiProvider::OpenAi => parsed
            .pointer("/choices/0/message/content")
            .and_then(|v| v.as_str())
            .unwrap_or_default(),
        AiProvider::Offline => "",
    };

    parse_ai_form_json(content_text).map_err(|e| format!("Invalid FormDesign JSON: {e}"))
}

pub(super) fn call_llm_text_blocking(
    system_prompt: &str,
    user_prompt: &str,
    provider: AiProvider,
    endpoint: &str,
    model: &str,
    api_key: &str,
) -> Result<String, String> {
    let curl = if cfg!(target_os = "windows") {
        "curl.exe"
    } else {
        "curl"
    };
    let effective_model = if model.trim().is_empty() {
        provider.default_model()
    } else {
        model.trim()
    };
    let effective_endpoint = if endpoint.trim().is_empty() {
        provider.default_endpoint()
    } else {
        endpoint.trim()
    };

    let (url, body_json, auth_header): (String, String, Option<String>) = match provider {
        AiProvider::Ollama => {
            let body = serde_json::json!({
                "model": effective_model,
                "system": system_prompt,
                "prompt": user_prompt,
                "stream": false
            });
            (effective_endpoint.to_string(), body.to_string(), None)
        }
        AiProvider::Gemini => {
            let key = if !api_key.trim().is_empty() {
                api_key.trim().to_string()
            } else {
                std::env::var("GEMINI_API_KEY").map_err(|_| "Missing GEMINI_API_KEY".to_string())?
            };
            let base = effective_endpoint.trim_end_matches('/');
            let url = format!("{base}/{effective_model}:generateContent?key={key}");
            let body = serde_json::json!({
                "systemInstruction": { "parts": [{ "text": system_prompt }] },
                "contents": [{ "parts": [{ "text": user_prompt }] }]
            });
            (url, body.to_string(), None)
        }
        AiProvider::OpenAi => {
            let key = if !api_key.trim().is_empty() {
                api_key.trim().to_string()
            } else {
                std::env::var("OPENAI_API_KEY").map_err(|_| "Missing OPENAI_API_KEY".to_string())?
            };
            let body = serde_json::json!({
                "model": effective_model,
                "messages": [
                    { "role": "system", "content": system_prompt },
                    { "role": "user", "content": user_prompt }
                ]
            });
            (
                effective_endpoint.to_string(),
                body.to_string(),
                Some(format!("Authorization: Bearer {key}")),
            )
        }
        AiProvider::Offline => return Err("offline".to_string()),
    };

    #[allow(unused_mut)]
    let mut cmd = std::process::Command::new(curl);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.args([
        "-fsSL",
        "--connect-timeout",
        "10",
        "--max-time",
        "35",
        "-X",
        "POST",
        "-H",
        "Content-Type: application/json",
    ]);
    if let Some(auth) = auth_header {
        cmd.arg("-H").arg(auth);
    }
    cmd.arg("-d").arg(&body_json).arg(&url);

    let output = cmd.output().map_err(|e| format!("curl failed: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    let parsed: serde_json::Value =
        serde_json::from_slice(&output.stdout).map_err(|e| format!("Invalid API JSON: {e}"))?;
    let content = match provider {
        AiProvider::Ollama => parsed
            .get("response")
            .and_then(|v| v.as_str())
            .unwrap_or_default(),
        AiProvider::Gemini => parsed
            .pointer("/candidates/0/content/parts/0/text")
            .and_then(|v| v.as_str())
            .unwrap_or_default(),
        AiProvider::OpenAi => parsed
            .pointer("/choices/0/message/content")
            .and_then(|v| v.as_str())
            .unwrap_or_default(),
        AiProvider::Offline => "",
    };
    let trimmed = content.trim();
    if trimmed.is_empty() {
        Err("empty LLM response".to_string())
    } else {
        Ok(trimmed.to_string())
    }
}

fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}
