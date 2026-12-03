//! Google Sheets and Google Drive export.
//!
//! The original writes exports with the Sheets v4 API (`uk/co/screamingfrog/utils/v/a`)
//! and can append to an existing sheet instead of overwriting. Both are plain REST calls
//! authenticated with an OAuth access token, so they work here without the bundled
//! Google client library.
//!
//! Credentials, in order: `googleSheets.accessToken` in the config, `GDRIVE_ACCESS_TOKEN`,
//! `GOOGLE_ACCESS_TOKEN`, `GSC_ACCESS_TOKEN`. `accessToken` expires in an hour; supply a
//! refresh token and client id/secret to mint new ones, or set the env var.

use crate::config::SpiderConfig;
use crate::model::Crawl;
use std::time::Duration;

fn http() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|e| e.to_string())
}

/// The Sheets API root. `SF_SHEETS_API_BASE` overrides it for tests and enterprise proxies,
/// the same seam `SF_GSC_API_BASE` and `SF_GA4_API_BASE` provide.
fn sheets_base() -> String {
    std::env::var("SF_SHEETS_API_BASE")
        .unwrap_or_else(|_| "https://sheets.googleapis.com".to_string())
        .trim_end_matches('/')
        .to_string()
}

fn access_token(cfg: &SpiderConfig) -> String {
    // With a client id configured, `token` is the refresh token, not a bearer token. Returning
    // it here meant the value was sent as an access token and the exchange was skipped - the same
    // fault GSC and GA4 had.
    if cfg.google_sheets.account.is_empty() && !cfg.google_sheets.token.is_empty() {
        return cfg.google_sheets.token.clone();
    }
    for key in [
        "GDRIVE_ACCESS_TOKEN",
        "GOOGLE_ACCESS_TOKEN",
        "GSC_ACCESS_TOKEN",
        "GA4_ACCESS_TOKEN",
    ] {
        if let Ok(v) = std::env::var(key) {
            if !v.is_empty() {
                return v;
            }
        }
    }
    String::new()
}

pub fn configured(cfg: &SpiderConfig) -> bool {
    cfg.google_sheets.enabled || !access_token(cfg).is_empty()
}

