//! Crawl comparison (Change Detection): added, removed and changed URLs between two
//! crawls, with the fields that changed.

use crate::model::{Crawl, Page};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangedUrl {
    pub address: String,
    pub fields: Vec<String>,
    pub status_before: i32,
    pub status_after: i32,
    pub word_count_before: u32,
    pub word_count_after: u32,
}

#[derive(Debug, Clone, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CrawlDiff {
    pub current_started: String,
    pub previous_started: String,
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub changed: Vec<ChangedUrl>,
    pub unchanged: u32,
}

impl CrawlDiff {
    pub fn rows(&self) -> (Vec<String>, Vec<Vec<String>>) {
        let columns = vec![
            "Change".to_string(),
            "Address".to_string(),
            "Status Before".to_string(),
            "Status After".to_string(),
            "Changed Fields".to_string(),
            "Word Count Before".to_string(),
            "Word Count After".to_string(),
        ];
        let mut rows = Vec::new();
        for url in &self.added {
            rows.push(vec![
                "New".into(),
                url.clone(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
            ]);
        }
        for url in &self.removed {
            rows.push(vec![
                "Missing".into(),
                url.clone(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
            ]);
        }
        for c in &self.changed {
            rows.push(vec![
                "Changed".into(),
                c.address.clone(),
                c.status_before.to_string(),
                c.status_after.to_string(),
                c.fields.join(", "),
                c.word_count_before.to_string(),
                c.word_count_after.to_string(),
            ]);
        }
        (columns, rows)
    }
}

fn changed_fields(before: &Page, after: &Page) -> Vec<String> {
    let mut fields = Vec::new();
    if before.status_code != after.status_code {
        fields.push("Status Code".into());
    }
    if before.indexability_status != after.indexability_status {
        fields.push("Indexability Status".into());
    }
    if before.title() != after.title() {
        fields.push("Title 1".into());
    }
    if before.meta_descriptions.first() != after.meta_descriptions.first() {
        fields.push("Meta Description 1".into());
    }
    if before.h1 != after.h1 {
        fields.push("H1-1".into());
    }
    if before.h2 != after.h2 {
        fields.push("H2-1".into());
    }
    if before.canonical() != after.canonical() {
        fields.push("Canonical".into());
    }
    if before.word_count != after.word_count {
        fields.push("Word Count".into());
    }
    if before.hash != after.hash {
        fields.push("Hash".into());
    }
    if before.unique_inlinks != after.unique_inlinks {
        fields.push("Unique Inlinks".into());
    }
    if before.unique_outlinks != after.unique_outlinks {
        fields.push("Unique Outlinks".into());
    }
    if before.hreflang.len() != after.hreflang.len() {
        fields.push("Hreflang".into());
    }
    fields
}

/// Compare two crawls; the newer `started_at` is treated as the current crawl.
pub fn compare(left: &Crawl, right: &Crawl) -> CrawlDiff {
    let (previous, current) = if left.meta.started_at <= right.meta.started_at {
        (left, right)
    } else {
        (right, left)
    };
    let prev: BTreeMap<&str, &Page> = previous
        .pages
        .iter()
        .map(|p| (p.address.as_str(), p))
        .collect();
    let curr: BTreeMap<&str, &Page> = current
        .pages
        .iter()
        .map(|p| (p.address.as_str(), p))
        .collect();
    let mut diff = CrawlDiff {
        current_started: current.meta.started_at.clone(),
        previous_started: previous.meta.started_at.clone(),
        ..Default::default()
    };
    for (address, page) in &curr {
        match prev.get(address) {
            None => diff.added.push((*address).to_string()),
            Some(before) => {
                let fields = changed_fields(before, page);
                if fields.is_empty() {
                    diff.unchanged += 1;
                } else {
                    diff.changed.push(ChangedUrl {
                        address: (*address).to_string(),
                        fields,
                        status_before: before.status_code,
                        status_after: page.status_code,
                        word_count_before: before.word_count.unwrap_or(0),
                        word_count_after: page.word_count.unwrap_or(0),
                    });
                }
            }
        }
    }
    for address in prev.keys() {
        if !curr.contains_key(*address) {
            diff.removed.push((*address).to_string());
        }
    }
    diff.added.sort();
    diff.removed.sort();
    diff.changed.sort_by(|a, b| a.address.cmp(&b.address));
    diff
}

pub fn summary_text(diff: &CrawlDiff) -> String {
    format!(
        "{} added, {} removed, {} changed, {} unchanged",
        diff.added.len(),
        diff.removed.len(),
        diff.changed.len(),
        diff.unchanged
    )
}
