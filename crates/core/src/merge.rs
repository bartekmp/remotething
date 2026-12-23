//! Saving the connections file while another running copy of the app may change it too.

use std::fs::File;
use std::path::Path;

use crate::Result;
use crate::config::{create_private, io_error};
use crate::model::{Connection, Credential, Folder, Store};

/// How a save ended. Both hold what the file contains now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Saved {
    /// The change is in the file, together with the changes of other copies.
    Written(Store),
    /// The change does not fit what another copy saved, and was left out.
    Refused(Store),
}

impl Store {
    /// Saves this tree, which was made by changing `base`, and keeps what another copy
    /// of the app has written to the file since `base` was read.
    ///
    /// When both changed the same item, this tree wins.
    pub fn save_change(&self, base: &Store, path: &Path) -> Result<Saved> {
        self.validate()?;
        let _lock = lock_beside(path)?;

        let on_disk = if path.exists() {
            Store::load(path)?
        } else {
            base.clone()
        };
        let Some(merged) = merge(base, self, &on_disk) else {
            return Ok(Saved::Refused(on_disk));
        };
        merged.save(path)?;
        Ok(Saved::Written(merged))
    }
}

/// Holds other copies back until the file is dropped. The lock is on a file of its own,
/// because saving replaces the connections file.
fn lock_beside(path: &Path) -> Result<File> {
    let mut lock_path = path.as_os_str().to_owned();
    lock_path.push(".lock");
    let lock_path = Path::new(&lock_path);

    let file = create_private(lock_path).map_err(|source| io_error(lock_path, source))?;
    file.lock().map_err(|source| io_error(lock_path, source))?;
    Ok(file)
}

/// `None` when the two changes do not fit together.
fn merge(base: &Store, mine: &Store, theirs: &Store) -> Option<Store> {
    if base == theirs {
        return Some(mine.clone());
    }
    let merged = Store {
        credentials: merge_items(&base.credentials, &mine.credentials, &theirs.credentials)?,
        folders: merge_items(&base.folders, &mine.folders, &theirs.folders)?,
        connections: merge_items(&base.connections, &mine.connections, &theirs.connections)?,
    };
    // For example: a connection was added here to a folder that was deleted there.
    merged.validate().ok()?;
    Some(merged)
}

trait Item: Clone + PartialEq {
    fn id(&self) -> &str;
}

impl Item for Credential {
    fn id(&self) -> &str {
        &self.id
    }
}

impl Item for Folder {
    fn id(&self) -> &str {
        &self.id
    }
}

impl Item for Connection {
    fn id(&self) -> &str {
        &self.id
    }
}

fn find<'a, T: Item>(items: &'a [T], id: &str) -> Option<&'a T> {
    items.iter().find(|item| item.id() == id)
}

fn merge_items<T: Item>(base: &[T], mine: &[T], theirs: &[T]) -> Option<Vec<T>> {
    // Ids come from names, so two new items can get the same one ("new-connection").
    let is_new_in_both =
        |item: &&T| find(base, item.id()).is_none() && find(theirs, item.id()).is_some();
    if mine.iter().any(|item| is_new_in_both(&item)) {
        return None;
    }

    // The order comes from the side that changed it, this one first.
    let (first, second) = if is_reordered(base, mine) {
        (mine, theirs)
    } else {
        (theirs, mine)
    };
    let only_in_second = second
        .iter()
        .filter(|item| find(first, item.id()).is_none());

    let merged = first
        .iter()
        .chain(only_in_second)
        .filter_map(|item| {
            let id = item.id();
            merge_item(find(base, id), find(mine, id), find(theirs, id))
        })
        .cloned()
        .collect();
    Some(merged)
}

/// The version of one item to keep; `None` when it is deleted.
fn merge_item<'a, T: Item>(
    base: Option<&'a T>,
    mine: Option<&'a T>,
    theirs: Option<&'a T>,
) -> Option<&'a T> {
    let unchanged_here = mine == base;
    if unchanged_here { theirs } else { mine }
}

/// Whether the items that both lists have are in another order.
fn is_reordered<T: Item>(base: &[T], changed: &[T]) -> bool {
    let kept = base
        .iter()
        .map(Item::id)
        .filter(|id| find(changed, id).is_some());
    let now = changed
        .iter()
        .map(Item::id)
        .filter(|id| find(base, id).is_some());
    !kept.eq(now)
}

#[cfg(test)]
#[path = "merge_tests.rs"]
mod tests;
