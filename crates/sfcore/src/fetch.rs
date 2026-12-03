//! HTTP layer: manual redirect handling so chains and loops are visible, retries,
//! timeouts, throttling, auth, cookies and HSTS.

use crate::config::{CookieStorage, SpiderConfig};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, ACCEPT_LANGUAGE, COOKIE, USER_AGENT};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Default)]
pub struct FetchResult {
    pub url: String,
    pub final_url: String,
    pub status_code: i32,
    pub status_text: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
    pub body_len: u64,
    pub content_length_header: Option<u64>,
    pub content_type: Option<String>,
    pub response_time_ms: u64,
    pub http_version: String,
    pub redirect_chain: Vec<String>,
    pub error: Option<String>,
    pub too_many_redirects: bool,
    pub hsts_redirect: bool,
    pub download_ms: u64,
}

impl FetchResult {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    pub fn is_redirect(&self) -> bool {
        (300..400).contains(&self.status_code)
    }
}

/// Token bucket shared by all workers to honour `urlsPerSecond`.
#[derive(Debug)]
struct RateLimiter {
    per_second: u32,
    next_at: Mutex<Instant>,
}

impl RateLimiter {
    fn new(per_second: u32) -> Self {
        Self {
            per_second,
            next_at: Mutex::new(Instant::now()),
        }
    }

    async fn acquire(&self) {
        if self.per_second == 0 {
            return;
        }
        let interval = Duration::from_secs_f64(1.0 / self.per_second as f64);
        let wait = {
            let mut next = self.next_at.lock().unwrap();
            let now = Instant::now();
            if *next < now {
                *next = now;
            }
            let slot = *next;
            *next += interval;
            slot.saturating_duration_since(now)
        };
        if !wait.is_zero() {
            tokio::time::sleep(wait).await;
        }
    }
}

#[derive(Clone)]
pub struct Fetcher {
    client: reqwest::Client,
    pub cfg: Arc<SpiderConfig>,
    rate: Arc<RateLimiter>,
    hsts_hosts: Arc<Mutex<HashSet<String>>>,
    robots_delay: Arc<Mutex<HashMap<String, Duration>>>,
    /// `autoThrottleEnabled`: when each host may next be contacted, after a 429 or 503 that
    /// carried `Retry-After`. Distinct from `robots_delay`, which is the host's own published
    /// Crawl-delay: this is the host pushing back on us while the crawl runs.
    host_backoff: Arc<Mutex<HashMap<String, Instant>>>,
    cookie_jar: Arc<Mutex<Vec<(String, String)>>>,
}

