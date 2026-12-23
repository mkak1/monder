use std::sync::Arc;

use crate::project::Project;

/// Lightweight `Arc`-based undo/redo stack.
/// Keeps snapshots capped so RAM stays tiny even on 8 GB laptops.
#[derive(Debug, Clone)]
pub struct UndoHistory {
    undo_stack: Vec<Arc<Project>>,
    redo_stack: Vec<Arc<Project>>,
    max_entries: usize,
}

impl Default for UndoHistory {
    fn default() -> Self {
        Self::new(64)
    }
}

impl UndoHistory {
    pub fn new(max_entries: usize) -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_entries: max_entries.max(4),
        }
    }

    pub fn push(&mut self, snapshot: &Project) {
        self.undo_stack.push(Arc::new(snapshot.clone()));
        if self.undo_stack.len() > self.max_entries {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    pub fn undo(&mut self, current: &Project) -> Option<Project> {
        let prev = self.undo_stack.pop()?;
        self.redo_stack.push(Arc::new(current.clone()));
        Some((*prev).clone())
    }

    pub fn redo(&mut self, current: &Project) -> Option<Project> {
        let next = self.redo_stack.pop()?;
        self.undo_stack.push(Arc::new(current.clone()));
        Some((*next).clone())
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_and_redo_restore_project_state() {
        let mut hist = UndoHistory::new(8);
        let mut p = Project::demo_scene();
        hist.push(&p);
        p.name = "Renamed".into();
        let restored = hist.undo(&p).expect("undo should return previous");
        assert_eq!(restored.name, "Hero_Scene");
        let redone = hist.redo(&restored).expect("redo should return newer");
        assert_eq!(redone.name, "Renamed");
    }
}
