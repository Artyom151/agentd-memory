use crate::vector;
use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use rusqlite::{params, Connection};
use std::path::{Path, PathBuf};

pub struct Store {
    conn: Connection,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Note {
    pub id: i64,
    pub text: String,
    pub created_at: String,
    pub source: String,
    pub score: f64,
}

/// Half-life, in days, for recency decay applied to search scores. A note
/// from 30 days ago contributes half the relevance weight of a fresh one.
const DECAY_HALF_LIFE_DAYS: f64 = 30.0;

fn memory_dir(project_root: &Path) -> PathBuf {
    project_root.join(".memory")
}

fn db_path(project_root: &Path) -> PathBuf {
    memory_dir(project_root).join("memory.db")
}

impl Store {
    pub fn init(project_root: &Path) -> Result<()> {
        let dir = memory_dir(project_root);
        std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
        let conn = Connection::open(db_path(project_root))?;
        conn.execute(
            "CREATE TABLE IF NOT EXISTS notes (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                text TEXT NOT NULL,
                created_at TEXT NOT NULL,
                source TEXT NOT NULL DEFAULT 'manual'
            )",
            [],
        )?;
        Ok(())
    }

    pub fn open(project_root: &Path) -> Result<Self> {
        let path = db_path(project_root);
        if !path.exists() {
            anyhow::bail!(
                "no memory store found at {} — run `memory init` first",
                path.display()
            );
        }
        let conn = Connection::open(path)?;
        // Cheap forward-compat migration for stores created before `source` existed.
        let has_source: bool = conn
            .prepare("SELECT 1 FROM pragma_table_info('notes') WHERE name = 'source'")?
            .exists([])?;
        if !has_source {
            conn.execute(
                "ALTER TABLE notes ADD COLUMN source TEXT NOT NULL DEFAULT 'manual'",
                [],
            )?;
        }
        Ok(Self { conn })
    }

    pub fn save(&self, text: &str, source: &str) -> Result<i64> {
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO notes (text, created_at, source) VALUES (?1, ?2, ?3)",
            params![text, now, source],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// TF-IDF cosine similarity search with recency decay: relevance still
    /// wins, but older notes are gently downweighted so stale decisions
    /// don't permanently outrank fresh, equally-relevant ones.
    pub fn query(&self, text: &str, limit: usize) -> Result<Vec<Note>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, text, created_at, source FROM notes")?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })?;

        let all: Vec<(i64, String, String, String)> = rows.collect::<Result<Vec<_>, _>>()?;
        let texts: Vec<String> = all.iter().map(|(_, t, _, _)| t.clone()).collect();
        let similarities = vector::score_corpus(text, &texts);
        let now = Utc::now();

        let mut scored: Vec<Note> = all
            .into_iter()
            .zip(similarities)
            .filter_map(|((id, note_text, created_at, source), similarity)| {
                if similarity <= 0.0 {
                    return None;
                }
                let decay = recency_decay(&created_at, now);
                Some(Note {
                    id,
                    text: note_text,
                    created_at,
                    source,
                    score: similarity * decay,
                })
            })
            .collect();

        scored.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap());
        scored.truncate(limit);
        Ok(scored)
    }

    pub fn all(&self) -> Result<Vec<Note>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, text, created_at, source FROM notes ORDER BY id DESC")?;
        let rows = stmt.query_map([], |row| {
            Ok(Note {
                id: row.get(0)?,
                text: row.get(1)?,
                created_at: row.get(2)?,
                source: row.get(3)?,
                score: 0.0,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// Deletes notes older than `max_age_days`. Returns the number removed.
    pub fn prune(&self, max_age_days: i64) -> Result<usize> {
        let cutoff = Utc::now() - chrono::Duration::days(max_age_days);
        let deleted = self.conn.execute(
            "DELETE FROM notes WHERE created_at < ?1",
            params![cutoff.to_rfc3339()],
        )?;
        Ok(deleted)
    }
}

fn recency_decay(created_at: &str, now: DateTime<Utc>) -> f64 {
    let created = match DateTime::parse_from_rfc3339(created_at) {
        Ok(dt) => dt.with_timezone(&Utc),
        Err(_) => return 1.0,
    };
    let age_days = (now - created).num_seconds() as f64 / 86_400.0;
    0.5_f64.powf(age_days.max(0.0) / DECAY_HALF_LIFE_DAYS)
}
