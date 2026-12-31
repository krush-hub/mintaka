// SPDX-License-Identifier: GPL-3.0-or-later
//! `DeckController`: QML bridge for the PC-owned Deck editor and live preview.

#![allow(clippy::too_many_arguments)]

use crate::i18n::tr;
use std::pin::Pin;

use cxx_qt::Threading;
use cxx_qt_lib::{QString, QUrl};
use serde::Serialize;
use zorya_core::{DeckAction, KeyMod, deck_kinds};

use super::prefs::qobject;
use crate::{bridge::app::show_message, deck, state::Changes};

#[derive(Default)]
pub struct DeckControllerRust {
    pub(super) pages_json: QString,
    pub(super) panel_json: QString,
    pub(super) camera_json: QString,
    pub(super) camera_features_json: QString,
    pub(super) volume: i32,
    pub(super) muted: bool,
    pub(super) mic_state: i32,
    pub(super) playing: bool,
}

#[derive(Serialize)]
struct UiTile {
    id: String,
    label: String,
    icon: String,
    color: String,
    kind: String,
    param: String,
    ctrl: bool,
    alt: bool,
    shift: bool,
    win: bool,
    status: String,
    subtitle: String,
    /// A toggle tile that's on (#640).
    on: bool,
    /// The ID of the picture shown instead of the icon, or "" (#490).
    image: String,
    /// A `file:` URL for that picture, or "" when there's none on disk.
    #[serde(rename = "imageUrl")]
    image_url: String,
}

#[derive(Serialize)]
struct UiPage {
    id: String,
    name: String,
    tiles: Vec<UiTile>,
}

fn action_fields(action: &DeckAction) -> (String, bool, bool, bool, bool, String) {
    match action {
        DeckAction::MediaPlayPause => (String::new(), false, false, false, false, tr!("Deck", "Media key")),
        DeckAction::MediaNext => (String::new(), false, false, false, false, tr!("Deck", "Media key")),
        DeckAction::MediaPrevious => (String::new(), false, false, false, false, tr!("Deck", "Media key")),
        DeckAction::VolumeUp => (String::new(), false, false, false, false, "+2%".into()),
        DeckAction::VolumeDown => (String::new(), false, false, false, false, "−2%".into()),
        DeckAction::VolumeMute => (String::new(), false, false, false, false, "Speaker".into()),
        DeckAction::MicMute => (String::new(), false, false, false, false, "Microphone".into()),
        DeckAction::LockPc => (String::new(), false, false, false, false, "Win + L".into()),
        DeckAction::ShowDesktop => (String::new(), false, false, false, false, "Win + D".into()),
        DeckAction::SwitchWindow => (String::new(), false, false, false, false, tr!("Deck", "Alt + Tab")),
        DeckAction::Screenshot => (String::new(), false, false, false, false, "Win + Shift + S".into()),
        DeckAction::ZoomIn | DeckAction::ZoomOut | DeckAction::MagnifierOff => {
            (String::new(), false, false, false, false, tr!("Deck", "Screen magnifier"))
        }
        DeckAction::Shortcut { key, mods } => {
            let ctrl = mods.contains(&KeyMod::Ctrl);
            let alt = mods.contains(&KeyMod::Alt);
            let shift = mods.contains(&KeyMod::Shift);
            let win = mods.contains(&KeyMod::Win);
            let mut parts = Vec::new();
            if ctrl {
                parts.push("Ctrl".to_owned());
            }
            if alt {
                parts.push("Alt".to_owned());
            }
            if shift {
                parts.push("Shift".to_owned());
            }
            if win {
                parts.push("Win".to_owned());
            }
            parts.push(key.to_ascii_uppercase());
            (key.clone(), ctrl, alt, shift, win, parts.join(" + "))
        }
        DeckAction::OpenUrl { url } => (url.clone(), false, false, false, false, url.clone()),
        DeckAction::TypeText { text } => {
            let preview: String = text.chars().take(28).collect();
            (text.clone(), false, false, false, false, format!("\"{preview}\""))
        }
        DeckAction::LaunchApp { path } => {
            let file_name =
                std::path::Path::new(path).file_name().and_then(|s| s.to_str()).unwrap_or(path).to_owned();
            (path.clone(), false, false, false, false, file_name)
        }
        DeckAction::RunCommand { command } => {
            let preview: String = command.chars().take(28).collect();
            (command.clone(), false, false, false, false, format!("cmd · {preview}"))
        }
        DeckAction::RestartPc => {
            (String::new(), false, false, false, false, tr!("Deck", "Asks on the phone first"))
        }
        DeckAction::ShutDownPc => {
            (String::new(), false, false, false, false, tr!("Deck", "Asks on the phone first"))
        }
        DeckAction::Macro { steps } => {
            // The steps as the editor edits them, in the param field.
            let editor: Vec<deck::EditorStep> =
                steps.iter().map(|s| editor_step(&s.action, s.delay_ms)).collect();
            let json = serde_json::to_string(&editor).unwrap_or_else(|_| "[]".into());
            let count =
                if steps.len() == 1 { tr!("Deck", "1 step") } else { tr!("Deck", "%1 steps", steps.len()) };
            (json, false, false, false, false, count)
        }
        DeckAction::Toggle { on, off } => {
            // On then off, as the editor edits them (#640).
            let editor = [editor_step(on, 0), editor_step(off, 0)];
            let json = serde_json::to_string(&editor).unwrap_or_else(|_| "[]".into());
            (json, false, false, false, false, tr!("Deck", "On / off"))
        }
    }
}

