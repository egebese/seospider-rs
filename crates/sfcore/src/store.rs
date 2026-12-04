//! Crawl storage: the SQLite database the MCP server and `--load-crawl` read, plus the
//! compressed JSON crawl file.

use crate::model::{Crawl, CrawlMeta, Page};
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use rusqlite::{params, Connection};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub const DB_FILENAME: &str = "seospider.db";

/// Where the crawl store lives, from explicit inputs.
///
/// Pure on purpose: the rule is a string decision, so it is tested by passing values rather
/// than by rewriting the process environment, which two tests cannot do at once.
///
/// * `home_override` is `SEO_SPIDER_HOME`. An empty value counts as unset — otherwise
///   `SEO_SPIDER_HOME=` would quietly put `seospider.db` in the current directory.
/// * A leading `~/` is expanded against `home`. A shell only expands it when the assignment
///   is unquoted, so `SEO_SPIDER_HOME=~/.seospider` reaches the program verbatim.
/// * Without the override the default is `<home>/.seospider`, falling back to `.` when even
///   `HOME` is unset.
pub fn resolve_dir(home_override: Option<&str>, home: Option<&str>) -> PathBuf {
    if let Some(dir) = home_override.map(str::trim).filter(|d| !d.is_empty()) {
        if let Some(rest) = dir.strip_prefix("~/") {
            if let Some(home) = home.map(str::trim).filter(|h| !h.is_empty()) {
                return PathBuf::from(format!("{home}/{rest}"));
            }
        }
        return PathBuf::from(dir);
    }
    PathBuf::from(home.map(str::trim).filter(|h| !h.is_empty()).unwrap_or(".")).join(".seospider")
}

pub fn default_dir() -> PathBuf {
    let home_override = std::env::var("SEO_SPIDER_HOME").ok();
    let home = std::env::var("HOME").ok();
    resolve_dir(home_override.as_deref(), home.as_deref())
}

pub fn default_db_path() -> PathBuf {
    default_dir().join(DB_FILENAME)
}

#[derive(Debug, Clone)]
pub struct StoredCrawl {
    pub id: i64,
    pub name: String,
    pub project: String,
    pub mode: String,
    pub start_url: String,
    pub started_at: String,
    pub finished_at: String,
    pub urls: u32,
    pub issues: u32,
    pub pages: u32,
    pub path: String,
}

impl StoredCrawl {
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "databaseId": self.id,
            "name": self.name,
            "project": self.project,
            "mode": self.mode,
            "startUrl": self.start_url,
            "startedAt": self.started_at,
            "finishedAt": self.finished_at,
            "urls": self.urls,
            "issues": self.issues,
            "pages": self.pages,
            "path": self.path,
        })
    }
}

pub struct Store {
    conn: Connection,
    pub path: PathBuf,
}

impl Store {
    pub fn open(path: &Path) -> Result<Store, String> {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let conn = Connection::open(path).map_err(|e| format!("open {}: {e}", path.display()))?;
        let store = Store {
            conn,
            path: path.to_path_buf(),
        };
        store.migrate()?;
        Ok(store)
    }

    pub fn open_default() -> Result<Store, String> {
        Store::open(&default_db_path())
    }

    /// Open `cfg.database_path` when configured, otherwise the default store under `SEO_SPIDER_HOME`.
    pub fn open_for_config(cfg: &crate::config::SpiderConfig) -> Result<Store, String> {
        if cfg.database_path.is_empty() {
            Store::open_default()
        } else {
            Store::open(Path::new(&cfg.database_path))
        }
    }

