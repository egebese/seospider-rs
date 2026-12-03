//! External API connections: Ahrefs, Moz, Majestic, Google Search Console and GA4.
//! Credentials come from the crawl configuration or the environment; the tools never
//! accept a key over MCP.

use crate::config::{ApiCredentials, SpiderConfig};
use crate::model::{ContentKind, Crawl};
use std::time::Duration;

pub struct Connection {
    pub name: &'static str,
    pub configured: bool,
    pub env_keys: &'static [&'static str],
}

pub fn list_connections(cfg: &SpiderConfig) -> serde_json::Value {
    let env = |keys: &[&str]| {
        keys.iter()
            .any(|k| std::env::var(k).map(|v| !v.is_empty()).unwrap_or(false))
    };
    serde_json::json!({
        "otherApis": [
            {"name": "ahrefs", "connected": cfg.ahrefs.enabled || !cfg.ahrefs.token.is_empty() || env(&["AHREFS_API_TOKEN"]), "credential": "API token"},
            {"name": "moz", "connected": cfg.moz.enabled || !cfg.moz.token.is_empty() || env(&["MOZ_ACCESS_ID"]), "credential": "Access ID + secret"},
            {"name": "majestic", "connected": cfg.majestic.enabled || !cfg.majestic.token.is_empty() || env(&["MAJESTIC_API_KEY"]), "credential": "API key"},
            {"name": "pagespeed", "connected": crate::psi::enabled(cfg), "credential": "API key (optional)"},
            {"name": "openai", "connected": cfg.openai.enabled || !cfg.openai.token.is_empty() || env(&["OPENAI_API_KEY"]), "credential": "API key"},
            {"name": "gemini", "connected": cfg.gemini.enabled || !cfg.gemini.token.is_empty() || env(&["GEMINI_API_KEY"]), "credential": "API key"},
            {"name": "anthropic", "connected": cfg.anthropic.enabled || !cfg.anthropic.token.is_empty() || env(&["ANTHROPIC_API_KEY"]), "credential": "API key"},
            {"name": "ollama", "connected": cfg.ollama.enabled || env(&["OLLAMA_HOST"]), "credential": "Local endpoint"},
        ],
        "googleApis": [
            {"name": "googleSearchConsole", "connected": cfg.google_search_console.enabled || !cfg.google_search_console.token.is_empty() || env(&["GSC_ACCESS_TOKEN"]), "credential": "OAuth access token"},
            {"name": "googleAnalytics4", "connected": cfg.google_analytics_4.enabled || !cfg.google_analytics_4.token.is_empty() || env(&["GA4_ACCESS_TOKEN"]), "credential": "OAuth access token"},
            {"name": "googleSheets", "connected": crate::sheets::configured(cfg), "credential": "OAuth access token"},
            {"name": "googleDrive", "connected": crate::sheets::configured(cfg), "credential": "OAuth access token"},
        ]
    })
}

fn token(primary: &str, env_keys: &[&str]) -> String {
    if !primary.is_empty() {
        return primary.to_string();
    }
    for k in env_keys {
        if let Ok(v) = std::env::var(k) {
            if !v.is_empty() {
                return v;
            }
        }
    }
    String::new()
}

/// Exchange a refresh token for an access token, the way `sheets.rs` does.
///
/// The Spider refreshes silently; the port accepted only a ready access token, so a user who
/// configured the client id and secret (the normal OAuth setup) got "not connected" forever
/// because the token expires within the hour.
///
/// Credentials follow `ApiCredentials`: `account` is the client id, `secret` the client secret,
/// `token` the refresh token once `account` is set.
async fn refresh_access_token(creds: &ApiCredentials, label: &str) -> Result<String, String> {
    if creds.account.is_empty() || creds.secret.is_empty() || creds.token.is_empty() {
        return Err(format!(
            "{label} is not connected: set an access token, or a client id, secret and refresh token"
        ));
    }
    let client = http()?;
    let resp = client
        // `SF_OAUTH_TOKEN_URL` points this at a local server, the same seam the API bases have;
        // without it the refresh path could not be exercised at all.
        .post(
            std::env::var("SF_OAUTH_TOKEN_URL")
                .unwrap_or_else(|_| "https://oauth2.googleapis.com/token".to_string()),
        )
        .form(&[
            ("client_id", creds.account.as_str()),
            ("client_secret", creds.secret.as_str()),
            ("refresh_token", creds.token.as_str()),
            ("grant_type", "refresh_token"),
        ])
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let value: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    value
        .get("access_token")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| format!("{label} token refresh failed: {value}"))
}