/// An action as one entry of the editor's list (a macro step, a toggle's side).
fn editor_step(action: &DeckAction, delay: u32) -> deck::EditorStep {
    let (param, ctrl, alt, shift, win, _) = action_fields(action);
    deck::EditorStep { kind: action.kind().into(), param, ctrl, alt, shift, win, delay }
}

impl cxx_qt::Initialize for qobject::DeckController {
    fn initialize(mut self: Pin<&mut Self>) {
        self.as_mut().refresh();
        super::subscribe(self.qt_thread(), Changes::DECK, Self::refresh);
    }
}

impl qobject::DeckController {
    fn refresh(mut self: Pin<&mut Self>) {
        let cfg = deck::config();
        let st = deck::state();
        let ui_pages: Vec<UiPage> = cfg
            .pages
            .iter()
            .map(|p| UiPage {
                id: p.id.clone(),
                name: p.name.clone(),
                tiles: p
                    .tiles
                    .iter()
                    .map(|t| {
                        let kind = t.action.kind().to_owned();
                        let (param, ctrl, alt, shift, win, raw_subtitle) = action_fields(&t.action);
                        let subtitle = if raw_subtitle.eq_ignore_ascii_case(t.label.trim()) {
                            String::new()
                        } else {
                            raw_subtitle
                        };
                        let on = st.is_on(&t.id);
                        let status = if kind == deck_kinds::TOGGLE {
                            if on { tr!("Deck", "On") } else { tr!("Deck", "Off") }
                        } else {
                            st.tile_status(&kind).unwrap_or_default()
                        };
                        UiTile {
                            id: t.id.clone(),
                            label: t.label.clone(),
                            icon: t.icon.clone(),
                            color: t.color.clone(),
                            kind,
                            param,
                            ctrl,
                            alt,
                            shift,
                            win,
                            status,
                            subtitle,
                            on,
                            image: t.image.clone().unwrap_or_default(),
                            image_url: t.image.as_deref().map(deck::image_url).unwrap_or_default(),
                        }
                    })
                    .collect(),
            })
            .collect();
        let json = serde_json::to_string(&ui_pages).unwrap_or_else(|_| "[]".into());
        self.as_mut().set_pages_json(QString::from(&json));
        let panel = cfg.panel.clone();
        let panel_json = serde_json::json!({
            "panelPage": panel.panel_page,
            "processesPage": panel.processes_page,
            "buttonsPage": panel.buttons_page,
            "clock": panel.clock,
            "media": panel.media,
            "cpuCard": panel.cpu_card,
            "gpuCard": panel.gpu_card,
            "ramCard": panel.ram_card,
            "pingCard": panel.ping_card,
            "alwaysFullscreen": panel.always_fullscreen,
            "cardOrder": panel.card_order.iter().map(|card| match card {
                0 => "cpu",
                1 => "gpu",
                2 => "ram",
                _ => "ping",
            }).collect::<Vec<_>>(),
            "theme": panel.theme,
            "cardColumns": panel.card_columns,
            "cameraPage": panel.camera_page,
            "cameraThumbnail": panel.camera_thumbnail,
            "cameraThumbnailX": panel.camera_thumbnail_x,
            "cameraThumbnailY": panel.camera_thumbnail_y,
            "panelWidgets": panel.panel_widgets.iter().map(|w| serde_json::json!({
                "id": w.id, "x": w.x, "y": w.y, "width": w.width, "height": w.height,
            })).collect::<Vec<_>>(),
        })
        .to_string();
        self.as_mut().set_panel_json(QString::from(&panel_json));
        // The camera as the Deck page may see it: its host and whether a
        // key is saved, never the key itself.
        let camera = deck::camera_config();
        let camera_json = serde_json::json!({
            "host": camera.host,
            "configured": camera.is_configured(),
            "hasKey": !camera.access_key.is_empty(),
        })
        .to_string();
        self.as_mut().set_camera_json(QString::from(&camera_json));
        // Features, live status, event history and recordings for the
        // Camera section: toggles and file URLs only, never a key.
        let features_json = serde_json::json!({
            "features": serde_json::to_value(crate::camera_features::features())
                .unwrap_or_else(|_| serde_json::json!({})),
            "status": crate::camera_features::status_json(),
            "events": crate::camera_features::events_json(30),
            "recordings": crate::camera_features::recordings_json(30),
            "second": crate::camera_features::second_camera_json(),
        })
        .to_string();
        self.as_mut().set_camera_features_json(QString::from(&features_json));
        self.as_mut().set_volume(i32::from(st.volume));
        self.as_mut().set_muted(st.muted);
        self.as_mut().set_mic_state(match st.mic_muted {
            None => -1,
            Some(false) => 0,
            Some(true) => 1,
        });
        self.as_mut().set_playing(st.playing);
    }

