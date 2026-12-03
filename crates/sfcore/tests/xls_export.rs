//! The legacy `.xls` export is a real BIFF8 workbook, not a renamed `.xlsx`.
//!
//! The Spider offers `csv`, `xls`, `xlsx` and `gsheet`, and `xls` is its own format with its own
//! limits (256 columns, 65,536 rows). This was missing entirely: `--export-format xls` was
//! rejected, so a config written for the original did not run.

use sfcore::config::SpiderConfig;
use sfcore::exports::{export_tab, OutFormat};

fn fixture_crawl() -> sfcore::model::Crawl {
    let page = |addr: &str, title: &str| sfcore::model::Page {
        address: addr.into(),
        content_type: Some("text/html".into()),
        status_code: 200,
        status: "OK".into(),
        kind: sfcore::model::ContentKind::Html,
        is_internal: true,
        indexability: sfcore::model::Indexability::Indexable,
        titles: vec![title.into()],
        word_count: Some(20),
        ..sfcore::model::Page::default()
    };
    let mut crawl = sfcore::model::Crawl {
        pages: vec![
            page("https://example.com/", "First page title here"),
            page("https://example.com/b", "Second page title here"),
        ],
        ..sfcore::model::Crawl::default()
    };
    crawl.meta.name = "xls".into();
    crawl.meta.start_urls = vec!["https://example.com/".into()];
    crawl
}

#[test]
fn xls_is_a_recognised_export_format() {
    assert_eq!(OutFormat::parse("xls"), Some(OutFormat::Xls));
    assert_eq!(OutFormat::Xls.extension(), "xls");
    // `xlsx` must not have been turned into the legacy format by the new arm.
    assert_eq!(OutFormat::parse("xlsx"), Some(OutFormat::Xlsx));
}

#[test]
fn an_xls_export_is_a_cfb_container_that_reads_back() {
    let dir = std::env::temp_dir().join(format!("sf-xls-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");

    let path = export_tab(
        &fixture_crawl(),
        &SpiderConfig::default(),
        "Internal",
        "All",
        OutFormat::Xls,
        &dir,
    )
    .expect("the xls export failed");

    let bytes = std::fs::read(&path).expect("no file was written");
    assert_eq!(
        &bytes[..8],
        &[0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1],
        "the file is not an OLE2/CFB container, so it is not a BIFF8 workbook"
    );

    // Round-trip: the workbook reads back with the header and both pages.
    let workbook = easyexcel_xls::read_path(&path).expect("the xls could not be read back");
    let document = easyexcel_model::model::TabularDocument::from_workbook(&workbook);
    let rows = document.tables()[0].rows();
    let text = |c: &easyexcel_model::model::TabularCell| match c.value() {
        easyexcel_model::model::CellValue::Text(t) => t.clone(),
        other => format!("{other:?}"),
    };
    let header: Vec<String> = rows[0].iter().map(text).collect();
    assert_eq!(
        header.first().map(String::as_str),
        Some("Address"),
        "the header row was not written: {header:?}"
    );
    assert_eq!(rows.len(), 3, "header plus two pages expected");
    let addresses: Vec<String> = rows[1..].iter().map(|r| text(&r[0])).collect();
    assert!(
        addresses.iter().any(|a| a.contains("example.com/")),
        "the page addresses were not written: {addresses:?}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// Both BIFF8 limits are enforced, and enforced by *our* writer rather than by the library.
///
/// Called directly: routing this through `export_tab` needs a whole crawl and a tab, and the
/// earlier version of this test then accepted any non-empty file in its success branch, so it
/// could pass with the guard removed.
#[test]
fn the_column_limit_is_refused_by_our_writer() {
    let dir = std::env::temp_dir().join(format!("sf-xls-cols-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let path = dir.join("wide.xls");

    // One column past the limit.
    let columns: Vec<String> = (0..=sfcore::exports::XLS_MAX_COLUMNS)
        .map(|i| format!("Column{i}"))
        .collect();
    let err =
        sfcore::exports::write_xls(&path, &columns, &[]).expect_err("257 columns were written");
    assert!(
        err.contains("at most") && err.contains("columns") && err.contains("xls"),
        "the refusal should name the limit and the format, was: {err}"
    );
    assert!(!path.exists(), "a refused export still wrote a file");

    // Exactly at the limit is accepted.
    let at_limit: Vec<String> = (0..sfcore::exports::XLS_MAX_COLUMNS)
        .map(|i| format!("Column{i}"))
        .collect();
    sfcore::exports::write_xls(&path, &at_limit, &[]).expect("256 columns should be accepted");

    let _ = std::fs::remove_dir_all(&dir);
}

/// The row limit counts the header, as the format does: 65,536 rows total.
#[test]
fn the_row_limit_is_refused_by_our_writer() {
    let dir = std::env::temp_dir().join(format!("sf-xls-rows-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let path = dir.join("tall.xls");

    // One data row past what the header leaves.
    let rows: Vec<Vec<String>> = (0..sfcore::exports::XLS_MAX_ROWS)
        .map(|i| vec![format!("row {i}")])
        .collect();
    let err = sfcore::exports::write_xls(&path, &["A".to_string()], &rows)
        .expect_err("65,537 rows were written");
    assert!(
        err.contains("at most") && err.contains("rows") && err.contains("xls"),
        "the refusal should name the limit and the format, was: {err}"
    );
    assert!(!path.exists(), "a refused export still wrote a file");
}
