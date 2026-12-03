//! Segment queries, in the Spider's shape: `[Column] CONTAINS "value" AND
//! [Other] = "x"`, evaluated against the exported columns.

use crate::exports;
use crate::model::{Crawl, Page};

#[derive(Debug, Clone)]
pub struct Condition {
    pub column: String,
    pub operator: Op,
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Equals,
    NotEquals,
    Contains,
    NotContains,
    StartsWith,
    EndsWith,
    Regex,
    Greater,
    Less,
    GreaterEqual,
    LessEqual,
    IsEmpty,
    IsNotEmpty,
}

#[derive(Debug, Clone)]
pub struct Segment {
    pub conditions: Vec<Condition>,
    pub join: Join,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Join {
    And,
    Or,
}

impl Segment {
    pub fn parse(query: &str) -> Result<Segment, String> {
        let mut conditions = Vec::new();
        let mut join = Join::And;
        for part in split_top_level(query) {
            let trimmed = part.trim();
            if trimmed.is_empty() {
                continue;
            }
            let upper = trimmed.to_ascii_uppercase();
            if upper == "AND" {
                join = Join::And;
                continue;
            }
            if upper == "OR" {
                join = Join::Or;
                continue;
            }
            conditions.push(parse_condition(trimmed)?);
        }
        if conditions.is_empty() {
            return Err("segment query has no conditions".into());
        }
        Ok(Segment { conditions, join })
    }

