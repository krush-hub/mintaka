# SPDX-License-Identifier: GPL-3.0-or-later
"""Tests for preflight.py: python3 -m unittest discover -s .github/scripts"""

import importlib.util
import pathlib
import tempfile
import unittest

spec = importlib.util.spec_from_file_location(
    "preflight", pathlib.Path(__file__).with_name("preflight.py")
)
preflight = importlib.util.module_from_spec(spec)
spec.loader.exec_module(preflight)


class HandlerCollisions(unittest.TestCase):
    def test_on_name_beside_sibling_is_caught(self):
        # The setup window shipped dead twice exactly like this.
        problems = preflight.qml_handler_collisions(
            "SetupWindow.qml",
            'NativeWindow {\n'
            '    readonly property color brand: "#2FD8C8"\n'
            '    readonly property color onBrand: "#04211D"\n'
            "}\n",
        )
        self.assertEqual(len(problems), 1)
        self.assertIn("onBrand", problems[0])

    def test_on_name_without_sibling_is_fine(self):
        problems = preflight.qml_handler_collisions(
            "CameraWindow.qml",
            "Window {\n    property bool onTop: true\n}\n",
        )
        self.assertEqual(problems, [])

    def test_sibling_in_another_object_is_fine(self):
        problems = preflight.qml_handler_collisions(
            "Page.qml",
            "Item {\n"
            "    property color brand: 'teal'\n"
            "    Item { property color onBrand: 'dark' }\n"
            "}\n",
        )
        self.assertEqual(problems, [])

    def test_signal_sibling_is_caught(self):
        problems = preflight.qml_handler_collisions(
            "Page.qml",
            "Item {\n    signal saved\n    property bool onSaved: false\n}\n",
        )
        self.assertEqual(len(problems), 1)

    def test_strings_and_comments_do_not_count(self):
        problems = preflight.qml_handler_collisions(
            "Page.qml",
            "Item {\n"
            "    // property color brand\n"
            "    property string label: 'property color onBrand'\n"
            "}\n",
        )
        self.assertEqual(problems, [])


class OnDemandDialogs(unittest.TestCase):
    def test_dialog_in_a_column_without_fill_false_is_caught(self):
        problems = preflight.ondemand_dialog_problems(
            "HomePage.qml",
            "Item {\n    Column {\n        OnDemand {\n"
            "            FileDialog {}\n        }\n    }\n}\n",
        )
        self.assertEqual(len(problems), 1)

    def test_dialog_in_a_column_with_fill_false_is_fine(self):
        problems = preflight.ondemand_dialog_problems(
            "HomePage.qml",
            "Item {\n    Column {\n        OnDemand {\n"
            "            fill: false\n            FileDialog {}\n"
            "        }\n    }\n}\n",
        )
        self.assertEqual(problems, [])

    def test_dialog_at_the_page_root_is_fine(self):
        problems = preflight.ondemand_dialog_problems(
            "SettingsPage.qml",
            "Item {\n    OnDemand {\n        FolderDialog {}\n    }\n}\n",
        )
        self.assertEqual(problems, [])


class VersionSync(unittest.TestCase):
    def tree(self, lock_version):
        root = tempfile.mkdtemp()
        pathlib.Path(root, "Cargo.toml").write_text(
            '[workspace]\nmembers = ["core/app"]\n\n'
            '[workspace.package]\nversion = "0.1.9"\n\n'
            '[workspace.dependencies]\n'
            'app = { path = "core/app", version = "0.1.9" }\n'
        )
        pathlib.Path(root, "Cargo.lock").write_text(
            f'[[package]]\nname = "app"\nversion = "{lock_version}"\n'
        )
        member = pathlib.Path(root, "core/app")
        member.mkdir(parents=True)
        (member / "Cargo.toml").write_text(
            '[package]\nname = "app"\nversion.workspace = true\n'
        )
        properties = pathlib.Path(root, "android/app")
        properties.mkdir(parents=True)
        (properties / "version.properties").write_text(
            "versionName=0.1.9\nversionCode=109999\n"
        )
        pathlib.Path(root, "CHANGELOG.md").write_text("## 0.1.9 (unreleased)\n")
        return root

    def test_in_sync_is_quiet(self):
        self.assertEqual(preflight.version_problems(self.tree("0.1.9")), [])

    def test_stale_lock_is_caught(self):
        # 0.1.8's first build: version bumped, Cargo.lock left behind.
        problems = preflight.version_problems(self.tree("0.1.8"))
        self.assertEqual(len(problems), 1)
        self.assertIn("Cargo.lock", problems[0])


if __name__ == "__main__":
    unittest.main()
