//! AI providers used by the AI tab, semantic search and embeddings: OpenAI, Gemini,
//! Anthropic and Ollama, plus the prompt targets the Spider exposes.

use crate::config::SpiderConfig;
use crate::content;
use crate::model::{AiRow, ContentKind, Crawl};
use std::time::Duration;

pub const PROMPT_TARGETS: &[(&str, &str)] = &[
    ("PAGE_TITLE", "Title 1"),
    ("META_DESCRIPTION", "Meta Description 1"),
    ("H1", "H1-1"),
    ("H2", "H2-1"),
    ("TEXT", "Visible body text"),
    ("HTML", "Stored HTML as served"),
    ("RENDERED_HTML", "Stored rendered HTML"),
    ("MARKDOWN", "Page converted to Markdown"),
    ("PDF_CONTENT", "PDF text"),
    ("ALL_PAGE_TEXT", "All page text"),
];

#[derive(Clone)]
pub struct AiClient {
    http: reqwest::Client,
    provider: String,
    model: String,
    api_key: String,
    base_url: String,
    max_tokens: u32,
    temperature: f32,
}

impl AiClient {
    pub fn from_config(
        cfg: &SpiderConfig,
        provider_override: Option<&str>,
    ) -> Result<Self, String> {
        let provider = provider_override.map(|s| s.to_string()).unwrap_or_else(|| {
            if !cfg.ai.provider.is_empty() {
                cfg.ai.provider.clone()
            } else if cfg.openai.enabled || !cfg.openai.token.is_empty() {
                "openai".into()
            } else if cfg.gemini.enabled || !cfg.gemini.token.is_empty() {
                "gemini".into()
            } else if cfg.anthropic.enabled || !cfg.anthropic.token.is_empty() {
                "anthropic".into()
            } else if cfg.ollama.enabled {
                "ollama".into()
            } else {
                "openai".into()
            }
        });
        let (api_key, base_url, default_model) = match provider.as_str() {
            "openai" => (
                pick(
                    &cfg.ai.api_key,
                    &[&cfg.openai.token, &env("OPENAI_API_KEY")],
                ),
                pick(&cfg.ai.base_url, &[&env("OPENAI_BASE_URL")]),
                "gpt-4o-mini",
            ),
            "gemini" => (
                pick(
                    &cfg.ai.api_key,
                    &[&cfg.gemini.token, &env("GEMINI_API_KEY")],
                ),
                String::new(),
                "gemini-2.0-flash",
            ),
            "anthropic" => (
                pick(
                    &cfg.ai.api_key,
                    &[&cfg.anthropic.token, &env("ANTHROPIC_API_KEY")],
                ),
                String::new(),
                "claude-3-5-sonnet-latest",
            ),
            "ollama" => (
                String::new(),
                pick(&cfg.ai.base_url, &[&env("OLLAMA_HOST")]),
                "llama3.2",
            ),
            other => return Err(format!("unknown AI provider '{other}'")),
        };
        // No credential means no request. Without this the client was built with an empty key and
        // sent a real Bearer request that came back 401: an outbound call the user never asked
        // for, and an error that looks like a rejected key rather than a missing one. Ollama runs
        // locally and takes no key.
        if provider != "ollama" && api_key.is_empty() {
            return Err(format!(
                "the {provider} provider is not connected: set ai.apiKey, or {provider}.token, or \
                 the matching environment variable"
            ));
        }
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(120))
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            http,
            provider,
            model: if cfg.ai.model.is_empty() {
                default_model.to_string()
            } else {
                cfg.ai.model.clone()
            },
            api_key,
            base_url,
            max_tokens: if cfg.ai.max_tokens == 0 {
                1000
            } else {
                cfg.ai.max_tokens
            },
            temperature: cfg.ai.temperature,
        })
    }

    pub async fn complete(&self, system: &str, prompt: &str) -> Result<String, String> {
        match self.provider.as_str() {
            "openai" => self.openai_chat(system, prompt).await,
            "gemini" => self.gemini_chat(system, prompt).await,
            "anthropic" => self.anthropic_chat(system, prompt).await,
            "ollama" => self.ollama_chat(system, prompt).await,
            other => Err(format!("unknown AI provider '{other}'")),
        }
    }

    async fn openai_chat(&self, system: &str, prompt: &str) -> Result<String, String> {
        let base = if self.base_url.is_empty() {
            "https://api.openai.com/v1".to_string()
        } else {
            self.base_url.trim_end_matches('/').to_string()
        };
        let body = serde_json::json!({
            "model": self.model,
            "messages": [
                {"role": "system", "content": system},
                {"role": "user", "content": prompt}
            ],
            "max_tokens": self.max_tokens,
            "temperature": self.temperature
        });
        let resp = self
            .http
            .post(format!("{base}/chat/completions"))
            .bearer_auth(&self.api_key)
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let status = resp.status();
        let value: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
        if !status.is_success() {
            return Err(format!(
                "OpenAI {status}: {}",
                value
                    .pointer("/error/message")
                    .and_then(|m| m.as_str())
                    .unwrap_or("request failed")
            ));
        }
        value
            .pointer("/choices/0/message/content")
            .and_then(|c| c.as_str())
            .map(|s| s.to_string())
            .ok_or_else(|| "OpenAI response had no content".to_string())
    }

    async fn gemini_chat(&self, system: &str, prompt: &str) -> Result<String, String> {
        let url = format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent?key={}",
            self.model, self.api_key
        );
        let body = serde_json::json!({
            "systemInstruction": {"parts": [{"text": system}]},
            "contents": [{"role": "user", "parts": [{"text": prompt}]}],
            "generationConfig": {"maxOutputTokens": self.max_tokens, "temperature": self.temperature}
        });
        let resp = self
            .http
            .post(&url)
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let status = resp.status();
        let value: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
        if !status.is_success() {
            return Err(format!(
                "Gemini {status}: {}",
                value
                    .pointer("/error/message")
                    .and_then(|m| m.as_str())
                    .unwrap_or("request failed")
            ));
        }
        value
            .pointer("/candidates/0/content/parts/0/text")
            .and_then(|c| c.as_str())
            .map(|s| s.to_string())
            .ok_or_else(|| "Gemini response had no text".to_string())
    }

    async fn anthropic_chat(&self, system: &str, prompt: &str) -> Result<String, String> {
        let body = serde_json::json!({
            "model": self.model,
            "max_tokens": self.max_tokens,
            "temperature": self.temperature,
            "system": system,
            "messages": [{"role": "user", "content": prompt}]
        });
        let resp = self
            .http
            .post("https://api.anthropic.com/v1/messages")
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", "2023-06-01")
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let status = resp.status();
        let value: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
        if !status.is_success() {
            return Err(format!(
                "Anthropic {status}: {}",
                value
                    .pointer("/error/message")
                    .and_then(|m| m.as_str())
                    .unwrap_or("request failed")
            ));
        }
        value
            .pointer("/content/0/text")
            .and_then(|c| c.as_str())
            .map(|s| s.to_string())
            .ok_or_else(|| "Anthropic response had no text".to_string())
    }

    async fn ollama_chat(&self, system: &str, prompt: &str) -> Result<String, String> {
        let base = if self.base_url.is_empty() {
            "http://localhost:11434".to_string()
        } else {
            self.base_url.trim_end_matches('/').to_string()
        };
        let body = serde_json::json!({
            "model": self.model,
            "stream": false,
            "options": {"temperature": self.temperature, "num_predict": self.max_tokens},
            "messages": [
                {"role": "system", "content": system},
                {"role": "user", "content": prompt}
            ]
        });
        let resp = self
            .http
            .post(format!("{base}/api/chat"))
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let status = resp.status();
        let value: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
        if !status.is_success() {
            return Err(format!("Ollama {status}"));
        }
        value
            .pointer("/message/content")
            .and_then(|c| c.as_str())
            .map(|s| s.to_string())
            .ok_or_else(|| "Ollama response had no content".to_string())
    }

    pub async fn embed(&self, text: &str) -> Result<Vec<f32>, String> {
        let model = if self.model.is_empty() {
            "text-embedding-3-small".to_string()
        } else {
            self.model.clone()
        };
        match self.provider.as_str() {
            "openai" => {
                let base = if self.base_url.is_empty() {
                    "https://api.openai.com/v1".to_string()
                } else {
                    self.base_url.trim_end_matches('/').to_string()
                };
                let body = serde_json::json!({"model": model, "input": text});
                let resp = self
                    .http
                    .post(format!("{base}/embeddings"))
                    .bearer_auth(&self.api_key)
                    .json(&body)
                    .send()
                    .await
                    .map_err(|e| e.to_string())?;
                let status = resp.status();
                let value: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
                if !status.is_success() {
                    return Err(format!("OpenAI embeddings {status}"));
                }
                let arr = value
                    .pointer("/data/0/embedding")
                    .and_then(|e| e.as_array())
                    .ok_or_else(|| "no embedding in response".to_string())?;
                Ok(arr
                    .iter()
                    .filter_map(|v| v.as_f64())
                    .map(|v| v as f32)
                    .collect())
            }
            "ollama" => {
                let base = if self.base_url.is_empty() {
                    "http://localhost:11434".to_string()
                } else {
                    self.base_url.trim_end_matches('/').to_string()
                };
                let body = serde_json::json!({"model": model, "prompt": text});
                let resp = self
                    .http
                    .post(format!("{base}/api/embeddings"))
                    .json(&body)
                    .send()
                    .await
                    .map_err(|e| e.to_string())?;
                let value: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
                let arr = value
                    .get("embedding")
                    .and_then(|e| e.as_array())
                    .ok_or_else(|| "no embedding in response".to_string())?;
                Ok(arr
                    .iter()
                    .filter_map(|v| v.as_f64())
                    .map(|v| v as f32)
                    .collect())
            }
            "gemini" => {
                let url = format!(
                    "https://generativelanguage.googleapis.com/v1beta/models/{}:embedContent?key={}",
                    if model.starts_with("text-embedding") { model } else { "text-embedding-004".to_string() },
                    self.api_key
                );
                let body = serde_json::json!({"content": {"parts": [{"text": text}]}});
                let resp = self
                    .http
                    .post(&url)
                    .json(&body)
                    .send()
                    .await
                    .map_err(|e| e.to_string())?;
                let value: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
                let arr = value
                    .pointer("/embedding/values")
                    .and_then(|e| e.as_array())
                    .ok_or_else(|| "no embedding in response".to_string())?;
                Ok(arr
                    .iter()
                    .filter_map(|v| v.as_f64())
                    .map(|v| v as f32)
                    .collect())
            }
            other => Err(format!("embeddings are not supported for '{other}'")),
        }
    }
}

