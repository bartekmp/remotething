# Changelog

What changed for people who use Remotething, newest first. New entries go
under "Unreleased"; `cargo xtask bump` moves them under the new version.

## Unreleased

## 1.12.1 - 2027-01-01

- The app starts with a **New tab** instead of an empty space, and shows one again when the last tab closes. Opening something from the tree replaces it.
- New button above the tree: **Start a new local terminal**.
- Files: select several files and folders with Ctrl-click or Shift-click, then download or delete them together. When the files fill the whole tab, Shift with the arrow keys works too.
- Files: downloading a folder asks before it replaces files that are already there. A download that fails or is cancelled no longer leaves half a file, or harms the one it was to replace.
- Files: **Refresh** keeps your place in the list, and so does the list after a delete, rename or upload.
- Security: updated the D-Bus library, which the system keyring is reached through, for three advisories.

## 1.9.0 - 2026-12-29

- New folders and connections: the cursor is in the **Name** field with the suggested name selected, so you can type at once and go on with Tab. **Host** starts empty.
- Saved passwords: a system keyring that is slow or starts after the app is now found and used by itself. Before, the app asked for a master password and your saved passwords seemed gone until a restart.
- Files and copied texts: drag the left edge of the pane to resize it, up to half of the tab. The width is remembered, and a wide enough file pane offers the details again.
- Files: the pane beside a terminal no longer offers the details, which left no room for the file names. Zoom the pane to see them.
- Files: when something fails, the message says why in plain words, such as "you do not have permission for this" or "the folder is not empty", and it goes away after 10 seconds.
- Closing the main window asks first when a connection is still active.

## 1.4.0 - 2026-12-23

- SSH: **Browse files** opens in the folder the shell is in, also inside tmux, on Linux servers with OpenSSH. Elsewhere it opens in the home folder, as before.
- Tabs: a terminal tab can be named after the running program instead of the connection. Off by default; set it for the app, a folder or a connection.
- Tabs: renaming a tab to an empty name goes back to the automatic name.
- Tabs: "Show beside the front tab" is now **Split right** and **Split left**, and the tab goes to that side.
- Remote desktops: clipboard sharing can be turned off for a connection or a folder. Nothing copied there is recorded then, and the Clipboard button is gone.
- Properties: a setting left open now says what applies and where it comes from, such as "From folder (On)" or "Default (On)", instead of "(inherit)".
- VNC: connecting to something that never answers now stops after 20 seconds with a reason, instead of waiting forever.
- Two running copies of the app no longer lose each other's connections, folders and credentials.

## 1.0.0 - 2026-12-22

- A crash while settings are being saved can no longer leave a broken settings file.
- The clipboard history no longer slows down copying when it holds large texts.
- Typing in terminals and remote desktops reacts faster on slow connections: every key press goes out at once.
- Remote desktops: moving the mouse while the connection is behind no longer leaves a key held down.
- VNC: an idle session wakes the processor far less often.
- Two running copies of the app no longer lose each other's stored passwords or accepted host keys.
- SSH: a remote forward to a host that does not answer no longer freezes the terminal and the files of that connection.
- SSH: a very long paste no longer hangs the terminal while the server echoes it.

## 0.94.2 - 2026-12-22

- No change for users: the build metadata no longer repeats the project address.

## 0.94.1 - 2026-12-22

- Updated the libraries behind NFS, SMB and remote desktop.

## 0.94.0 - 2026-12-20

- A tab can be renamed: right-click it and choose Rename. Names have up to 40 characters.

## 0.93.0 - 2026-12-16

- Every terminal and remote desktop tab has a Clipboard panel with the texts copied inside it, with the time, hidden until shown, and buttons to copy them or paste them back. They are kept encrypted in memory only and are gone when the tab closes.
- Terminal: Ctrl+Left and Ctrl+Right jump a word, and Shift, Alt and Ctrl work with the other arrows too.
- A session tab can open in a window of its own, for another screen: right-click the tab and choose Open in a new window. Move back, or close that window, to return it to the main window.
- Drag a session tab out of the window and let go to open it in a window of its own, where you dropped it.
- Terminal: text indented with tabs, as `modprobe -h` prints it, no longer shows a box at the start of each line.
- Opening a tab in a window of its own no longer switches the app to the light theme.
- Drag a tab from a window of its own onto the main window to move it back.

