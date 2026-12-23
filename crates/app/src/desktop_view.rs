//! Draws a Remote Desktop tab and turns the pointer over it into input.

use iced::widget::{button, column, container, mouse_area, responsive, row, sensor, text};
use iced::{Element, Font, Length, Point, Size, Theme, mouse};
use remotething_rdp::Button;

use crate::clipboard_panel;
use crate::credentials::Hidden;
use crate::desktop::{Form, Live, Message, Stage, State};
use crate::desktop_cursor;
use crate::features;
use crate::i18n::fl;
use crate::meter;
use crate::note::Note;
use crate::picture;
use crate::quality_choice;
use crate::status_bar::{self, Bar};
use crate::theme;

const FORM_WIDTH: f32 = 320.0;

pub fn view(state: &State) -> Element<'_, Message> {
    match &state.stage {
        Stage::LoadingSecret | Stage::Connecting => {
            let host = state.connection.host.as_str();
            let message = if state.reconnects > 0 {
                fl!("desktop-reconnecting", host = host)
            } else {
                fl!("session-connecting", host = host)
            };
            centred(text(message).style(theme::secondary_text))
        }
        Stage::Asking(form) => centred(sign_in_form(&state.connection.name, form)),
        Stage::Certificate {
            certificate,
            changed,
        } => centred(certificate_question(
            &certificate.host,
            &certificate.fingerprint,
            *changed,
        )),
        Stage::Connected(live) => with_status_bar(
            live,
            shared_clips(state),
            &state.connection.host,
            state.connection.desktop_quality,
        ),
        Stage::Ended(reason) => {
            let reconnect = button(text(fl!("session-reconnect")))
                .style(theme::primary)
                .on_press(Message::ReconnectPressed);
            centred(
                column![text(reason.as_str()), reconnect]
                    .spacing(theme::GAP)
                    .max_width(FORM_WIDTH),
            )
        }
    }
}

fn centred<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content).center(Length::Fill).into()
}

fn sign_in_form<'a>(name: &str, form: &'a Form) -> Element<'a, Message> {
    let mut fields = column![text(name.to_string()).size(theme::TEXT_TITLE)]
        .spacing(10)
        .max_width(FORM_WIDTH);
    if let Some(note) = &form.note {
        fields = fields.push(text(note.as_str()).style(text::danger));
    }
    if form.ask_username {
        fields = fields.push(
            theme::input(&fl!("session-username"), &form.username)
                .on_input(Message::UsernameChanged)
                .on_submit(Message::Submitted),
        );
    }
    fields = fields.push(
        theme::input(&fl!("session-password"), &form.password)
            .secure(true)
            .on_input(|typed| Message::PasswordChanged(Hidden(typed)))
            .on_submit(Message::Submitted),
    );
    fields
        .push(
            button(text(fl!("session-connect")))
                .style(theme::primary)
                .on_press(Message::Submitted),
        )
        .into()
}

fn certificate_question<'a>(
    host: &'a str,
    fingerprint: &'a str,
    changed: bool,
) -> Element<'a, Message> {
    let (explanation, trust_label) = if changed {
        (
            text(fl!("desktop-certificate-changed", host = host)).style(text::danger),
            fl!("session-trust-changed"),
        )
    } else {
        (
            text(fl!("desktop-certificate-new", host = host)),
            fl!("session-trust"),
        )
    };
    let shown = column![
        text(fl!("session-fingerprint"))
            .size(theme::TEXT_SMALL)
            .style(theme::secondary_text),
        // A fingerprint has no spaces to break at.
        text(fingerprint)
            .font(Font::MONOSPACE)
            .wrapping(text::Wrapping::Glyph),
    ]
    .spacing(2);
    // A changed certificate is the dangerous case, so trusting it is not the highlighted action.
    let style: fn(&Theme, button::Status) -> button::Style = if changed {
        theme::danger
    } else {
        theme::primary
    };
    let trust = button(text(trust_label))
        .style(style)
        .on_press(Message::TrustPressed);
    column![explanation, shown, row![trust]]
        .spacing(theme::GAP)
        .max_width(FORM_WIDTH + 120.0)
        .into()
}

