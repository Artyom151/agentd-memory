use anyhow::{Context, Result};
use chrono::Utc;
use rusqlite::{params, Connection};
use std::path::{Path, PathBuf};

pub struct Store {
    conn: Connection,
}

#[derive(Debug, serde::Serialize)]
pub struct Note {
    pub id: i64,
    pub text: String,
    pub created_at: String,
    pub score: f64,
}

fn memory_dir(project_root: &Path) -> PathBuf {
    project_root.join(".memory")
}

fn db_path(project_root: &Path) -> PathBuf {
    memory_dir(project_root).join("memory.db")
}

impl Store {
    pub fn init(project_root: &Path) -> Result<()> {
        let dir = memory_dir(project_root);
        std::fs::create_dir_all(&dir)
            .with_context(|| format!("creating {}", dir.display()))?;
        let conn = Connection::open(db_path(project_root))?;
        conn.execute(
            "CREATE TABLE IF NOT EXISTS notes (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                text TEXT NOT NULL,
                created_at TEXT NOT NULL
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
        Ok(Self {
            conn: Connection::open(path)?,
        })
    }

    pub fn save(&self, text: &str) -> Result<i64> {
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO notes (text, created_at) VALUES (?1, ?2)",
            params![text, now],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Naive keyword-overlap search. Good enough for an MVP; swap for
    /// vector/embedding search once the corpus grows past a few hundred notes.
    pub fn query(&self, text: &str, limit: usize) -> Result<Vec<Note>> {
        let query_words = tokenize(text);

        let mut stmt = self
            .conn
            .prepare("SELECT id, text, created_at FROM notes")?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;

        let mut scored: Vec<Note> = Vec::new();
        for row in rows {
            let (id, note_text, created_at) = row?;
            let note_words = tokenize(&note_text);
            let score = overlap_score(&query_words, &note_words);
            if score > 0.0 {
                scored.push(Note {
                    id,
                    text: note_text,
                    created_at,
                    score,
                });
            }
        }

        scored.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap());
        scored.truncate(limit);
        Ok(scored)
    }

    pub fn all(&self) -> Result<Vec<Note>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, text, created_at FROM notes ORDER BY id DESC")?;
        let rows = stmt.query_map([], |row| {
            Ok(Note {
                id: row.get(0)?,
                text: row.get(1)?,
                created_at: row.get(2)?,
                score: 0.0,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }
}

fn tokenize(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() > 2)
        .map(|w| w.to_string())
        .collect()
}

fn overlap_score(query: &[String], note: &[String]) -> f64 {
    if query.is_empty() || note.is_empty() {
        return 0.0;
    }
    let matches = query.iter().filter(|w| note.contains(w)).count();
    matches as f64 / query.len() as f64
}
