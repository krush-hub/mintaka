#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Cheap checks that catch, in seconds and before any tag, the mistakes
that have already broken Zorya releases:

- the version drifting apart between Cargo.toml, Cargo.lock, the Android
  version.properties and CHANGELOG.md (a stale Cargo.lock fails every
  `--locked` build; 0.1.8's first build died exactly like that);
- a QML property named `on<Name>` beside a sibling property or signal
  `<name>`: QML reads it as that sibling's change handler, assigning it a
  value fails, and the whole component refuses to load (the setup window
  shipped dead twice this way, as `onAccent` and then `onBrand`);
- an interaction handler (`onPressed`, `onReleased`, …) on one of our
  own QML components that declares no such signal: QML refuses the
  whole component and the page loads blank (the Deck page shipped
  empty in 0.1.17 when hold-to-talk used `onPressed` on a Button that
  only had `clicked`);
- a file/folder dialog built through OnDemand without `fill: false`,
  which anchors it inside its parent Column and breaks the layout (the
  UI check caught this only after a 25-minute release build);
- an offered Android language missing strings the English file has
  (LocalesTest checks that, but only inside a 25-minute Android CI job;
  the Deck panel shipped 18 new strings translated into one of fifteen
  languages, 2026-12-28), or with different format arguments, which
  LocalesTest doesn't check at all and the phone would crash on;
- tab characters in workflow YAML, which YAML forbids.

    python3 .github/scripts/preflight.py [repo-root]

Exits 1 and prints one line per problem. No network, no compiler.
"""

import glob
import os
import re
import sys
import tomllib
import xml.etree.ElementTree as ET


def version_problems(root):
    problems = []
    with open(os.path.join(root, "Cargo.toml"), "rb") as f:
        manifest = tomllib.load(f)
    version = manifest["workspace"]["package"]["version"]

    for name, dep in manifest["workspace"].get("dependencies", {}).items():
        if isinstance(dep, dict) and "path" in dep and dep.get("version") != version:
            problems.append(
                f"Cargo.toml: workspace dependency {name} is {dep.get('version')}, "
                f"workspace version is {version} (run .github/scripts/set-version.sh)"
            )

    # Every workspace member that takes the workspace version must carry it
    # in Cargo.lock too, or `--locked` builds refuse to start.
    members = []
    for pattern in manifest["workspace"].get("members", []):
        members += sorted(glob.glob(os.path.join(root, pattern)))
    locked = {}
    lock_path = os.path.join(root, "Cargo.lock")
    if os.path.exists(lock_path):
        with open(lock_path, "rb") as f:
            for package in tomllib.load(f).get("package", []):
                locked.setdefault(package["name"], []).append(package["version"])
    for member in members:
        member_manifest = os.path.join(member, "Cargo.toml")
        if not os.path.exists(member_manifest):
            continue
        with open(member_manifest, "rb") as f:
            package = tomllib.load(f).get("package", {})
        package_version = package.get("version")
        if not (isinstance(package_version, dict) and package_version.get("workspace")):
            continue
        name = package["name"]
        if version not in locked.get(name, []):
            problems.append(
                f"Cargo.lock: {name} is {locked.get(name, 'missing')}, workspace "
                f"version is {version}; `--locked` builds will fail "
                f"(run .github/scripts/set-version.sh {version})"
            )

    properties_path = os.path.join(root, "android/app/version.properties")
    if os.path.exists(properties_path):
        properties = {}
        with open(properties_path, encoding="utf-8") as f:
            for line in f:
                if "=" in line and not line.startswith("#"):
                    key, value = line.strip().split("=", 1)
                    properties[key] = value
        if properties.get("versionName") != version:
            problems.append(
                f"android/app/version.properties: versionName is "
                f"{properties.get('versionName')}, workspace version is {version}"
            )
        plain = version.split("+")[0]
        base, _, nightly = plain.partition("-nightly.")
        major, minor, patch = (int(part) for part in base.split("."))
        build = int(nightly) if nightly else 999
        code = major * 10_000_000 + minor * 100_000 + patch * 1_000 + build
        if properties.get("versionCode") != str(code):
            problems.append(
                f"android/app/version.properties: versionCode is "
                f"{properties.get('versionCode')}, {version} gives {code}"
            )

    changelog_path = os.path.join(root, "CHANGELOG.md")
    if "-" not in version and os.path.exists(changelog_path):
        with open(changelog_path, encoding="utf-8") as f:
            if not re.search(rf"^## {re.escape(version)}\b", f.read(), re.MULTILINE):
                problems.append(
                    f"CHANGELOG.md: no '## {version}' section; the release "
                    f"notes would fall back to generated ones"
                )
    return problems


def strip_qml_noise(text):
    """Blank out strings and comments, keeping newlines so lines still count."""
    out = []
    i, n = 0, len(text)
    while i < n:
        pair = text[i : i + 2]
        if pair == "//":
            end = text.find("\n", i)
            end = n if end == -1 else end
            out.append(" " * (end - i))
            i = end
        elif pair == "/*":
            end = text.find("*/", i + 2)
            end = n if end == -1 else end + 2
            out.append("".join(c if c == "\n" else " " for c in text[i:end]))
            i = end
        elif text[i] in "\"'`":
            quote = text[i]
            j = i + 1
            while j < n:
                if text[j] == "\\":
                    j += 2
                    continue
                if text[j] == quote or (quote != "`" and text[j] == "\n"):
                    break
                j += 1
            end = min(j + 1, n)
            out.append("".join(c if c == "\n" else " " for c in text[i:end]))
            i = end
        else:
            out.append(text[i])
            i += 1
    return "".join(out)


PROPERTY = re.compile(
    r"\b(?:readonly\s+|default\s+|required\s+)?property\s+"
    r"(?:alias\s+([A-Za-z_]\w*)|[A-Za-z_][\w.]*\s+([A-Za-z_]\w*))"
)
SIGNAL = re.compile(r"\bsignal\s+([A-Za-z_]\w*)")
EVENT = re.compile(
    r"(?P<brace>[{}])"
    r"|\b(?:readonly\s+|default\s+|required\s+)?property\s+"
    r"(?:alias\s+(?P<alias>[A-Za-z_]\w*)|[A-Za-z_][\w.]*\s+(?P<prop>[A-Za-z_]\w*))"
    r"|\bsignal\s+(?P<signal>[A-Za-z_]\w*)"
)


def qml_handler_collisions(path, text):
    """Properties named on<Name> beside a sibling <name> property or signal."""
    stripped = strip_qml_noise(text)
    scopes = [{}]  # scope id stack; each maps name -> line declared
    declared = {0: {}}
    next_scope = 1
    properties = []  # (scope, name, line)
    for match in EVENT.finditer(stripped):
        if match.group("brace") == "{":
            scopes.append(next_scope)
            declared[next_scope] = {}
            next_scope += 1
        elif match.group("brace") == "}":
            if len(scopes) > 1:
                scopes.pop()
        else:
            name = match.group("alias") or match.group("prop") or match.group("signal")
            line = stripped.count("\n", 0, match.start()) + 1
            declared[scopes[-1]].setdefault(name, line)
            if match.group("signal") is None:
                properties.append((scopes[-1], name, line))
    problems = []
    for scope, name, line in properties:
        if len(name) > 2 and name.startswith("on") and name[2].isupper():
            sibling = name[2].lower() + name[3:]
            if sibling in declared[scope]:
                problems.append(
                    f"{path}:{line}: property '{name}' beside sibling "
                    f"'{sibling}' (line {declared[scope][sibling]}): QML reads "
                    f"it as {sibling}'s change handler and the component "
                    f"won't load; rename it (e.g. '{sibling}Ink')"
                )
    return problems


POSITIONERS = {"Column", "Row", "Grid", "Flow", "ColumnLayout", "RowLayout", "GridLayout"}


def ondemand_dialog_problems(path, text):
    """A file/folder dialog through OnDemand inside a positioner or layout
    must set fill: false; at a page's root, filling the page is fine."""
    stripped = strip_qml_noise(text)
    problems = []
    stack = []
    for match in re.finditer(r"([A-Za-z_][\w.]*)\s*\{|\{|\}", stripped):
        if match.group(0) == "}":
            if stack:
                stack.pop()
            continue
        # A bare brace (a JS block or object literal) still pushes, so its
        # closing brace can't pop a real QML object off the stack.
        name = (match.group(1) or "").rsplit(".", 1)[-1]
        if name == "OnDemand" and POSITIONERS.intersection(stack):
            depth = 1
            i = match.end()
            while i < len(stripped) and depth:
                depth += {"{": 1, "}": -1}.get(stripped[i], 0)
                i += 1
            block = stripped[match.end() : i]
            if re.search(r"\b(?:FileDialog|FolderDialog)\s*\{", block) and not re.search(
                r"\bfill\s*:\s*false\b", block
            ):
                line = stripped.count("\n", 0, match.start()) + 1
                inside = next(a for a in reversed(stack) if a in POSITIONERS)
                problems.append(
                    f"{path}:{line}: OnDemand builds a file/folder dialog "
                    f"inside a {inside} without 'fill: false'; anchored "
                    f"there it breaks the layout (see components/OnDemand.qml)"
                )
        stack.append(name)
    return problems


INTERACTION_HANDLERS = {
    "onPressed": "pressed",
    "onReleased": "released",
    "onCanceled": "canceled",
    "onClicked": "clicked",
    "onDoubleClicked": "doubleClicked",
    "onPressAndHold": "pressAndHold",
    "onToggled": "toggled",
}


def qml_unknown_interaction_handlers(path, text, component_signals):
    """Interaction handlers on our own components that declare no such
    signal. Qt types (MouseArea, TapHandler, …) aren't in
    component_signals and are left alone; attached handlers
    (Keys.onPressed) are not assignments on the object either."""
    stripped = strip_qml_noise(text)
    problems = []
    stack = []
    token = re.compile(
        r"([A-Za-z_][\w.]*)\s*\{|\{|\}|\b(on[A-Z]\w*)\s*:"
    )
    for match in token.finditer(stripped):
        if match.group(0) == "}":
            if stack:
                stack.pop()
            continue
        handler = match.group(2)
        if handler is not None:
            if match.start() > 0 and stripped[match.start() - 1] == ".":
                continue
            signal = INTERACTION_HANDLERS.get(handler)
            owner = stack[-1] if stack else ""
            if (
                signal is not None
                and owner in component_signals
                and signal not in component_signals[owner]
            ):
                line = stripped.count("\n", 0, match.start()) + 1
                problems.append(
                    f"{path}:{line}: '{handler}' on {owner}, which "
                    f"declares no '{signal}' signal: QML refuses the "
                    f"whole component and the page loads blank; add "
                    f"the signal to {owner}.qml or drop the handler"
                )
            continue
        # A bare brace (a JS block or object literal) still pushes, so
        # its closing brace can't pop a real QML object off the stack,
        # and handlers inside it aren't read as the object's own.
        stack.append((match.group(1) or "").rsplit(".", 1)[-1])
    return problems


def qml_problems(root):
    problems = []
    qml_root = os.path.join(root, "desktop/app/qml")
    files = []
    for folder, dirs, files_in_folder in os.walk(qml_root):
        dirs.sort()
        for name in sorted(files_in_folder):
            if not name.endswith(".qml"):
                continue
            full = os.path.join(folder, name)
            relative = os.path.relpath(full, root).replace(os.sep, "/")
            with open(full, encoding="utf-8") as f:
                files.append((relative, name[:-4], f.read()))
    component_signals = {
        name: set(SIGNAL.findall(strip_qml_noise(text)))
        for _, name, text in files
    }
    # A component built on another of ours inherits its signals
    # (ToolbarIconButton is an IconButton, clicked and all).
    root_type = {}
    for _, name, text in files:
        match = re.search(
            r"^([A-Z]\w*)\s*\{", strip_qml_noise(text), re.MULTILINE
        )
        if match:
            root_type[name] = match.group(1)
    for name in component_signals:
        seen = set()
        parent = root_type.get(name)
        while parent in component_signals and parent not in seen:
            seen.add(parent)
            component_signals[name] |= component_signals[parent]
            parent = root_type.get(parent)
    for relative, _, text in files:
        problems += qml_handler_collisions(relative, text)
        problems += ondemand_dialog_problems(relative, text)
        problems += qml_unknown_interaction_handlers(
            relative, text, component_signals
        )
    return problems


ANDROID_NS = "{http://schemas.android.com/apk/res/android}"


def format_arguments(text):
    """The format arguments a string consumes: positional ones as a set
    (a translation may reuse %1$s, Japanese does), plain ones in order.
    Flags, width and precision (%2$02d, %1$.1f) don't change which
    argument is consumed, only how it prints, so they are skipped over
    rather than compared."""
    positional, plain = set(), []
    pattern = r"%(?:(\d+)\$)?[-#+ 0,(<]*\d*(?:\.\d+)?([a-zA-Z%])"
    for match in re.finditer(pattern, text):
        if match.group(2) == "%":
            continue
        if match.group(1):
            positional.add((match.group(1), match.group(2)))
        else:
            plain.append(match.group(2))
    return positional, plain


def android_strings(path):
    """Translatable strings (name -> text) and plurals (name -> the format
    arguments their items consume between them) in a strings.xml, plus any
    duplicated name, which aapt refuses. Mirrors LocalesTest, and checks
    format arguments, which it doesn't. A plural's arguments are the union
    over its quantities: Arabic's zero/one/two items legitimately name the
    number in words and drop %1$d, so no single item has to carry it."""
    strings, plurals, duplicates = {}, {}, []
    seen = set()
    for element in ET.parse(path).getroot():
        if element.tag not in ("string", "plurals"):
            continue
        name = element.get("name")
        if (element.tag, name) in seen:
            duplicates.append(name)
        seen.add((element.tag, name))
        if element.get("translatable") == "false":
            continue
        if element.tag == "string":
            strings[name] = "".join(element.itertext())
        else:
            positional, plain = set(), set()
            for item in element:
                item_positional, item_plain = format_arguments(
                    "".join(item.itertext())
                )
                positional |= item_positional
                plain |= set(item_plain)
            plurals[name] = (positional, plain)
    return strings, plurals, duplicates


def locale_problems(root):
    """Every language the app offers is fully translated, with the same
    format arguments as English. Same rule as LocalesTest, in seconds."""
    res = os.path.join(root, "android/app/src/main/res")
    config = os.path.join(res, "xml/locales_config.xml")
    english_file = os.path.join(res, "values/strings.xml")
    if not (os.path.exists(config) and os.path.exists(english_file)):
        return []
    problems = []
    try:
        english, english_plurals, duplicates = android_strings(english_file)
    except ET.ParseError as error:
        return [f"android/app/src/main/res/values/strings.xml: {error}"]
    for name in duplicates:
        problems.append(f"values/strings.xml: '{name}' is defined twice")
    try:
        offered = [
            element.get(f"{ANDROID_NS}name")
            for element in ET.parse(config).getroot()
            if element.tag == "locale"
        ]
    except ET.ParseError as error:
        return problems + [
            f"android/app/src/main/res/xml/locales_config.xml: {error}"
        ]
    for tag in offered:
        if tag == "en":
            continue
        parts = tag.split("-")
        folder = f"values-{parts[0]}" + (f"-r{parts[1]}" if len(parts) > 1 else "")
        relative = f"android/app/src/main/res/{folder}/strings.xml"
        path = os.path.join(res, folder, "strings.xml")
        if not os.path.exists(path):
            problems.append(f"{tag} is offered but has no {relative}")
            continue
        try:
            strings, plurals, duplicates = android_strings(path)
        except ET.ParseError as error:
            problems.append(f"{relative}: {error}")
            continue
        for name in duplicates:
            problems.append(f"{folder}/strings.xml: '{name}' is defined twice")
        missing = [name for name in english if not strings.get(name, "").strip()]
        if missing:
            shown = ", ".join(missing[:5])
            more = f" and {len(missing) - 5} more" if len(missing) > 5 else ""
            problems.append(
                f"{folder}/strings.xml: {tag} is offered but misses "
                f"{len(missing)} string(s): {shown}{more} "
                f"(LocalesTest would fail the Android job over this)"
            )
        missing_plurals = sorted(english_plurals.keys() - plurals.keys())
        if missing_plurals:
            problems.append(
                f"{folder}/strings.xml: {tag} is offered but misses "
                f"plural(s): {', '.join(missing_plurals)}"
            )
        mismatched = [
            name
            for name, text in english.items()
            if strings.get(name, "").strip()
            and format_arguments(text) != format_arguments(strings[name])
        ] + [
            name
            for name, arguments in english_plurals.items()
            if name in plurals and plurals[name] != arguments
        ]
        if mismatched:
            shown = ", ".join(mismatched[:5])
            more = f" and {len(mismatched) - 5} more" if len(mismatched) > 5 else ""
            problems.append(
                f"{folder}/strings.xml: format arguments differ from "
                f"English in {len(mismatched)} string(s): {shown}{more}"
            )
    return problems


def workflow_problems(root):
    problems = []
    folder = os.path.join(root, ".github/workflows")
    if not os.path.isdir(folder):
        return problems
    for name in sorted(os.listdir(folder)):
        if not name.endswith((".yml", ".yaml")):
            continue
        with open(os.path.join(folder, name), encoding="utf-8") as f:
            for number, line in enumerate(f, 1):
                if "\t" in line:
                    problems.append(
                        f".github/workflows/{name}:{number}: tab character; "
                        f"YAML forbids tabs"
                    )
    return problems


def main(argv):
    root = argv[1] if len(argv) > 1 else os.path.dirname(
        os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    )
    problems = (
        version_problems(root)
        + qml_problems(root)
        + locale_problems(root)
        + workflow_problems(root)
    )
    for problem in problems:
        print(f"  {problem}")
    if problems:
        print(f"preflight: {len(problems)} problem(s) that would break a release")
        return 1
    print(
        "preflight: version in sync, no QML handler collisions, "
        "dialogs unanchored, offered languages fully translated"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
