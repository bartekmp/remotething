//! The tabbed sessions in the centre: what is open and what happens to it.
//! A tab holds an SSH session, the page of a new tab, or (for RDP and VNC,
//! which cannot connect yet) a summary. Drawing is in `tabs_view.rs`.

use iced::Task;
use remotething_core::{Protocol, QuickTarget, ResolvedConnection};

use crate::desktop;
use crate::ftp_tab;
use crate::i18n::fl;
use crate::launcher;
use crate::recent::Recent;
use crate::session::{self, Context};
use crate::side_pane;
use crate::vnc_tab;

mod front;
mod layout;
mod update;

pub use update::update;
use update::{start, start_quick};

/// A size to show while the window is being resized.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewSize {
    /// Columns and lines of a terminal.
    Characters(usize, usize),
    /// Pixels of a desktop or of the window.
    Pixels(u32, u32),
}

#[derive(Default)]
pub struct State {
    pub(crate) tabs: Vec<Tab>,
    pub(crate) active: usize,
    /// Tabs move when others close, so results of background work find theirs by id.
    pub(crate) next_id: u64,
    /// The tab whose close is waiting for a yes or no.
    pub(crate) confirming_close: Option<u64>,
    /// The tab picked up while the mouse button is down.
    pub(crate) dragged: Option<u64>,
    /// The position in the bar under the pointer.
    pub(crate) hovered: Option<usize>,
    /// A tab that was just dropped in a new place, and how its glow fades.
    pub(crate) glowing: Option<(u64, crate::motion::Tween)>,
    /// Whether the list of tabs that do not fit is showing.
    pub(crate) overflow_open: bool,
    /// The tab whose right-click menu is showing.
    pub(crate) menu: Option<u64>,
    /// The tab being renamed, and the name typed so far.
    pub(crate) renaming: Option<(u64, String)>,
    /// A typed connection the user asked to save, until the window collects it.
    pub(crate) save_request: Option<(u64, QuickTarget)>,
    /// The tab shown beside the one in front, when the view is split. It is never the one in front.
    pub(crate) split: Option<u64>,
    /// Whether the panes of a split are stacked, one above the other, instead of side by side.
    pub(crate) split_stacked: bool,
    /// Whether the size of the view shows over the tab, while the window is being resized.
    pub(crate) size_badge: bool,
    /// How much of the split the first pane (left, or top) takes, from 0 to 1.
    pub(crate) split_share: Option<f32>,
    /// Whether the divider is being dragged.
    pub(crate) resizing: bool,
    /// Whether these tabs are in a window of their own, not the main one.
    pub(crate) detached: bool,
    /// A tab that asked to move to another window, until the app collects it.
    pub(crate) move_request: Option<u64>,
}

/// The most characters in the name of a tab.
pub(crate) const NAME_LIMIT: usize = 40;

/// The widget id of the field where a tab is renamed.
pub(crate) const RENAME_INPUT: &str = "tab-rename";

/// The smallest and largest share of a split that a pane can have.
const SHARE_LIMITS: (f32, f32) = (0.2, 0.8);

pub(crate) struct Tab {
    pub(crate) id: u64,
    pub(crate) title: String,
    pub(crate) content: Content,
    /// What was typed to open this tab, while the connection is not in the tree.
    pub(crate) unsaved: Option<QuickTarget>,
    /// The name the user typed. It wins over the title and the running program.
    pub(crate) typed_name: Option<String>,
}

/// A screen of the app that lives in a tab: it is switched to and closed like a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Page {
    Credentials,
    Settings,
}

pub(crate) enum Content {
    /// The credentials or the settings. Their state belongs to the window, not to the tab.
    Page(Page),
    /// A new tab that has not picked its connection yet, with the search typed so far.
    Launcher(String),
    Session(Box<session::State>),
    Desktop(Box<desktop::State>),
    Vnc(Box<vnc_tab::State>),
    Ftp(Box<ftp_tab::State>),
}

/// The side of the front tab that another tab is shown on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

#[derive(Debug, Clone)]
pub enum Message {
    /// A press on a tab: bring it to the front and pick it up.
    TabPressed(usize),
    TabEntered(usize),
    TabExited(usize),
    /// The close button of a tab.
    CloseRequested(usize),
    CloseConfirmed,
    CloseCancelled,
    NewTabPressed,
    OverflowToggled,
    /// A tab chosen from the list of those that do not fit.
    OverflowPicked(usize),
    /// A right-click on a tab.
    MenuRequested(usize),
    MenuDismissed,
    /// "Save this connection" in a tab's menu.
    MenuSavePressed,
    /// "Close" in a tab's menu.
    MenuClosePressed,
    /// "Split right" or "Split left" in a tab's menu.
    MenuSplitPressed(Side),
    /// "Open in a new window", or "Move back to the main window", in a tab's menu.
    MenuMovePressed,
    /// "Rename" in a tab's menu.
    MenuRenamePressed,
    /// A key typed in the name of the tab being renamed.
    RenameTyped(String),
    RenameSubmitted,
    RenameCancelled,
    /// "Back to one tab" in a tab's menu.
    MenuUnsplitPressed,
    /// "Stack the panes" or "Put the panes side by side" in a tab's menu.
    MenuRotatePressed,
    /// A double-click on the divider: both panes take half again.
    DividerReset,
    /// The mouse went down on the divider between the panes.
    DividerPressed,
    /// While the divider is dragged: the pointer is at this share of the split.
    DividerMoved(f32),
    /// A click on the pane that does not have the keyboard: it gets it.
    PaneFocused(u64),
    Launcher(u64, launcher::Message),
    Session(u64, session::Message),
    Desktop(u64, desktop::Message),
    Vnc(u64, vnc_tab::Message),
    Ftp(u64, ftp_tab::Message),
    /// A message of a page shown in a tab, for the window to handle.
    Page(Box<crate::app::Message>),
}

