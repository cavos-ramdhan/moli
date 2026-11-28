import importlib.util
import sys
import tempfile
import threading
import unittest
from pathlib import Path
from unittest import mock


SCRIPT = Path(__file__).with_name("measure-renderer-rustc.py")
SPEC = importlib.util.spec_from_file_location("measure_renderer_rustc", SCRIPT)
assert SPEC is not None and SPEC.loader is not None
measurement = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = measurement
SPEC.loader.exec_module(measurement)


GiB = 1024**3


def record(
    *,
    renderer_related=True,
    exit_status=0,
    peak_rss_bytes=4096,
    finished_at="2026-11-28T00:00:01Z",
):
    return measurement.CompilerRecord(
        invocation_id="invocation-1",
        pid=123,
        start_time_ticks=456,
        target="moli_renderer_v8",
        renderer_related=renderer_related,
        command_digest="a" * 64,
        started_at="2026-11-28T00:00:00Z",
        finished_at=finished_at,
        exit_status=exit_status,
        peak_rss_bytes=peak_rss_bytes,
        cgroup_identity="0::/renderer-test",
    )


class RendererRustcMeasurementTests(unittest.TestCase):
    def test_one_compiler_like_child_is_measured(self):
        measured = measurement.measure_child_for_test(
            [sys.executable, "-c", "value = bytearray(2 * 1024 * 1024)"],
            target="moli_renderer_v8",
        )

        self.assertEqual(measured.exit_status, 0)
        self.assertTrue(measured.renderer_related)
        self.assertGreater(measured.peak_rss_bytes, 0)
        self.assertGreater(measured.finished_at, measured.started_at)

    def test_two_overlapping_children_are_independently_measured(self):
        results = []

        def run(target):
            results.append(
                measurement.measure_child_for_test(
                    [sys.executable, "-c", "import time; time.sleep(0.15)"],
                    target=target,
                )
            )

        threads = [
            threading.Thread(target=run, args=("moli_renderer_v8",)),
            threading.Thread(target=run, args=("moli_renderer_v8_tests",)),
        ]
        for thread in threads:
            thread.start()
        for thread in threads:
            thread.join()

        self.assertEqual(len(results), 2)
        self.assertEqual(len({item.invocation_id for item in results}), 2)
        self.assertEqual(len({(item.pid, item.start_time_ticks) for item in results}), 2)

    def test_child_exiting_between_samples_keeps_wait4_peak(self):
        measured = measurement.measure_child_for_test(
            [sys.executable, "-c", "pass"],
            target="moli_renderer_v8",
            sample_interval=0.2,
        )

        self.assertEqual(measured.exit_status, 0)
        self.assertGreater(measured.peak_rss_bytes, 0)

    def test_proc_exit_race_is_treated_as_a_finished_process(self):
        identity = measurement.ProcessIdentity(pid=41, start_time_ticks=900)
        with mock.patch.object(
            Path,
            "read_text",
            side_effect=ProcessLookupError(3, "No such process"),
        ):
            self.assertIsNone(measurement.read_process_rss(identity))

    def test_running_process_before_mm_accounting_has_zero_sample(self):
        identity = measurement.ProcessIdentity(pid=41, start_time_ticks=900)
        stat = "41 (clippy-driver) R " + " ".join(["0"] * 18 + ["900"] + ["0"] * 20)
        status = "Name:\tclippy-driver\nState:\tR (running)\nThreads:\t1\n"
        with mock.patch.object(Path, "read_text", side_effect=[stat, status]):
            self.assertEqual(measurement.read_process_rss(identity), 0)

    def test_pid_reuse_is_distinguished_by_start_time(self):
        original = measurement.ProcessIdentity(pid=41, start_time_ticks=900)
        reused = "41 (rustc worker) S " + " ".join(["0"] * 18 + ["901"] + ["0"] * 20)

        with self.assertRaisesRegex(measurement.MeasurementError, "process_identity_changed"):
            measurement.require_same_process(original, reused)

    def test_non_renderer_rustc_is_retained_but_not_thresholded(self):
        result = measurement.evaluate(
            records=[record(renderer_related=False, peak_rss_bytes=9 * GiB)],
            max_rss_bytes=8 * GiB,
            events_before={"oom": 0, "oom_kill": 0},
            events_after={"oom": 0, "oom_kill": 0},
        )

        self.assertTrue(result.passed)
        self.assertEqual(result.audited_records, 1)
        self.assertEqual(result.renderer_records, 0)

    def test_malformed_proc_stat_fails_closed(self):
        with self.assertRaisesRegex(measurement.MeasurementError, "malformed_proc_stat"):
            measurement.ProcessIdentity.from_stat("not a proc stat record")

    def test_missing_final_status_is_failure(self):
        result = measurement.evaluate(
            records=[record(finished_at=None)],
            max_rss_bytes=8 * GiB,
            events_before={"oom": 0, "oom_kill": 0},
            events_after={"oom": 0, "oom_kill": 0},
        )

        self.assertFalse(result.passed)
        self.assertEqual(result.reason, "incomplete_compiler_record")

    def test_aggregate_oom_increment_is_failure(self):
        result = measurement.evaluate(
            records=[record()],
            max_rss_bytes=8 * GiB,
            events_before={"oom": 0, "oom_kill": 0},
            events_after={"oom": 1, "oom_kill": 0},
        )

        self.assertFalse(result.passed)
        self.assertEqual(result.reason, "cgroup_oom_increment")

    def test_success_above_limit_is_failure(self):
        result = measurement.evaluate(
            records=[record(exit_status=0, peak_rss_bytes=8 * GiB + 1)],
            max_rss_bytes=8 * GiB,
            events_before={"oom": 0, "oom_kill": 0},
            events_after={"oom": 0, "oom_kill": 0},
        )

        self.assertFalse(result.passed)
        self.assertEqual(result.reason, "renderer_rustc_peak_exceeded")

    def test_duplicate_invocation_id_is_failure(self):
        result = measurement.evaluate(
            records=[record(), record()],
            max_rss_bytes=8 * GiB,
            events_before={"oom": 0, "oom_kill": 0},
            events_after={"oom": 0, "oom_kill": 0},
        )

        self.assertFalse(result.passed)
        self.assertEqual(result.reason, "duplicate_invocation_id")

    def test_changed_renderer_artifact_without_record_is_wrapper_bypass(self):
        result = measurement.evaluate(
            records=[],
            max_rss_bytes=8 * GiB,
            events_before={"oom": 0, "oom_kill": 0},
            events_after={"oom": 0, "oom_kill": 0},
            renderer_artifacts_changed=True,
        )

        self.assertFalse(result.passed)
        self.assertEqual(result.reason, "rustc_wrapper_bypass")

    def test_record_from_another_cgroup_is_failure(self):
        result = measurement.evaluate(
            records=[record()],
            max_rss_bytes=8 * GiB,
            events_before={"oom": 0, "oom_kill": 0},
            events_after={"oom": 0, "oom_kill": 0},
            expected_cgroup="0::/another-run",
        )

        self.assertFalse(result.passed)
        self.assertEqual(result.reason, "compiler_cgroup_mismatch")

    def test_incomplete_temporary_record_is_rejected(self):
        with tempfile.TemporaryDirectory() as directory:
            Path(directory, "unfinished.running").write_text("running\n", encoding="utf-8")
            with self.assertRaisesRegex(measurement.MeasurementError, "incomplete_compiler_record"):
                measurement.load_records(Path(directory))

    def test_command_digest_redacts_workspace_path(self):
        first = measurement.command_digest(
            ["rustc", "/first/workspace/src/lib.rs"], Path("/first/workspace")
        )
        second = measurement.command_digest(
            ["rustc", "/second/workspace/src/lib.rs"], Path("/second/workspace")
        )

        self.assertEqual(first, second)

    def test_facade_target_is_renderer_related_by_source_owner(self):
        self.assertTrue(
            measurement.is_renderer_related(
                "facade_contract",
                ["/repo/moli-renderer-v8-tests/tests/facade_contract.rs"],
                Path("/repo"),
            )
        )


if __name__ == "__main__":
    unittest.main()