    fn migrate(&self) -> Result<(), String> {
        self.conn
            .execute_batch(
                r#"
PRAGMA journal_mode=WAL;
CREATE TABLE IF NOT EXISTS crawls (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    project TEXT NOT NULL DEFAULT '',
    mode TEXT NOT NULL DEFAULT 'SPIDER',
    start_url TEXT NOT NULL DEFAULT '',
    started_at TEXT NOT NULL DEFAULT '',
    finished_at TEXT NOT NULL DEFAULT '',
    urls INTEGER NOT NULL DEFAULT 0,
    issues INTEGER NOT NULL DEFAULT 0,
    pages INTEGER NOT NULL DEFAULT 0,
    data BLOB NOT NULL
);
CREATE TABLE IF NOT EXISTS pages (
    crawl_id INTEGER NOT NULL,
    address TEXT NOT NULL,
    status_code INTEGER NOT NULL DEFAULT 0,
    indexability TEXT NOT NULL DEFAULT '',
    kind TEXT NOT NULL DEFAULT '',
    title TEXT NOT NULL DEFAULT '',
    data TEXT NOT NULL,
    PRIMARY KEY (crawl_id, address)
);
CREATE INDEX IF NOT EXISTS idx_pages_crawl ON pages(crawl_id);
CREATE INDEX IF NOT EXISTS idx_pages_status ON pages(crawl_id, status_code);
CREATE TABLE IF NOT EXISTS links (
    crawl_id INTEGER NOT NULL,
    src TEXT NOT NULL,
    dst TEXT NOT NULL,
    link_type TEXT NOT NULL DEFAULT '',
    anchor TEXT NOT NULL DEFAULT '',
    follow INTEGER NOT NULL DEFAULT 1,
    is_internal INTEGER NOT NULL DEFAULT 1
);
CREATE INDEX IF NOT EXISTS idx_links_dst ON links(crawl_id, dst);
CREATE INDEX IF NOT EXISTS idx_links_src ON links(crawl_id, src);
CREATE TABLE IF NOT EXISTS projects (
    name TEXT PRIMARY KEY,
    created_at TEXT NOT NULL DEFAULT ''
);
"#,
            )
            .map_err(|e| e.to_string())
    }