impl Message {
    /// The tab a message is meant for, when it names one: answers of background work come
    /// back by tab id, and the tab may have moved to another window since.
    pub(crate) fn tab_id(&self) -> Option<u64> {
        match self {
            Message::Launcher(id, _)
            | Message::Session(id, _)
            | Message::Desktop(id, _)
            | Message::Vnc(id, _)
            | Message::Ftp(id, _)
            | Message::PaneFocused(id) => Some(*id),
            _ => None,
        }
    }
}

impl State {
    /// Opens a new tab for the connection, brings it to the front and starts connecting.
    pub fn open(
        &mut self,
        connection: ResolvedConnection,
        context: &Context<'_>,
        recent: &mut Recent,
    ) -> Task<Message> {
        let id = self.new_id();
        let (title, content, task) = start(id, connection, context, recent);
        self.leave_unused_launcher();
        self.tabs.push(Tab {
            id,
            title,
            content,
            unsaved: None,
            typed_name: None,
        });
        self.active = self.tabs.len() - 1;
        task
    }

    /// The title of the tab being carried, once the pointer has left it: for the ghost that
    /// follows the pointer.
    pub fn carried_title(&self) -> Option<String> {
        let index = self.index_of(self.dragged?)?;
        (self.hovered != Some(index)).then(|| self.tabs[index].name())
    }