    pub fn default_label_for(&self, kind: &QString) -> QString {
        QString::from(deck_kinds::default_label(&String::from(kind)))
    }

    pub fn default_icon_for(&self, kind: &QString) -> QString {
        QString::from(deck_kinds::default_icon(&String::from(kind)))
    }

    pub fn default_color_for(&self, kind: &QString) -> QString {
        QString::from(deck_kinds::default_color(&String::from(kind)))
    }

    pub fn add_page(self: Pin<&mut Self>, name: &QString) -> QString {
        let id = deck::add_page(&String::from(name));
        self.refresh();
        QString::from(&id)
    }

    pub fn rename_page(self: Pin<&mut Self>, page_id: &QString, name: &QString) {
        deck::rename_page(&String::from(page_id), &String::from(name));
        self.refresh();
    }

    pub fn remove_page(self: Pin<&mut Self>, page_id: &QString) {
        deck::remove_page(&String::from(page_id));
        self.refresh();
    }

    pub fn reset_default(self: Pin<&mut Self>) {
        deck::reset_default();
        self.refresh();
    }

    pub fn move_tile(self: Pin<&mut Self>, page_id: &QString, from_index: i32, to_index: i32) {
        if let (Ok(from), Ok(to)) = (usize::try_from(from_index), usize::try_from(to_index)) {
            deck::move_tile(&String::from(page_id), from, to);
            self.refresh();
        }
    }

    pub fn remove_tile(self: Pin<&mut Self>, page_id: &QString, tile_id: &QString) {
        deck::remove_tile(&String::from(page_id), &String::from(tile_id));
        self.refresh();
    }

    #[allow(clippy::too_many_arguments)]
    pub fn save_tile(
        self: Pin<&mut Self>,
        page_id: &QString,
        tile_id: &QString,
        label: &QString,
        icon: &QString,
        color: &QString,
        kind: &QString,
        param: &QString,
        ctrl: bool,
        alt: bool,
        shift: bool,
        win_mod: bool,
        image: &QString,
    ) -> QString {
        let action =
            match deck::build_action(&String::from(kind), &String::from(param), ctrl, alt, shift, win_mod) {
                Ok(a) => a,
                Err(e) => return QString::from(&e),
            };
        match deck::save_tile(
            &String::from(page_id),
            &String::from(tile_id),
            &String::from(label),
            &String::from(icon),
            &String::from(color),
            action,
            Some(String::from(image).as_str()),
        ) {
            Ok(_) => {
                self.refresh();
                QString::from("")
            }
            Err(e) => QString::from(&e),
        }
    }