/// The Clipboard panel, unless clipboard sharing is off for this connection.
pub(crate) fn shared_clips(state: &State) -> Option<&clipboard_panel::State> {
    state.connection.desktop_clipboard.then_some(&state.clips)
}

fn with_status_bar<'a>(
    live: &'a Live,
    clips: Option<&'a clipboard_panel::State>,
    host: &str,
    quality: remotething_core::Quality,
) -> Element<'a, Message> {
    let mut actions = vec![(fl!("desktop-ctrl-alt-del"), Message::CtrlAltDelPressed)];
    actions.push((
        crate::send_keys_view::button_label(),
        Message::SendKeys(crate::send_keys::Message::Toggled),
    ));
    actions.extend(live.files.actions());
    if features::screenshots() {
        actions.push((fl!("screenshot-button"), Message::ScreenshotPressed));
    }
    if features::desktop_recording() {
        let label = if live.video.is_active() {
            fl!("recording-stop")
        } else {
            fl!("recording-start")
        };
        actions.push((label, Message::RecordPressed));
    }
    if let Some(clips) = clips {
        actions.push((
            clips.button_label(),
            Message::Clips(clipboard_panel::Message::Toggled),
        ));
    }
    let bar = Bar {
        summary: format!("{host} · {} × {}", live.size.0, live.size.1),
        live: live_rate(live),
        recording: live.video.elapsed().map(meter::clock),
        details: details(live, host, quality),
        details_open: live.details_open,
        progress: live.files.progress_share(),
        actions,
    };
    // The desktop follows the room it gets: its size is reported as the tab changes.
    let room = sensor(desktop(live))
        .on_show(Message::AreaChanged)
        .on_resize(Message::AreaChanged);
    let popup =
        crate::send_keys_view::view(&live.send_keys).map(|panel| panel.map(Message::SendKeys));
    let body = match clips {
        Some(clips) => clipboard_panel::over(room.into(), clips, Message::Clips),
        None => room.into(),
    };
    status_bar::view_with_popup(body, bar, Message::DetailsToggled, popup)
}

fn live_rate(live: &Live) -> String {
    if live.reconnecting {
        return fl!("desktop-reconnecting-short");
    }
    if let Some(files) = live.files.status() {
        return files;
    }
    if let Some(note) = live.note.as_ref().and_then(Note::current) {
        return note.to_string();
    }
    if let Some(problem) = live.video.problem() {
        return problem.to_string();
    }
    match &live.meter.reading {
        Some(reading) => format!(
            "↓ {}/s · {} fps",
            meter::bytes(reading.received_per_second),
            reading.frames_per_second
        ),
        None => String::new(),
    }
}

fn details(live: &Live, host: &str, quality: remotething_core::Quality) -> Vec<(String, String)> {
    let mut lines = vec![
        (fl!("details-protocol"), "RDP".to_string()),
        (fl!("details-host"), host.to_string()),
        (fl!("details-address"), live.info.peer.to_string()),
        (fl!("details-security"), live.info.security.to_string()),
        (fl!("details-quality"), quality_choice::label(quality)),
        (fl!("details-codec"), live.info.codec.to_string()),
        (
            fl!("details-size"),
            format!("{} × {}", live.size.0, live.size.1),
        ),
    ];
    if let Some(path) = live.video.path() {
        lines.push((fl!("details-recording"), path.display().to_string()));
    }
    if let Some(reading) = &live.meter.reading {
        lines.push((
            fl!("details-rate"),
            format!("{}/s", meter::bytes(reading.received_per_second)),
        ));
        lines.push((fl!("details-total"), meter::bytes(reading.totals.received)));
        lines.push((fl!("details-frames"), reading.frames_per_second.to_string()));
        lines.push((fl!("details-uptime"), meter::clock(reading.uptime)));
    }
    lines
}