    /// How many tabs are open.
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.tabs.len()
    }

    /// The page in front, when the tab in front is one.
    pub fn front_page(&self) -> Option<Page> {
        match &self.tabs.get(self.active)?.content {
            Content::Page(page) => Some(*page),
            _ => None,
        }
    }

    /// Brings the tab of a page to the front, opening it first when there is none.
    pub fn open_page(&mut self, page: Page) {
        let existing = self
            .tabs
            .iter()
            .position(|tab| matches!(tab.content, Content::Page(shown) if shown == page));
        if let Some(index) = existing {
            self.set_active(index);
            return;
        }
        let id = self.new_id();
        let title = match page {
            Page::Credentials => fl!("tree-credentials"),
            Page::Settings => fl!("tree-settings"),
        };
        self.leave_unused_launcher();
        self.tabs.push(Tab {
            id,
            title,
            content: Content::Page(page),
            unsaved: None,
            typed_name: None,
        });
        self.active = self.tabs.len() - 1;
    }

    /// Closes the tab of a page, when it is open.
    pub fn close_page(&mut self, page: Page) {
        let existing = self
            .tabs
            .iter()
            .position(|tab| matches!(tab.content, Content::Page(shown) if shown == page));
        if let Some(index) = existing {
            self.close(index);
        }
    }

    /// Opens a tab with the user's own shell on this machine. It is not in the tree, but can be saved.
    pub fn open_local_terminal(&mut self, context: &Context<'_>) -> Task<Message> {
        let target = QuickTarget {
            protocol: Protocol::Local,
            username: None,
            host: String::new(),
            port: None,
        };
        let id = self.new_id();
        let (title, content, task) = start_quick(id, &target, context);
        self.leave_unused_launcher();
        self.tabs.push(Tab {
            id,
            title,
            content,
            unsaved: Some(target),
            typed_name: None,
        });
        self.active = self.tabs.len() - 1;
        task
    }

    /// Opens an empty tab that lists recent connections, with the keyboard in its search field.
    pub fn open_launcher(&mut self) -> Task<Message> {
        let id = self.new_id();
        let tab = Tab {
            id,
            title: fl!("tabs-new"),
            content: Content::Launcher(String::new()),
            unsaved: None,
            typed_name: None,
        };
        // In a split view the panes are in tab order, so the new tab goes right after the
        // one in front to take over its pane rather than jump to the other side.
        if self.split.is_some() && self.active < self.tabs.len() {
            self.active += 1;
            self.tabs.insert(self.active, tab);
        } else {
            self.tabs.push(tab);
            self.active = self.tabs.len() - 1;
        }
        iced::widget::operation::focus(launcher::SEARCH_INPUT)
    }

    /// Tells the file panes which of Ctrl, Shift and the like are down.
    pub(crate) fn set_modifiers(&mut self, modifiers: iced::keyboard::Modifiers) {
        for tab in &mut self.tabs {
            let Some(files) = tab.files() else {
                continue;
            };
            files.modifiers = modifiers;
            if let Some(other) = files.other.as_mut() {
                other.modifiers = modifiers;
            }
        }
    }

    /// A "New tab" that is the only tab and was not typed in makes room for what is opened.
    fn leave_unused_launcher(&mut self) {
        let [only] = self.tabs.as_slice() else {
            return;
        };
        if matches!(&only.content, Content::Launcher(query) if query.trim().is_empty()) {
            self.tabs.clear();
        }
    }

    fn new_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// A typed connection the user asked to save, with the id of its tab. It is handed out once.
    pub fn take_save_request(&mut self) -> Option<(u64, QuickTarget)> {
        self.save_request.take()
    }

    /// The tab that asked to move to another window. It is handed out once.
    pub fn take_move_request(&mut self) -> Option<u64> {
        self.move_request.take()
    }

    /// Whether a tab with this id is here.
    pub fn has_tab(&self, id: u64) -> bool {
        self.index_of(id).is_some()
    }

    /// Takes a tab out without closing it, to show it in another window.
    pub(crate) fn take_tab(&mut self, id: u64) -> Option<Tab> {
        let index = self.index_of(id)?;
        let was_in_front = index == self.active;
        let tab = self.tabs.remove(index);
        if self.split == Some(id) {
            self.split = None;
        }
        if was_in_front {
            let beside = self.split.take().and_then(|id| self.index_of(id));
            self.active = beside.unwrap_or_else(|| index.min(self.tabs.len().saturating_sub(1)));
        } else if self.active > index {
            self.active -= 1;
        }
        self.dragged = None;
        self.hovered = None;
        Some(tab)
    }

    /// Puts a tab, moved from another window, at the end and brings it to the front.
    pub(crate) fn adopt(&mut self, tab: Tab) {
        self.leave_unused_launcher();
        self.tabs.push(tab);
        self.active = self.tabs.len() - 1;
    }

    /// The tabs of a window of its own. Their ids start at `first_id`, far from the ids of the
    /// main window, so a tab can move back without clashing.
    pub(crate) fn for_window(first_id: u64) -> Self {
        State {
            next_id: first_id,
            detached: true,
            ..State::default()
        }
    }

    /// Whether a tab can live in a window of its own: sessions can, pages and launchers cannot.
    pub(crate) fn can_move(tab: &Tab) -> bool {
        matches!(
            tab.content,
            Content::Session(_) | Content::Desktop(_) | Content::Vnc(_) | Content::Ftp(_)
        )
    }

    /// The typed connection of a tab is now in the tree under `connection_id`.
    pub fn mark_saved(&mut self, tab_id: u64, connection_id: &str, name: &str) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == tab_id) else {
            return;
        };
        tab.unsaved = None;
        tab.title = name.to_string();
        let connection = match &mut tab.content {
            Content::Session(session) => &mut session.connection,
            Content::Desktop(desktop) => &mut desktop.connection,
            Content::Vnc(vnc) => &mut vnc.connection,
            Content::Ftp(ftp) => &mut ftp.connection,
            Content::Launcher(_) | Content::Page(_) => return,
        };
        connection.id = connection_id.to_string();
        connection.name = name.to_string();
    }
}

impl Tab {
    /// What the tab is called: the name the user typed, the running program when the tab
    /// follows it, or else the name of the connection.
    pub(crate) fn name(&self) -> String {
        if let Some(name) = &self.typed_name {
            return name.clone();
        }
        let program = match &self.content {
            Content::Session(session) => session.program_tab_name(),
            _ => None,
        };
        program.unwrap_or_else(|| self.title.clone())
    }

    /// The file pane of this tab, when it has one.
    fn files(&mut self) -> Option<&mut crate::files_pane::State> {
        match &mut self.content {
            Content::Session(session) => session.files(),
            Content::Ftp(ftp) => ftp.files(),
            _ => None,
        }
    }

    /// Ends the drag of a pane's edge, if there is one.
    fn release_side_panes(&mut self) {
        let clips = match &mut self.content {
            Content::Session(session) => {
                if let Some(files) = session.files_beside() {
                    side_pane::release(&mut files.resizing);
                }
                &mut session.clips
            }
            Content::Desktop(desktop) => &mut desktop.clips,
            Content::Vnc(vnc) => &mut vnc.clips,
            _ => return,
        };
        side_pane::release(&mut clips.resizing);
    }

    /// Whether closing this tab would cut a connection.
    fn is_live(&self) -> bool {
        match &self.content {
            Content::Session(session) => session.is_connected(),
            Content::Desktop(desktop) => desktop.is_connected(),
            Content::Vnc(vnc) => vnc.is_connected(),
            Content::Ftp(ftp) => ftp.is_connected(),
            _ => false,
        }
    }
}

#[cfg(test)]
#[path = "tabs_tests.rs"]
mod tests;
