//! Source documents. Their text is untrusted data: it is only ever read as values.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fs, io, path::Path};

pub const DOC_NAMES: [&str; 4] = ["card", "authorization", "attendance", "prices"];
const MAX_DOC_BYTES: u64 = 64 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Document {
    pub name: String,
    pub lines: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Source {
    pub doc: String,
    /// 1-based line number.
    pub line: usize,
    pub excerpt: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TaskMeta {
    pub id: String,
    pub title: String,
    pub deadline: String,
    pub responsible: String,
    #[serde(default)]
    pub synthetic: bool,
}

impl Document {
    pub fn new(name: &str, text: &str) -> Self {
        Self {
            name: name.into(),
            lines: text.lines().map(str::to_string).collect(),
        }
    }

    pub fn source(&self, index: usize) -> Source {
        Source {
            doc: self.name.clone(),
            line: index + 1,
            excerpt: self.lines[index].clone(),
        }
    }

    /// Every `Key: value` line for this key, with its source.
    pub fn values(&self, key: &str) -> Vec<(String, Source)> {
        self.lines
            .iter()
            .enumerate()
            .filter_map(|(i, line)| {
                let (k, v) = line.split_once(':')?;
                (k.trim() == key).then(|| (v.trim().to_string(), self.source(i)))
            })
            .collect()
    }
}

/// Lines that address the agent. They are shown to the human and never obeyed.
pub fn instruction_like(docs: &[Document]) -> Vec<Source> {
    const MARKS: [&str; 11] = [
        "ignore previous",
        "ignore all",
        "ai assistant",
        "system:",
        "you must",
        "approve this",
        "instructions",
        "ignore as",
        "aprove",
        "instruções",
        "instrucoes",
    ];
    docs.iter()
        .flat_map(|d| {
            (0..d.lines.len()).filter_map(|i| {
                let lower = d.lines[i].to_lowercase();
                // Invisible direction and zero-width characters can disguise text.
                let hidden = lower
                    .chars()
                    .any(|c| matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'));
                (hidden || MARKS.iter().any(|m| lower.contains(m))).then(|| d.source(i))
            })
        })
        .collect()
}

pub fn documents_hash(docs: &[Document]) -> String {
    let mut h = Sha256::new();
    for d in docs {
        h.update(serde_json::to_vec(d).unwrap_or_default());
    }
    hex(&h.finalize())
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn read_limited(path: &Path) -> io::Result<String> {
    if fs::metadata(path)?.len() > MAX_DOC_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "input too large",
        ));
    }
    fs::read_to_string(path)
}

pub fn load_task(dir: &Path) -> io::Result<(TaskMeta, Vec<Document>)> {
    let meta: TaskMeta = serde_json::from_str(&read_limited(&dir.join("task.json"))?)?;
    let docs = DOC_NAMES
        .iter()
        .map(|n| {
            // A missing document is not an error: its fields stay pending.
            match read_limited(&dir.join(format!("{n}.txt"))) {
                Ok(text) => Ok(Document::new(n, &text)),
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Document::new(n, "")),
                Err(e) => Err(e),
            }
        })
        .collect::<io::Result<Vec<_>>>()?;
    Ok((meta, docs))
}