    pub fn test_tile(self: Pin<&mut Self>, tile_id: &QString) {
        let id = String::from(tile_id);
        // Off the GUI thread, as a phone's tap runs it: some actions wait on
        // Windows (Lock PC checks the lock took, up to a few seconds), and the
        // window mustn't freeze meanwhile. The message is queued back to Qt.
        let spawned = std::thread::Builder::new().name("deck-test".into()).spawn(move || {
            if let Err(e) = deck::execute_tile(&id) {
                show_message(e);
            }
        });
        if let Err(e) = spawned {
            show_message(e.to_string());
        }
    }

    pub fn url_to_local_path(&self, url: &QString) -> QString {
        let raw = QUrl::from(url)
            .to_local_file()
            .map(|p| String::from(&p))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| String::from(url));
        QString::from(raw.trim())
    }

    /// One panel choice (`panelPage`, `cpuCard`, …) from the Deck page:
    /// saved on this PC and sent to phones in `deck.layout`.
    pub fn set_panel_option(self: Pin<&mut Self>, key: &QString, on: bool) {
        deck::set_panel_option(&String::from(key), on);
        self.refresh();
    }

    /// The preview's card order, as a JSON array of card keys
    /// (`["ping","cpu","gpu","ram"]`): saved and sent to phones.
    pub fn set_panel_card_order(self: Pin<&mut Self>, order_json: &QString) {
        let keys: Vec<String> = serde_json::from_str(&String::from(order_json)).unwrap_or_default();
        deck::set_panel_card_order(&keys);
        self.refresh();
    }

    /// The preview's panel theme: saved and sent to phones.
    pub fn set_panel_theme(self: Pin<&mut Self>, theme: i32) {
        if let Ok(theme) = u8::try_from(theme) {
            deck::set_panel_theme(theme);
            self.refresh();
        }
    }

    /// The preview's card columns (2 or 4), from dragging a card up or
    /// down: saved and sent to phones.
    pub fn set_panel_card_columns(self: Pin<&mut Self>, columns: i32) {
        if let Ok(columns) = u8::try_from(columns) {
            deck::set_panel_card_columns(columns);
            self.refresh();
        }
    }

    /// The preview's free widget layout, as a JSON array of
    /// `{id,x,y,width,height}` in permille: saved and sent to phones.
    pub fn set_panel_widgets(self: Pin<&mut Self>, widgets_json: &QString) {
        #[derive(serde::Deserialize)]
        struct Widget {
            id: u8,
            x: u16,
            y: u16,
            width: u16,
            height: u16,
        }
        let widgets: Vec<Widget> = serde_json::from_str(&String::from(widgets_json)).unwrap_or_default();
        deck::set_panel_widgets(
            widgets
                .into_iter()
                .map(|w| zorya_core::PanelWidgetLayout {
                    id: w.id,
                    x: w.x,
                    y: w.y,
                    width: w.width,
                    height: w.height,
                })
                .collect(),
        );
        self.refresh();
    }

    /// The camera-thumbnail center, in permille of the panel's inner
    /// width/height: saved and sent to phones.
    pub fn set_panel_camera_thumbnail_position(self: Pin<&mut Self>, x: i32, y: i32) {
        if let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y)) {
            deck::set_panel_camera_thumbnail_position(x, y);
            self.refresh();
        }
    }

    pub fn set_page_active(&self, active: bool) {
        deck::set_page_active(active);
    }

    /// Saves the Mibo camera's host and access key on this PC only. An
    /// empty key keeps the saved one. Returns "" or what is wrong, in
    /// words for the Deck page.
    pub fn save_camera(self: Pin<&mut Self>, host: &QString, access_key: &QString) -> QString {
        match deck::save_camera(&String::from(host), &String::from(access_key)) {
            Ok(()) => {
                self.refresh();
                QString::from("")
            }
            Err(error) => QString::from(&camera_error_text(&error)),
        }
    }

    /// Forgets the camera and turns its panel surfaces off.
    pub fn clear_camera(self: Pin<&mut Self>) {
        deck::clear_camera();
        self.refresh();
    }

    /// Probes the live stream now, off the UI thread; `camera_tested`
    /// follows with whether the camera answered, a message for the page,
    /// and a preview picture as a data URL when one came back.
    pub fn test_camera(self: Pin<&mut Self>) {
        let qt = self.qt_thread();
        let work = move || {
            let (ok, message, picture) = match deck::test_camera() {
                Ok(Some(jpeg)) => {
                    let message =
                        tr!("Deck", "Live camera answered. Preview: a %1 KB picture.", jpeg.len() / 1024);
                    let picture = format!("data:image/jpeg;base64,{}", data_encoding::BASE64.encode(&jpeg));
                    (true, message, picture)
                }
                Ok(None) => (
                    true,
                    tr!(
                        "Deck",
                        "Live camera answered. No preview picture from this camera, but the live stream works."
                    ),
                    String::new(),
                ),
                Err(error) => (false, camera_error_text(&error), String::new()),
            };
            let _ = qt.queue(move |object| {
                object.camera_tested(ok, QString::from(&message), QString::from(&picture))
            });
        };
        if let Err(e) = std::thread::Builder::new().name("deck-camera-test".into()).spawn(work) {
            tracing::warn!(error = %e, "couldn't start testing the camera");
        }
    }

    /// Makes the picture file at `url` a tile picture, off the UI thread;
    /// `image_chosen` tells the editor its ID and URL, or what went wrong.
    pub fn choose_image(self: Pin<&mut Self>, url: &QString) {
        let file = std::path::PathBuf::from(String::from(&self.url_to_local_path(url)));
        let qt = self.qt_thread();
        let work = move || {
            let (id, url, error) = match deck::add_image(&file) {
                Ok(id) => {
                    let url = deck::image_url(&id);
                    (id, url, String::new())
                }
                Err(e) => (String::new(), String::new(), e),
            };
            let _ = qt.queue(move |object| {
                object.image_chosen(QString::from(&id), QString::from(&url), QString::from(&error))
            });
        };
        if let Err(e) = std::thread::Builder::new().name("deck-picture".into()).spawn(work) {
            tracing::warn!(error = %e, "couldn't start preparing a deck picture");
        }
    }

    /// A `file:` URL for the tile picture `id`, or "" when it's not on disk.
    pub fn image_url(&self, id: &QString) -> QString {
        QString::from(&deck::image_url(&String::from(id)))
    }

    /// One camera feature toggle from the Deck page. Jumping to the
    /// camera on motion needs the phone's camera page to exist, so
    /// turning it on brings that page with it (like the thumbnail does).
    pub fn set_camera_feature(self: Pin<&mut Self>, key: &QString, on: bool) {
        let key = String::from(key);
        crate::camera_features::set_feature(&key, on);
        if on && key == "jumpToCamera" {
            deck::set_panel_option("cameraPage", true);
        }
        // Listening starts/stops with its toggle; talking is press-and-hold
        // in the page, so turning the feature off ends any talk at once.
        if key == "listenAudio" {
            crate::camera_features::set_listen(on);
        }
        if key == "talkAudio" && !on {
            crate::camera_features::set_talk(false);
        }
        self.refresh();
    }

    pub fn set_camera_retention_days(self: Pin<&mut Self>, days: i32) {
        if let Ok(days) = u32::try_from(days) {
            crate::camera_features::set_retention_days(days);
        }
        self.refresh();
    }

    pub fn set_camera_zone(self: Pin<&mut Self>, x: i32, y: i32, width: i32, height: i32) {
        let clamp = |v: i32| u16::try_from(v.clamp(0, 1000)).unwrap_or(0);
        crate::camera_features::set_zone(clamp(x), clamp(y), clamp(width), clamp(height));
        self.refresh();
    }

    pub fn set_camera_night_mode(self: Pin<&mut Self>, mode: &QString) {
        crate::camera_features::set_night_mode(&String::from(mode));
        self.refresh();
    }

    pub fn set_camera_privacy_hours(self: Pin<&mut Self>, start: i32, end: i32) {
        let hour = |v: i32| u8::try_from(v).ok().filter(|h| *h < 24);
        crate::camera_features::set_privacy_hours(hour(start), hour(end));
        self.refresh();
    }

    pub fn save_second_camera(self: Pin<&mut Self>, host: &QString, access_key: &QString) -> QString {
        match crate::camera_features::save_second_camera(&String::from(host), &String::from(access_key)) {
            Ok(()) => {
                self.refresh();
                QString::from("")
            }
            Err(error) => QString::from(&camera_error_text(&error)),
        }
    }

    pub fn clear_second_camera(self: Pin<&mut Self>) {
        crate::camera_features::clear_second_camera();
        self.refresh();
    }

    pub fn set_active_camera(self: Pin<&mut Self>, which: i32) {
        if let Ok(which) = u8::try_from(which) {
            crate::camera_features::set_active_camera(which);
            // Streams follow the newly active camera.
            deck::camera_switched();
        }
        self.refresh();
    }

    /// Quick snapshot saved on this PC, off the UI thread;
    /// `camera_snapshot_done` follows with its `file:` URL or the problem.
    pub fn camera_snapshot(self: Pin<&mut Self>) {
        let qt = self.qt_thread();
        let work = move || {
            let (ok, url, error) = match crate::camera_features::take_snapshot() {
                Ok(url) => (true, url, String::new()),
                Err(e) => (false, String::new(), e),
            };
            let _ = qt.queue(move |object| {
                object.camera_snapshot_done(ok, QString::from(&url), QString::from(&error))
            });
        };
        if let Err(e) = std::thread::Builder::new().name("camera-snapshot".into()).spawn(work) {
            tracing::warn!(error = %e, "couldn't start the camera snapshot");
        }
    }

    pub fn set_camera_talk(self: Pin<&mut Self>, on: bool) {
        crate::camera_features::set_talk(on);
        self.refresh();
    }

    pub fn set_camera_listen(self: Pin<&mut Self>, on: bool) {
        crate::camera_features::set_listen(on);
        self.refresh();
    }

    pub fn open_camera_file(&self, url: &QString) {
        let url = String::from(url);
        if url.starts_with("file:") {
            let _ = crate::links::open_here(&url);
        }
    }
}

