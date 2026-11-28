"""Tests for wait_bounds.py: what it lists and what it lets through."""

import contextlib
import io
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import wait_bounds
from wait_bounds import hits_in, script_tests


def listed(*lines: str) -> list[int]:
    """The line numbers `hits_in` lists in a file made of `lines`."""
    return [number for number, _ in hits_in("\n".join(lines) + "\n")]


class WaitTest(unittest.TestCase):
    def test_a_timeout_other_than_120_on_a_wait_is_listed(self):
        self.assertEqual(listed(
            "proc.wait(timeout=5)",
            "subprocess.run(['git'], timeout=60)",
            "thread.join(timeout=30)",
            "event.wait(timeout=10)",
            "out, _ = proc.communicate(timeout=119)",
            "proc.wait(timeout=121)",
            "proc.wait(timeout=120)",
        ), [1, 2, 3, 4, 5, 6])

    def test_a_name_counts_only_when_the_file_binds_it_to_120_alone(self):
        self.assertEqual(listed(
            "BOUND = 120",
            "LIMIT = 60",
            "TWICE = 120",
            "TWICE = 60",
            "proc.wait(timeout=BOUND)",
            "proc.wait(timeout=LIMIT)",
            "proc.wait(timeout=TWICE)",
            "proc.wait(timeout=UNKNOWN)",
        ), [6, 7, 8])

    def test_an_expression_is_listed_and_no_bound_passes(self):
        self.assertEqual(listed(
            "proc.wait(timeout=None)",
            "proc.wait(timeout=limit * 2)",
            "proc.wait()",
        ), [2])

    def test_a_timeout_given_to_anything_but_a_wait_passes(self):
        self.assertEqual(listed(
            "counts = Counter(timeout=1)",
            "proc.communicate.assert_called_once_with(timeout=1.0)",
            "outcome = run_test('cpk', cwd, timeout=5)",
        ), [])

    def test_a_number_as_a_wait_or_join_s_first_argument_is_listed(self):
        self.assertEqual(listed(
            "LIMIT = 30",
            "thread.join(30)",
            "barrier.wait(10)",
            "thread.join(LIMIT)",
            "thread.join(120)",
            "proc.communicate(5)",
        ), [2, 3, 4])

    def test_a_join_of_strings_or_paths_passes(self):
        self.assertEqual(listed(
            "PARTS = ['a', 'b']",
            "text = ', '.join(PARTS)",
            "path = os.path.join(folder, name)",
            "line = ''.join(['a'])",
        ), [])

    def test_a_split_call_is_listed_at_its_bound_s_line(self):
        self.assertEqual(listed(
            "subprocess.run(",
            "    ['git', 'status'],",
            "    timeout=60,",
            ")",
        ), [3])


class DeadlineTest(unittest.TestCase):
    def test_a_clock_plus_anything_but_120_is_listed(self):
        self.assertEqual(listed(
            "BOUND = 120",
            "deadline = time.monotonic() + 30",
            "deadline = 30 + time.monotonic()",
            "deadline = driver.time.monotonic() + 5",
            "deadline = monotonic() + 5",
            "deadline = time.perf_counter() + 5",
            "deadline = time.monotonic() + 120",
            "deadline = time.monotonic() + BOUND",
            "deadline = 120 + time.monotonic()",
        ), [2, 3, 4, 5, 6])

    def test_a_reading_kept_in_a_name_plus_anything_but_120_is_listed(self):
        self.assertEqual(listed(
            "def test_it(self):",
            "    start = time.monotonic()",
            "    deadline = start + 30",
            "    deadline = start + 120",
            "    later = other + 30",
        ), [3])

    def test_a_clock_minus_a_number_passes(self):
        self.assertEqual(listed(
            "old = time.time() - 60",
            "later = now + 60",
            "later = record.time() + 30",
        ), [])