/// The picture, scaled to fit. Pointer positions are mapped back to the remote desktop.
fn desktop(live: &Live) -> Element<'_, Message> {
    let picture = live.picture.clone();
    let remote = live.size;
    let look = live.cursor.clone();
    let (pointer, over) = (live.pointer, live.over);
    let interaction = if look.hides_local() {
        mouse::Interaction::Hidden
    } else {
        mouse::Interaction::None
    };
    responsive(move |area| {
        let desktop = mouse_area(picture::view(&picture))
            .on_move(move |point| {
                let (x, y) = remote_position(area, remote, point);
                Message::Moved(x, y)
            })
            .on_press(Message::Button(Button::Left, true))
            .on_release(Message::Button(Button::Left, false))
            .on_right_press(Message::Button(Button::Right, true))
            .on_right_release(Message::Button(Button::Right, false))
            .on_middle_press(Message::Button(Button::Middle, true))
            .on_middle_release(Message::Button(Button::Middle, false))
            .on_scroll(|delta| Message::Wheel(wheel_units(delta)))
            .on_enter(Message::PointerOver(true))
            .on_exit(Message::PointerOver(false))
            .interaction(interaction);
        desktop_cursor::with_pointer(desktop.into(), &look, pointer, over, area, remote)
    })
    .into()
}

/// Where a point of the view is on the remote desktop, when the picture is
/// scaled to fit the view and centred. Points outside the picture snap to its edge.
pub(crate) fn remote_position(view: Size, remote: (u32, u32), point: Point) -> (u16, u16) {
    let (width, height) = (remote.0.max(1) as f32, remote.1.max(1) as f32);
    let scale = (view.width / width).min(view.height / height);
    if scale <= 0.0 {
        return (0, 0);
    }
    let left = (view.width - width * scale) / 2.0;
    let top = (view.height - height * scale) / 2.0;
    let x = ((point.x - left) / scale).clamp(0.0, width - 1.0);
    let y = ((point.y - top) / scale).clamp(0.0, height - 1.0);
    (x as u16, y as u16)
}

/// One notch of a wheel is 120 units, like on Windows.
pub(crate) fn wheel_units(delta: mouse::ScrollDelta) -> i16 {
    match delta {
        mouse::ScrollDelta::Lines { y, .. } => (y * 120.0) as i16,
        // Touchpads report pixels; a few pixels per notch feels about right.
        mouse::ScrollDelta::Pixels { y, .. } => (y * 3.0) as i16,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_that_fills_the_view_maps_one_to_one() {
        let at = remote_position(
            Size::new(1280.0, 800.0),
            (1280, 800),
            Point::new(100.0, 50.0),
        );

        assert_eq!(at, (100, 50));
    }

    #[test]
    fn a_larger_view_scales_and_centres_the_picture() {
        // 2x wide view with the same shape: scale 2, no bars.
        let scaled = remote_position(
            Size::new(2560.0, 1600.0),
            (1280, 800),
            Point::new(200.0, 100.0),
        );
        // A square view leaves bars above and below a 2:1 picture.
        let barred = remote_position(
            Size::new(1000.0, 1000.0),
            (1000, 500),
            Point::new(10.0, 250.0),
        );

        assert_eq!(scaled, (100, 50));
        assert_eq!(barred, (10, 0));
    }

    #[test]
    fn points_in_the_bars_snap_to_the_edge_of_the_picture() {
        let top = remote_position(
            Size::new(1000.0, 1000.0),
            (1000, 500),
            Point::new(500.0, 10.0),
        );
        let outside = remote_position(
            Size::new(1000.0, 1000.0),
            (1000, 500),
            Point::new(5000.0, 5000.0),
        );

        assert_eq!(top, (500, 0));
        assert_eq!(outside, (999, 499));
    }

    #[test]
    fn a_wheel_notch_is_120_units() {
        let notch = mouse::ScrollDelta::Lines { x: 0.0, y: 1.0 };
        let down = mouse::ScrollDelta::Lines { x: 0.0, y: -2.0 };

        assert_eq!(wheel_units(notch), 120);
        assert_eq!(wheel_units(down), -240);
    }
}