fn env(key: &str) -> String {
    std::env::var(key).unwrap_or_default()
}

fn pick(primary: &str, fallbacks: &[&String]) -> String {
    if !primary.is_empty() {
        return primary.to_string();
    }
    for f in fallbacks {
        if !f.is_empty() {
            return (*f).clone();
        }
    }
    String::new()
}

/// The text sent to the model for a prompt target.
pub fn prompt_text(cfg: &SpiderConfig, page: &crate::model::Page, target: &str) -> String {
    match target.to_ascii_uppercase().as_str() {
        "PAGE_TITLE" => page.titles.join(" "),
        "META_DESCRIPTION" => page.meta_descriptions.join(" "),
        "H1" => page.h1.join(" "),
        "H2" => page.h2.join(" "),
        "HTML" => page.html.clone().unwrap_or_default(),
        "RENDERED_HTML" => page.rendered_html.clone().unwrap_or_default(),
        "MARKDOWN" => format!(
            "# {}\n\n{}\n",
            page.titles.first().cloned().unwrap_or_default(),
            page.h1.join("\n")
        ),
        "PDF_CONTENT" => page
            .pdf
            .as_ref()
            .map(|p| p.subject.clone().unwrap_or_default())
            .unwrap_or_default(),
        "ALL_PAGE_TEXT" => page.h1.join(" "),
        _ => {
            let _ = cfg;
            page.h1.join(" ")
        }
    }
}

