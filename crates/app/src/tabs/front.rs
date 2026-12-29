//! What the tab in front is and wants, and what is passed on to remote desktops.

use iced::keyboard::Modifiers;

use super::{Content, Message, State, Tab, ViewSize};
use crate::desktop;
use crate::desktop_files;
use crate::files_pane;
use crate::ftp_tab;
use crate::session;

impl State {
    /// The size to show while resizing, for the tabs where it means something: a terminal's
    /// characters, and an RDP desktop's pixels as it will be asked for. Other tabs show nothing;
    /// a VNC picture is only scaled to fit, so it has no size to aim for.
    pub fn front_view_size(&self) -> Option<ViewSize> {
        match &self.tabs.get(self.active)?.content {
            Content::Session(session) => session
                .terminal_size()
                .map(|(columns, lines)| ViewSize::Characters(columns, lines)),
            Content::Desktop(desktop) => desktop
                .target_size()
                .map(|(width, height)| ViewSize::Pixels(width, height)),
            _ => None,
        }
    }

    /// Whether the tab in front is a terminal, which has a row of buttons above its screen.
    pub fn front_has_toolbar(&self) -> bool {
        matches!(
            self.tabs.get(self.active).map(|tab| &tab.content),
            Some(Content::Session(session)) if session.terminal_size().is_some()
        )
    }

    /// Whether the tab in front is a live terminal, which gets Ctrl+W for itself.
    /// Whether the tab in front shows a sign-in form.
    pub fn front_is_asking(&self) -> bool {
        match self.tabs.get(self.active).map(|tab| &tab.content) {
            Some(Content::Session(session)) => session.is_asking(),
            Some(Content::Desktop(desktop)) => desktop.is_asking(),
            Some(Content::Vnc(vnc)) => vnc.is_asking(),
            Some(Content::Ftp(ftp)) => ftp.is_asking(),
            _ => false,
        }
    }

    /// How many tabs hold a connection that closing them would cut.
    pub(crate) fn live_count(&self) -> usize {
        self.tabs.iter().filter(|tab| tab.is_live()).count()
    }

    pub fn front_is_terminal(&self) -> bool {
        self.tabs.get(self.active).is_some_and(Tab::is_live)
    }

    /// The message for a dropped file, when the tab in front takes files: a session with
    /// its file pane open, a file-only tab, or a remote desktop.
    pub fn file_dropped(&self, path: std::path::PathBuf) -> Option<Message> {
        let tab = self.tabs.get(self.active)?;
        let upload = || files_pane::Message::UploadPicked(Some(path.clone()));
        match &tab.content {
            Content::Session(session) if session.has_files_open() => {
                Some(Message::Session(tab.id, session::Message::Files(upload())))
            }
            Content::Ftp(ftp) if ftp.is_connected() => {
                Some(Message::Ftp(tab.id, ftp_tab::Message::Files(upload())))
            }
            // A dropped file goes to the remote desktop, which can paste it.
            Content::Desktop(desktop) if desktop.is_connected() => Some(Message::Desktop(
                tab.id,
                desktop::Message::Files(desktop_files::Message::Dropped(path)),
            )),
            _ => None,
        }
    }

    /// Whether a question or a menu of the tab bar is open, which then takes the keys.
    pub fn has_question(&self) -> bool {
        self.confirming_close.is_some() || self.menu.is_some() || self.renaming.is_some()
    }

    /// Whether a connected remote desktop (RDP or VNC) is in front.
    pub fn front_is_desktop(&self) -> bool {
        match self.tabs.get(self.active).map(|tab| &tab.content) {
            Some(Content::Desktop(desktop)) => desktop.is_connected(),
            Some(Content::Vnc(vnc)) => vnc.is_connected(),
            _ => false,
        }
    }

