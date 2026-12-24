//! Per-pass project resolution for rows, and the inbox state's heap accounting.


use opencode_kit::model::{Project, SessionInfo};
use rustc_hash::FxHashMap;

use crate::App;

/// Per-pass memoized project lookup by `(session.project, session.directory)` so multi-hundred-row
/// Inbox scans avoid repeated O(|projects|) `project_for_session` walks.
pub(super) struct ProjectResolver<'a> {
    by_id: FxHashMap<&'a str, &'a Project>,
    by_key: FxHashMap<(&'a str, &'a str), Option<&'a Project>>,
}

impl<'a> ProjectResolver<'a> {
    pub(super) fn new(s: &'a App) -> Self {
        let mut by_id = FxHashMap::with_capacity_and_hasher(s.projects.len(), Default::default());
        for p in &*s.projects {
            by_id.entry(p.id.as_str()).or_insert(p);
        }
        Self { by_id, by_key: FxHashMap::default() }
    }

    pub(super) fn resolve(&mut self, s: &'a App, info: &'a SessionInfo) -> Option<&'a Project> {
        let dir = opencode_kit::path::trim(info.directory.trim());
        if !dir.is_empty()
            && !info.project.is_empty()
            && info.project != "global"
            && let Some(&p) = self.by_id.get(info.project.as_str())
            && opencode_kit::path::same(opencode_kit::path::trim(&p.directory), dir)
        {
            return Some(p);
        }
        *self.by_key.entry((info.project.as_str(), info.directory.as_str())).or_insert_with(|| s.project_for_session(info))
    }
}