fn http() -> Result<reqwest::Client, String> {
    let mut builder = reqwest::Client::builder().timeout(Duration::from_secs(60));
    // `SF_NO_EXTERNAL_HTTP=1` makes every API call fail locally. The tests set it so a missing
    // or clobbered `SF_*_API_BASE` override can never turn a unit test into a request to the
    // real Google endpoint - which is how a CI run ended up with a genuine 401.
    if std::env::var("SF_NO_EXTERNAL_HTTP").is_ok_and(|v| v == "1") {
        builder =
            builder.proxy(reqwest::Proxy::all("http://127.0.0.1:1").map_err(|e| e.to_string())?);
    }
    builder.build().map_err(|e| e.to_string())
}

pub struct Ahrefs {
    client: reqwest::Client,
    token: String,
}

impl Ahrefs {
    pub fn new(cfg: &SpiderConfig) -> Result<Self, String> {
        Ok(Self {
            client: http()?,
            token: token(&cfg.ahrefs.token, &["AHREFS_API_TOKEN"]),
        })
    }

    pub async fn url_metrics(&self, url: &str) -> Result<serde_json::Value, String> {
        if self.token.is_empty() {
            return Err("Ahrefs is not connected".into());
        }
        let date = chrono::Utc::now().format("%Y-%m-%d").to_string();
        let resp = self
            .client
            .get("https://api.ahrefs.com/v3/site-explorer/metrics")
            .bearer_auth(&self.token)
            .query(&[("target", url), ("mode", "exact"), ("date", date.as_str())])
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let status = resp.status();
        let value: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
        if !status.is_success() {
            return Err(format!("Ahrefs {status}: {}", value));
        }
        Ok(value)
    }
}

pub struct Moz {
    client: reqwest::Client,
    access_id: String,
    secret: String,
}

impl Moz {
    pub fn new(cfg: &SpiderConfig) -> Result<Self, String> {
        Ok(Self {
            client: http()?,
            access_id: token(&cfg.moz.token, &["MOZ_ACCESS_ID"]),
            secret: token(&cfg.moz.secret, &["MOZ_SECRET"]),
        })
    }

    pub async fn url_metrics(&self, urls: &[String]) -> Result<serde_json::Value, String> {
        if self.access_id.is_empty() || self.secret.is_empty() {
            return Err("Moz is not connected".into());
        }
        let resp = self
            .client
            .post("https://lsapi.seomoz.com/v2/url_metrics")
            .basic_auth(&self.access_id, Some(&self.secret))
            .json(&serde_json::json!({"targets": urls}))
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let status = resp.status();
        let value: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
        if !status.is_success() {
            return Err(format!("Moz {status}: {}", value));
        }
        Ok(value)
    }
}

pub struct Majestic {
    client: reqwest::Client,
    key: String,
}

impl Majestic {
    pub fn new(cfg: &SpiderConfig) -> Result<Self, String> {
        Ok(Self {
            client: http()?,
            key: token(&cfg.majestic.token, &["MAJESTIC_API_KEY"]),
        })
    }

    pub async fn url_metrics(&self, url: &str) -> Result<serde_json::Value, String> {
        if self.key.is_empty() {
            return Err("Majestic is not connected".into());
        }
        let resp = self
            .client
            .get("https://api.majestic.com/api/json")
            .query(&[
                ("app_api_key", self.key.as_str()),
                ("cmd", "GetIndexItemInfo"),
                ("items", "1"),
                ("item0", url),
            ])
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let status = resp.status();
        let value: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
        if !status.is_success() {
            return Err(format!("Majestic {status}: {}", value));
        }
        Ok(value)
    }
}

