//! Task queue and local state, kept in a Git-ignored folder.

use crate::docs::{load_task, Document, TaskMeta};
use crate::prepare::{prepare, Preparation};
use crate::review::Review;
use serde::{Deserialize, Serialize};
use std::os::unix::fs::PermissionsExt;
use std::{fs, io, path::Path, path::PathBuf};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum TaskState {
    Queued,
    Prepared,
    Failed,
    Signed,
    Rejected,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Task {
    pub meta: TaskMeta,
    pub state: TaskState,
    pub docs: Vec<Document>,
    pub source_dir: PathBuf,
    pub preparation: Option<Preparation>,
    #[serde(default)]
    pub review: Review,
}

pub struct Store {
    pub data_dir: PathBuf,
    pub tasks: Vec<Task>,
}

impl Store {
    /// Loads saved state, then queues any fixture that is not in it yet.
    pub fn open(data_dir: &Path, fixtures: &Path) -> io::Result<Self> {
        fs::create_dir_all(data_dir)?;
        // Local state may hold health data in a pilot: owner access only.
        fs::set_permissions(data_dir, fs::Permissions::from_mode(0o700))?;
        let state = data_dir.join("state.json");
        let mut tasks: Vec<Task> = match fs::read_to_string(&state) {
            Ok(text) => serde_json::from_str(&text)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(e),
        };
        let mut dirs: Vec<PathBuf> = fs::read_dir(fixtures)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.is_dir())
            .collect();
        dirs.sort();
        for dir in dirs {
            let (meta, docs) = load_task(&dir)?;
            if !tasks.iter().any(|t| t.meta.id == meta.id) {
                tasks.push(Task {
                    meta,
                    state: TaskState::Queued,
                    docs,
                    source_dir: dir,
                    preparation: None,
                    review: Review::default(),
                });
            }
        }
        let store = Self {
            data_dir: data_dir.to_path_buf(),
            tasks,
        };
        store.save()?;
        Ok(store)
    }

    pub fn save(&self) -> io::Result<()> {
        let tmp = self.data_dir.join("state.json.tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(&self.tasks)?)?;
        fs::rename(tmp, self.data_dir.join("state.json"))
    }

    /// Takes the next queued task. Returns false when the queue is empty.
    pub fn work_one(&mut self) -> io::Result<bool> {
        let Some(task) = self.tasks.iter_mut().find(|t| t.state == TaskState::Queued) else {
            return Ok(false);
        };
        // A task with no readable document at all cannot be prepared.
        if task.docs.iter().all(|d| d.lines.is_empty()) {
            task.state = TaskState::Failed;
        } else {
            task.preparation = Some(prepare(&task.docs));
            task.state = TaskState::Prepared;
        }
        eprintln!("task {} -> {:?}", task.meta.id, task.state);
        self.save()?;
        Ok(true)
    }

    pub fn task_mut(&mut self, id: &str) -> Option<&mut Task> {
        self.tasks.iter_mut().find(|t| t.meta.id == id)
    }
}
