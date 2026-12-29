// SPDX-License-Identifier: GPL-3.0-or-later
package app.zorya.services;

import android.os.ParcelFileDescriptor;
import app.zorya.services.IDisplaySession;
import app.zorya.services.IZoryaServiceCallback;
import app.zorya.services.PointerScreenInfo;
import app.zorya.services.ServiceStatus;

interface IZoryaService {
    int getApiVersion();
    ServiceStatus getStatus();
    void registerCallback(IZoryaServiceCallback callback);
    void unregisterCallback(IZoryaServiceCallback callback);
    boolean provisionAppPermissions(String targetPackage);

    boolean injectTouch(int displayId, int action, float x, float y);
    boolean injectScroll(int displayId, float x, float y, float dx, float dy);
    boolean injectKey(int displayId, int keyCode, int metaState);
    boolean injectText(int displayId, String text);
    boolean injectGamepad(int displayId, int buttons, int lx, int ly, int rx, int ry, int lt, int rt);

    PointerScreenInfo pointerStart(String edge, float y);
    boolean pointerMove(int dx, int dy, int buttons, int wheel);
    float[] pointerWhere();
    void pointerStop();

    IDisplaySession openScreenMirror(int width, int height, int dpi, int bitrate, int fps, String codec);
    IDisplaySession openAppDisplay(String pkg, int width, int height, int dpi, int bitrate, int fps, String codec);

    ParcelFileDescriptor openDeviceAudio();
    boolean isCallAudioSupported();
    ParcelFileDescriptor openCallAudio();

    boolean setScreenOff(boolean off);
    boolean wakeScreen();

    boolean setClipboard(String text, String html, boolean sensitive);
    boolean clearClipboard(String text);

    boolean expandNotifications();
    boolean setWifiEnabled(boolean enabled);
    boolean setBluetoothEnabled(boolean enabled);
    boolean setHotspotEnabled(boolean enabled);
    boolean setScreenBrightness(int brightness);
    boolean setMusicVolume(int index);
    boolean uninstallPackage(String pkg);
    boolean launchActivityFromBackground(String pkg, String activityClass);

    ParcelFileDescriptor openInputServerChannel();
}
