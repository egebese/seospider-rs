//! The store location, which is how the CLI, the MCP server and `--load-crawl` find each
//! other's data.
//!
//! A mistyped or unexpanded `SEO_SPIDER_HOME` used to fail silently: the spider created a
//! directory literally named `~` and then reported "no crawls", which reads as an empty
//! database rather than a wrong path.
//!
//! None of these tests touch the process environment. `resolve_dir` takes the two values as
//! arguments, so the rule is exercised directly, and the store test opens a path it was given
//! instead of going through `open_default`. Two tests rewriting `HOME` in the same process
//! would race against each other and against every other test that reads it, and a panic
//! would leave the environment modified for whatever ran next.

use sfcore::store;
use std::path::PathBuf;

#[test]
fn a_literal_tilde_in_the_home_override_is_expanded() {
    // `SEO_SPIDER_HOME=~/.seospider`, written without shell expansion, arrives verbatim.
    assert_eq!(
        store::resolve_dir(Some("~/.seospider"), Some("/home/ege")),
        PathBuf::from("/home/ege/.seospider"),
        "the tilde must expand against HOME, not become a directory named ~"
    );
    // Nested paths keep everything after the `~/`.
    assert_eq!(
        store::resolve_dir(Some("~/a/b/c"), Some("/home/ege")),
        PathBuf::from("/home/ege/a/b/c")
    );
    // Only the documented `~/` form expands; a bare tilde is left alone.
    assert_eq!(
        store::resolve_dir(Some("~"), Some("/home/ege")),
        PathBuf::from("~")
    );
}

#[test]
fn an_absolute_override_is_used_verbatim() {
    assert_eq!(
        store::resolve_dir(Some("/var/tmp/sf-explicit"), Some("/home/ege")),
        PathBuf::from("/var/tmp/sf-explicit")
    );
    // A relative override stays relative rather than being joined onto HOME: rewriting it
    // would put data somewhere the operator did not ask for.
    assert_eq!(
        store::resolve_dir(Some("relative/store"), Some("/home/ege")),
        PathBuf::from("relative/store")
    );
    // Surrounding whitespace from an assignment is trimmed.
    assert_eq!(
        store::resolve_dir(Some("  /var/tmp/x  "), Some("/home/ege")),
        PathBuf::from("/var/tmp/x")
    );
}

#[test]
fn without_an_override_the_default_is_home_dot_seospider() {
    assert_eq!(
        store::resolve_dir(None, Some("/home/ege")),
        PathBuf::from("/home/ege/.seospider")
    );
    // `SEO_SPIDER_HOME=` must not mean "current directory": that would drop the database into
    // whatever folder happened to be cwd.
    assert_eq!(
        store::resolve_dir(Some(""), Some("/home/ege")),
        PathBuf::from("/home/ege/.seospider"),
        "an empty override counts as unset"
    );
    assert_eq!(
        store::resolve_dir(Some("   "), Some("/home/ege")),
        PathBuf::from("/home/ege/.seospider")
    );
    // With nothing set at all there is still a usable relative default.
    assert_eq!(
        store::resolve_dir(None, None),
        PathBuf::from("./.seospider")
    );
}

#[test]
fn a_tilde_override_without_home_stays_literal() {
    // Nothing to expand against: keeping the raw value is visible, whereas silently writing to
    // `.seospider` in the cwd would hide the misconfiguration.
    assert_eq!(
        store::resolve_dir(Some("~/.seospider"), None),
        PathBuf::from("~/.seospider")
    );
    assert_eq!(
        store::resolve_dir(Some("~/.seospider"), Some("")),
        PathBuf::from("~/.seospider")
    );
}

#[test]
fn a_saved_crawl_is_listed_and_reloadable() {
    // The store is the contract between a crawl and everything that reads it later.
    //
    // A directory unique to this call, without touching the environment: `Store::open` takes
    // the database path, so the test never needs `SEO_SPIDER_HOME`.
    let tmp = std::env::temp_dir().join(format!(
        "sf-store-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).expect("mkdir");
    let db_path = tmp.join(store::DB_FILENAME);

    let page = sfcore::model::Page {
        address: "https://example.com/".into(),
        content_type: Some("text/html".into()),
        status_code: 200,
        status: "OK".into(),
        kind: sfcore::model::ContentKind::Html,
        is_internal: true,
        indexability: sfcore::model::Indexability::Indexable,
        word_count: Some(12),
        ..sfcore::model::Page::default()
    };
    let mut crawl = sfcore::model::Crawl {
        pages: vec![page],
        ..sfcore::model::Crawl::default()
    };
    crawl.meta.name = "roundtrip".into();
    // The project is read from the crawl's own metadata; save_crawl's second argument is an
    // optional display name.
    crawl.meta.project = "proj".into();
    crawl.meta.start_urls = vec!["https://example.com/".into()];
    // `crawls.urls` is populated from the encounter counter, not from the stored page count.
    crawl.meta.urls_encountered = 1;
    crawl.meta.finished_at = Some("2026-01-01T00:00:00Z".into());

    let mut db = store::Store::open(&db_path).expect("open");
    let id = db.save_crawl(&crawl, None).expect("save");

    let listed = db.list_crawls(10).expect("list");
    let row = listed
        .iter()
        .find(|c| c.id == id)
        .expect("the saved crawl must be listed");
    assert_eq!(row.project, "proj");
    assert_eq!(row.urls, 1);
    assert_eq!(row.name, "roundtrip");

    let loaded = db.load_crawl_data(id).expect("load");
    assert_eq!(loaded.pages.len(), 1);
    assert_eq!(loaded.pages[0].address, "https://example.com/");
    assert_eq!(loaded.pages[0].word_count, Some(12));

    // The database really is where the caller asked, which is the property the override
    // exists to control.
    assert!(
        db_path.exists(),
        "the database must be created at the given path: {}",
        db_path.display()
    );

    drop(db);
    let _ = std::fs::remove_dir_all(&tmp);
}
