# SPDX-License-Identifier: GPL-3.0-or-later
"""Tests for wait-for-ci.sh, with a stub gh: python3 -m unittest discover -s .github/scripts"""

import os
import pathlib
import subprocess
import tempfile
import unittest

SCRIPT = pathlib.Path(__file__).with_name("wait-for-ci.sh")

ESSENTIAL = [
    "Preflight",
    "Windows app (x64)",
    "Windows app (x64) checks",
    "Android app",
    "Core (ubuntu-latest)",
    "Core (windows-latest)",
]

# A stub gh: the run query prints $STUB_RUN (or, once $STUB_AFTER_FIRST
# is set and a marker exists, that instead, to model CI finishing while
# the gate waits); the jobs query prints $STUB_JOBS.
STUB = """#!/usr/bin/env bash
case "$*" in
  *"/jobs?"*) printf '%s\\n' "$STUB_JOBS" ;;
  *"ci.yml/runs"*)
    if [ -n "${STUB_AFTER_FIRST:-}" ] && [ -e "$STUB_MARKER" ]; then
      printf '%s\\n' "$STUB_AFTER_FIRST"
    else
      : > "$STUB_MARKER"
      [ -n "${STUB_RUN:-}" ] && printf '%s\\n' "$STUB_RUN"
    fi
    ;;
esac
exit 0
"""


def jobs(**overrides):
    lines = [f"{name}\t{overrides.get(name, 'success')}" for name in ESSENTIAL]
    lines += [f"{name}\t{conclusion}" for name, conclusion in overrides.items()
              if name not in ESSENTIAL]
    return "\n".join(lines)


class WaitForCi(unittest.TestCase):
    def run_gate(self, run, job_lines, after_first=""):
        folder = tempfile.mkdtemp()
        stub = pathlib.Path(folder, "gh")
        stub.write_text(STUB)
        stub.chmod(0o755)
        env = {
            **os.environ,
            "GITHUB_REPOSITORY": "krush-hub/mintaka",
            "GITHUB_SHA": "48a16df000000000000000000000000000000000",
            "GH_BIN": str(stub),
            "STUB_RUN": run,
            "STUB_AFTER_FIRST": after_first,
            "STUB_JOBS": job_lines,
            "STUB_MARKER": str(pathlib.Path(folder, "seen")),
            "WAIT_CI_POLL_SECONDS": "0",
            "WAIT_CI_GRACE_SECONDS": "0",
            "WAIT_CI_MAX_SECONDS": "5",
        }
        return subprocess.run(
            ["bash", str(SCRIPT)], env=env, capture_output=True, text=True
        )

    def test_green_ci_proceeds(self):
        result = self.run_gate(
            "1 completed success https://example.invalid/1", jobs()
        )
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("CI is green", result.stdout)

    def test_red_ci_aborts_naming_the_job(self):
        # 0.1.10: tagged while CI ran, the Android failure surfaced hours
        # later. The gate must refuse in minutes, saying which job.
        result = self.run_gate(
            "1 completed failure https://example.invalid/1",
            jobs(**{"Android app": "failure"}),
        )
        self.assertEqual(result.returncode, 1)
        self.assertIn("Android app", result.stdout)
        self.assertIn("never", result.stdout.lower())

    def test_cancelled_macos_is_tolerated(self):
        result = self.run_gate(
            "1 completed cancelled https://example.invalid/1",
            jobs(**{"macOS app": "cancelled", "Core (macos-latest)": "cancelled"}),
        )
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("::warning::", result.stdout)

    def test_cancelled_linux_aborts(self):
        # Only a cancelled macOS job is tolerated; a cancelled Linux job
        # is code CI never proved, however green the essential jobs are.
        result = self.run_gate(
            "1 completed cancelled https://example.invalid/1",
            jobs(**{"Linux app (x64)": "cancelled"}),
        )
        self.assertEqual(result.returncode, 1)
        self.assertIn("Linux app (x64)", result.stdout)

    def test_failed_macos_aborts(self):
        result = self.run_gate(
            "1 completed failure https://example.invalid/1",
            jobs(**{"macOS app": "failure"}),
        )
        self.assertEqual(result.returncode, 1)
        self.assertIn("macOS app", result.stdout)

    def test_running_ci_is_waited_for(self):
        result = self.run_gate(
            "1 in_progress - https://example.invalid/1",
            jobs(),
            after_first="1 completed success https://example.invalid/1",
        )
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("waiting for it", result.stdout)

    def test_no_ci_run_aborts(self):
        result = self.run_gate("", jobs())
        self.assertEqual(result.returncode, 1)
        self.assertIn("no CI run on main", result.stdout)

    def test_duplicated_essential_name_must_all_succeed(self):
        # A matrix stub shares the real job's name in ci.yml; a success
        # beside a skipped namesake is not proof.
        result = self.run_gate(
            "1 completed success https://example.invalid/1",
            jobs() + "\nCore (ubuntu-latest)\tskipped",
        )
        self.assertEqual(result.returncode, 1)
        self.assertIn("Core (ubuntu-latest)", result.stdout)

    def test_skipped_essential_job_aborts(self):
        # A docs-only push: CI exists but never built the code.
        result = self.run_gate(
            "1 completed success https://example.invalid/1",
            jobs(**{"Android app": "skipped"}),
        )
        self.assertEqual(result.returncode, 1)
        self.assertIn("Android app", result.stdout)


if __name__ == "__main__":
    unittest.main()