/// Exchange a refresh token for an access token (the original does this silently).
async fn refresh(cfg: &SpiderConfig) -> Result<String, String> {
    if cfg.google_sheets.secret.is_empty() || cfg.google_sheets.account.is_empty() {
        return Err("no OAuth client id/secret configured and no access token available".into());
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
            ("client_id", cfg.google_sheets.account.as_str()),
            ("client_secret", cfg.google_sheets.secret.as_str()),
            ("refresh_token", cfg.google_sheets.token.as_str()),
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
        .ok_or_else(|| format!("token refresh failed: {value}"))
}

/// A worksheet payload: header + rows.
pub struct Sheet {
    pub title: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

struct Sheets {
    client: reqwest::Client,
    token: String,
    spreadsheet_id: String,
}

impl Sheets {
    async fn new(cfg: &SpiderConfig) -> Result<Self, String> {
        let mut token = access_token(cfg);
        if token.is_empty() {
            token = refresh(cfg).await?;
        }
        let client = http()?;
        let mut sheets = Sheets {
            client,
            token,
            spreadsheet_id: cfg.google_sheets.property.clone(),
        };
        if sheets.spreadsheet_id.is_empty() {
            sheets.spreadsheet_id = sheets.create_spreadsheet(&cfg.task_name).await?;
        }
        Ok(sheets)
    }

    fn url(&self, suffix: &str) -> String {
        format!(
            "{}/v4/spreadsheets/{}{suffix}",
            sheets_base(),
            self.spreadsheet_id
        )
    }

    async fn create_spreadsheet(&self, name: &str) -> Result<String, String> {
        let title = if name.is_empty() {
            "SEO Spider export"
        } else {
            name
        };
        let resp = self
            .client
            .post(format!("{}/v4/spreadsheets", sheets_base()))
            .bearer_auth(&self.token)
            .json(&serde_json::json!({
                "properties": {"title": title},
                "sheets": [{"properties": {"title": "Sheet1"}}]
            }))
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let status = resp.status();
        let value: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
        if !status.is_success() {
            return Err(format!(
                "Sheets create {status}: {}",
                value
                    .pointer("/error/message")
                    .and_then(|m| m.as_str())
                    .unwrap_or("request failed")
            ));
        }
        value
            .get("spreadsheetId")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .ok_or_else(|| "Sheets create returned no spreadsheetId".into())
    }

    /// Add a worksheet (tab) to the spreadsheet; ignores "already exists".
    async fn add_sheet(&self, title: &str) -> Result<(), String> {
        let resp = self
            .client
            .post(self.url(":batchUpdate"))
            .bearer_auth(&self.token)
            .json(&serde_json::json!({
                "requests": [{"addSheet": {"properties": {"title": title}}}]
            }))
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if resp.status().is_success() {
            return Ok(());
        }
        let body = resp.text().await.unwrap_or_default();
        if body.contains("already exists") {
            Ok(())
        } else {
            Err(format!("Sheets addSheet: {body}"))
        }
    }

    /// Write a whole range (used for overwrite and consolidation).
    async fn write(&self, sheet_title: &str, rows: &[Vec<String>]) -> Result<(), String> {
        let range = format!("{}!A1", sheet_title.replace('\'', "''"));
        let resp = self
            .client
            .put(self.url(&format!(
                "/values/{}?valueInputOption=RAW",
                percent_encoding::utf8_percent_encode(&range, percent_encoding::NON_ALPHANUMERIC)
            )))
            .bearer_auth(&self.token)
            .json(&serde_json::json!({"values": rows}))
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let status = resp.status();
        if status.is_success() {
            Ok(())
        } else {
            Err(format!(
                "Sheets write {status}: {}",
                resp.text().await.unwrap_or_default()
            ))
        }
    }

    /// Append rows after the current last row (`--append-output`).
    async fn append(&self, sheet_title: &str, rows: &[Vec<String>]) -> Result<(), String> {
        let range = format!("{}!A1", sheet_title.replace('\'', "''"));
        let resp = self
            .client
            .post(self.url(&format!(
                "/values/{}:append?valueInputOption=RAW&insertDataOption=INSERT_ROWS",
                percent_encoding::utf8_percent_encode(&range, percent_encoding::NON_ALPHANUMERIC)
            )))
            .bearer_auth(&self.token)
            .json(&serde_json::json!({"values": rows}))
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let status = resp.status();
        if status.is_success() {
            Ok(())
        } else {
            Err(format!(
                "Sheets append {status}: {}",
                resp.text().await.unwrap_or_default()
            ))
        }
    }
}

fn as_matrix(sheet: &Sheet) -> Vec<Vec<String>> {
    let mut out = Vec::with_capacity(sheet.rows.len() + 1);
    out.push(sheet.columns.clone());
    out.extend(sheet.rows.iter().cloned());
    out
}

/// Upload sheets to Google Sheets and return the spreadsheet URL.
pub async fn upload_sheets(
    cfg: &SpiderConfig,
    sheets: &[Sheet],
    consolidate: bool,
    append: bool,
) -> Result<String, String> {
    let api = Sheets::new(cfg).await?;
    if consolidate {
        for sheet in sheets {
            api.add_sheet(&sheet.title).await?;
            api.write(&sheet.title, &as_matrix(sheet)).await?;
        }
    } else if append {
        for sheet in sheets {
            api.add_sheet(&sheet.title).await?;
            // Appending to an existing tab: no header when the tab already has rows.
            let mut rows = as_matrix(sheet);
            if append {
                rows.remove(0);
            }
            api.append(&sheet.title, &rows).await?;
        }
    } else if let Some(first) = sheets.first() {
        api.write("Sheet1", &as_matrix(first)).await?;
        for sheet in sheets.iter().skip(1) {
            api.add_sheet(&sheet.title).await?;
            api.write(&sheet.title, &as_matrix(sheet)).await?;
        }
    }
    Ok(format!(
        "https://docs.google.com/spreadsheets/d/{}",
        api.spreadsheet_id
    ))
}

/// Upload a file to Google Drive (the original's `--export-format gsheet` Drive flow and
/// Google Drive account export both land here).
pub async fn upload_drive(
    cfg: &SpiderConfig,
    path: &std::path::Path,
    folder_id: &str,
) -> Result<String, String> {
    let mut token = access_token(cfg);
    if token.is_empty() {
        token = refresh(cfg).await?;
    }
    let client = http()?;
    let bytes = tokio::fs::read(path)
        .await
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "export".into());
    let mime = match path.extension().and_then(|e| e.to_str()) {
        Some("csv") => "text/csv",
        Some("json") => "application/json",
        Some("ndjson") => "application/x-ndjson",
        Some("html") => "text/html",
        Some("xlsx") => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        _ => "application/octet-stream",
    };
    let mut metadata = serde_json::json!({"name": name});
    if !folder_id.is_empty() {
        metadata["parents"] = serde_json::json!([folder_id]);
    }
    let mut body = Vec::new();
    body.extend_from_slice(
        format!(
            "--sf_boundary\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{}\r\n--sf_boundary\r\nContent-Type: {}\r\n\r\n",
            metadata, mime
        )
        .as_bytes(),
    );
    body.extend_from_slice(&bytes);
    body.extend_from_slice(b"\r\n--sf_boundary--");
    let resp = client
        .post("https://www.googleapis.com/upload/drive/v3/files?uploadType=multipart&fields=id,webViewLink")
        .bearer_auth(&token)
        .header("content-type", "multipart/related; boundary=sf_boundary")
        .body(body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let status = resp.status();
    let value: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(format!(
            "Drive upload {status}: {}",
            value
                .pointer("/error/message")
                .and_then(|m| m.as_str())
                .unwrap_or("request failed")
        ));
    }
    Ok(value
        .get("webViewLink")
        .and_then(|v| v.as_str())
        .or_else(|| value.get("id").and_then(|v| v.as_str()))
        .unwrap_or("")
        .to_string())
}

/// Create a Drive folder (used when `--project-name` names a Drive folder).
pub async fn create_folder(cfg: &SpiderConfig, name: &str) -> Result<String, String> {
    let mut token = access_token(cfg);
    if token.is_empty() {
        token = refresh(cfg).await?;
    }
    let client = http()?;
    let resp = client
        .post("https://www.googleapis.com/drive/v3/files?fields=id")
        .bearer_auth(&token)
        .json(&serde_json::json!({
            "name": name,
            "mimeType": "application/vnd.google-apps.folder"
        }))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let status = resp.status();
    let value: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(format!("Drive folder {status}: {value}"));
    }
    Ok(value
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string())
}