## 0.90.1 - 2026-12-12

- Terminal: with Ctrl held, the web address under the pointer is underlined and the cursor becomes a pointing hand.

## 0.90.0 - 2026-12-12

- Terminal: Ctrl+click on a web address (http or https) opens it in your browser.

## 0.89.1 - 2026-12-02

- The properties panel has more room between fields and faint lines between its groups: the item, its sign-in, its options and its icon.

## 0.89.0 - 2026-12-02

- SSH: a connection can sign in with a private key right in its properties: user name plus a key file chosen with a file picker, or the default key from `~/.ssh` when no file is given. The Credentials screen has the picker too, and `~` in key paths works.

## 0.88.1 - 2026-11-27

- SSH: the command to run is started through the remote login shell, so programs on your `PATH` such as `herdr` are found (it ended with exit status 127 before).
- Duplicating a connection no longer puts invisible characters into the new name; names that have them are cleaned when the file is read.

## 0.88.0 - 2026-11-27

- SSH: **Command to run** in the properties of a connection or folder runs a command, such as `tmux new -A -s main`, instead of the login shell.

## 0.87.0 - 2026-11-27

- RDP and VNC: a **Send keys** menu in the strip under the desktop sends Alt+Tab, Win+L, Ctrl+Alt+Del and other combinations your system would take. **Custom…** builds your own from modifier buttons and a key name, or reads them from the keyboard.

## 0.86.0 - 2026-11-26

- About: **Check for updates** beside the version tells you whether a newer release exists (only when pressed).
- Settings → Terminal: imported themes are listed first, then a separator, then the built-in ones. The built-in themes cannot be deleted.

## 0.85.1 - 2026-11-26

- VNC: the connection details say whether the server can resize its desktop to the tab (TigerVNC can; TightVNC cannot).

## 0.85.0 - 2026-11-26

- VNC: the desktop follows the size of the tab, when the server can resize (the app detects that by itself).
- VNC: the Tight encoding is offered after ZRLE, for servers that have no ZRLE, such as TightVNC.

## 0.84.1 - 2026-11-26

- When a credential has no saved password in the keyring, the sign-in form says so instead of just asking.

## 0.84.0 - 2026-11-26

- A terminal theme can be chosen per connection or folder (Terminal theme in the properties panel). Default follows Settings → Terminal.

## 0.83.3 - 2026-11-26

- The themes (Dracula, Catppuccin, Gruvbox, Nord, Solarized, Monokai, dark and light) are now terminal themes, in Settings → Terminal. The Theme list in General is back to System, Light and Dark, plus "Follow terminal theme" when that feature is on.
- Hints on icon-only buttons are opaque.

## 0.83.2 - 2026-11-26

- A cut-off name in the tree shows in full in a hint under the pointer.

## 0.83.1 - 2026-11-26

- Long folder and connection names in the tree end in "…" instead of wrapping.
- The connection tree cannot be made narrower than 240 pixels, and below 300 its buttons show only icons so they do not overflow.

## 0.83.0 - 2026-11-26

- New themes: Dracula, Catppuccin, Gruvbox, Nord, Solarized and Monokai, each in a dark and a light variant.
- Optional feature "Follow terminal theme" (off by default): adds a Theme choice that takes the window colours from the terminal theme.

## 0.82.0 - 2026-11-25

- In the file pane's details view, a header names the columns and their left edges can be dragged to resize them. The widths are remembered.

## 0.81.1 - 2026-11-25

- Long names wrap in the file panes too.

## 0.81.0 - 2026-11-25

