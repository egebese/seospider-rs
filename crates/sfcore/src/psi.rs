//! Google PageSpeed Insights (Lighthouse) integration: the data behind the PageSpeed
//! tab, the PSI report and the PageSpeed issue filters.

use crate::config::SpiderConfig;
use crate::model::{ContentKind, Crawl, PsiOpportunity, PsiRow};
use std::time::Duration;

const ENDPOINT: &str = "https://www.googleapis.com/pagespeedonline/v5/runPagespeed";

fn api_key(cfg: &SpiderConfig) -> String {
    if !cfg.pagespeed.api_key.is_empty() {
        return cfg.pagespeed.api_key.clone();
    }
    std::env::var("PSI_API_KEY")
        .or_else(|_| std::env::var("GOOGLE_API_KEY"))
        .unwrap_or_default()
}

pub fn enabled(cfg: &SpiderConfig) -> bool {
    cfg.pagespeed.enabled || !api_key(cfg).is_empty()
}

pub struct PsiClient {
    http: reqwest::Client,
    key: String,
    strategy: String,
}

impl PsiClient {
    pub fn new(cfg: &SpiderConfig) -> Result<Self, String> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(90))
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            http,
            key: api_key(cfg),
            strategy: if cfg.pagespeed.strategy.is_empty() {
                "mobile".into()
            } else {
                cfg.pagespeed.strategy.clone()
            },
        })
    }

    pub async fn analyze(&self, url: &str) -> PsiRow {
        let mut req = self
            .http
            .get(ENDPOINT)
            .query(&[("url", url), ("strategy", self.strategy.as_str())])
            .query(&[("category", "performance"), ("category", "accessibility")])
            .query(&[("category", "best-practices"), ("category", "seo")]);
        if !self.key.is_empty() {
            req = req.query(&[("key", self.key.as_str())]);
        }
        let response = match req.send().await {
            Ok(r) => r,
            Err(e) => {
                return PsiRow {
                    request_status: format!("Request failed: {e}"),
                    strategy: self.strategy.clone(),
                    ..Default::default()
                }
            }
        };
        let status = response.status();
        let body: serde_json::Value = match response.json().await {
            Ok(v) => v,
            Err(e) => {
                return PsiRow {
                    request_status: format!("Invalid response ({status}): {e}"),
                    strategy: self.strategy.clone(),
                    ..Default::default()
                }
            }
        };
        if !status.is_success() {
            let message = body
                .pointer("/error/message")
                .and_then(|m| m.as_str())
                .unwrap_or("PSI error");
            return PsiRow {
                request_status: format!("{status}: {message}"),
                strategy: self.strategy.clone(),
                json: Some(body),
                ..Default::default()
            };
        }
        parse_row(&body, &self.strategy)
    }
}