/// Convert the crawl to sheet payloads for a set of tab/bulk exports.
pub fn sheets_for(
    crawl: &Crawl,
    cfg: &SpiderConfig,
    tab_specs: &[String],
    bulk_names: &[String],
) -> Vec<Sheet> {
    let mut out = Vec::new();
    for spec in tab_specs {
        let (tab, filter) = spec
            .split_once(':')
            .map(|(a, b)| (a.trim().to_string(), b.trim().to_string()))
            .unwrap_or_else(|| (spec.trim().to_string(), "All".to_string()));
        if let Ok((stem, columns, rows)) = crate::exports::tab_rows(crawl, cfg, &tab, &filter) {
            out.push(Sheet {
                title: sheet_title(&stem),
                columns,
                rows,
            });
        }
    }
    for name in bulk_names {
        if let Ok((stem, columns, rows)) = crate::exports::bulk_rows(crawl, cfg, name) {
            out.push(Sheet {
                title: sheet_title(&stem),
                columns,
                rows,
            });
        }
    }
    out
}

/// Google Sheets tab titles: <= 100 chars, no []:*?/\
fn sheet_title(stem: &str) -> String {
    let cleaned: String = stem
        .chars()
        .map(|c| match c {
            '[' | ']' | ':' | '*' | '?' | '/' | '\\' => '_',
            c => c,
        })
        .collect();
    cleaned.chars().take(100).collect()
}

pub fn status(cfg: &SpiderConfig) -> String {
    if configured(cfg) {
        if cfg.google_sheets.property.is_empty() {
            "Sheets: connected (will create a new spreadsheet)".into()
        } else {
            format!(
                "Sheets: connected to spreadsheet {}",
                cfg.google_sheets.property
            )
        }
    } else {
        "Sheets: not connected (set googleSheets.accessToken or GDRIVE_ACCESS_TOKEN)".into()
    }
}