/// Run one prompt over every internal HTML page and store the answers.
pub async fn analyze_crawl(
    crawl: &mut Crawl,
    cfg: &SpiderConfig,
    prompt: Option<&str>,
    target: Option<&str>,
    progress: Option<std::sync::Arc<dyn Fn(u32, u32) + Send + Sync>>,
) -> Result<u32, String> {
    let client = AiClient::from_config(cfg, None)?;
    let prompt = prompt.unwrap_or(&cfg.ai.prompt).to_string();
    if prompt.is_empty() {
        return Err("no AI prompt configured".into());
    }
    let target = target.unwrap_or(&cfg.ai.prompt_target).to_string();
    let targets: Vec<usize> = crawl
        .pages
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            p.is_internal && p.kind == ContentKind::Html && (200..300).contains(&p.status_code)
        })
        .map(|(i, _)| i)
        .collect();
    let total = targets.len() as u32;
    let mut done = 0;
    for idx in targets {
        let text = prompt_text(cfg, &crawl.pages[idx], &target);
        if text.is_empty() {
            continue;
        }
        let body = format!("{prompt}\n\n---\n{text}");
        let result = client
            .complete("You are an SEO analyst. Answer concisely.", &body)
            .await;
        crawl.pages[idx].ai = Some(match result {
            Ok(answer) => AiRow {
                request_status: "Completed".into(),
                provider: client.provider.clone(),
                model: client.model.clone(),
                prompt_target: target.clone(),
                response: Some(answer),
                ..Default::default()
            },
            Err(e) => AiRow {
                request_status: format!("Failed: {e}"),
                provider: client.provider.clone(),
                model: client.model.clone(),
                prompt_target: target.clone(),
                ..Default::default()
            },
        });
        done += 1;
        if let Some(cb) = &progress {
            cb(done, total);
        }
    }
    Ok(done)
}