pub fn parse_row(body: &serde_json::Value, strategy: &str) -> PsiRow {
    let lh = body.get("lighthouseResult");
    let score = |cat: &str| -> Option<f64> {
        lh.and_then(|l| l.pointer(&format!("/categories/{cat}/score")))
            .and_then(|s| s.as_f64())
            .map(|s| s * 100.0)
    };
    let audit = |id: &str| -> Option<f64> {
        lh.and_then(|l| l.pointer(&format!("/audits/{id}/numericValue")))
            .and_then(|s| s.as_f64())
    };
    // Mobile audits such as `target-size`, `viewport` and `font-size` carry only a score, so
    // storing `numericValue` alone left every mobile filter unreachable on real PSI data.
    // Keep the score too, and fall back to it when there is no numeric value.
    let mut audits = std::collections::BTreeMap::new();
    if let Some(a) = lh.and_then(|l| l.get("audits")).and_then(|a| a.as_object()) {
        for (k, v) in a {
            let numeric = v.get("numericValue").and_then(|x| x.as_f64());
            let score = v.get("score").and_then(|x| x.as_f64());
            if let Some(n) = numeric.or(score) {
                audits.insert(k.clone(), n);
            }
        }
    }
    let mut opportunities = Vec::new();
    if let Some(a) = lh.and_then(|l| l.get("audits")).and_then(|a| a.as_object()) {
        for (id, v) in a {
            let score = v.get("score").and_then(|s| s.as_f64());
            let details_type = v
                .pointer("/details/type")
                .and_then(|t| t.as_str())
                .unwrap_or("");
            let savings_ms = v
                .pointer("/details/overallSavingsMs")
                .and_then(|s| s.as_f64());
            let savings_bytes = v
                .pointer("/details/overallSavingsBytes")
                .and_then(|s| s.as_f64());
            let is_opportunity = details_type == "opportunity"
                || savings_ms.unwrap_or(0.0) > 0.0
                || savings_bytes.unwrap_or(0.0) > 500.0;
            if is_opportunity && score.map(|s| s < 0.9).unwrap_or(true) {
                opportunities.push(PsiOpportunity {
                    id: id.clone(),
                    title: v
                        .get("title")
                        .and_then(|t| t.as_str())
                        .unwrap_or(id)
                        .to_string(),
                    score,
                    display_value: v
                        .get("displayValue")
                        .and_then(|d| d.as_str())
                        .map(|s| s.to_string()),
                    savings_ms,
                    savings_bytes,
                });
            }
        }
    }
    opportunities.sort_by(|a, b| {
        b.savings_ms
            .unwrap_or(0.0)
            .partial_cmp(&a.savings_ms.unwrap_or(0.0))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let metric = |m: &str| -> Option<f64> {
        body.pointer(&format!("/loadingExperience/metrics/{m}/percentile"))
            .and_then(|v| v.as_f64())
            .or_else(|| {
                body.pointer(&format!("/originLoadingExperience/metrics/{m}/percentile"))
                    .and_then(|v| v.as_f64())
            })
    };
    let cwv_assessment = |cat: &str| -> String {
        body.pointer("/loadingExperience/overall_category")
            .and_then(|c| c.as_str())
            .map(|s| s.to_string())
            .or_else(|| {
                body.pointer("/originLoadingExperience/overall_category")
                    .and_then(|c| c.as_str())
                    .map(|s| s.to_string())
            })
            .unwrap_or_else(|| {
                if cat.is_empty() {
                    "N/A".into()
                } else {
                    cat.to_string()
                }
            })
    };
    let total_savings: f64 = opportunities.iter().filter_map(|o| o.savings_ms).sum();
    let total_bytes: f64 = opportunities.iter().filter_map(|o| o.savings_bytes).sum();
    PsiRow {
        request_status: "Completed".into(),
        strategy: strategy.to_string(),
        performance_score: score("performance"),
        accessibility_score: score("accessibility"),
        seo_score: score("seo"),
        best_practices_score: score("best-practices"),
        lcp_ms: metric("LARGEST_CONTENTFUL_PAINT_MS").or_else(|| audit("largest-contentful-paint")),
        cls: metric("CUMULATIVE_LAYOUT_SHIFT_SCORE")
            .map(|v| v / 100.0)
            .or_else(|| audit("cumulative-layout-shift")),
        inp_ms: metric("INTERACTION_TO_NEXT_PAINT").or_else(|| audit("interaction-to-next-paint")),
        fcp_ms: metric("FIRST_CONTENTFUL_PAINT_MS").or_else(|| audit("first-contentful-paint")),
        ttfb_ms: metric("EXPERIMENTAL_TIME_TO_FIRST_BYTE")
            .or_else(|| audit("server-response-time")),
        speed_index_ms: audit("speed-index"),
        total_byte_weight: audit("total-byte-weight").map(|v| v as u64),
        total_requests: audit("network-requests").map(|v| v as u64),
        total_size_savings: Some(total_bytes as u64),
        total_time_savings: Some(total_savings),
        cwv_assessment: cwv_assessment(""),
        audits,
        opportunities,
        json: Some(body.clone()),
    }
}

/// Run PSI for the internal HTML pages of a crawl.
pub async fn analyze_crawl(
    crawl: &mut Crawl,
    cfg: &SpiderConfig,
    progress: Option<std::sync::Arc<dyn Fn(u32, u32) + Send + Sync>>,
) -> Result<u32, String> {
    if !enabled(cfg) {
        return Err("PageSpeed API is not connected (set pagespeed.apiKey or PSI_API_KEY)".into());
    }
    let client = PsiClient::new(cfg)?;
    let targets: Vec<usize> = crawl
        .pages
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            p.is_internal && p.kind == ContentKind::Html && (200..300).contains(&p.status_code)
        })
        .map(|(i, _)| i)
        .collect();
    let limit = if cfg.pagespeed.max_urls == 0 {
        targets.len()
    } else {
        (cfg.pagespeed.max_urls as usize).min(targets.len())
    };
    let targets: Vec<usize> = targets.into_iter().take(limit).collect();
    let total = targets.len() as u32;
    let mut done = 0u32;
    let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(2));
    let mut set = tokio::task::JoinSet::new();
    for &idx in &targets {
        let client = std::sync::Arc::new(PsiClient {
            http: client.http.clone(),
            key: client.key.clone(),
            strategy: client.strategy.clone(),
        });
        let url = crawl.pages[idx].address.clone();
        let sem = sem.clone();
        set.spawn(async move {
            let _permit = sem.acquire().await.ok();
            let row = client.analyze(&url).await;
            (idx, row)
        });
    }
    let mut failures: Vec<String> = Vec::new();
    let mut completed = 0u32;
    while let Some(res) = set.join_next().await {
        if let Ok((idx, row)) = res {
            if row.request_status == "Completed" {
                completed += 1;
            } else {
                failures.push(row.request_status.clone());
            }
            crawl.pages[idx].psi = Some(row);
            done += 1;
            if let Some(cb) = &progress {
                cb(done, total);
            }
        }
    }
    if completed == 0 {
        return Err(format!(
            "PageSpeed returned no result for any URL ({})",
            failures
                .first()
                .cloned()
                .unwrap_or_else(|| "no response".into())
        ));
    }
    Ok(completed)
}
