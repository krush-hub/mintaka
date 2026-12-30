// SPDX-License-Identifier: GPL-3.0-or-later
//! `SecurityCamera`: QML singleton for the security camera watched live
//! on this PC (the Home tile and its window). It exposes only whether a
//! camera is configured and where the window stands — never the camera's
//! address or access key, which stay in Rust (see
//! `crate::security_camera`).

use std::pin::Pin;

use cxx_qt::Threading;
use cxx_qt_lib::QString;

use crate::{camera_window::Place, security_camera, state::Changes};

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        /// A camera is configured in Deck > Camera.
        #[qproperty(bool, configured)]
        /// The live window is open (App.qml creates it from this).
        #[qproperty(bool, window_open, cxx_name = "windowOpen")]
        /// Pictures are being shown (the window's green dot).
        #[qproperty(bool, live)]
        /// "closed", "connecting", "live" or "ended".
        #[qproperty(QString, phase)]
        type SecurityCamera = super::SecurityCameraRust;
    }

    impl cxx_qt::Threading for SecurityCamera {}
    impl cxx_qt::Initialize for SecurityCamera {}

    unsafe extern "RustQt" {
        /// Opens the live window, starting the stream; open already,
        /// it's brought to the front (and a stream that ended for good
        /// is retried). `false` when no camera is configured: the
        /// caller goes to Deck > Camera instead.
        #[qinvokable]
        #[cxx_name = "openWindow"]
        fn open_window(self: Pin<&mut SecurityCamera>) -> bool;
        #[qinvokable]
        #[cxx_name = "closeWindow"]
        fn close_window(self: &SecurityCamera);
        /// The window can show pictures right now (not minimized).
        #[qinvokable]
        #[cxx_name = "setWatching"]
        fn set_watching(self: &SecurityCamera, on: bool);
        #[qinvokable]
        #[cxx_name = "windowPlace"]
        fn window_place(self: &SecurityCamera) -> QString;
        #[qinvokable]
        #[cxx_name = "saveWindowPlace"]
        fn save_window_place(self: &SecurityCamera, x: i32, y: i32, width: i32, height: i32, on_top: bool);
        /// The window was asked for while it's open.
        #[qsignal]
        #[cxx_name = "windowRaiseRequested"]
        fn window_raise_requested(self: Pin<&mut SecurityCamera>);
    }
}

#[derive(Default)]
pub struct SecurityCameraRust {
    configured: bool,
    window_open: bool,
    live: bool,
    phase: QString,
}

impl cxx_qt::Initialize for qobject::SecurityCamera {
    fn initialize(mut self: Pin<&mut Self>) {
        self.as_mut().refresh();
        // DECK too: saving or removing the camera there is what
        // `configured` reads, and an open window follows the edit.
        super::subscribe(self.qt_thread(), Changes::SECURITY_CAMERA | Changes::DECK, Self::refresh);
    }
}

impl qobject::SecurityCamera {
    fn refresh(mut self: Pin<&mut Self>) {
        security_camera::config_changed();
        let phase = security_camera::phase();
        self.as_mut().set_configured(security_camera::is_configured());
        self.as_mut().set_window_open(security_camera::is_open());
        self.as_mut().set_live(phase == security_camera::Phase::Live);
        self.as_mut().set_phase(QString::from(phase.as_str()));
    }

    pub fn open_window(mut self: Pin<&mut Self>) -> bool {
        let was_open = security_camera::is_open();
        let opened = security_camera::open();
        if opened && was_open {
            self.as_mut().window_raise_requested();
        }
        opened
    }

    pub fn close_window(&self) {
        security_camera::close();
    }

    pub fn set_watching(&self, on: bool) {
        security_camera::set_watching(on);
    }

    pub fn window_place(&self) -> QString {
        QString::from(&security_camera::place_json())
    }

    pub fn save_window_place(&self, x: i32, y: i32, width: i32, height: i32, on_top: bool) {
        security_camera::save_place(Place::new(x, y, width, height, on_top, 0));
    }
}