pub struct SearchConsole {
    client: reqwest::Client,
    token: String,
    /// The credentials, so an expired access token can be refreshed.
    creds: ApiCredentials,
    site: String,
    /// API root. Overridable because the request shape is only testable against a local
    /// server, and because enterprise proxies terminate Google APIs at their own host.
    base: String,
}

impl SearchConsole {
    pub fn new(cfg: &SpiderConfig) -> Result<Self, String> {
        Ok(Self {
            client: http()?,
            // When a client id is set, `token` is the refresh token, not a bearer token; using
            // it as one produced a 401 and skipped the exchange entirely.
            token: if cfg.google_search_console.account.is_empty() {
                token(&cfg.google_search_console.token, &["GSC_ACCESS_TOKEN"])
            } else {
                String::new()
            },
            creds: cfg.google_search_console.clone(),
            site: if cfg.google_search_console.website.is_empty() {
                cfg.start_url().unwrap_or("").to_string()
            } else {
                cfg.google_search_console.website.clone()
            },
            base: std::env::var("SF_GSC_API_BASE")
                .unwrap_or_else(|_| "https://searchconsole.googleapis.com".to_string()),
        })
    }

    pub async fn analytics(&self, rows: u32) -> Result<serde_json::Value, String> {
        // A configured client id/secret with a refresh token is a connected account: refresh
        // rather than refusing, which is what the Spider does silently.
        let token = if self.token.is_empty() {
            refresh_access_token(&self.creds, "Search Console").await?
        } else {
            self.token.clone()
        };
        let end = chrono::Utc::now().date_naive();
        let start = end - chrono::Duration::days(28);
        let url = format!(
            "{}/webmasters/v3/sites/{}/searchAnalytics/query",
            self.base.trim_end_matches('/'),
            urlencoding(&self.site)
        );
        let body = serde_json::json!({
            "startDate": start.format("%Y-%m-%d").to_string(),
            "endDate": end.format("%Y-%m-%d").to_string(),
            "dimensions": ["page"],
            "rowLimit": rows,
        });
        let resp = self
            .client
            .post(&url)
            .bearer_auth(&token)
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let status = resp.status();
        let value: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
        if !status.is_success() {
            return Err(format!("Search Console {status}: {}", value));
        }
        Ok(value)
    }
}

pub struct Analytics4 {
    client: reqwest::Client,
    token: String,
    /// The credentials, so an expired access token can be refreshed.
    creds: ApiCredentials,
    property: String,
    /// See `SearchConsole::base`.
    base: String,
}

impl Analytics4 {
    pub fn new(cfg: &SpiderConfig) -> Result<Self, String> {
        Ok(Self {
            client: http()?,
            // See `SearchConsole::new`: a client id means `token` is the refresh token.
            token: if cfg.google_analytics_4.account.is_empty() {
                token(&cfg.google_analytics_4.token, &["GA4_ACCESS_TOKEN"])
            } else {
                String::new()
            },
            creds: cfg.google_analytics_4.clone(),
            property: cfg.google_analytics_4.property.clone(),
            base: std::env::var("SF_GA4_API_BASE")
                .unwrap_or_else(|_| "https://analyticsdata.googleapis.com".to_string()),
        })
    }

    pub async fn report(&self, rows: u32) -> Result<serde_json::Value, String> {
        let token = if self.token.is_empty() {
            refresh_access_token(&self.creds, "Google Analytics 4").await?
        } else {
            self.token.clone()
        };
        let property = if self.property.starts_with("properties/") {
            self.property.clone()
        } else {
            format!("properties/{}", self.property)
        };
        let url = format!(
            "{}/v1beta/{property}:runReport",
            self.base.trim_end_matches('/')
        );
        let body = serde_json::json!({
            "dateRanges": [{"startDate": "28daysAgo", "endDate": "today"}],
            "dimensions": [{"name": "pagePath"}],
            "metrics": [{"name": "screenPageViews"}, {"name": "bounceRate"}],
            "limit": rows,
        });
        let resp = self
            .client
            .post(&url)
            .bearer_auth(&token)
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let status = resp.status();
        let value: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
        if !status.is_success() {
            return Err(format!("GA4 {status}: {}", value));
        }
        Ok(value)
    }
}

