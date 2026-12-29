//! Tests of `keyring.rs`.

use std::sync::Arc;

use remotething_secrets::{MemoryStore, Secret, SecretStore};

use crate::app::{Message, State, Unlocked, update};
use crate::vault;

const ONE_CREDENTIAL: &str = r#"
    [[credential]]
    id = "cred-ops"
    name = "ops"
    kind = "password"
    username = "ops"
"#;

/// The app as it starts without a keyring: with the prompt, and looking for one.
fn state_without_keyring(directory: &tempfile::TempDir) -> State {
    let path = directory.path().join("connections.toml");
    std::fs::write(&path, ONE_CREDENTIAL).unwrap();
    let store = remotething_core::Store::load(&path).unwrap();
    let mut state = State::new(path, Ok(store), Arc::new(MemoryStore::new()), None)
        .with_vault_prompt(
            directory.path().join("secrets.toml"),
            "no keyring".to_string(),
        );
    let _ = state.look_for_keyring();
    state
}

fn store_with(password: &str) -> Arc<dyn SecretStore> {
    let store = MemoryStore::new();
    store
        .set("cred-ops", &Secret::new(password.to_string()))
        .unwrap();
    Arc::new(store)
}

fn password(state: &State) -> Option<String> {
    let secret = state.secrets.get("cred-ops").unwrap();
    secret.map(|secret| secret.expose().to_string())
}

#[test]
fn a_keyring_that_comes_late_closes_the_prompt_and_its_passwords_are_used() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = state_without_keyring(&directory);

    let found = Message::KeyringFound(Unlocked(store_with("from keyring")));
    let _ = update(&mut state, found);

    assert!(state.vault.is_none());
    assert_eq!(password(&state).as_deref(), Some("from keyring"));
    assert!(state.notice.is_some());
    let _ = update(&mut state, Message::KeyringNoticeExpired);
    assert!(state.notice.is_none());

    // The passwords file, opened at the same moment, comes too late.
    let opened = Message::VaultOpened(Ok(Unlocked(store_with("from file"))));
    let _ = update(&mut state, opened);
    assert_eq!(password(&state).as_deref(), Some("from keyring"));
}

#[test]
fn the_keyring_is_still_used_after_not_now_and_gets_what_was_saved_meanwhile() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = state_without_keyring(&directory);
    let _ = update(&mut state, Message::Vault(vault::Message::SkipPressed));
    state.secrets = store_with("typed today");

    let keyring: Arc<dyn SecretStore> = Arc::new(MemoryStore::new());
    let task = update(
        &mut state,
        Message::KeyringFound(Unlocked(Arc::clone(&keyring))),
    );

    assert!(Arc::ptr_eq(&state.secrets, &keyring));
    assert_eq!(
        task.units(),
        2,
        "one password moves to the keyring, and the notice ends"
    );
}

#[test]
fn an_unlocked_passwords_file_stays_in_use() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = state_without_keyring(&directory);

    let opened = Message::VaultOpened(Ok(Unlocked(store_with("from file"))));
    let _ = update(&mut state, opened);
    let found = Message::KeyringFound(Unlocked(store_with("from keyring")));
    let _ = update(&mut state, found);

    assert_eq!(password(&state).as_deref(), Some("from file"));
}