    pub fn save_crawl(&mut self, crawl: &Crawl, name: Option<&str>) -> Result<i64, String> {
        let json = serde_json::to_vec(crawl).map_err(|e| e.to_string())?;
        let mut gz = GzEncoder::new(Vec::new(), Compression::fast());
        gz.write_all(&json).map_err(|e| e.to_string())?;
        let blob = gz.finish().map_err(|e| e.to_string())?;
        let crawl_name = name
            .map(|s| s.to_string())
            .unwrap_or_else(|| crawl.meta.name.clone());
        let issue_count = crawl.issue_counts().len() as u32;
        let start_url = crawl.meta.start_urls.first().cloned().unwrap_or_default();
        self.conn
            .execute(
                "INSERT INTO crawls (name, project, mode, start_url, started_at, finished_at, urls, issues, pages, data)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    crawl_name,
                    crawl.meta.project,
                    crawl.meta.mode,
                    start_url,
                    crawl.meta.started_at,
                    crawl.meta.finished_at.clone().unwrap_or_default(),
                    crawl.meta.urls_encountered,
                    issue_count,
                    crawl.pages.len() as u32,
                    blob
                ],
            )
            .map_err(|e| e.to_string())?;
        let id = self.conn.last_insert_rowid();
        self.index_crawl(id, crawl)?;
        Ok(id)
    }

    fn index_crawl(&mut self, id: i64, crawl: &Crawl) -> Result<(), String> {
        let tx = self.conn.transaction().map_err(|e| e.to_string())?;
        {
            let mut stmt = tx
                .prepare("INSERT OR REPLACE INTO pages (crawl_id, address, status_code, indexability, kind, title, data) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)")
                .map_err(|e| e.to_string())?;
            for p in &crawl.pages {
                let data = serde_json::to_string(p).map_err(|e| e.to_string())?;
                stmt.execute(params![
                    id,
                    p.address,
                    p.status_code,
                    p.indexability.label(),
                    p.kind.label(),
                    p.title().unwrap_or(""),
                    data
                ])
                .map_err(|e| e.to_string())?;
            }
        }
        {
            let mut stmt = tx
                .prepare("INSERT INTO links (crawl_id, src, dst, link_type, anchor, follow, is_internal) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)")
                .map_err(|e| e.to_string())?;
            for l in &crawl.links {
                stmt.execute(params![
                    id,
                    l.from,
                    l.to,
                    l.link_type,
                    l.anchor.clone().unwrap_or_default(),
                    l.follow as i32,
                    l.is_internal as i32
                ])
                .map_err(|e| e.to_string())?;
            }
        }
        tx.commit().map_err(|e| e.to_string())
    }

    pub fn load_crawl_data(&self, id: i64) -> Result<Crawl, String> {
        let blob: Vec<u8> = self
            .conn
            .query_row(
                "SELECT data FROM crawls WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .map_err(|e| format!("crawl {id} not found: {e}"))?;
        // A blob is written by `save_crawl`, but the database file itself is user data: a
        // corrupted or hostile row must not expand without a bound either.
        let json = decode_crawl_json(&blob, MAX_CRAWL_JSON_BYTES, &format!("crawl {id}"))?;
        serde_json::from_slice(&json).map_err(|e| format!("crawl {id} is corrupt: {e}"))
    }

    pub fn list_crawls(&self, limit: u32) -> Result<Vec<StoredCrawl>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, project, mode, start_url, started_at, finished_at, urls, issues, pages FROM crawls ORDER BY id DESC LIMIT ?1")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![limit.max(1) as i64], |row| {
                Ok(StoredCrawl {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    project: row.get(2)?,
                    mode: row.get(3)?,
                    start_url: row.get(4)?,
                    started_at: row.get(5)?,
                    finished_at: row.get(6)?,
                    urls: row.get(7)?,
                    issues: row.get(8)?,
                    pages: row.get(9)?,
                    path: self.path.display().to_string(),
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn latest_crawl(&self) -> Result<Option<StoredCrawl>, String> {
        Ok(self.list_crawls(1)?.into_iter().next())
    }

    pub fn delete_crawl(&self, id: i64) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM crawls WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        self.conn
            .execute("DELETE FROM pages WHERE crawl_id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        self.conn
            .execute("DELETE FROM links WHERE crawl_id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn rename_crawl(&self, id: i64, new_name: &str) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE crawls SET name = ?1 WHERE id = ?2",
                params![new_name, id],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn move_crawl(&self, id: i64, project: &str) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE crawls SET project = ?1 WHERE id = ?2",
                params![project, id],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn create_project(&self, name: &str) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT OR IGNORE INTO projects (name, created_at) VALUES (?1, ?2)",
                params![name, chrono::Local::now().to_rfc3339()],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn rename_project(&self, old: &str, new: &str) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE projects SET name = ?1 WHERE name = ?2",
                params![new, old],
            )
            .map_err(|e| e.to_string())?;
        self.conn
            .execute(
                "UPDATE crawls SET project = ?1 WHERE project = ?2",
                params![new, old],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn delete_project(&self, name: &str) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM projects WHERE name = ?1", params![name])
            .map_err(|e| e.to_string())?;
        self.conn
            .execute(
                "DELETE FROM pages WHERE crawl_id IN (SELECT id FROM crawls WHERE project = ?1)",
                params![name],
            )
            .map_err(|e| e.to_string())?;
        self.conn
            .execute(
                "DELETE FROM links WHERE crawl_id IN (SELECT id FROM crawls WHERE project = ?1)",
                params![name],
            )
            .map_err(|e| e.to_string())?;
        self.conn
            .execute("DELETE FROM crawls WHERE project = ?1", params![name])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn list_projects(&self) -> Result<Vec<String>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT name FROM projects ORDER BY name")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    /// Page rows for one filter, read from the indexed table (fast for large crawls).
    pub fn pages_in_db(&self, crawl_id: i64) -> Result<Vec<Page>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT data FROM pages WHERE crawl_id = ?1 ORDER BY rowid")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![crawl_id], |row| row.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for row in rows {
            let data = row.map_err(|e| e.to_string())?;
            if let Ok(p) = serde_json::from_str::<Page>(&data) {
                out.push(p);
            }
        }
        Ok(out)
    }

    pub fn meta_for(&self, id: i64) -> Result<CrawlMeta, String> {
        let crawl = self.load_crawl_data(id)?;
        Ok(crawl.meta)
    }
}

/// The most decompressed JSON a crawl may be read from.
///
/// A crawl file is shareable - it is what the Spider's `.json.gz` is for - so it is untrusted
/// input, and gzip reaches about 1000:1. Unbounded, a few hundred kilobytes asks for gigabytes.
/// One gigabyte is generous for a crawl of a few hundred thousand URLs and still refuses a bomb.
pub const MAX_CRAWL_JSON_BYTES: u64 = 1024 * 1024 * 1024;

/// Decompress (or pass through) a crawl blob, bounded by `cap`.
///
/// The decoder is read through `take(cap + 1)`, so the allocation is bounded by the cap rather
/// than by the stream: a bomb costs one byte over the limit, not all the memory it asked for.
pub fn decode_crawl_json(bytes: &[u8], cap: u64, label: &str) -> Result<Vec<u8>, String> {
    if !bytes.starts_with(&[0x1f, 0x8b]) {
        if bytes.len() as u64 > cap {
            return Err(format!(
                "{label} is {} bytes, past the {} limit",
                bytes.len(),
                cap
            ));
        }
        return Ok(bytes.to_vec());
    }
    let mut out = Vec::new();
    let mut decoder = GzDecoder::new(bytes).take(cap + 1);
    decoder.read_to_end(&mut out).map_err(|e| e.to_string())?;
    if out.len() as u64 > cap {
        return Err(format!("{label} decompresses past the {cap} byte limit"));
    }
    Ok(out)
}

/// Save a crawl as a single compressed file (`.seospider.json.gz`).
pub fn save_crawl_file(crawl: &Crawl, path: &Path) -> Result<PathBuf, String> {
    let json = serde_json::to_vec(crawl).map_err(|e| e.to_string())?;
    let mut gz = GzEncoder::new(Vec::new(), Compression::default());
    gz.write_all(&json).map_err(|e| e.to_string())?;
    let blob = gz.finish().map_err(|e| e.to_string())?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, blob).map_err(|e| e.to_string())?;
    Ok(path.to_path_buf())
}

pub fn load_crawl_file(path: &Path) -> Result<Crawl, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    // `load_crawl_file` is reached from the desktop window's `/api/open` and the MCP
    // `sf_load_crawl(path)` tool, so the bytes are whatever the user pointed at.
    let json = decode_crawl_json(&bytes, MAX_CRAWL_JSON_BYTES, &path.display().to_string())?;
    serde_json::from_slice(&json).map_err(|e| format!("{}: {e}", path.display()))
}

/// Resolve a `--load-crawl` argument: a file path or a database id.
pub fn resolve_crawl(arg: &str) -> Result<Crawl, String> {
    let path = Path::new(arg);
    // `is_file`, not `exists`: a directory also exists, and handing it to `load_crawl_file` fails
    // with "Is a directory" before the candidate search below can run, leaving that branch
    // unreachable.
    if path.is_file() {
        return load_crawl_file(path);
    }
    // A directory containing a crawl file.
    if path.is_dir() {
        for candidate in [
            path.join("crawl.json.gz"),
            path.join("crawl.json"),
            path.join("crawl.seospider.json.gz"),
        ] {
            if candidate.exists() {
                return load_crawl_file(&candidate);
            }
        }
    }
    // A database id, last: a directory of that name would have been tried above.
    if let Ok(id) = arg.parse::<i64>() {
        let store = Store::open_default()?;
        return store.load_crawl_data(id);
    }
    Err(format!("no crawl found at '{arg}'"))
}
