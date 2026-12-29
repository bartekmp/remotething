//! Which tab is in front, the split, closing, dragging, and the keys.

use iced::Task;
use iced::keyboard::key::Named;
use iced::keyboard::{Key, Modifiers};

use super::{Content, Message, Side, State};

impl State {
    /// Brings the next tab, or the previous one, to the front, wrapping round the ends.
    pub fn cycle(&mut self, forward: bool) {
        let count = self.tabs.len();
        if count < 2 {
            return;
        }
        let next = if forward {
            (self.active + 1) % count
        } else {
            (self.active + count - 1) % count
        };
        self.set_active(next);
        self.dragged = None;
    }

    /// Brings the tab with this number (from 1) to the front. 9 is always the last tab, as in browsers.
    pub fn activate_number(&mut self, number: usize) {
        let last = self.tabs.len().saturating_sub(1);
        let index = if number >= 9 {
            last
        } else {
            number.saturating_sub(1)
        };
        if index < self.tabs.len() {
            self.set_active(index);
            self.dragged = None;
        }
    }

    /// Brings the tab at `index` to the front. A tab that was beside the front one trades
    /// places with it, so no tab is shown twice.
    pub(crate) fn set_active(&mut self, index: usize) {
        if let Some(id) = self.tabs.get(index).map(|tab| tab.id) {
            self.activate_id(id);
        }
    }

    pub(super) fn activate_id(&mut self, id: u64) {
        let Some(index) = self.index_of(id) else {
            return;
        };
        let before = self.tabs.get(self.active).map(|tab| tab.id);
        if self.split == Some(id) {
            self.split = before.filter(|before| *before != id);
        }
        self.active = index;
    }

    /// How much of the split the first pane takes.
    pub(crate) fn share(&self) -> f32 {
        self.split_share.unwrap_or(0.5)
    }

    /// The index of the tab shown beside the front one.
    pub(crate) fn split_index(&self) -> Option<usize> {
        self.split.and_then(|id| self.index_of(id))
    }

    /// Whether the tab at `index` is on show: in front, or beside the one in front.
    pub(crate) fn is_shown(&self, index: usize) -> bool {
        index == self.active || self.split_index() == Some(index)
    }

    /// Splits the view, or goes back to one tab when it is split. The next tab goes beside
    /// the front one; with only one tab open, a new tab does.
    pub fn toggle_split(&mut self) -> Task<Message> {
        if self.split.take().is_some() {
            self.resizing = false;
            return Task::none();
        }
        if self.tabs.len() >= 2 {
            let next = (self.active + 1) % self.tabs.len();
            self.split = self.tabs.get(next).map(|tab| tab.id);
            return Task::none();
        }
        let Some(front) = self.tabs.get(self.active).map(|tab| tab.id) else {
            return Task::none();
        };
        // The new tab takes the keyboard, so a connection can be typed at once.
        let task = self.open_launcher();
        self.split = Some(front);
        task
    }

    /// Shows a tab on one side of the front one. The panes are in tab order, so the tab
    /// moves next to the front one in the bar too.
    pub(super) fn split_beside_front(&mut self, id: u64, side: Side) {
        let Some(source) = self.index_of(id) else {
            return;
        };
        if source == self.active {
            return;
        }
        let front = self.tabs[self.active].id;
        let tab = self.tabs.remove(source);
        let front_index = self.index_of(front).unwrap_or(0);
        let target = match side {
            Side::Left => front_index,
            Side::Right => front_index + 1,
        };
        self.tabs.insert(target, tab);
        self.active = self.index_of(front).unwrap_or(0);
        self.split = Some(id);
        self.split_stacked = false;
    }

    /// Stacks the panes of a split view, or puts them side by side again.
    pub fn rotate_split(&mut self) {
        if self.split.is_some() {
            self.split_stacked = !self.split_stacked;
        }
    }

    /// Gives the keyboard to the other pane of a split view.
    pub fn focus_other_pane(&mut self) {
        if let Some(id) = self.split {
            self.activate_id(id);
        }
    }

    /// Closes the tab in front, after a question when it holds a live session.
    pub fn close_front(&mut self) {
        self.request_close(self.active);
    }

    pub(super) fn request_close(&mut self, index: usize) {
        self.dragged = None;
        let Some(tab) = self.tabs.get(index) else {
            return;
        };
        if tab.is_live() {
            self.confirming_close = Some(tab.id);
        } else {
            self.close(index);
        }
    }