/// Percent-encode a path segment, leaving the RFC 3986 unreserved characters alone.
///
/// `NON_ALPHANUMERIC` also encodes `-`, `.`, `_` and `~`, which turns `example.com` into
/// `example%2Ecom`. That is legal but pointless, and stricter proxies and validators reject
/// it, so the unreserved set is preserved.
fn urlencoding(s: &str) -> String {
    use percent_encoding::{AsciiSet, NON_ALPHANUMERIC};
    const UNRESERVED_KEPT: &AsciiSet = &NON_ALPHANUMERIC
        .remove(b'-')
        .remove(b'.')
        .remove(b'_')
        .remove(b'~');
    percent_encoding::utf8_percent_encode(s, UNRESERVED_KEPT).to_string()
}

/// Attach Search Console / GA data to pages, when connected.
pub async fn enrich_gsc(crawl: &mut Crawl, cfg: &SpiderConfig) -> Result<u32, String> {
    let gsc = SearchConsole::new(cfg)?;
    let value = gsc.analytics(25_000).await?;
    let rows = value
        .get("rows")
        .and_then(|r| r.as_array())
        .cloned()
        .unwrap_or_default();
    let mut matched = 0;
    for row in rows {
        let page = row
            .pointer("/keys/0")
            .and_then(|k| k.as_str())
            .unwrap_or("")
            .to_string();
        let clicks = row
            .pointer("/clicks")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        let impressions = row
            .pointer("/impressions")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        let ctr = row.pointer("/ctr").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let position = row
            .pointer("/position")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        if let Some(page) = crawl.pages.iter_mut().find(|p| p.address == page) {
            page.extraction
                .insert("GSC Clicks".into(), format!("{clicks:.0}"));
            page.extraction
                .insert("GSC Impressions".into(), format!("{impressions:.0}"));
            page.extraction
                .insert("GSC CTR".into(), format!("{:.2}", ctr * 100.0));
            page.extraction
                .insert("GSC Position".into(), format!("{position:.1}"));
            matched += 1;
        }
    }
    Ok(matched)
}

pub async fn enrich_ga4(crawl: &mut Crawl, cfg: &SpiderConfig) -> Result<u32, String> {
    let ga = Analytics4::new(cfg)?;
    let value = ga.report(25_000).await?;
    let rows = value
        .get("rows")
        .and_then(|r| r.as_array())
        .cloned()
        .unwrap_or_default();
    let mut matched = 0;
    for row in rows {
        let path = row
            .pointer("/dimensionValues/0/value")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if path.is_empty() {
            continue;
        }
        let views = row
            .pointer("/metricValues/0/value")
            .and_then(|v| v.as_str())
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(0.0);
        let bounce = row
            .pointer("/metricValues/1/value")
            .and_then(|v| v.as_str())
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(0.0);
        if let Some(page) = crawl
            .pages
            .iter_mut()
            .find(|p| p.kind == ContentKind::Html && p.address.ends_with(path))
        {
            page.extraction
                .insert("GA Pageviews".into(), format!("{views:.0}"));
            page.extraction
                .insert("GA Bounce Rate".into(), format!("{:.2}", bounce * 100.0));
            matched += 1;
        }
    }
    Ok(matched)
}

/// One-line status for `sf api --list`.
pub fn status_text(cfg: &SpiderConfig) -> String {
    let v = list_connections(cfg);
    let mut lines = Vec::new();
    for group in ["otherApis", "googleApis"] {
        if let Some(arr) = v.get(group).and_then(|g| g.as_array()) {
            for item in arr {
                let name = item.get("name").and_then(|n| n.as_str()).unwrap_or("");
                let connected = item
                    .get("connected")
                    .and_then(|c| c.as_bool())
                    .unwrap_or(false);
                lines.push(format!(
                    "{:<22} {}",
                    name,
                    if connected {
                        "connected"
                    } else {
                        "not connected"
                    }
                ));
            }
        }
    }
    lines.join("\n")
}
