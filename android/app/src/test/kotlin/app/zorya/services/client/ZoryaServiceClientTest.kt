// SPDX-License-Identifier: GPL-3.0-or-later
package app.zorya.services.client

import app.zorya.services.ServiceStatus
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ZoryaServiceClientTest {
    @Test
    fun pinnedServiceCertificatesAreValidSha256Digests() {
        assertTrue(ZoryaServiceContract.TRUSTED_SERVICE_CERT_SHA256.isNotEmpty())
        for (digestHex in ZoryaServiceContract.TRUSTED_SERVICE_CERT_SHA256) {
            val bytes = ZoryaServiceClient.decodeSha256Hex(digestHex)
            assertNotNull("Expected valid 32-byte SHA-256 hex digest for $digestHex", bytes)
            assertEquals(32, bytes!!.size)
        }
    }

    @Test
    fun decodeSha256HexNormalizesCaseAndColonsAndRejectsInvalid() {
        val raw = "E055B7E6A622168DA36E7B9F730369C8F140E5BA87DF1E16F31FD754434EEA0D"
        val colons = "e0:55:b7:e6:a6:22:16:8d:a3:6e:7b:9f:73:03:69:c8:f1:40:e5:ba:87:df:1e:16:f3:1f:d7:54:43:4e:ea:0d"
        val decodedRaw = ZoryaServiceClient.decodeSha256Hex(raw)
        val decodedColons = ZoryaServiceClient.decodeSha256Hex(colons)
        assertNotNull(decodedRaw)
        assertArrayEquals(decodedRaw, decodedColons)
        assertNull(ZoryaServiceClient.decodeSha256Hex(""))
        assertNull(ZoryaServiceClient.decodeSha256Hex("abcd"))
        assertNull(ZoryaServiceClient.decodeSha256Hex("g".repeat(64)))
    }

    @Test
    fun matchesAnyDigestRequiresExactMatch() {
        val allowed = ZoryaServiceContract.TRUSTED_SERVICE_CERT_SHA256.mapNotNull(ZoryaServiceClient::decodeSha256Hex)
        val matching = ZoryaServiceClient.decodeSha256Hex("e055b7e6a622168da36e7b9f730369c8f140e5ba87df1e16f31fd754434eea0d")!!
        val bogus = ByteArray(32) { 0x42 }
        assertTrue(ZoryaServiceClient.matchesAnyDigest(matching, allowed))
        assertFalse(ZoryaServiceClient.matchesAnyDigest(bogus, allowed))
        assertFalse(ZoryaServiceClient.matchesAnyDigest(matching, emptyList()))
    }

    @Test
    fun uninstallPackageLimitsRejectZoryaAndMalformedPackages() {
        assertEquals("sn.zorya.services", ZoryaServiceContract.SERVICE_PACKAGE)
        assertEquals("sn.zorya.services.ACTION_BIND", ZoryaServiceContract.ACTION_BIND)
        assertEquals("sn.zorya.services.ACTION_SETTINGS", ZoryaServiceContract.ACTION_SETTINGS)
        assertTrue(ZoryaServiceContract.isAllowedUninstallPackage("com.example.app", "app.zorya"))
        assertTrue(ZoryaServiceContract.isAllowedUninstallPackage("org.Some_App.v2", "app.zorya"))
        assertFalse(ZoryaServiceContract.isAllowedUninstallPackage("app.zorya", "app.zorya"))
        assertFalse(ZoryaServiceContract.isAllowedUninstallPackage("app.zorya.dev", "app.zorya"))
        assertFalse(ZoryaServiceContract.isAllowedUninstallPackage("app.zorya.services", "app.zorya"))
        assertFalse(ZoryaServiceContract.isAllowedUninstallPackage("sn.zorya.services", "app.zorya"))
        assertFalse(ZoryaServiceContract.isAllowedUninstallPackage("sn.zorya.services.dev", "app.zorya"))
        assertFalse(ZoryaServiceContract.isAllowedUninstallPackage("com.custom.fork", "com.custom.fork"))
        assertFalse(ZoryaServiceContract.isAllowedUninstallPackage("com.example.app; reboot"))
        assertFalse(ZoryaServiceContract.isAllowedUninstallPackage("--user 0 com.example.app"))
        assertFalse(ZoryaServiceContract.isAllowedUninstallPackage("com"))
        assertFalse(ZoryaServiceContract.isAllowedUninstallPackage(""))
    }

    @Test
    fun backgroundLaunchAndProvisioningRestrictPackageAndActivity() {
        val allowed = setOf("app.zorya", "app.zorya.dev")
        val pcStart = ZoryaServiceContract.ALLOWED_BACKGROUND_ACTIVITY
        assertTrue(ZoryaServiceContract.isAllowedBackgroundLaunch("app.zorya", pcStart, allowed))
        assertTrue(ZoryaServiceContract.isAllowedBackgroundLaunch("app.zorya.dev", pcStart, allowed))
        assertFalse(ZoryaServiceContract.isAllowedBackgroundLaunch("app.zorya", "app.zorya.android.MainActivity", allowed))
        assertFalse(ZoryaServiceContract.isAllowedBackgroundLaunch("com.other.app", pcStart, allowed))
        assertFalse(ZoryaServiceContract.isAllowedBackgroundLaunch("app.zorya", "", allowed))

        assertTrue(ZoryaServiceContract.isAllowedProvisionPackage("app.zorya", allowed))
        assertFalse(ZoryaServiceContract.isAllowedProvisionPackage("com.other.app", allowed))
        assertFalse(ZoryaServiceContract.isAllowedProvisionPackage("invalid", allowed))
    }

    @Test
    fun displayPointerBrightnessAndShellCommandsEnforceHelperLimits() {
        assertTrue(ZoryaServiceContract.isAllowedBrightness(0))
        assertTrue(ZoryaServiceContract.isAllowedBrightness(255))
        assertFalse(ZoryaServiceContract.isAllowedBrightness(-1))
        assertFalse(ZoryaServiceContract.isAllowedBrightness(256))

        assertTrue(ZoryaServiceContract.isAllowedDisplayRequest(1080, 1920, 320, 8_000_000, 60, "h264"))
        assertFalse(ZoryaServiceContract.isAllowedDisplayRequest(8, 1920, 320, 8_000_000, 60, "h264"))
        assertFalse(ZoryaServiceContract.isAllowedDisplayRequest(1080, 1920, 50, 8_000_000, 60, "h264"))
        assertFalse(ZoryaServiceContract.isAllowedDisplayRequest(1080, 1920, 320, 0, 60, "h264"))
        assertFalse(ZoryaServiceContract.isAllowedDisplayRequest(1080, 1920, 320, 8_000_000, 60, "vp9"))

        assertTrue(ZoryaServiceContract.isAllowedPointerStart("left", 0.5f))
        assertTrue(ZoryaServiceContract.isAllowedPointerStart("right", 0.0f))
        assertFalse(ZoryaServiceContract.isAllowedPointerStart("top", 0.5f))
        assertFalse(ZoryaServiceContract.isAllowedPointerStart("left", Float.NaN))

        val allowed = setOf("app.zorya", "app.zorya.dev")
        assertTrue(ZoryaServiceContract.isAllowedShellCommand("svc wifi enable", allowed))
        assertTrue(ZoryaServiceContract.isAllowedShellCommand("settings put system screen_brightness 128", allowed))
        assertTrue(ZoryaServiceContract.isAllowedShellCommand("pm uninstall com.example.app", allowed))
        assertTrue(
            ZoryaServiceContract.isAllowedShellCommand(
                "am start -n app.zorya/${ZoryaServiceContract.ALLOWED_BACKGROUND_ACTIVITY}",
                allowed,
            ),
        )
        assertFalse(ZoryaServiceContract.isAllowedShellCommand("pm uninstall app.zorya", allowed))
        assertFalse(ZoryaServiceContract.isAllowedShellCommand("pm uninstall app.zorya.dev", allowed))
        assertFalse(ZoryaServiceContract.isAllowedShellCommand("am start -n app.zorya/.MainActivity", allowed))
        assertFalse(ZoryaServiceContract.isAllowedShellCommand("am start -n com.example/.MainActivity", allowed))
        assertFalse(ZoryaServiceContract.isAllowedShellCommand("reboot", allowed))
    }

    @Test
    fun apiVersionHandshakeRejectsUnknownAndMismatchedVersions() {
        assertTrue(ZoryaServiceContract.isSupportedApiVersion(ZoryaServiceContract.API_VERSION))
        assertFalse(ZoryaServiceContract.isSupportedApiVersion(0))
        assertFalse(ZoryaServiceContract.isSupportedApiVersion(-1))
        assertFalse(ZoryaServiceContract.isSupportedApiVersion(ZoryaServiceContract.API_VERSION + 1))

        fun status(version: Int, enabled: Boolean = true, authorized: Boolean = true) = ServiceStatus(
            apiVersion = version,
            serviceEnabled = enabled,
            callerAuthorized = authorized,
            privilegedApp = true,
            capabilities = 0L,
            callAudioSupported = false,
            uhidAvailable = true,
            virtualDeviceSupported = true,
        )

        assertNull(
            ZoryaServiceClient.handshakeRejectionReason(
                ZoryaServiceContract.API_VERSION,
                status(ZoryaServiceContract.API_VERSION),
            ),
        )
        assertNotNull(ZoryaServiceClient.handshakeRejectionReason(0, status(1)))
        assertNotNull(ZoryaServiceClient.handshakeRejectionReason(2, status(2)))
        assertNotNull(ZoryaServiceClient.handshakeRejectionReason(1, status(2)))
        assertNotNull(ZoryaServiceClient.handshakeRejectionReason(1, null))
        assertEquals(
            "service disabled",
            ZoryaServiceClient.handshakeRejectionReason(1, status(1, enabled = false)),
        )
        assertEquals(
            "caller not authorized",
            ZoryaServiceClient.handshakeRejectionReason(1, status(1, authorized = false)),
        )
    }
}
