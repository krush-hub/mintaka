// SPDX-License-Identifier: GPL-3.0-or-later
package app.zorya.services;

import app.zorya.services.ServiceStatus;

oneway interface IZoryaServiceCallback {
    void onClipboardChanged(String text, String html, boolean isSensitive);
    void onInputBlocked();
    void onStatusChanged(in ServiceStatus status);
}