    pub(super) fn close(&mut self, index: usize) {
        if index >= self.tabs.len() {
            return;
        }
        let was_in_front = index == self.active;
        // Dropping the tab drops its session, which closes the connection.
        let closed = self.tabs.remove(index).id;
        if self.split == Some(closed) {
            self.split = None;
        }
        if was_in_front {
            // The tab beside it, if any, moves up; else the one that took its place.
            let beside = self.split.take().and_then(|id| self.index_of(id));
            self.active = beside.unwrap_or_else(|| index.min(self.tabs.len().saturating_sub(1)));
        } else if self.active > index {
            self.active -= 1;
        }
        self.hovered = None;
    }

    pub(crate) fn index_of(&self, id: u64) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.id == id)
    }

    /// The mouse button went up somewhere in the window: drop a carried tab where it is.
    ///
    /// With `animate`, the tab that moved glows for a moment so the eye finds it.
    pub fn release(&mut self, animate: bool) {
        self.resizing = false;
        for tab in &mut self.tabs {
            tab.release_side_panes();
        }
        let (Some(id), Some(target)) = (self.dragged.take(), self.hovered) else {
            return;
        };
        let Some(source) = self.index_of(id) else {
            return;
        };
        if source == target || target >= self.tabs.len() {
            return;
        }
        let tab = self.tabs.remove(source);
        self.tabs.insert(target, tab);
        // The carried tab was brought to the front when it was pressed.
        self.activate_id(id);
        if animate {
            let glow = crate::motion::Tween::between(
                1.0,
                0.0,
                std::time::Instant::now(),
                crate::motion::GLOW,
            );
            self.glowing = Some((id, glow));
        }
    }

    /// How brightly a tab glows at `now`, from 0 (not at all) to 1.
    pub fn glow_of(&self, id: u64, now: std::time::Instant) -> f32 {
        match &self.glowing {
            Some((glowing, tween)) if *glowing == id => tween.value(now),
            _ => 0.0,
        }
    }

    /// Whether a tab is still glowing at `now`.
    pub fn is_glowing(&self, now: std::time::Instant) -> bool {
        self.glowing
            .as_ref()
            .is_some_and(|(_, tween)| tween.is_running(now))
    }

    /// A key press that no text field took. A pending close question gets it
    /// first, then the session in front.
    pub fn key(&mut self, key: &Key, modifiers: Modifiers, text: Option<&str>) -> Task<Message> {
        if self.renaming.is_some() {
            // The field takes the typing; what reaches here goes nowhere.
            if *key == Key::Named(Named::Escape) {
                self.renaming = None;
            }
            return Task::none();
        }
        if self.menu.is_some() {
            // Escape closes the menu; no key reaches the session behind it.
            if *key == Key::Named(Named::Escape) {
                self.menu = None;
            }
            return Task::none();
        }
        if self.confirming_close.is_some() {
            match key {
                Key::Named(Named::Enter) => self.confirm_close(),
                Key::Named(Named::Escape) => self.confirming_close = None,
                // Nothing reaches the session while the question is open.
                _ => {}
            }
            return Task::none();
        }

        let Some(tab) = self.tabs.get_mut(self.active) else {
            return Task::none();
        };
        let id = tab.id;
        match &mut tab.content {
            Content::Session(session) => session
                .key(key, modifiers, text)
                .map(move |message| Message::Session(id, message)),
            Content::Ftp(ftp) => ftp
                .key(key, modifiers)
                .map(move |message| Message::Ftp(id, message)),
            _ => Task::none(),
        }
    }

    pub(super) fn confirm_close(&mut self) {
        if let Some(index) = self
            .confirming_close
            .take()
            .and_then(|id| self.index_of(id))
        {
            self.close(index);
        }
    }

    #[cfg(test)]
    pub fn open_ids(&self) -> Vec<&str> {
        self.tabs
            .iter()
            .filter_map(|tab| match &tab.content {
                Content::Session(session) => Some(session.connection.id.as_str()),
                Content::Desktop(desktop) => Some(desktop.connection.id.as_str()),
                Content::Vnc(vnc) => Some(vnc.connection.id.as_str()),
                Content::Ftp(ftp) => Some(ftp.connection.id.as_str()),
                Content::Launcher(_) | Content::Page(_) => None,
            })
            .collect()
    }
}