    pub fn matches(&self, page: &Page) -> bool {
        match self.join {
            Join::And => self.conditions.iter().all(|c| eval(c, page)),
            Join::Or => self.conditions.iter().any(|c| eval(c, page)),
        }
    }
}

fn split_top_level(query: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let chars: Vec<char> = query.chars().collect();
    let mut i = 0;
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    while i < chars.len() {
        let c = chars[i];
        if let Some(q) = quote {
            current.push(c);
            if c == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        match c {
            '"' | '\'' => {
                quote = Some(c);
                current.push(c);
                i += 1;
            }
            '[' => {
                depth += 1;
                current.push(c);
                i += 1;
            }
            ']' => {
                depth -= 1;
                current.push(c);
                i += 1;
            }
            _ => {
                let rest: String = chars[i..].iter().collect();
                let upper = rest.to_ascii_uppercase();
                let mut matched = None;
                for (word, join) in [("AND", Join::And), ("OR", Join::Or)] {
                    if upper.starts_with(word) {
                        let before_ok =
                            i == 0 || chars[i - 1].is_whitespace() || chars[i - 1] == ']';
                        let after_idx = i + word.len();
                        let after_ok = after_idx >= chars.len()
                            || chars[after_idx].is_whitespace()
                            || chars[after_idx] == '[';
                        if depth == 0 && before_ok && after_ok {
                            matched = Some((word.len(), join));
                            break;
                        }
                    }
                }
                if let Some((len, join)) = matched {
                    parts.push(current.trim().to_string());
                    parts.push(match join {
                        Join::And => "AND".to_string(),
                        Join::Or => "OR".to_string(),
                    });
                    current = String::new();
                    i += len;
                } else {
                    current.push(c);
                    i += 1;
                }
            }
        }
    }
    if !current.trim().is_empty() {
        parts.push(current.trim().to_string());
    }
    parts
}

fn parse_condition(s: &str) -> Result<Condition, String> {
    let (column, rest) = if let Some(stripped) = s.strip_prefix('[') {
        match stripped.split_once(']') {
            Some((col, rest)) => (col.trim().to_string(), rest.trim().to_string()),
            None => return Err(format!("unclosed column in '{s}'")),
        }
    } else {
        let upper = s.to_ascii_uppercase();
        let known = exports::custom_summary_columns();
        let mut best: Option<String> = None;
        for col in &known {
            let cu = col.to_ascii_uppercase();
            if upper.starts_with(&cu)
                && s[col.len()..]
                    .chars()
                    .next()
                    .map(|c| c.is_whitespace() || "=<>!".contains(c))
                    .unwrap_or(true)
                && best.as_ref().map(|b| col.len() > b.len()).unwrap_or(true)
            {
                best = Some(col.clone());
            }
        }
        match best {
            Some(col) => (col.clone(), s[col.len()..].trim().to_string()),
            None => {
                let mut it = s.splitn(2, char::is_whitespace);
                let col = it.next().unwrap_or("").trim().to_string();
                (col, it.next().unwrap_or("").trim().to_string())
            }
        }
    };
    let upper = rest.to_ascii_uppercase();
    let operators: &[(&str, Op)] = &[
        ("DOES NOT CONTAIN", Op::NotContains),
        ("STARTS WITH", Op::StartsWith),
        ("ENDS WITH", Op::EndsWith),
        ("CONTAINS", Op::Contains),
        ("IS NOT EMPTY", Op::IsNotEmpty),
        ("IS EMPTY", Op::IsEmpty),
        ("NOT EQUALS", Op::NotEquals),
        ("EQUALS", Op::Equals),
        ("REGEX", Op::Regex),
        (">=", Op::GreaterEqual),
        ("<=", Op::LessEqual),
        ("!=", Op::NotEquals),
        ("==", Op::Equals),
        (">", Op::Greater),
        ("<", Op::Less),
        ("=", Op::Equals),
    ];
    for (needle, op) in operators {
        if upper.starts_with(needle) {
            let value = rest[needle.len()..]
                .trim()
                .trim_matches('"')
                .trim_matches('\'')
                .to_string();
            return Ok(Condition {
                column,
                operator: *op,
                value,
            });
        }
    }
    Err(format!("could not parse condition '{s}'"))
}

fn eval(cond: &Condition, page: &Page) -> bool {
    let cell = exports::cell(page, &cond.column);
    let v = &cond.value;
    match cond.operator {
        Op::Equals => cell.eq_ignore_ascii_case(v),
        Op::NotEquals => !cell.eq_ignore_ascii_case(v),
        Op::Contains => cell.to_lowercase().contains(&v.to_lowercase()),
        Op::NotContains => !cell.to_lowercase().contains(&v.to_lowercase()),
        Op::StartsWith => cell.to_lowercase().starts_with(&v.to_lowercase()),
        Op::EndsWith => cell.to_lowercase().ends_with(&v.to_lowercase()),
        Op::Regex => regex::Regex::new(v)
            .map(|r| r.is_match(&cell))
            .unwrap_or(false),
        Op::Greater => num(&cell)
            .map(|n| n > num(v).unwrap_or(0.0))
            .unwrap_or(false),
        Op::Less => num(&cell)
            .map(|n| n < num(v).unwrap_or(0.0))
            .unwrap_or(false),
        Op::GreaterEqual => num(&cell)
            .map(|n| n >= num(v).unwrap_or(0.0))
            .unwrap_or(false),
        Op::LessEqual => num(&cell)
            .map(|n| n <= num(v).unwrap_or(0.0))
            .unwrap_or(false),
        Op::IsEmpty => cell.trim().is_empty(),
        Op::IsNotEmpty => !cell.trim().is_empty(),
    }
}

fn num(s: &str) -> Option<f64> {
    s.trim().replace(',', "").parse::<f64>().ok()
}

/// Apply a segment query, tagging matching pages.
pub fn apply(crawl: &mut Crawl, name: &str, query: &str) -> Result<usize, String> {
    let segment = Segment::parse(query)?;
    let mut count = 0;
    for p in &mut crawl.pages {
        if segment.matches(p) {
            if !p.segments.iter().any(|s| s == name) {
                p.segments.push(name.to_string());
            }
            count += 1;
        }
    }
    Ok(count)
}

/// Columns a segment query may reference (for `sf_list_segment_query_columns`).
pub fn columns() -> Vec<(String, String)> {
    exports::custom_summary_columns()
        .into_iter()
        .map(|c| (c.clone(), c))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Page;

    #[test]
    fn parses_and_matches() {
        let seg = Segment::parse(r#"[Status Code] = "200" AND [Unique Inlinks] < 3"#).unwrap();
        let mut p = Page::new("https://e.com/a");
        p.status_code = 200;
        p.unique_inlinks = 1;
        assert!(seg.matches(&p));
        p.unique_inlinks = 9;
        assert!(!seg.matches(&p));
    }

    #[test]
    fn contains_quoted_value() {
        let seg = Segment::parse(r#"[Address] CONTAINS "/blog/""#).unwrap();
        let mut p = Page::new("https://e.com/blog/post");
        p.status_code = 200;
        assert!(seg.matches(&p));
    }

    #[test]
    fn is_empty_operator() {
        let seg = Segment::parse(r#"[Title 1] IS EMPTY"#).unwrap();
        let p = Page::new("https://e.com/a");
        assert!(seg.matches(&p));
    }
}