impl Fetcher {
    pub fn new(cfg: Arc<SpiderConfig>) -> Result<Self, String> {
        let mut headers = HeaderMap::new();
        headers.insert(
            USER_AGENT,
            HeaderValue::from_str(&cfg.user_agent).map_err(|e| e.to_string())?,
        );
        if !cfg.accept_language.is_empty() {
            if let Ok(v) = HeaderValue::from_str(&cfg.accept_language) {
                headers.insert(ACCEPT_LANGUAGE, v);
            }
        }
        for (k, v) in &cfg.custom_http_headers {
            if let (Ok(name), Ok(value)) = (
                HeaderName::from_bytes(k.as_bytes()),
                HeaderValue::from_str(v),
            ) {
                headers.insert(name, value);
            }
        }
        let mut builder = reqwest::Client::builder()
            .default_headers(headers)
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(
                cfg.response_timeout_in_seconds.max(1) as u64
            ))
            .connect_timeout(Duration::from_secs(
                cfg.response_timeout_in_seconds.max(1) as u64
            ))
            .pool_max_idle_per_host(cfg.threads.max(1) as usize)
            .danger_accept_invalid_certs(false)
            .brotli(true)
            .gzip(true)
            .deflate(true);
        if !cfg.proxy.is_empty() {
            builder = builder.proxy(reqwest::Proxy::all(&cfg.proxy).map_err(|e| e.to_string())?);
        }
        if cfg.cookie_storage == CookieStorage::Persistent {
            let jar = reqwest::cookie::Jar::default();
            builder = builder.cookie_provider(Arc::new(jar));
        }
        let client = builder.build().map_err(|e| e.to_string())?;
        Ok(Self {
            client,
            cfg: cfg.clone(),
            rate: Arc::new(RateLimiter::new(cfg.urls_per_second)),
            hsts_hosts: Arc::new(Mutex::new(HashSet::new())),
            robots_delay: Arc::new(Mutex::new(HashMap::new())),
            host_backoff: Arc::new(Mutex::new(HashMap::new())),
            cookie_jar: Arc::new(Mutex::new(Vec::new())),
        })
    }

    pub fn set_robots_delay(&self, host: &str, delay: Option<f64>) {
        let mut map = self.robots_delay.lock().unwrap();
        match delay {
            Some(d) if d > 0.0 => {
                map.insert(host.to_string(), Duration::from_secs_f64(d));
            }
            _ => {
                map.remove(host);
            }
        }
    }

    /// Wait out a host's Crawl-delay and any backoff the host itself asked for.
    ///
    /// A 429 or 503 is the host telling us to slow down; honouring it only for the retry of the
    /// same URL leaves every *other* request to that host going out at full speed, which is what
    /// the configuration documents (`Slow requests to a host that returns 429 or 503`). The
    /// backoff is per host and survives the request that caused it.
    async fn wait_for_host(&self, url: &str) {
        let host = crate::urls::host_of(url);
        let crawl_delay = self.robots_delay.lock().unwrap().get(&host).copied();
        if let Some(delay) = crawl_delay {
            tokio::time::sleep(delay).await;
        }
        let until = self.host_backoff.lock().unwrap().get(&host).copied();
        if let Some(until) = until {
            let now = Instant::now();
            if until > now {
                tokio::time::sleep(until - now).await;
            } else {
                self.host_backoff.lock().unwrap().remove(&host);
            }
        }
    }

    /// Record that `host` should not be contacted again before `after`.
    fn back_off_host(&self, url: &str, after: Duration) {
        if after.is_zero() {
            return;
        }
        let host = crate::urls::host_of(url);
        let until = Instant::now() + after;
        let mut map = self.host_backoff.lock().unwrap();
        // Never shorten a backoff another request already recorded.
        let entry = map.entry(host).or_insert(until);
        if until > *entry {
            *entry = until;
        }
    }

    /// Fetch a single hop (no redirect following). The crawl engine walks redirects
    /// itself so every hop becomes its own row, like the Spider.
    pub async fn fetch_one(&self, url: &str, keep_body: bool) -> FetchResult {
        if self.cfg.respect_hsts_policy {
            if let Some(rest) = url.strip_prefix("http://") {
                let host = rest.split('/').next().unwrap_or("").to_string();
                if self.hsts_hosts.lock().unwrap().contains(&host) {
                    let https = format!("https://{rest}");
                    return FetchResult {
                        url: url.to_string(),
                        final_url: https.clone(),
                        status_code: 307,
                        status_text: "HSTS Policy".into(),
                        http_version: String::new(),
                        hsts_redirect: true,
                        ..Default::default()
                    };
                }
            }
        }
        if self.cfg.cookie_storage == CookieStorage::None {
            // still send no cookies; the per-request builder honours the jar
        }
        self.wait_for_host(url).await;
        self.rate.acquire().await;
        let started = Instant::now();
        match self.fetch_once(url, keep_body, started).await {
            Ok(mut result) => {
                if let Some(sts) = result.header("strict-transport-security") {
                    if !sts.is_empty() {
                        self.hsts_hosts
                            .lock()
                            .unwrap()
                            .insert(crate::urls::host_of(url));
                    }
                }
                for (k, v) in &result.headers {
                    if k.eq_ignore_ascii_case("set-cookie") {
                        if let Some(pair) = v.split(';').next() {
                            if let Some((name, val)) = pair.split_once('=') {
                                let mut jar = self.cookie_jar.lock().unwrap();
                                jar.retain(|(n, _)| n != name.trim());
                                if self.cfg.cookie_storage != CookieStorage::None {
                                    jar.push((name.trim().to_string(), val.trim().to_string()));
                                }
                            }
                        }
                    }
                }
                result.final_url = url.to_string();
                result
            }
            Err(e) => FetchResult {
                url: url.to_string(),
                final_url: url.to_string(),
                status_code: 0,
                status_text: error_status(&e),
                response_time_ms: started.elapsed().as_millis() as u64,
                error: Some(e.to_string()),
                ..Default::default()
            },
        }
    }

    /// Fetch a URL, following redirects up to the configured limit and recording each hop.
    pub async fn fetch(&self, url: &str, keep_body: bool) -> FetchResult {
        let mut chain: Vec<String> = Vec::new();
        let mut current = url.to_string();
        let started = Instant::now();
        let mut hops = 0u32;
        let max_redirects = self.cfg.max_redirects_to_follow;

        loop {
            // HSTS policy: a host known to enforce HTTPS is not requested over HTTP.
            if self.cfg.respect_hsts_policy {
                if let Some(rest) = current.strip_prefix("http://") {
                    let host = rest.split('/').next().unwrap_or("").to_string();
                    if self.hsts_hosts.lock().unwrap().contains(&host) {
                        let https = format!("https://{rest}");
                        chain.push(https.clone());
                        return FetchResult {
                            url: url.to_string(),
                            final_url: https.clone(),
                            status_code: 307,
                            status_text: "HSTS Policy".into(),
                            headers: Vec::new(),
                            body: None,
                            body_len: 0,
                            content_length_header: None,
                            content_type: None,
                            response_time_ms: started.elapsed().as_millis() as u64,
                            http_version: String::new(),
                            redirect_chain: chain,
                            error: None,
                            too_many_redirects: false,
                            hsts_redirect: true,
                            download_ms: 0,
                        };
                    }
                }
            }

            self.wait_for_host(&current).await;
            self.rate.acquire().await;

            let attempt = self.fetch_once(&current, keep_body, started).await;
            match attempt {
                Ok(mut result) => {
                    if let Some(sts) = result.header("strict-transport-security") {
                        if !sts.is_empty() {
                            let host = crate::urls::host_of(&current);
                            self.hsts_hosts.lock().unwrap().insert(host);
                        }
                    }
                    for (k, v) in &result.headers {
                        if k.eq_ignore_ascii_case("set-cookie") {
                            if let Some(pair) = v.split(';').next() {
                                if let Some((name, val)) = pair.split_once('=') {
                                    let mut jar = self.cookie_jar.lock().unwrap();
                                    jar.retain(|(n, _)| n != name.trim());
                                    if self.cfg.cookie_storage != CookieStorage::None {
                                        jar.push((name.trim().to_string(), val.trim().to_string()));
                                    }
                                }
                            }
                        }
                    }
                    if result.is_redirect() {
                        let location = result.header("location").unwrap_or("").to_string();
                        if location.is_empty() {
                            result.redirect_chain = chain;
                            return result;
                        }
                        if hops >= max_redirects {
                            return FetchResult {
                                url: url.to_string(),
                                final_url: current.clone(),
                                status_code: 404,
                                status_text: "Too Many Redirects".into(),
                                headers: result.headers,
                                body: None,
                                body_len: 0,
                                content_length_header: None,
                                content_type: None,
                                response_time_ms: started.elapsed().as_millis() as u64,
                                http_version: result.http_version,
                                redirect_chain: chain,
                                error: None,
                                too_many_redirects: true,
                                hsts_redirect: false,
                                download_ms: 0,
                            };
                        }
                        let base = url::Url::parse(&current).ok();
                        let next = base
                            .and_then(|b| b.join(&location).ok())
                            .map(|u| crate::urls::normalize(&u))
                            .unwrap_or(location.clone());
                        if next == current || chain.contains(&next) {
                            // redirect loop
                            chain.push(next);
                            return FetchResult {
                                url: url.to_string(),
                                final_url: current.clone(),
                                status_code: result.status_code,
                                status_text: "Redirect Loop".into(),
                                headers: result.headers,
                                body: None,
                                body_len: 0,
                                content_length_header: None,
                                content_type: None,
                                response_time_ms: started.elapsed().as_millis() as u64,
                                http_version: result.http_version,
                                redirect_chain: chain,
                                error: None,
                                too_many_redirects: true,
                                hsts_redirect: false,
                                download_ms: 0,
                            };
                        }
                        chain.push(next.clone());
                        current = next;
                        hops += 1;
                        continue;
                    }
                    result.url = url.to_string();
                    result.final_url = current.clone();
                    result.redirect_chain = chain;
                    return result;
                }
                Err(e) => {
                    return FetchResult {
                        url: url.to_string(),
                        final_url: current.clone(),
                        status_code: 0,
                        status_text: error_status(&e),
                        headers: Vec::new(),
                        body: None,
                        body_len: 0,
                        content_length_header: None,
                        content_type: None,
                        response_time_ms: started.elapsed().as_millis() as u64,
                        http_version: String::new(),
                        redirect_chain: chain,
                        error: Some(e.to_string()),
                        too_many_redirects: false,
                        hsts_redirect: false,
                        download_ms: 0,
                    };
                }
            }
        }
    }

    async fn fetch_once(
        &self,
        url: &str,
        keep_body: bool,
        started: Instant,
    ) -> Result<FetchResult, reqwest::Error> {
        let mut retries = 0u32;
        loop {
            let mut request = self.client.get(url);
            if let Ok(parsed) = url::Url::parse(url) {
                if !parsed.username().is_empty() {
                    request = request.basic_auth(
                        parsed.username().to_string(),
                        parsed.password().map(|p| p.to_string()),
                    );
                } else if let Some(host) = parsed.host_str() {
                    if let Some(auth) = self
                        .cfg
                        .http_auth
                        .iter()
                        .find(|a| a.host.eq_ignore_ascii_case(host))
                    {
                        request =
                            request.basic_auth(auth.username.clone(), Some(auth.password.clone()));
                    }
                }
            }
            if self.cfg.cookie_storage != CookieStorage::None {
                let cookie_header = {
                    let jar = self.cookie_jar.lock().unwrap();
                    if jar.is_empty() {
                        None
                    } else {
                        Some(
                            jar.iter()
                                .map(|(k, v)| format!("{k}={v}"))
                                .collect::<Vec<_>>()
                                .join("; "),
                        )
                    }
                };
                if let Some(c) = cookie_header {
                    if let Ok(v) = HeaderValue::from_str(&c) {
                        request = request.header(COOKIE, v);
                    }
                }
            }

            let send_started = Instant::now();
            let response = request.send().await;
            match response {
                Ok(resp) => {
                    let status = resp.status();
                    let version = format!("{:?}", resp.version());
                    let mut headers = Vec::new();
                    for (k, v) in resp.headers() {
                        headers
                            .push((k.as_str().to_string(), v.to_str().unwrap_or("").to_string()));
                    }
                    let content_type = resp
                        .headers()
                        .get(reqwest::header::CONTENT_TYPE)
                        .and_then(|v| v.to_str().ok())
                        .map(|s| s.split(';').next().unwrap_or(s).trim().to_ascii_lowercase());
                    let content_length = resp.content_length();
                    let elapsed_first = send_started.elapsed().as_millis() as u64;

                    // `autoThrottleEnabled` decides whether a host that pushes back is
                    // retried at all, and `Retry-After` is honoured when the host supplied it.
                    // With the key off, a 429 is never retried and a 503 is left to
                    // `max5xxRetries` - which is exactly what the configuration documents.
                    let retry_after = self.cfg.auto_throttle_enabled.then(|| {
                        resp.headers()
                            .get("retry-after")
                            .and_then(|v| v.to_str().ok())
                            .and_then(parse_retry_after)
                    });
                    let retry_after = retry_after.flatten();
                    // The host asked us to slow down. Remember it for the whole host, not just
                    // this request, so the next URL to it also waits.
                    if matches!(status.as_u16(), 429 | 503) && self.cfg.auto_throttle_enabled {
                        // With no usable `Retry-After` the backoff is a short politeness pause,
                        // not a second-long default that would mask a header we failed to read.
                        self.back_off_host(url, retry_after.unwrap_or(Duration::from_millis(100)));
                    }
                    if status.is_server_error() && retries < self.cfg.five_xx_response_retries {
                        retries += 1;
                        let delay =
                            retry_after.unwrap_or(Duration::from_millis(250 * retries as u64));
                        tokio::time::sleep(delay).await;
                        continue;
                    }
                    if status.as_u16() == 429
                        && self.cfg.auto_throttle_enabled
                        && retries < self.cfg.rate_limit_retries
                    {
                        retries += 1;
                        let delay = retry_after.unwrap_or(Duration::from_secs(retries as u64));
                        tokio::time::sleep(delay).await;
                        continue;
                    }

                    let cap = (self.cfg.max_page_size_kb.max(1) * 1024) as usize;
                    let (body, truncated, body_len) = if keep_body {
                        let bytes = resp.bytes().await?;
                        let len = bytes.len();
                        let mut b = bytes.to_vec();
                        let truncated = len > cap;
                        if truncated {
                            b.truncate(cap);
                        }
                        let blen = b.len() as u64;
                        (Some(b), truncated, blen)
                    } else {
                        (None, false, content_length.unwrap_or(0))
                    };
                    let total_ms = started.elapsed().as_millis() as u64;
                    return Ok(FetchResult {
                        url: url.to_string(),
                        final_url: url.to_string(),
                        status_code: status.as_u16() as i32,
                        status_text: reason_phrase(status.as_u16()),
                        headers,
                        body,
                        body_len,
                        content_length_header: content_length,
                        content_type,
                        response_time_ms: total_ms,
                        http_version: version,
                        redirect_chain: Vec::new(),
                        error: if truncated {
                            Some("Max Page Size Exceeded".into())
                        } else {
                            None
                        },
                        too_many_redirects: false,
                        hsts_redirect: false,
                        download_ms: total_ms.saturating_sub(elapsed_first),
                    });
                }
                Err(e) => {
                    let retryable = e.is_connect() || e.is_timeout() || e.is_request();
                    if retryable && retries < self.cfg.connection_failure_retries {
                        retries += 1;
                        tokio::time::sleep(Duration::from_millis(200 * retries as u64)).await;
                        continue;
                    }
                    return Err(e);
                }
            }
        }
    }
}