    /// Whether the creator of a key combination is open on the desktop in front, and so
    /// takes the keys.
    pub fn front_creates_keys(&self) -> bool {
        let menu = match self.tabs.get(self.active).map(|tab| &tab.content) {
            Some(Content::Desktop(desktop)) => desktop.send_keys(),
            Some(Content::Vnc(vnc)) => vnc.send_keys(),
            _ => None,
        };
        menu.is_some_and(|menu| menu.wants_keys())
    }

    /// A key went down while the creator of a key combination reads keys.
    pub fn front_captures_key(
        &mut self,
        physical: iced::keyboard::key::Physical,
        modifiers: Modifiers,
    ) -> bool {
        let menu = match self.tabs.get_mut(self.active).map(|tab| &mut tab.content) {
            Some(Content::Desktop(desktop)) => desktop.send_keys_mut(),
            Some(Content::Vnc(vnc)) => vnc.send_keys_mut(),
            _ => None,
        };
        menu.is_some_and(|menu| menu.capture(physical, modifiers))
    }

    /// Passes a key to the remote desktop in front, if there is one. RDP takes the
    /// place of the key, VNC the character it makes.
    pub fn desktop_key(
        &mut self,
        key: &iced::keyboard::Key,
        physical: iced::keyboard::key::Physical,
        text: Option<&str>,
        pressed: bool,
    ) {
        match self.tabs.get_mut(self.active).map(|tab| &mut tab.content) {
            Some(Content::Desktop(desktop)) => {
                if let Some(scancode) = crate::scancodes::of(physical) {
                    desktop.key(scancode, pressed);
                }
            }
            Some(Content::Vnc(vnc)) => vnc.key(key, physical, text, pressed),
            _ => {}
        }
    }

    /// The terminal colours or text size changed: open terminals are drawn again.
    pub fn terminal_look_changed(&mut self) {
        for tab in &mut self.tabs {
            if let Content::Session(session) = &mut tab.content {
                session.redraw();
            }
        }
    }

    /// The screen scaling changed; remote desktops follow.
    pub fn rescale_desktops(&mut self) {
        for tab in &mut self.tabs {
            if let Content::Desktop(desktop) = &mut tab.content {
                desktop.rescaled();
            }
        }
    }

    /// Offers the local clipboard text to the remote desktop in front, if there is one.
    pub fn desktop_clipboard(&mut self, text: String) {
        match self.tabs.get_mut(self.active).map(|tab| &mut tab.content) {
            Some(Content::Desktop(desktop)) => desktop.local_clipboard(text),
            Some(Content::Vnc(vnc)) => vnc.local_clipboard(text),
            _ => {}
        }
    }

    /// Offers a picture from the local clipboard to the remote desktop in front.
    /// Only RDP shares pictures.
    pub fn desktop_clipboard_picture(&mut self, picture: remotething_rdp::Picture) {
        if let Some(Content::Desktop(desktop)) =
            self.tabs.get_mut(self.active).map(|tab| &mut tab.content)
        {
            desktop.local_picture(picture);
        }
    }

    /// Offers files from the local clipboard to the remote desktop in front. Only RDP shares
    /// files; false when the tab in front is not one, so the clipboard is looked at for text.
    pub fn desktop_clipboard_files(&mut self, paths: Vec<std::path::PathBuf>) -> bool {
        let Some(Content::Desktop(desktop)) =
            self.tabs.get_mut(self.active).map(|tab| &mut tab.content)
        else {
            return false;
        };
        desktop.local_files(paths);
        true
    }

    /// Whether any remote desktop is being recorded, which needs a tick ten times a second.
    pub fn any_recording(&self) -> bool {
        self.tabs.iter().any(|tab| match &tab.content {
            Content::Desktop(desktop) => desktop.is_recording(),
            Content::Vnc(vnc) => vnc.is_recording(),
            _ => false,
        })
    }

    /// Takes the next slot of every desktop recording.
    pub fn record_tick(&mut self) {
        for tab in &mut self.tabs {
            match &mut tab.content {
                Content::Desktop(desktop) => desktop.tick_recording(),
                Content::Vnc(vnc) => vnc.tick_recording(),
                _ => {}
            }
        }
    }
}
