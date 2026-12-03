//! robots.txt parsing and matching with Google's semantics: the most specific
//! (longest) matching rule wins, `Allow` wins ties, `*` and `$` are supported, and
//! groups are selected by user-agent precedence.

use std::collections::BTreeMap;

#[derive(Debug, Clone, Default)]
pub struct Rule {
    pub allow: bool,
    pub pattern: String,
    pub line: String,
}

#[derive(Debug, Clone, Default)]
pub struct RobotsGroup {
    pub agents: Vec<String>,
    pub rules: Vec<Rule>,
    pub crawl_delay: Option<f64>,
}

#[derive(Debug, Clone, Default)]
pub struct RobotsTxt {
    pub groups: Vec<RobotsGroup>,
    pub sitemaps: Vec<String>,
    pub raw: String,
    pub fetched: bool,
    pub status_code: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RobotsDecision {
    pub allowed: bool,
    pub matched_line: Option<String>,
    pub crawl_delay: Option<f64>,
}

impl RobotsTxt {
    pub fn parse(text: &str) -> RobotsTxt {
        let mut out = RobotsTxt {
            fetched: true,
            status_code: 200,
            raw: text.to_string(),
            ..Default::default()
        };
        let mut current: Option<RobotsGroup> = None;
        let mut in_agents = false;
        for raw_line in text.lines() {
            let line = raw_line.split('#').next().unwrap_or("").trim().to_string();
            if line.is_empty() {
                continue;
            }
            let (field, value) = match line.split_once(':') {
                Some((f, v)) => (f.trim().to_ascii_lowercase(), v.trim().to_string()),
                None => continue,
            };
            match field.as_str() {
                "user-agent" => {
                    if !in_agents || current.is_none() {
                        if let Some(g) = current.take() {
                            out.groups.push(g);
                        }
                        current = Some(RobotsGroup::default());
                        in_agents = true;
                    }
                    if let Some(g) = current.as_mut() {
                        g.agents.push(value.to_ascii_lowercase());
                    }
                }
                "disallow" | "allow" => {
                    in_agents = false;
                    if let Some(g) = current.as_mut() {
                        if !value.is_empty() {
                            g.rules.push(Rule {
                                allow: field == "allow",
                                pattern: value.clone(),
                                line: raw_line.trim().to_string(),
                            });
                        }
                    }
                }
                "crawl-delay" => {
                    in_agents = false;
                    if let Some(g) = current.as_mut() {
                        if let Ok(v) = value.parse::<f64>() {
                            g.crawl_delay = Some(v);
                        }
                    }
                }
                "sitemap" => {
                    out.sitemaps.push(value);
                }
                _ => {}
            }
        }
        if let Some(g) = current.take() {
            out.groups.push(g);
        }
        out
    }

    /// `None` matches allow everything (no robots.txt or no matching group).
    pub fn decision_for(&self, user_agent: &str, path_and_query: &str) -> RobotsDecision {
        if !self.fetched || self.status_code >= 500 || self.status_code == 404 {
            return RobotsDecision {
                allowed: true,
                matched_line: None,
                crawl_delay: None,
            };
        }
        let ua = user_agent.to_ascii_lowercase();
        let mut best: Option<&RobotsGroup> = None;
        for group in &self.groups {
            for agent in &group.agents {
                let hit = if agent == "*" {
                    best.is_none()
                } else {
                    agent.len() >= 2 && ua.contains(agent)
                };
                if hit {
                    let better = match best {
                        None => true,
                        Some(b) => {
                            let blen = b
                                .agents
                                .iter()
                                .filter(|a| *a != "*")
                                .map(|a| a.len())
                                .max()
                                .unwrap_or(0);
                            let alen = if agent == "*" { 0 } else { agent.len() };
                            alen > blen
                        }
                    };
                    if better {
                        best = Some(group);
                    }
                }
            }
        }
        let Some(group) = best else {
            return RobotsDecision {
                allowed: true,
                matched_line: None,
                crawl_delay: None,
            };
        };
        let mut winner: Option<(usize, &Rule)> = None;
        for rule in &group.rules {
            if rule_matches(&rule.pattern, path_and_query) {
                let len = rule.pattern.len();
                let wins = match winner {
                    None => true,
                    Some((wlen, wrule)) => {
                        len > wlen || (len == wlen && rule.allow && !wrule.allow)
                    }
                };
                if wins {
                    winner = Some((len, rule));
                }
            }
        }
        match winner {
            Some((_, rule)) => RobotsDecision {
                allowed: rule.allow,
                matched_line: Some(rule.line.clone()),
                crawl_delay: group.crawl_delay,
            },
            None => RobotsDecision {
                allowed: true,
                matched_line: None,
                crawl_delay: group.crawl_delay,
            },
        }
    }

