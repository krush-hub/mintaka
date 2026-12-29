// SPDX-License-Identifier: GPL-3.0-or-later
//
// main.swift — Entry point for ZoryaCamera.systemextension.

import CoreMediaIO
import Foundation

@main
enum ZoryaCameraMain {
    static func main() {
        autoreleasepool {
            let providerSource = ZoryaProviderSource(clientQueue: nil)
            CMIOExtensionProvider.startService(provider: providerSource.provider)
            CFRunLoopRun()
        }
    }
}
