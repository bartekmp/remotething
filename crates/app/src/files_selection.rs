//! What the file pane can tell about its tree and selection.

use std::collections::HashSet;

use remotething_files::{Entry, EntryKind};

use crate::files_pane::{Listing, Row, State};

impl State {
    /// The tree as the lines to draw: the root's contents, and under each
    /// unfolded folder its own.
    pub fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        self.push_rows(&self.root, 0, &mut rows);
        rows
    }

    pub(crate) fn push_rows(&self, folder: &str, depth: usize, rows: &mut Vec<Row>) {
        let Some(Listing::Loaded(entries)) = self.listings.get(folder) else {
            return;
        };
        for entry in entries {
            let path = remotething_files::join(folder, &entry.name);
            let is_open = entry.kind == EntryKind::Folder && self.expanded.contains(&path);
            rows.push(Row {
                depth,
                path: path.clone(),
                entry: entry.clone(),
            });
            if is_open {
                self.push_rows(&path, depth + 1, rows);
            }
        }
    }

    /// Where an upload goes: into the selected folder, beside the selected
    /// file, or into the root when nothing or more than one row is selected.
    pub(crate) fn upload_folder(&self) -> String {
        match self.only_selected() {
            Some((path, EntryKind::Folder)) => path.clone(),
            Some((path, _)) => remotething_files::parent(path).unwrap_or_else(|| self.root.clone()),
            None => self.root.clone(),
        }
    }

    /// The remote path an upload of `local` would write to.
    pub(crate) fn upload_target(&self, local: &std::path::Path) -> Option<String> {
        let name = local.file_name()?.to_string_lossy();
        Some(remotething_files::join(&self.upload_folder(), &name))
    }

    /// The selected row, unless there are more.
    pub(crate) fn only_selected(&self) -> Option<&(String, EntryKind)> {
        match self.selected.as_slice() {
            [only] => Some(only),
            _ => None,
        }
    }

    pub(crate) fn has_many_selected(&self) -> bool {
        self.selected.len() > 1
    }

    pub(crate) fn is_selected(&self, path: &str) -> bool {
        self.selected.iter().any(|(selected, _)| selected == path)
    }

    /// Whether something is selected that can be downloaded: files or folders.
    pub(crate) fn can_download(&self) -> bool {
        self.selected
            .iter()
            .any(|(_, kind)| *kind != EntryKind::Other)
    }

    /// The selected path, when it is a single file.
    pub(crate) fn selected_file(&self) -> Option<&str> {
        match self.only_selected() {
            Some((path, EntryKind::File | EntryKind::Link)) => Some(path),
            _ => None,
        }
    }

    /// The selection without what is inside a selected folder, which comes with the folder.
    pub(crate) fn outermost_selected(&self) -> Vec<(String, EntryKind)> {
        let is_outermost = |path: &str| {
            let mut folders = self
                .selected
                .iter()
                .filter(|(_, kind)| *kind == EntryKind::Folder);
            !folders.any(|(folder, _)| is_inside(path, folder))
        };
        let outermost = self.selected.iter().filter(|(path, _)| is_outermost(path));
        outermost.cloned().collect()
    }

    /// Selects one row and nothing else.
    pub(crate) fn select_only(&mut self, path: String, kind: EntryKind) {
        self.anchor = Some(path.clone());
        self.selected = vec![(path, kind)];
    }

    pub(crate) fn clear_selection(&mut self) {
        self.anchor = None;
        self.selected.clear();
    }

    /// Adds a row to the selection, or takes it out.
    pub(crate) fn toggle_selected(&mut self, path: String, kind: EntryKind) {
        self.anchor = Some(path.clone());
        if self.is_selected(&path) {
            self.selected.retain(|(selected, _)| *selected != path);
            return;
        }
        // Opening a folder selects it. Picking files in it then means those files, not the
        // whole folder.
        self.selected
            .retain(|(selected, _)| !is_inside(&path, selected));
        self.selected.push((path, kind));
        self.drop_special_files();
    }

    /// Selects every row from the last one picked to this one.
    pub(crate) fn select_up_to(&mut self, path: &str) {
        let rows = self.rows();
        let position = |wanted: &str| rows.iter().position(|row| row.path == wanted);
        let Some(end) = position(path) else {
            return;
        };
        let start = self.anchor.as_deref().and_then(position).unwrap_or(end);
        let range = &rows[start.min(end)..=start.max(end)];
        self.anchor = Some(rows[start].path.clone());
        self.selected = range
            .iter()
            .map(|row| (row.path.clone(), row.entry.kind))
            .collect();
        // The row the keyboard is on comes last.
        if end < start {
            self.selected.reverse();
        }
        self.drop_special_files();
    }

    /// Devices, sockets and the like offer neither download nor delete, so they are only
    /// ever selected alone.
    fn drop_special_files(&mut self) {
        if self.has_many_selected() {
            self.selected.retain(|(_, kind)| *kind != EntryKind::Other);
        }
    }

    /// A folder was read again: what is not in it any more is not selected or unfolded either,
    /// with everything that was inside.
    pub(crate) fn forget_missing(&mut self, folder: &str, entries: &[Entry]) {
        let present: HashSet<String> = entries
            .iter()
            .map(|entry| remotething_files::join(folder, &entry.name))
            .collect();
        let is_gone = |path: &str| {
            child_on_the_way(folder, path).is_some_and(|child| !present.contains(child))
        };
        self.expanded.retain(|path| !is_gone(path));
        self.listings.retain(|path, _| !is_gone(path));
        let before = self.selected.len();
        self.selected.retain(|(path, _)| !is_gone(path));
        if self.selected.len() != before {
            // Its question may have been about those.
            self.menu = None;
        }
    }
}

/// The entry of `folder` that is `path` or leads to it, when `path` is under `folder`.
fn child_on_the_way<'a>(folder: &str, path: &'a str) -> Option<&'a str> {
    if !is_inside(path, folder) {
        return None;
    }
    let start = folder.trim_end_matches('/').len() + 1;
    let end = path[start..].find('/').map_or(path.len(), |at| start + at);
    Some(&path[..end])
}

/// Whether `path` is somewhere under `folder`.
fn is_inside(path: &str, folder: &str) -> bool {
    let folder = folder.trim_end_matches('/');
    path.strip_prefix(folder)
        .is_some_and(|rest| rest.len() > 1 && rest.starts_with('/'))
}

#[cfg(test)]
#[path = "files_selection_tests.rs"]
mod tests;