- Long folder and connection names wrap in the tree, and the tree can be resized by dragging its right edge.

## 0.80.21 - 2026-11-25

## 0.80.20 - 2026-11-24

## 0.80.19 - 2026-11-24

## 0.80.18 - 2026-11-24

## 0.80.17 - 2026-11-24

- A Windows installer (per user, no administrator rights) next to the zip, built by a manual release workflow.

## 0.80.16 - 2026-11-24

- Packages (.deb, .rpm, Flatpak, Windows zip) now include `THIRD-PARTY-LICENSES.txt`: the licence texts of the libraries, fonts and icons.

## 0.80.15 - 2026-11-24

## 0.80.14 - 2026-11-24

## 0.80.13 - 2026-11-24

- New password files use a stronger key derivation (64 MiB, 3 passes); the connections file is readable by you alone on Linux; release builds check integer overflow. New Security page in the guide and a SECURITY.md.

## 0.80.12 - 2026-11-24

- Fixed the Windows build, which stopped on the version information.

## 0.80.11 - 2026-11-24

- Settings → About shows the link to the project on GitHub. Pressing it opens it in the browser.

## 0.80.10 - 2026-11-24

- The Windows `.exe` carries version information (name, version, author, license) in its Properties.

## 0.80.9 - 2026-11-24

- The Windows `.exe` carries the app icon.

## 0.80.8 - 2026-11-24

- Cleaned two warnings of the Windows build.

## 0.80.7 - 2026-11-24

- The Windows build links the C runtime in, so it no longer needs the Visual C++ Redistributable.

## 0.80.6 - 2026-11-23

- On Windows the app no longer opens an empty console window beside it. `--version` prints nothing there.

## 0.80.5 - 2026-11-23

- Credentials and Settings lose their Close button; close the tab instead.

## 0.80.4 - 2026-11-23

- Without a graphics driver, the panels no longer get a grey wash from their shadows.

## 0.80.3 - 2026-11-23

- The .deb and .rpm ship AppStream data, so software centres show the name, license and author.

## 0.80.2 - 2026-11-23

- The .deb lists a maintainer contact address.

## 0.80.1 - 2026-11-23

- Tab moves between the user name and password in the sign-in form of a tab. The packages ship the license text.

## 0.80.0 - 2026-11-23

- Remotething is now free software under the GNU General Public License, version 3. The packages (.deb, .rpm, Flatpak) carry the author, license and project address.

## 0.79.4 - 2026-11-23

- Removing a connection, a folder or a credential asks first. Closing the properties panel of a new connection or folder you never filled in or saved removes it.

## 0.79.3 - 2026-11-23

- The Shell field of a local shell says it takes a command or a path, and the list under it is a chooser for the shells found on this computer.

## 0.79.2 - 2026-11-23

- A tab you drag shows a silhouette of itself that follows the pointer.

## 0.79.1 - 2026-11-23

- Choosing Local shell for a new connection clears the placeholder address from the Shell field.

## 0.79.0 - 2026-11-23

- Credentials and Settings open as tabs, so you can switch to them and close them like a session.

## 0.78.0 - 2026-11-23

- Local terminals: **New local terminal** (Ctrl+Shift+L, the new-tab box, the palette) opens your shell in a tab, and a **Local shell** connection can be saved with the shell (bash, zsh, tmux, herdr, …), arguments, start folder and variables.

## 0.77.0 - 2026-11-23

- The sidebar shows which screen is open (Credentials, Settings), the right-click menu has icons and separators, and the Properties panel no longer repeats its title.

## 0.76.1 - 2026-11-23

- Programs in a terminal can copy to your clipboard again (OSC 52): selecting text in herdr or tmux fills it.

## 0.76.0 - 2026-11-23

- The window opens with the size it had when you closed it, and maximized if it was.

## 0.75.0 - 2026-11-22

- The sidebar buttons have icons and stay as icons on the folded sidebar; pressing one unfolds it. Credentials are outlined and divided from their form, empty checkboxes are visible, and the icon picker moved below the other connection fields.


