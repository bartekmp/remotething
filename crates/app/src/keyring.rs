//! Finding the system keyring, also when it is slow or starts after the app.

use std::sync::Arc;
use std::time::Duration;

use iced::Task;
use remotething_secrets::{KeyringStore, SecretStore, TimeoutStore, run_with_timeout};

use crate::app::{Message, State, Unlocked};
use crate::credentials::SecretAction;
use crate::i18n::fl;
use crate::vault;

/// How long the window waits for the keyring before it opens without one.
const OPEN_TIMEOUT: Duration = Duration::from_secs(5);
/// A single call may wait for the user to type the keyring password.
const CALL_TIMEOUT: Duration = Duration::from_secs(60);
/// The pause between two looks for a missing keyring: short at first, as it often comes up
/// with the desktop, then longer.
const FIRST_PAUSE: Duration = Duration::from_secs(1);
const LONGEST_PAUSE: Duration = Duration::from_secs(30);
/// How long the good news is shown.
const NOTICE_SHOWN_FOR: Duration = Duration::from_secs(10);

/// The system keyring, or the reason there is none.
pub(crate) fn open() -> Result<Arc<dyn SecretStore>, String> {
    run_with_timeout(OPEN_TIMEOUT, KeyringStore::open)
        .map(with_timeout)
        .map_err(|error| error.to_string())
}

fn with_timeout(keyring: KeyringStore) -> Arc<dyn SecretStore> {
    Arc::new(TimeoutStore::new(Arc::new(keyring), CALL_TIMEOUT))
}

/// Looks for the keyring until there is one.
async fn appears() -> Unlocked {
    let mut pause = FIRST_PAUSE;
    loop {
        tokio::time::sleep(pause).await;
        pause = (pause * 2).min(LONGEST_PAUSE);

        // A keyring that hangs keeps this one thread, and is used once it answers. It is not
        // a thread of the runtime, which would wait for it when the app quits.
        let (sender, answer) = tokio::sync::oneshot::channel();
        std::thread::spawn(move || {
            // Nobody listens any more when the search was given up.
            let _ = sender.send(KeyringStore::open());
        });
        if let Ok(Ok(keyring)) = answer.await {
            return Unlocked(with_timeout(keyring));
        }
    }
}

impl State {
    /// Keeps looking for the keyring in the background, until a master password is used instead.
    pub(crate) fn look_for_keyring(&mut self) -> Task<Message> {
        let (search, handle) = Task::perform(appears(), Message::KeyringFound).abortable();
        self.keyring_search = Some(handle.abort_on_drop());
        search
    }

    /// The keyring is there after all: it takes over from the temporary store.
    pub(crate) fn on_keyring_found(&mut self, keyring: Unlocked) -> Task<Message> {
        if self.keyring_search.take().is_none() {
            // The passwords file was unlocked in the meantime.
            return Task::none();
        }
        let temporary = std::mem::replace(&mut self.secrets, keyring.0);
        if self.vault.as_mut().is_some_and(vault::State::keyring_found) {
            self.vault = None;
        }
        if self.error == Some(fl!("vault-skipped")) {
            self.error = None;
        }
        self.notice = Some(fl!("keyring-found"));

        // What was saved "until you quit" moves along, and what was deleted goes there too.
        let mut changes = Vec::new();
        for credential in &self.store.credentials {
            if let Ok(Some(secret)) = temporary.get(&credential.id) {
                changes.push((credential.id.clone(), SecretAction::Set(secret)));
            }
        }
        for id in std::mem::take(&mut self.deleted_secrets) {
            changes.push((id, SecretAction::Delete));
        }
        let mut tasks = Vec::new();
        for (id, action) in changes {
            tasks.push(self.secret_task(id, action));
        }
        let notice_ends =
            Task::perform(async { tokio::time::sleep(NOTICE_SHOWN_FOR).await }, |()| {
                Message::KeyringNoticeExpired
            });
        tasks.push(notice_ends);
        Task::batch(tasks)
    }

    pub(crate) fn end_keyring_notice(&mut self) {
        // Another notice may have taken its place.
        if self.notice == Some(fl!("keyring-found")) {
            self.notice = None;
        }
    }
}

#[cfg(test)]
#[path = "keyring_tests.rs"]
mod tests;