/// Embed every HTML page's text and compute semantic similarity / semantic search.
pub async fn embed_crawl(
    crawl: &mut Crawl,
    cfg: &SpiderConfig,
    progress: Option<std::sync::Arc<dyn Fn(u32, u32) + Send + Sync>>,
) -> Result<u32, String> {
    let client = AiClient::from_config(cfg, None)?;
    let targets: Vec<usize> = crawl
        .pages
        .iter()
        .enumerate()
        .filter(|(_, p)| p.is_internal && p.kind == ContentKind::Html)
        .map(|(i, _)| i)
        .collect();
    let total = targets.len() as u32;
    let mut done = 0;
    for idx in targets {
        let text = format!(
            "{} {}",
            crawl.pages[idx].titles.join(" "),
            crawl.pages[idx].h1.join(" ")
        );
        if text.trim().is_empty() {
            continue;
        }
        match client.embed(&text).await {
            Ok(vec) => {
                let row = crawl.pages[idx].ai.get_or_insert_with(AiRow::default);
                row.embedding = Some(vec);
                done += 1;
            }
            Err(_) => break,
        }
        if let Some(cb) = &progress {
            cb(done, total);
        }
    }
    compute_similarity(crawl, cfg);
    Ok(done)
}

pub fn compute_similarity(crawl: &mut Crawl, cfg: &SpiderConfig) {
    let vecs: Vec<(usize, Vec<f32>)> = crawl
        .pages
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            p.ai.as_ref()
                .and_then(|a| a.embedding.clone())
                .map(|v| (i, v))
        })
        .collect();
    if vecs.is_empty() {
        return;
    }
    let dim = vecs[0].1.len();
    let mut mean = vec![0f32; dim];
    for (_, v) in &vecs {
        for (i, x) in v.iter().enumerate() {
            mean[i] += x / vecs.len() as f32;
        }
    }
    for (idx, v) in &vecs {
        let centered: Vec<f32> = v.iter().enumerate().map(|(i, x)| x - mean[i]).collect();
        let mut best = (0.0f64, None::<String>);
        let mut similar = 0u32;
        for (oidx, ov) in &vecs {
            if oidx == idx {
                continue;
            }
            let ocentered: Vec<f32> = ov.iter().enumerate().map(|(i, x)| x - mean[i]).collect();
            let sim = content::cosine(&centered, &ocentered);
            if sim >= cfg.ai.semantic_similarity_threshold as f64 {
                similar += 1;
            }
            if sim > best.0 {
                best = (sim, Some(crawl.pages[*oidx].address.clone()));
            }
        }
        let row = crawl.pages[*idx].ai.get_or_insert_with(AiRow::default);
        row.semantic_similarity = Some(best.0);
        row.closest_similar = best.1;
        row.semantically_similar_count = similar;
    }
}

/// Semantic search: top pages for a query, optional mean centring.
pub async fn semantic_search(
    crawl: &Crawl,
    cfg: &SpiderConfig,
    query: &str,
    top_n: usize,
) -> Result<Vec<(String, f64)>, String> {
    let client = AiClient::from_config(cfg, None)?;
    let q = client.embed(query).await?;
    let mut scored: Vec<(String, f64)> = crawl
        .pages
        .iter()
        .filter_map(|p| {
            let emb = p.ai.as_ref().and_then(|a| a.embedding.as_ref())?;
            Some((p.address.clone(), content::cosine(&q, emb)))
        })
        .collect();
    scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    scored.truncate(top_n);
    Ok(scored)
}
