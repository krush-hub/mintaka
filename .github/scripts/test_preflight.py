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


class UnknownInteractionHandlers(unittest.TestCase):
    # The Deck page shipped blank in 0.1.17 exactly like this:
    # hold-to-talk put onPressed on a Button that only had clicked.
    def test_handler_without_signal_is_caught(self):
        problems = preflight.qml_unknown_interaction_handlers(
            "DeckPage.qml",
            "Item {\n    Button {\n"
            "        onPressed: talk(true)\n"
            "        onReleased: talk(false)\n"
            "    }\n}\n",
            {"Button": {"clicked"}},
        )
        self.assertEqual(len(problems), 2)
        self.assertIn("onPressed", problems[0])

    def test_handler_with_signal_is_fine(self):
        problems = preflight.qml_unknown_interaction_handlers(
            "DeckPage.qml",
            "Item {\n    Button {\n"
            "        onPressed: talk(true)\n"
            "        onClicked: save()\n"
            "    }\n}\n",
            {"Button": {"clicked", "pressed"}},
        )
        self.assertEqual(problems, [])

    def test_qt_types_and_attached_handlers_are_left_alone(self):
        problems = preflight.qml_unknown_interaction_handlers(
            "Page.qml",
            "Item {\n"
            "    MouseArea { onPressed: go() }\n"
            "    Button { Keys.onPressed: go() }\n"
            "}\n",
            {"Button": {"clicked"}},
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


class LocaleParity(unittest.TestCase):
    def tree(self, german):
        root = tempfile.mkdtemp()
        res = pathlib.Path(root, "android/app/src/main/res")
        (res / "xml").mkdir(parents=True)
        (res / "xml/locales_config.xml").write_text(
            '<locale-config xmlns:android="http://schemas.android.com/apk/res/android">'
            '<locale android:name="en" /><locale android:name="de" />'
            "</locale-config>"
        )
        (res / "values").mkdir()
        (res / "values/strings.xml").write_text(
            "<resources>"
            '<string name="hello">Hello %1$s</string>'
            '<string name="brand" translatable="false">Zorya</string>'
            '<plurals name="days"><item quantity="other">%d days</item></plurals>'
            "</resources>"
        )
        (res / "values-de").mkdir()
        (res / "values-de/strings.xml").write_text(german)
        return root

    def test_fully_translated_is_quiet(self):
        problems = preflight.locale_problems(
            self.tree(
                "<resources>"
                '<string name="hello">Hallo %1$s</string>'
                '<plurals name="days"><item quantity="other">%d Tage</item></plurals>'
                "</resources>"
            )
        )
        self.assertEqual(problems, [])

    def test_missing_string_is_caught(self):
        # The Deck panel's 18 strings, translated into one language of
        # fifteen, found by LocalesTest 25 minutes into the Android job.
        problems = preflight.locale_problems(
            self.tree(
                "<resources>"
                '<plurals name="days"><item quantity="other">%d Tage</item></plurals>'
                "</resources>"
            )
        )
        self.assertEqual(len(problems), 1)
        self.assertIn("hello", problems[0])

    def test_blank_string_and_missing_plural_are_caught(self):
        problems = preflight.locale_problems(
            self.tree('<resources><string name="hello"> </string></resources>')
        )
        self.assertEqual(len(problems), 2)

    def test_format_argument_mismatch_is_caught(self):
        problems = preflight.locale_problems(
            self.tree(
                "<resources>"
                '<string name="hello">Hallo</string>'
                '<plurals name="days"><item quantity="other">%d Tage</item></plurals>'
                "</resources>"
            )
        )
        self.assertEqual(len(problems), 1)
        self.assertIn("format arguments", problems[0])

    def test_width_and_precision_arguments_are_seen(self):
        # %2$02d and %1$.1f are real strings (task_took_hm, the zoom
        # label); a regex that only allows %<n>$<letter> sees neither, so
        # a translation dropping one passed.
        self.assertEqual(
            preflight.format_arguments("Took %1$dh %2$02dm"),
            ({("1", "d"), ("2", "d")}, []),
        )
        self.assertEqual(
            preflight.format_arguments("Zoom %1$.1f×"), ({("1", "f")}, [])
        )
        self.assertEqual(preflight.format_arguments("%1$d%%"), ({("1", "d")}, []))

    def test_plural_argument_dropped_everywhere_is_caught(self):
        problems = preflight.locale_problems(
            self.tree(
                "<resources>"
                '<string name="hello">Hallo %1$s</string>'
                '<plurals name="days"><item quantity="other">Tage</item></plurals>'
                "</resources>"
            )
        )
        self.assertEqual(len(problems), 1)
        self.assertIn("days", problems[0])

    def test_plural_quantity_naming_the_number_is_fine(self):
        # Arabic's zero/one/two items drop the number; another quantity
        # still carries it, so the plural as a whole consumes it.
        problems = preflight.locale_problems(
            self.tree(
                "<resources>"
                '<string name="hello">Hallo %1$s</string>'
                '<plurals name="days">'
                '<item quantity="one">ein Tag</item>'
                '<item quantity="other">%d Tage</item>'
                "</plurals>"
                "</resources>"
            )
        )
        self.assertEqual(problems, [])

    def test_reused_positional_argument_is_fine(self):
        # Japanese reuses %1$s where English uses it once.
        problems = preflight.locale_problems(
            self.tree(
                "<resources>"
                '<string name="hello">%1$s, hallo %1$s</string>'
                '<plurals name="days"><item quantity="other">%d Tage</item></plurals>'
                "</resources>"
            )
        )
        self.assertEqual(problems, [])


if __name__ == "__main__":
    unittest.main()