fn error_status(e: &reqwest::Error) -> String {
    if e.is_timeout() {
        "Connection Timeout".into()
    } else if e.is_connect() {
        "Connection Refused".into()
    } else if e.is_body() || e.is_decode() {
        "Transfer Error".into()
    } else {
        "No Response".into()
    }
}

pub fn reason_phrase(code: u16) -> String {
    match code {
        200 => "OK",
        201 => "Created",
        202 => "Accepted",
        203 => "Non-Authoritative Information",
        204 => "No Content",
        205 => "Reset Content",
        206 => "Partial Content",
        300 => "Multiple Choices",
        301 => "Moved Permanently",
        302 => "Found",
        303 => "See Other",
        304 => "Not Modified",
        307 => "Temporary Redirect",
        308 => "Permanent Redirect",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        406 => "Not Acceptable",
        408 => "Request Timeout",
        410 => "Gone",
        429 => "Too Many Requests",
        451 => "Unavailable For Legal Reasons",
        500 => "Internal Server Error",
        501 => "Not Implemented",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        504 => "Gateway Timeout",
        505 => "HTTP Version Not Supported",
        _ => {
            if (200..300).contains(&code) {
                "OK"
            } else if (300..400).contains(&code) {
                "Redirection"
            } else if (400..500).contains(&code) {
                "Client Error"
            } else if (500..600).contains(&code) {
                "Server Error"
            } else {
                "Unknown"
            }
        }
    }
    .to_string()
}