class SpeedTest(unittest.TestCase):
    def test_an_assertion_on_a_clock_s_difference_is_listed(self):
        self.assertEqual(listed(
            "def test_it(self):",
            "    start = time.monotonic()",
            "    self.assertLess(time.monotonic() - start, 30)",
            "    elapsed = time.monotonic() - start",
            "    self.assertLess(elapsed, 5)",
            "    end = time.perf_counter()",
            "    assert end - start < 5",
        ), [3, 5, 7])

    def test_a_deadline_check_or_a_difference_outside_an_assertion_passes(self):
        self.assertEqual(listed(
            "def test_it(self):",
            "    start = time.monotonic()",
            "    deadline = start + 120",
            "    self.assertLess(time.monotonic(), deadline, 'it never ended')",
            "    print(time.monotonic() - start)",
            "    self.assertEqual(b - a, 2)",
        ), [])

    def test_a_name_bound_in_another_function_is_no_clock_reading(self):
        self.assertEqual(listed(
            "def setup():",
            "    start = time.monotonic()",
            "def test_it(self):",
            "    start = 3",
            "    self.assertEqual(start - 1, 2)",
        ), [])


class MarkerTest(unittest.TestCase):
    def test_a_marker_with_a_reason_on_the_line_or_the_comment_above_exempts(self):
        self.assertEqual(listed(
            "proc.wait(timeout=1)  # waitbound: a window the child must not enter",
            "# waitbound: a window the child must not enter",
            "proc.wait(timeout=1)",
        ), [])

    def test_a_bare_marker_a_marker_two_lines_up_or_on_code_above_exempts_nothing(self):
        self.assertEqual(listed(
            "proc.wait(timeout=1)  # waitbound:",
            "# waitbound: a window",
            "x = 1",
            "proc.wait(timeout=1)",
            "y = 2  # waitbound: a window",
            "proc.wait(timeout=1)",
        ), [1, 4, 6])


class ScriptTestsTest(unittest.TestCase):
    def test_only_test_files_under_scripts_are_read(self):
        self.assertEqual(script_tests([
            "scripts/commit_test.py",
            "scripts/gates/wait_bounds_test.py",
            "scripts/gates/wait_bounds.py",
            "scripts/test_helpers.py",
            "crates/x/tests/y_test.py",
            "docs/scripts/z_test.py",
        ]), ["scripts/commit_test.py", "scripts/gates/wait_bounds_test.py"])



class UnreadTest(unittest.TestCase):
    def test_the_shapes_the_docstring_names_as_unread_pass_unlisted(self):
        # Each is a bound other than 120 the gate does not read; were it to read one, the
        # docstring's list would be out of date.
        self.assertEqual(listed(
            "item = queue.get(True, 5)",
            "subprocess.run(argv, **{'timeout': 30})",
            "def test_it(self):",
            "    deadline = time.monotonic()",
            "    deadline += 30",
            "    self.start = time.monotonic()",
            "    later = self.start + 30",
            "    start = time.monotonic()",
            "    if time.monotonic() - start > 5:",
            "        self.fail('too slow')",
        ), [])


class MainTest(unittest.TestCase):
    def run_main(self, text: str) -> tuple[int, str]:
        """`main` over a tree whose one script test is `text`: its exit code and output."""
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / "scripts").mkdir()
            (Path(tmp) / "scripts" / "a_test.py").write_text(text, encoding="utf-8")
            # `scripts/gone_test.py` is listed but not on disk, as a tracked file deleted in the
            # working copy is.
            listing = subprocess.CompletedProcess(
                [], 0, stdout="scripts/a_test.py\nscripts/gone_test.py\nscripts/a.py\n")
            # `main` reconfigures stdout, which a StringIO cannot.
            out = io.TextIOWrapper(io.BytesIO(), encoding="utf-8")
            with mock.patch.object(wait_bounds, "ROOT", Path(tmp)), \
                    mock.patch.object(wait_bounds.subprocess, "run", return_value=listing), \
                    contextlib.redirect_stdout(out):
                code = wait_bounds.main()
            out.flush()
            return code, out.buffer.getvalue().decode("utf-8")

    def test_a_listed_wait_fails_the_gate_and_is_named(self):
        code, out = self.run_main("x = 1\nproc.wait(timeout=5)\n")
        self.assertEqual(code, 1)
        self.assertIn("scripts/a_test.py:2: a wait bounded by 5", out)

    def test_a_clean_tree_passes_the_gate(self):
        code, out = self.run_main("proc.wait(timeout=120)\n")
        self.assertEqual(code, 0)
        self.assertNotIn("a_test.py", out)


if __name__ == "__main__":
    unittest.main()