/// A camera failure in words for the Deck page: what happened and what
/// to check, without ever naming the access key.
fn camera_error_text(error: &crate::pc_camera::CameraError) -> String {
    use crate::pc_camera::CameraError;
    match error {
        CameraError::NotConfigured => {
            tr!("Deck", "Enter the camera's IP address and access key first.")
        }
        CameraError::InvalidHost => {
            tr!("Deck", "Enter the camera's IP address or host name, like 192.168.1.10.")
        }
        CameraError::HttpsNotSupported => tr!(
            "Deck",
            "Use the camera's IP address without https:// — the live stream uses your local network."
        ),
        CameraError::Resolve => {
            tr!("Deck", "That host name didn't resolve. Check the camera's IP address.")
        }
        CameraError::Connect => {
            tr!("Deck", "Couldn't connect to the camera. Check it's on and on the same network as this PC.")
        }
        CameraError::Timeout => tr!("Deck", "The camera took too long to answer."),
        CameraError::Io => tr!("Deck", "The connection to the camera broke."),
        CameraError::Unauthorized => {
            tr!(
                "Deck",
                "The camera refused the access key. Check the access key from the camera label in the Mibo app (it is case-sensitive, and it is not your account password)."
            )
        }
        CameraError::NotFound => {
            tr!(
                "Deck",
                "That address answered, but it has no live camera stream. Check the IP is the camera's."
            )
        }
        CameraError::HttpStatus(status) => {
            tr!("Deck", "The camera answered with an error (HTTP %1).", status)
        }
        CameraError::NotImage => {
            tr!("Deck", "That address didn't return a live camera stream. Check the IP is the camera's.")
        }
        CameraError::TooLarge => tr!(
            "Deck",
            "The camera's stream is too large for the phone. Lower the sub-stream resolution in the Mibo app."
        ),
        CameraError::UnsupportedAuth => {
            tr!("Deck", "The camera asks for a sign-in this app doesn't speak.")
        }
        CameraError::BadResponse => tr!("Deck", "The camera's answer couldn't be read."),
    }
}
