//! Search Console and GA4 clients, exercised against a local server.
//!
//! These clients were written but never run: without OAuth there is no real endpoint to call,
//! so nothing proved the URL, the bearer token, the request body or the field mapping. A local
//! server can prove all four, and it makes the failure modes explicit. The API roots are
//! overridable (`SF_GSC_API_BASE`, `SF_GA4_API_BASE`) for exactly this reason, and for
//! enterprise proxies that terminate Google APIs elsewhere.

use sfcore::apis::{enrich_ga4, enrich_gsc};
use sfcore::config::{ApiCredentials, SpiderConfig};
use sfcore::model::{ContentKind, Crawl, Page};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug)]
struct Recorded {
    path: String,
    authorization: String,
    body: String,
}

type Log = Arc<Mutex<Vec<Recorded>>>;

/// Both tests mutate the process environment, so they must not overlap. An async mutex is
/// required because the guard is held across `await` points.
static ENV_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Points the two API bases at a local server and puts the old values back on drop.
///
/// Restoring in `Drop` rather than after the assertions matters: an assertion that panics
/// would otherwise leave the process pointing at a server that has stopped listening, so the
/// next test in this binary would fail for a reason that has nothing to do with it.
struct ApiBaseOverride {
    saved: [(&'static str, Option<String>); 2],
}

impl ApiBaseOverride {
    fn to(base: &str) -> ApiBaseOverride {
        const KEYS: [&str; 2] = ["SF_GSC_API_BASE", "SF_GA4_API_BASE"];
        let saved = KEYS.map(|k| (k, std::env::var(k).ok()));
        for k in KEYS {
            std::env::set_var(k, base);
        }
        ApiBaseOverride { saved }
    }
}

impl Drop for ApiBaseOverride {
    fn drop(&mut self) {
        for (key, value) in &self.saved {
            match value {
                Some(v) => std::env::set_var(key, v),
                None => std::env::remove_var(key),
            }
        }
    }
}

async fn serve(log: Log, responses: HashMap<&'static str, &'static str>) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = axum::Router::new().fallback(move |req: axum::extract::Request| {
        let log = log.clone();
        let responses = responses.clone();
        async move {
            let path = req.uri().path().to_string();
            let authorization = req
                .headers()
                .get("authorization")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .to_string();
            let body = axum::body::to_bytes(req.into_body(), 1 << 20)
                .await
                .map(|b| String::from_utf8_lossy(&b).to_string())
                .unwrap_or_default();
            log.lock().unwrap().push(Recorded {
                path: path.clone(),
                authorization,
                body,
            });
            let payload = responses
                .iter()
                .find(|(needle, _)| path.contains(**needle))
                .map(|(_, v)| *v)
                .unwrap_or("{}");
            axum::response::Response::builder()
                .header("content-type", "application/json")
                .body(axum::body::Body::from(payload))
                .unwrap()
        }
    });
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    format!("http://{addr}")
}

fn page(address: &str) -> Page {
    Page {
        address: address.to_string(),
        content_type: Some("text/html".into()),
        status_code: 200,
        status: "OK".into(),
        kind: ContentKind::Html,
        is_internal: true,
        ..Page::default()
    }
}

/// One test, so the process environment is not mutated behind a parallel test's back.
#[tokio::test]
async fn the_google_connectors_send_the_right_requests_and_map_the_responses() {
    let _guard = ENV_LOCK.lock().await;
    // Shapes taken from the documented API responses, with values chosen so a broken mapping
    // cannot accidentally produce the expected string.
    const GSC_OK: &str = r#"{"rows":[{"keys":["https://example.com/a"],"clicks":10,"impressions":100,"ctr":0.125,"position":3.5}]}"#;
    const GA4_OK: &str = r#"{"rows":[{"dimensionValues":[{"value":"/a"}],"metricValues":[{"value":"50"},{"value":"0.4"}]}]}"#;

    let log: Log = Arc::new(Mutex::new(Vec::new()));
    let mut responses = HashMap::new();
    responses.insert("searchAnalytics", GSC_OK);
    responses.insert("runReport", GA4_OK);
    let base = serve(log.clone(), responses).await;

    let _bases = ApiBaseOverride::to(&base);

    let cfg = SpiderConfig {
        start_urls: vec!["https://example.com/".into()],
        google_search_console: ApiCredentials {
            enabled: true,
            token: "test-token".into(),
            website: "https://example.com/".into(),
            ..ApiCredentials::default()
        },
        google_analytics_4: ApiCredentials {
            enabled: true,
            token: "test-token".into(),
            property: "1234".into(),
            ..ApiCredentials::default()
        },
        ..SpiderConfig::default()
    };

    let mut crawl = Crawl::default();
    crawl.pages.push(page("https://example.com/a"));

    let gsc_matched = enrich_gsc(&mut crawl, &cfg).await.expect("gsc");
    let ga_matched = enrich_ga4(&mut crawl, &cfg).await.expect("ga4");

    let recorded = log.lock().unwrap().clone();
    assert_eq!(recorded.len(), 2, "expected one request per connector");

    let gsc = recorded
        .iter()
        .find(|r| r.path.contains("searchAnalytics"))
        .expect("no Search Console request");
    assert!(
        gsc.path.contains("/webmasters/v3/sites/"),
        "wrong Search Console path: {}",
        gsc.path
    );
    assert!(
        gsc.path.contains("example.com"),
        "the site was not put in the path: {}",
        gsc.path
    );
    assert_eq!(
        gsc.authorization, "Bearer test-token",
        "the bearer token was not attached"
    );
    let body: serde_json::Value = serde_json::from_str(&gsc.body).expect("gsc body is json");
    assert_eq!(
        body.pointer("/dimensions/0").and_then(|v| v.as_str()),
        Some("page"),
        "Search Console must group by page: {}",
        gsc.body
    );
    assert!(
        body.pointer("/startDate").is_some() && body.pointer("/endDate").is_some(),
        "the date range is missing: {}",
        gsc.body
    );

    let ga = recorded
        .iter()
        .find(|r| r.path.contains("runReport"))
        .expect("no GA4 request");
    assert!(
        ga.path.contains("/v1beta/properties/1234:runReport"),
        "wrong GA4 path: {}",
        ga.path
    );
    assert_eq!(
        ga.authorization, "Bearer test-token",
        "the GA4 bearer token was not attached"
    );
    let body: serde_json::Value = serde_json::from_str(&ga.body).expect("ga4 body is json");
    assert_eq!(
        body.pointer("/dimensions/0/name").and_then(|v| v.as_str()),
        Some("pagePath"),
        "GA4 must group by pagePath: {}",
        ga.body
    );
    assert_eq!(
        body.pointer("/metrics/0/name").and_then(|v| v.as_str()),
        Some("screenPageViews"),
        "GA4 must request page views first: {}",
        ga.body
    );
    assert_eq!(
        body.pointer("/metrics/1/name").and_then(|v| v.as_str()),
        Some("bounceRate"),
        "GA4 must request bounce rate second: {}",
        ga.body
    );

    assert_eq!(gsc_matched, 1, "Search Console matched no page");
    assert_eq!(ga_matched, 1, "GA4 matched no page");

    let p = crawl.by_url("https://example.com/a").expect("page");
    assert_eq!(
        p.extraction.get("GSC Clicks").map(String::as_str),
        Some("10")
    );
    assert_eq!(
        p.extraction.get("GSC Impressions").map(String::as_str),
        Some("100")
    );
    assert_eq!(
        p.extraction.get("GSC CTR").map(String::as_str),
        Some("12.50"),
        "CTR must be a percentage"
    );
    assert_eq!(
        p.extraction.get("GSC Position").map(String::as_str),
        Some("3.5")
    );
    assert_eq!(
        p.extraction.get("GA Pageviews").map(String::as_str),
        Some("50")
    );
    assert_eq!(
        p.extraction.get("GA Bounce Rate").map(String::as_str),
        Some("40.00"),
        "bounce rate must be a percentage"
    );
}

#[tokio::test]
async fn a_connector_without_a_token_reports_that_it_is_not_connected() {
    // The API bases are set to a local server that records nothing, then restored on drop.
    // This test also runs after the one above, so a leaked override would show up here as a
    // call being recorded.
    let _guard = ENV_LOCK.lock().await;
    // No request must be made: an unconfigured connector is "no data", never a silent zero.
    let cfg = SpiderConfig {
        start_urls: vec!["https://example.com/".into()],
        ..SpiderConfig::default()
    };

    let log: Log = Arc::new(Mutex::new(Vec::new()));
    let base = serve(log.clone(), HashMap::new()).await;
    let _bases = ApiBaseOverride::to(&base);

    let mut crawl = Crawl::default();
    crawl.pages.push(page("https://example.com/a"));
    let gsc_err = enrich_gsc(&mut crawl, &cfg).await.expect_err("must fail");
    let ga_err = enrich_ga4(&mut crawl, &cfg).await.expect_err("must fail");

    assert!(
        gsc_err.contains("not connected"),
        "unhelpful GSC error: {gsc_err}"
    );
    assert!(
        ga_err.contains("not connected"),
        "unhelpful GA4 error: {ga_err}"
    );
    assert!(
        log.lock().unwrap().is_empty(),
        "an unconfigured connector still called the API"
    );
}

#[tokio::test]
async fn the_guard_restores_both_bases() {
    // This test removes the two variables to check the "was unset" path, so it must hold the
    // same lock as the connector tests: otherwise it can clear the override while a connector
    // test is mid-request and that test reaches the real Google endpoint. That is exactly what
    // happened in CI, where the harness runs more threads than this machine.
    let _guard = ENV_LOCK.lock().await;
    // The guard's whole job is to leave no trace; prove it by setting known values, entering
    // the guard, and checking the values are back afterwards.
    let keys = ["SF_GSC_API_BASE", "SF_GA4_API_BASE"];
    for k in keys {
        std::env::set_var(k, "http://original.invalid");
    }
    {
        let _bases = ApiBaseOverride::to("http://temporary.invalid");
        for k in keys {
            assert_eq!(std::env::var(k).unwrap(), "http://temporary.invalid");
        }
    }
    for k in keys {
        assert_eq!(
            std::env::var(k).unwrap(),
            "http://original.invalid",
            "{k} was not restored on drop"
        );
    }

    // And an unset variable must go back to unset, not to an empty string.
    for k in keys {
        std::env::remove_var(k);
    }
    {
        let _bases = ApiBaseOverride::to("http://temporary.invalid");
    }
    for k in keys {
        assert!(
            std::env::var(k).is_err(),
            "{k} must be removed again, not left as an empty value"
        );
    }
}

#[tokio::test]
async fn a_connector_cannot_reach_the_real_endpoint_when_the_guard_is_on() {
    // Belt and braces for the race that produced a live 401 in CI: with every override cleared
    // and SF_NO_EXTERNAL_HTTP set, the client must fail locally instead of calling Google.
    let _guard = ENV_LOCK.lock().await;
    std::env::remove_var("SF_GSC_API_BASE");
    std::env::remove_var("SF_GA4_API_BASE");
    std::env::set_var("SF_NO_EXTERNAL_HTTP", "1");

    let cfg = SpiderConfig {
        start_urls: vec!["https://example.com/".into()],
        google_search_console: ApiCredentials {
            enabled: true,
            token: "test-token".into(),
            website: "https://example.com/".into(),
            ..ApiCredentials::default()
        },
        ..SpiderConfig::default()
    };
    let mut crawl = Crawl::default();
    crawl.pages.push(page("https://example.com/a"));

    let err = enrich_gsc(&mut crawl, &cfg)
        .await
        .expect_err("the call must fail when external HTTP is blocked");
    // A blocked connection is not an authentication answer: the error has to name a transport
    // failure, never a 401 from searchconsole.googleapis.com.
    assert!(
        !err.contains("401"),
        "the connector reached the real endpoint: {err}"
    );
    std::env::remove_var("SF_NO_EXTERNAL_HTTP");
}
