#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Bridge copies (0.1.12 rename): a 0.1.11 install only takes update files
named Mintaka-* / nectarlink_* / nectarlink-*, the new one only
Zorya-* / zorya_*. release-files.sh must publish both names, summed."""

import hashlib
import os
import subprocess
import tarfile
import tempfile
import unittest

SCRIPT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "release-files.sh")
V = "0.1.12"
NEW = [
    f"Zorya-{V}-x64-setup.exe",
    f"Zorya-{V}-arm64-setup.exe",
    f"Zorya-{V}-android.apk",
    f"Zorya-{V}-x86_64.AppImage",
    f"Zorya-{V}-x86_64.AppImage.zsync",
    f"zorya_{V}_amd64.deb",
    f"zorya-{V}-1.x86_64.rpm",
    f"Zorya-{V}-linux-x86_64.tar.gz",
    f"Zorya-{V}-universal.dmg",
    "install.sh",
]
BRIDGE = [
    f"Mintaka-{V}-x64-setup.exe",
    f"Mintaka-{V}-arm64-setup.exe",
    f"Mintaka-{V}-android.apk",
    f"Mintaka-{V}-x86_64.AppImage",
    f"nectarlink_{V}_amd64.deb",
    f"nectarlink-{V}-1.x86_64.rpm",
    f"Mintaka-{V}-linux-x86_64.tar.gz",
]


def old_takes(name, suffix):
    return name.endswith(suffix) and name.startswith(
        ("Mintaka-", "nectarlink_", "nectarlink-")
    )


def new_takes(name, suffix):
    return name.endswith(suffix) and name.startswith(("Zorya-", "zorya_", "zorya-"))


class BridgeCopies(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp()
        for name in NEW:
            path = os.path.join(self.dir, name)
            if name.endswith(".tar.gz"):
                top = name[: -len(".tar.gz")]
                inner = os.path.join(self.dir, top)
                os.makedirs(inner)
                with open(os.path.join(inner, "install.sh"), "w") as f:
                    f.write("#!/bin/sh\n")
                with tarfile.open(path, "w:gz") as tar:
                    tar.add(inner, arcname=top)
                subprocess.run(["rm", "-rf", inner], check=True)
            else:
                with open(path, "wb") as f:
                    f.write(name.encode())

    def run_sum(self):
        subprocess.run(
            ["bash", SCRIPT, "sum", self.dir], check=True, capture_output=True
        )

    def test_both_names_published_and_summed(self):
        self.run_sum()
        present = set(os.listdir(self.dir))
        for name in NEW + BRIDGE:
            self.assertIn(name, present)
        # No bridge copy for files with no self-update path.
        self.assertNotIn(f"Mintaka-{V}-x86_64.AppImage.zsync", present)
        self.assertNotIn(f"Mintaka-{V}-universal.dmg", present)
        with open(os.path.join(self.dir, "SHA256SUMS.txt")) as f:
            sums = dict(line.split()[::-1] for line in f if line.strip())
        for name in NEW + BRIDGE:
            if name == "install.sh":
                continue
            with open(os.path.join(self.dir, name), "rb") as f:
                self.assertEqual(sums[name], hashlib.sha256(f.read()).hexdigest())

    def test_each_client_picks_its_own_name(self):
        self.run_sum()
        files = sorted(os.listdir(self.dir))
        for suffix in ("-x64-setup.exe", "-arm64-setup.exe", "-android.apk",
                       "-x86_64.AppImage", "_amd64.deb", ".x86_64.rpm",
                       "-linux-x86_64.tar.gz"):
            old = [f for f in files if old_takes(f, suffix)]
            new = [f for f in files if new_takes(f, suffix)]
            self.assertEqual(len(old), 1, (suffix, old))
            self.assertEqual(len(new), 1, (suffix, new))

    def test_tarball_bridge_renames_top_folder(self):
        self.run_sum()
        with tarfile.open(
            os.path.join(self.dir, f"Mintaka-{V}-linux-x86_64.tar.gz")
        ) as tar:
            self.assertIn(f"Mintaka-{V}-linux-x86_64/install.sh", tar.getnames())
            self.assertFalse(any(n.startswith("Zorya-") for n in tar.getnames()))

    def test_idempotent(self):
        self.run_sum()
        self.run_sum()
        self.assertEqual(
            sorted(os.listdir(self.dir)),
            sorted(NEW + BRIDGE + ["SHA256SUMS.txt"]),
        )


if __name__ == "__main__":
    unittest.main()
