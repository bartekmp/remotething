use super::*;
use crate::{Protocol, Settings};

fn connection(id: &str) -> Connection {
    Connection {
        id: id.to_string(),
        name: id.to_string(),
        parent: None,
        protocol: Protocol::Ssh,
        host: "host".to_string(),
        icon: None,
        settings: Settings::default(),
    }
}

fn folder(id: &str) -> Folder {
    Folder {
        id: id.to_string(),
        name: id.to_string(),
        parent: None,
        icon: None,
        settings: Settings::default(),
    }
}

fn store(connections: &[&str]) -> Store {
    Store {
        connections: connections.iter().map(|id| connection(id)).collect(),
        ..Store::default()
    }
}

fn ids(store: &Store) -> Vec<&str> {
    store.connections.iter().map(|c| c.id.as_str()).collect()
}

/// Saves `theirs` as another copy would, then `mine`; both started from `base`.
fn save_both(base: &Store, theirs: &Store, mine: &Store) -> Saved {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("connections.toml");
    base.save(&path).unwrap();
    theirs.save_change(base, &path).unwrap();

    let saved = mine.save_change(base, &path).unwrap();
    let (Saved::Written(now) | Saved::Refused(now)) = &saved;
    assert_eq!(&Store::load(&path).unwrap(), now);
    saved
}

fn written(saved: Saved) -> Store {
    match saved {
        Saved::Written(store) => store,
        Saved::Refused(_) => panic!("the change was refused"),
    }
}

#[test]
fn connections_added_by_two_copies_are_both_kept() {
    let now = written(save_both(
        &store(&["a"]),
        &store(&["a", "theirs"]),
        &store(&["a", "mine"]),
    ));
    assert_eq!(ids(&now), ["a", "theirs", "mine"]);
}

#[test]
fn edits_of_different_connections_are_both_kept() {
    let base = store(&["a", "b"]);
    let mut theirs = base.clone();
    theirs.connections[0].host = "theirs".to_string();
    let mut mine = base.clone();
    mine.connections[1].host = "mine".to_string();

    let now = written(save_both(&base, &theirs, &mine));
    assert_eq!(now.connections[0].host, "theirs");
    assert_eq!(now.connections[1].host, "mine");
}

#[test]
fn the_last_save_wins_for_the_same_connection() {
    let base = store(&["a"]);
    let mut theirs = base.clone();
    theirs.connections[0].host = "theirs".to_string();
    let mut mine = base.clone();
    mine.connections[0].host = "mine".to_string();

    let now = written(save_both(&base, &theirs, &mine));
    assert_eq!(now.connections[0].host, "mine");
}

#[test]
fn deletions_of_both_copies_count() {
    let now = written(save_both(
        &store(&["a", "b", "c"]),
        &store(&["b", "c"]),
        &store(&["a", "b"]),
    ));
    assert_eq!(ids(&now), ["b"]);
}

#[test]
fn a_new_order_is_kept_from_either_copy() {
    let base = store(&["a", "b"]);
    let reordered = store(&["b", "a"]);
    let added = store(&["a", "b", "new"]);

    let mine_reordered = written(save_both(&base, &added, &reordered));
    assert_eq!(ids(&mine_reordered), ["b", "a", "new"]);
    let theirs_reordered = written(save_both(&base, &reordered, &added));
    assert_eq!(ids(&theirs_reordered), ["b", "a", "new"]);
}

/// Even when they are equal: each copy goes on to fill in its own.
#[test]
fn two_new_connections_with_one_id_are_not_taken_for_the_same() {
    let added = store(&["a", "new-connection"]);
    let saved = save_both(&store(&["a"]), &added, &added);
    assert_eq!(saved, Saved::Refused(added));
}

#[test]
fn a_connection_added_to_a_folder_deleted_elsewhere_is_refused() {
    let base = Store {
        folders: vec![folder("f")],
        ..Store::default()
    };
    let theirs = Store::default();
    let mut mine = base.clone();
    mine.connections.push(Connection {
        parent: Some("f".to_string()),
        ..connection("a")
    });

    assert_eq!(save_both(&base, &theirs, &mine), Saved::Refused(theirs));
}

#[test]
fn a_file_that_cannot_be_read_is_not_overwritten() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("connections.toml");
    std::fs::write(&path, "not toml [").unwrap();

    assert!(store(&["a"]).save_change(&Store::default(), &path).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "not toml [");
}

#[test]
fn a_missing_file_is_written() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("connections.toml");
    let mine = store(&["a"]);

    let saved = mine.save_change(&Store::default(), &path).unwrap();
    assert_eq!(saved, Saved::Written(mine));
}
