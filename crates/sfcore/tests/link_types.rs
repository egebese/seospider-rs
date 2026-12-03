//! Link types must be the ones the distribution declares.
//!
//! The spec lists 31 (`spec/link_types.json`) and the UI filters by them, so a crawl emitting
//! `Media` - which is not one of the 31 - produced a type no filter could select. `Video` and
//! `Audio` are the declared ones.

use sfcore::config::SpiderConfig;
use sfcore::crawl::{self, CrawlMode};
use std::collections::HashMap;
use std::sync::Arc;

type Site = Vec<(&'static str, &'static str, Vec<u8>)>;

async fn crawl_site(site: Site, tweak: impl FnOnce(&mut SpiderConfig)) -> sfcore::model::Crawl {
    let table: Arc<HashMap<String, (&'static str, Vec<u8>)>> = Arc::new(
        site.into_iter()
            .map(|(p, ct, b)| (p.to_string(), (ct, b)))
            .collect(),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = axum::Router::new().fallback(move |req: axum::extract::Request| {
        let table = table.clone();
        async move {
            match table.get(req.uri().path()) {
                Some((ct, body)) => axum::response::Response::builder()
                    .header("content-type", *ct)
                    .body(axum::body::Body::from(body.clone()))
                    .unwrap(),
                None => axum::response::Response::builder()
                    .status(404)
                    .body(axum::body::Body::from("no"))
                    .unwrap(),
            }
        }
    });
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    let mut cfg = SpiderConfig {
        start_urls: vec![format!("http://{addr}/")],
        threads: 1,
        crawl_analysis: true,
        ..SpiderConfig::default()
    };
    tweak(&mut cfg);
    crawl::run(cfg, CrawlMode::Spider, None).await
}

fn types(crawl: &sfcore::model::Crawl) -> Vec<String> {
    let mut v: Vec<String> = crawl.links.iter().map(|l| l.link_type.clone()).collect();
    v.sort();
    v.dedup();
    v
}

/// A `<video>` and an `<audio>` are `Video` and `Audio`, not one `Media` type.
#[tokio::test]
async fn video_and_audio_are_separate_declared_types() {
    let site = vec![(
        "/",
        "text/html",
        b"<!doctype html><html><head><title>Media types fixture page</title></head><body>\
          <video src=\"/clip.mp4\"></video><audio src=\"/sound.mp3\"></audio></body></html>"
            .to_vec(),
    )];
    let crawl = crawl_site(site, |c| {
        c.crawl_media = true;
        c.store_media = true;
    })
    .await;
    let t = types(&crawl);
    assert!(
        t.contains(&"Video".to_string()),
        "no Video link type: {t:?}"
    );
    assert!(
        t.contains(&"Audio".to_string()),
        "no Audio link type: {t:?}"
    );
    assert!(
        !t.contains(&"Media".to_string()),
        "the undeclared `Media` type is still emitted: {t:?}"
    );
}

/// Every link type a crawl emits must be one the distribution declares.
#[tokio::test]
async fn emitted_types_are_all_declared() {
    let site = vec![
        (
            "/",
            "text/html",
            b"<!doctype html><html><head><title>All link types fixture page</title>\
              <link rel=canonical href=/c.html><link rel=alternate hreflang=fr href=/fr.html>\
              <link rel=next href=/n.html><link rel=stylesheet href=/s.css>\
              <link rel=amphtml href=/amp.html>\
              </head><body><a href=/a.html>a</a><img src=/i.png>\
              <video src=/v.mp4></video><audio src=/au.mp3></audio>\
              <iframe src=/f.html></iframe></body></html>"
                .to_vec(),
        ),
        (
            "/c.html",
            "text/html",
            b"<!doctype html><html><head><title>c</title></head></html>".to_vec(),
        ),
        (
            "/fr.html",
            "text/html",
            b"<!doctype html><html><head><title>fr</title></head></html>".to_vec(),
        ),
        (
            "/n.html",
            "text/html",
            b"<!doctype html><html><head><title>n</title></head></html>".to_vec(),
        ),
        (
            "/amp.html",
            "text/html",
            b"<!doctype html><html><head><title>amp</title></head></html>".to_vec(),
        ),
        (
            "/a.html",
            "text/html",
            b"<!doctype html><html><head><title>a</title></head></html>".to_vec(),
        ),
        (
            "/f.html",
            "text/html",
            b"<!doctype html><html><head><title>f</title></head></html>".to_vec(),
        ),
        ("/s.css", "text/css", b"body{}".to_vec()),
        ("/i.png", "image/png", vec![0x89, b'P', b'N', b'G']),
        ("/v.mp4", "video/mp4", vec![0, 0, 0]),
        ("/au.mp3", "audio/mpeg", vec![0, 0, 0]),
    ];
    let crawl = crawl_site(site, |c| {
        c.crawl_media = true;
        c.crawl_images = true;
        c.crawl_css = true;
        c.crawl_iframes = true;
        c.store_media = true;
        c.store_images = true;
        c.store_css = true;
        c.store_canonicals = true;
        c.store_hreflang = true;
        c.store_amp = true;
    })
    .await;

    let declared: std::collections::HashSet<String> = sfcore::spec::link_types()
        .iter()
        .map(|l| l.label.clone())
        .collect();
    let emitted = types(&crawl);
    let undeclared: Vec<&String> = emitted.iter().filter(|t| !declared.contains(*t)).collect();
    assert!(
        undeclared.is_empty(),
        "link types emitted that the distribution does not declare: {undeclared:?}\nall emitted: {emitted:?}"
    );
    assert!(
        emitted.len() >= 5,
        "the fixture should emit several types, got {emitted:?}"
    );
}