    pub fn urls_by_tab(&self) -> BTreeMap<String, Vec<String>> {
        let mut m = BTreeMap::new();
        if !self.sitemaps.is_empty() {
            m.insert("sitemaps".to_string(), self.sitemaps.clone());
        }
        m
    }
}

fn rule_matches(pattern: &str, path: &str) -> bool {
    if pattern == "/" {
        return true;
    }
    let mut pat = pattern.to_string();
    let anchored = pat.ends_with('$');
    if anchored {
        pat.pop();
    }
    let parts: Vec<&str> = pat.split('*').collect();
    let mut pos = 0usize;
    if !pat.starts_with('*') && !path.starts_with(parts[0]) {
        return false;
    }
    for (i, part) in parts.iter().enumerate() {
        if part.is_empty() {
            continue;
        }
        if i == 0 {
            match path.find(part) {
                Some(p) => pos = p + part.len(),
                None => return false,
            }
        } else {
            match path[pos..].find(part) {
                Some(p) => pos = pos + p + part.len(),
                None => return false,
            }
        }
    }
    if anchored {
        let last = parts.last().copied().unwrap_or("");
        return path.ends_with(last);
    }
    true
}

/// The `robots.txt` URL for a site root.
pub fn robots_url(scheme: &str, host: &str, port: Option<u16>) -> String {
    match port {
        Some(p) if !(scheme == "http" && p == 80) && !(scheme == "https" && p == 443) => {
            format!("{scheme}://{host}:{p}/robots.txt")
        }
        _ => format!("{scheme}://{host}/robots.txt"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn longest_match_and_allow_tie() {
        let r = RobotsTxt::parse(
            "User-agent: *\nDisallow: /private\nAllow: /private/ok\nDisallow: /*.pdf$\n",
        );
        assert!(!r.decision_for("frog", "/private/x").allowed);
        assert!(r.decision_for("frog", "/private/ok/page").allowed);
        assert!(!r.decision_for("frog", "/docs/a.pdf").allowed);
        assert!(r.decision_for("frog", "/docs/a.pdf?x=1").allowed);
        assert!(r.decision_for("frog", "/public").allowed);
    }

    #[test]
    fn ua_specific_beats_star() {
        let r = RobotsTxt::parse("User-agent: *\nDisallow: /\n\nUser-agent: frog\nDisallow: /no\n");
        assert!(
            !r.decision_for("Mozilla/5.0 (compatible; Frog/1.0)", "/no/x")
                .allowed
        );
        assert!(
            r.decision_for("Mozilla/5.0 (compatible; Frog/1.0)", "/yes")
                .allowed
        );
        assert!(!r.decision_for("Mozilla/5.0", "/yes").allowed);
    }

    #[test]
    fn empty_disallow_allows_all() {
        let r = RobotsTxt::parse("User-agent: *\nDisallow:\n");
        assert!(r.decision_for("x", "/anything").allowed);
    }

    #[test]
    fn sitemap_directive() {
        let r = RobotsTxt::parse("Sitemap: https://e.com/sitemap.xml\n");
        assert_eq!(r.sitemaps, vec!["https://e.com/sitemap.xml"]);
    }
}