## 0.74.0 - 2026-11-22

- A Search button beside Browse files opens and closes the terminal search.


## 0.73.0 - 2026-11-22

- A Flatpak: `cargo xtask package flatpak` builds a bundle that runs on any distribution with Flatpak.

## 0.72.0 - 2026-11-22

- SSH accepts host certificates from the authorities in `~/.ssh/known_hosts` (`@cert-authority`), with no question per server.
## 0.71.1 - 2026-11-22

- Terminal search finds a phrase that wrapped onto the next line.

## 0.71.0 - 2026-11-22

- Terminal programs that use the mouse (tmux, htop, mc) get clicks, drags and the wheel; hold Shift to select text. The wheel moves less and similar programs.

## 0.70.0 - 2026-11-18

- Duplicate a connection from its right-click menu, then edit the copy.

## 0.69.1 - 2026-11-18

- The Linux packages carry the real logo (the menu and window icon were a placeholder), in every size, and the desktop entry matches the window.

## 0.69.0 - 2026-11-18

- A jump host with an "ask every time" credential now asks for its password when you connect, instead of refusing.

- The guide has screenshots, a shortcuts page and a troubleshooting page, and a new introduction.

## 0.68.0 - 2026-11-18

- High contrast colours in Settings, Tab and Shift+Tab move between the fields of forms, and an Accessibility chapter in the guide.

## 0.67.0 - 2026-11-18

- SSH remote forwards (`R:9000:localhost:3000`) and dynamic forwards (a SOCKS5 proxy, `D:1080`); the PuTTY import brings them over.

## 0.66.1 - 2026-11-18

- The SMB guide no longer says the administrative shares (`C$`) are listed; they are not.

## 0.66.0 - 2026-11-18

- NFS (experimental): browse and transfer files on an NFS 3 server. The server needs the `insecure` export option; see the NFS chapter of the guide.

## 0.65.4 - 2026-11-17

- The size shown while resizing is no longer shown over VNC.

## 0.65.3 - 2026-11-17

- The size shown while resizing appears only over SSH terminals, RDP and VNC.

## 0.65.2 - 2026-11-17

- The size shown while resizing is the remote desktop size that will be asked for, so it matches the status bar once it settles; a terminal shows only columns × lines.

## 0.65.1 - 2026-11-17

- The size shown while resizing sits in the top right corner of the remote view itself, below its buttons.

## 0.65.0 - 2026-11-17

- Resizing the window shows its size in the top right corner, and the columns × lines of a terminal in front.

## 0.64.1 - 2026-11-17

- The properties panel is a little wider and keeps its fields clear of the scrollbar.

## 0.64.0 - 2026-11-17

- Split view: a new tab takes the place of the pane that has the keyboard.
- Terminal themes: Alacritty's older YAML files can be imported.
- SCP file browsing shows modification times on servers with a GNU `ls`.

## 0.63.0 - 2026-11-17

- The compact file pane beside a terminal has icon buttons and no "This computer"; zoomed, the buttons have labels too.

## 0.62.0 - 2026-11-17

- The file pane beside a terminal shows only names and sizes, and has a Zoom button that fills the tab and shows permissions and dates.

## 0.61.2 - 2026-11-17

## 0.61.1 - 2026-11-17

- The window opens at the same size on screen at any interface size.

## 0.61.0 - 2026-11-17

- Settings → General: Interface size, to draw the whole window up to twice as big.

## 0.60.1 - 2026-11-17

- Ctrl+mouse wheel changes the terminal text size by one step per notch on X11, not two.

## 0.60.0 - 2026-11-17

- Terminal text size: Ctrl+Plus, Ctrl+Minus and Ctrl+mouse wheel.

## 0.59.0 - 2026-11-17

- Terminal font: Settings → Terminal takes the name of an installed monospace font.

## 0.58.0 - 2026-11-17