/// Parse a `Retry-After` value: either delta-seconds or an RFC 7231 HTTP-date.
///
/// RFC 7231 allows both forms, and servers use both - a 429 from a CDN is often an HTTP-date.
/// Only the integer form was read, so a date-valued header was silently ignored and the backoff
/// fell back to one second.
fn parse_retry_after(value: &str) -> Option<Duration> {
    let value = value.trim();
    if let Ok(secs) = value.parse::<u64>() {
        return Some(Duration::from_secs(secs));
    }
    // IMF-fixdate is the preferred form; the two obsolete forms are accepted too.
    let formats = [
        "%a, %d %b %Y %H:%M:%S GMT",
        "%A, %d-%b-%y %H:%M:%S GMT",
        "%a %b %e %H:%M:%S %Y",
    ];
    for fmt in formats {
        if let Ok(at) = chrono::NaiveDateTime::parse_from_str(value, fmt) {
            let at = at.and_utc();
            let now = chrono::Utc::now();
            // A date in the past means "retry now", never a negative wait.
            let wait = (at - now).num_seconds().max(0) as u64;
            return Some(Duration::from_secs(wait));
        }
    }
    None
}

#[cfg(test)]
mod retry_after_tests {
    use super::*;

    #[test]
    fn delta_seconds_are_read() {
        assert_eq!(parse_retry_after("2"), Some(Duration::from_secs(2)));
        assert_eq!(parse_retry_after("  0 "), Some(Duration::from_secs(0)));
    }

    #[test]
    fn an_http_date_is_read_as_a_wait_from_now() {
        let now = chrono::Utc::now();
        let at = now + chrono::Duration::seconds(5);
        let value = at.format("%a, %d %b %Y %H:%M:%S GMT").to_string();
        let wait = parse_retry_after(&value).expect("an IMF-fixdate was not parsed");
        // The header has second resolution, so the wait is within a second of five.
        assert!(
            (4..=5).contains(&wait.as_secs()),
            "expected about five seconds, got {wait:?}"
        );
    }

    #[test]
    fn a_date_in_the_past_means_retry_now() {
        let now = chrono::Utc::now();
        let at = now - chrono::Duration::seconds(30);
        let value = at.format("%a, %d %b %Y %H:%M:%S GMT").to_string();
        assert_eq!(parse_retry_after(&value), Some(Duration::from_secs(0)));
    }

    #[test]
    fn nonsense_is_not_a_delay() {
        assert_eq!(parse_retry_after("soon-ish"), None);
        assert_eq!(parse_retry_after(""), None);
    }
}
