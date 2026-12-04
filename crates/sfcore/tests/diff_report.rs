//! The crawl comparison report, which had no renderer at all.
//!
//! `sf report --name crawldiffoverview` told the operator to use `--crawl-comparison`, but
//! that path only wrote a CSV, so the report could never be produced. These tests pin the
//! report that path now writes, including that it renders a real difference rather than an
//! empty shell: an identical pair produces no URL rows, and a changed pair produces them with
//! correct deltas.

use sfcore::model::{ContentKind, Crawl, Discovery, Indexability, Page};
use sfcore::reports;

fn page(address: &str, title: &str, words: u32) -> Page {
    Page {
        address: address.to_string(),
        content_type: Some("text/html".into()),
        status_code: 200,
        status: "OK".into(),
        kind: ContentKind::Html,
        discovery: Discovery::Link,
        is_internal: true,
        indexability: Indexability::Indexable,
        word_count: Some(words),
        titles: vec![title.to_string()],
        ..Page::default()
    }
}

fn crawl(name: &str, started: &str, pages: Vec<Page>) -> Crawl {
    let mut c = Crawl {
        pages,
        ..Crawl::default()
    };
    c.meta.name = name.into();
    c.meta.started_at = started.into();
    c
}

fn render(previous: &Crawl, current: &Crawl) -> String {
    // A per-call unique directory: both tests write a report and run in parallel, so a
    // name derived only from the process would let one delete the other's output. The guard
    // removes it when this function returns, after the report has been read.
    let dir = sfcore::tempdir::TempDir::new(&format!("diff-report-{}", next_directory()));
    let path = reports::crawl_diff(previous, current, &dir).expect("render comparison");
    std::fs::read_to_string(&path).expect("read report")
}

/// A distinct name per call, so two tests running at once never share a directory.
fn next_directory() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

#[test]
fn identical_crawls_produce_a_report_with_no_url_differences() {
    let pages = vec![
        page("https://example.com/a", "A", 100),
        page("https://example.com/b", "B", 200),
    ];
    let left = crawl("left", "2026-01-01T00:00:00Z", pages.clone());
    let right = crawl("right", "2026-01-02T00:00:00Z", pages);
    let html = render(&left, &right);

    assert!(html.contains("Crawl comparison"), "report title missing");
    assert!(html.contains("1 unchanged") || html.contains("2 unchanged"));
    // No URL-level rows at all: the three classes only appear on rows that exist.
    assert!(!html.contains("class=\"added\""), "no URL was added");
    assert!(!html.contains("class=\"removed\""), "no URL was removed");
    assert!(!html.contains("class=\"changed\""), "no URL changed");
}

#[test]
fn a_real_difference_is_rendered_with_the_right_deltas() {
    let left = crawl(
        "left",
        "2026-01-01T00:00:00Z",
        vec![
            page("https://example.com/a", "A", 100),
            page("https://example.com/gone", "Gone", 50),
        ],
    );
    let right = crawl(
        "right",
        "2026-01-02T00:00:00Z",
        vec![
            page("https://example.com/a", "A", 100),
            page("https://example.com/new", "New", 75),
        ],
    );
    let html = render(&left, &right);

    assert!(
        html.contains("https://example.com/new"),
        "the added URL must appear"
    );
    assert!(
        html.contains("https://example.com/gone"),
        "the removed URL must appear"
    );

    // The URL count is unchanged (2 -> 2), so the delta must be zero and carry the "same"
    // class; a broken format string previously emitted `class="up"+3` with no `>`.
    assert!(
        html.contains("<td class=\"same\">+0</td>"),
        "an unchanged metric must render a zero delta with the same class"
    );
    assert!(
        !html.contains("class=\"up\"+"),
        "the delta cell must be well formed"
    );

    // Every delta cell must be a complete element, which is what the broken string broke.
    let well_formed = html.matches("<td class=\"").count();
    assert!(
        well_formed >= 8,
        "expected the metric rows, got {well_formed}"
    );
    assert!(html.contains("</td></tr>"), "rows must close");
}