- Split view: Ctrl+Shift+R stacks or unstacks the panes, and a double-click on the divider makes them equal.

## 0.57.0 - 2026-11-17

- Split view: drag the divider to resize the panes, and stack them one above the other from a tab's menu.

## 0.56.0 - 2026-11-17

- Split view: two tabs side by side (Ctrl+Shift+S, or a tab's menu), Ctrl+Shift+O switches the keyboard between them.

## 0.55.0 - 2026-11-17

- Settings → Terminal: text size, and colour themes imported from Alacritty, kitty or Ghostty files, with a preview before applying.

## 0.54.0 - 2026-11-17

- File browser rows show permissions and modification time; a Details button hides them.

## 0.53.0 - 2026-11-17

- The file browser works on SSH servers that have no SFTP, using SCP and shell commands. Transfers there cannot resume.

## 0.52.0 - 2026-11-17

- F1 shows a list of the keyboard shortcuts.

## 0.51.0 - 2026-11-17

- The connection tree and the properties panel slide in and out, a carried tab lifts off the bar, and a dropped tab glows for a moment. Settings has a switch to turn animations off.

## 0.50.0 - 2026-11-17

- File browsers can be driven from the keyboard: arrows, Enter, Backspace, F2 to rename, Delete, F5, and Tab to switch between the two panes.

## 0.49.0 - 2026-11-17

- Command palette (Ctrl+Shift+P): jump to a connection or action by typing, with arrow keys and Enter. Ctrl+Tab and Ctrl+Shift+Tab cycle tabs, Alt+1 to Alt+9 pick one.

## 0.48.1 - 2026-11-17

- Copying from the server to this computer refuses a file or folder name that would lead outside the chosen local folder.

## 0.48.0 - 2026-11-16

- File browsers can show your own disk in a second pane beside the server's, with copy buttons between them.

## 0.47.0 - 2026-11-16

- A connection's properties can save a typed user name and password as a credential in one step, without going to the Credentials screen. The password goes to the system keyring and never to the connections file.

## 0.46.0 - 2026-11-16

- New protocol SMB: a file browser for Windows and Samba shares (SMB 2 and 3, pure Rust). The shares of the server are the top folders; uploads and downloads resume.

## 0.45.0 - 2026-11-16

- Windows: WSL distributions open as local terminals, as in Windows Terminal (`wsl.exe -d NAME`), with no addresses and no SSH server. The WSL import now lists every installed distribution and adds them as WSL connections. This replaces the address-based import of 0.44.0.

## 0.44.0 - 2026-11-16

- Windows: Settings → Import and export → Import from WSL finds the running WSL distributions and adds them as SSH connections in a WSL folder. Importing again updates their addresses.

## 0.43.0 - 2026-11-16

- Settings are grouped into pages: General, Import and export, Optional features and About.

## 0.42.1 - 2026-11-16

- Remote Desktop: files waiting to be pasted stay announced in the status strip ("3 files (12 MB) ready to paste") until they are pasted or the clipboard changes, instead of a message that fades after a few seconds.

## 0.42.0 - 2026-11-16

- Ctrl+F searches the connections; a middle click closes a tab; 32 more icons for folders and connections.
- Settings: choose the folders for screenshots, terminal recordings and desktop recordings. A folder that already exists keeps its permissions; the files are private either way.
- Remote Desktop: files copied in your file manager are offered to the remote desktop automatically; paste them there. This works on Wayland, where dropping files does not.
- Fixed: keys went to a remote desktop while the "close this tab?" question was open.

## 0.41.1 - 2026-11-16

- VNC: when the server sends an empty pointer, as Windows does on a machine without a mouse, your own arrow stays visible instead of no pointer at all.

## 0.41.0 - 2026-11-16

- VNC: servers that offer only the Tight security type now work with a password. A server that offers only its own user name and password method is reported with what it offered and how to fix it.

## 0.40.1 - 2026-11-16

- Remote Desktop: a progress bar over the status strip while files are received. Sending has none; Windows shows its own while it pastes.

## 0.40.0 - 2026-11-16

- Remote Desktop: copy files both ways. Send files with a button or by dropping them on the window and paste them on the remote desktop; copy files there and receive them into a folder. Nothing is ever replaced.

## 0.39.0 - 2026-11-16

- New protocols FTP and FTPS: the tab is a file browser. FTPS pins the server's certificate and asks before the password is sent. Uploads and downloads resume.

## 0.38.0 - 2026-11-16

- New protocol SFTP: a connection that opens only the file browser, with no shell. It signs in like SSH, jump hosts included.

## 0.37.1 - 2026-11-16

- Internal: the file pane works through a backend interface, ready for FTP.

## 0.37.0 - 2026-11-16

- File pane: drop files or folders on the window to upload them (not on a native Wayland window, where the toolkit gives no drop events).

## 0.36.0 - 2026-11-16

- File pane: a right-click menu on rows with rename, delete (asks first), new folder, copy path, preview and download.

## 0.35.0 - 2026-11-16

- File pane: preview a remote text file or picture without downloading it.

## 0.34.1 - 2026-11-16

- File pane: a folder download is refused when the server lists a file name that would write outside the chosen folder.

## 0.34.0 - 2026-11-16

- File pane: upload and download whole folders. Each file goes through the transfer list.

## 0.33.0 - 2026-11-16

- File pane: uploads and downloads go into a list with progress. Several can be queued, two run at once, each can be cancelled, and a failed or cancelled one can be retried from where it stopped.

## 0.32.2 - 2026-11-16

- Remote Desktop: when a broken connection is made again, the last picture stays on screen and recordings and the clipboard carry on. Resizes wait a little longer to settle, so fewer are sent.

## 0.32.1 - 2026-11-16

- Remote Desktop: a connection that breaks on the way, which Windows 11 sometimes causes when the desktop changes size, is made again by itself up to three times.

## 0.32.0 - 2026-11-15

- Recording of remote desktops (RDP and VNC) as a Motion JPEG video, an optional feature in Settings.

## 0.31.0 - 2026-11-15

- Screenshots, an optional feature in Settings: a PNG of an RDP or VNC desktop, or the text on an SSH terminal's screen.

## 0.30.1 - 2026-11-15

- Recordings are readable by their owner alone on Linux.

## 0.30.0 - 2026-11-15

- Optional features in Settings, all off at first. The first one records SSH terminals as asciicast files, with a red indicator while it runs.

## 0.29.1 - 2026-11-15

- Remote Desktop: a connection that the server drops half way through, as happens right after closing the previous session, is retried once.

## 0.29.0 - 2026-11-15

- Remote Desktop: pictures are shared between your clipboard and the remote one, as text already was.

## 0.28.0 - 2026-11-15

- VNC: quality presets; low bandwidth uses 16-bit colour. The quality setting now applies to both RDP and VNC (`desktop.quality` in the connections file; `rdp.quality` still loads).

## 0.27.0 - 2026-11-15

- VNC: tunnel through an SSH connection by choosing it as the jump host.

## 0.26.0 - 2026-11-15

- VNC: connections open a desktop tab with password sign-in, mouse, keyboard, text clipboard, pointer shapes and a connection details panel.

## 0.25.0 - 2026-11-15

- Groundwork for VNC: a new crate that connects to VNC servers with a password, and passes pictures, the pointer and input. Not usable from the app yet.

## 0.24.0 - 2026-11-15

- Remote Desktop: the pointer takes the shapes the remote machine asks for (text cursor, resize arrows, busy ring).

## 0.23.0 - 2026-11-15

- Remote Desktop: sharp picture and right-sized interface on screens with display scaling.

## 0.22.0 - 2026-11-15

- Remote Desktop: quality presets (best, balanced, low bandwidth) in the properties panel, and the RemoteFX codec, which cuts the picture data a lot.

## 0.21.0 - 2026-11-15

- A logo: the window and taskbar icon, and an About block with the version at the bottom of **Settings**.

## 0.20.0 - 2026-11-15

- Remote Desktop: text is shared between your clipboard and the remote one.

## 0.19.0 - 2026-11-15

- SSH: a status strip under the terminal with an (i) button that shows address, user, sign-in method, server software, host key, traffic and uptime.

## 0.18.0 - 2026-11-15

- Remote Desktop: a Ctrl+Alt+Del button in the status strip.

## 0.17.0 - 2026-11-15

- Remote Desktop: the desktop resizes with the tab.

## 0.16.0 - 2026-11-15

- Remote Desktop: a status strip under the desktop with an (i) button that shows address, security, codec, bandwidth, frame rate and uptime.

## 0.15.2 - 2026-11-15

- Remote Desktop: on machines without a usable GPU the desktop is drawn as a plain image instead of staying blank.

## 0.15.1 - 2026-11-15

- Remote Desktop: the picture is drawn through one GPU texture updated in place, to stop the blinking on some drivers.

## 0.15.0 - 2026-11-15

- Remote Desktop: RDP connections open in a tab with NLA sign-in, certificate pinning, mouse and keyboard.

## 0.14.0 - 2026-11-15

- Groundwork for RDP: a new crate that connects to Windows hosts with NLA, pins the server certificate and passes frames and input. Not usable from the app yet.

## 0.13.0 - 2026-11-15

- Terminal search: **Ctrl+Shift+F** finds text on the screen and in the scrollback.

## 0.12.0 - 2026-11-15

- Importing a Remotething file shows its connections first, so you can leave some out.

## 0.11.0 - 2026-11-15

- Folders and connections can be reordered with **Move up** and **Move down** in the tree's context menu.

## 0.10.1 - 2026-11-15

- Tab titles too long for the tab are cut with an ellipsis; the full title shows when you hover over the tab.

## 0.10.0 - 2026-11-15

- Terminal: double-click selects a word, triple-click a line.

## 0.9.0 - 2026-11-15

- Removing a folder with content now asks first and removes everything inside it.
- The properties panel no longer covers the message bar.

## 0.8.1 - 2026-11-15

- PuTTY import now brings over local port forwards.

## 0.8.0 - 2026-11-15

- PuTTY `.ppk` key files (versions 2 and 3, encrypted or not) work as private key credentials, including ones imported from PuTTY.

## 0.7.0 - 2026-11-15

- Two-factor sign-in: a new "Keyboard-interactive" credential shows the server's questions (password, one-time code) in the tab.

## 0.6.0 - 2026-11-15

- Local port forwards (`-L`) per connection or folder, opened with the SSH session.

## 0.5.0 - 2026-11-14

- Sign in with keys held by ssh-agent (OpenSSH agent or Pageant on Windows) through a new "ssh-agent" credential kind, also for jump hosts.

## 0.4.0 - 2026-11-14

- Import PuTTY sessions from Settings, with a preview: from `~/.putty/sessions` on Linux, the registry on Windows, or a `.reg` file.

## 0.3.1 - 2026-11-14

- Uploading to a file pane folder now asks before replacing a file of the same name.

## 0.3.0 - 2026-11-14

- Connect through one or more jump hosts, with each host's key checked and named.

## 0.2.0 - 2026-11-14

- Version shown in Settings; the version now goes up with every feature and fix.
- Connection tree with folders, inherited settings, icons, right-click menus, in-place rename and drag and drop.
- Credentials kept in the system keyring, or in an encrypted file behind a master password.
- SSH sessions in tabs: host-key trust on first use, password and key-file sign-in, a terminal with colours, scrollback, selection, copy and guarded paste.
- Tabs: new-tab page with recent connections and typed connection strings, close question, reordering, overflow handling.
- File pane on SSH sessions: folder tree, upload and download over SFTP.
- Export and import of connections as JSON.
- Light and dark themes, following the system by default.

## 0.1.0

Nothing released; the starting point of the version count.
