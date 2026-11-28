#!/usr/bin/env python3
"""Measure every rustc owned by one Cargo invocation without retaining secrets."""

from __future__ import annotations

import argparse
import dataclasses
import datetime as dt
import hashlib
import json
import os
import resource
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import uuid
from pathlib import Path
from typing import Iterable


RECORD_DIR_ENV = "MOLI_RENDERER_RUSTC_RECORD_DIR"
CGROUP_ENV = "MOLI_RENDERER_RUSTC_CGROUP"
WORKSPACE_ENV = "MOLI_RENDERER_RUSTC_WORKSPACE"
SCHEMA_VERSION = 1
RENDERER_CRATES = frozenset({"moli_renderer_v8", "moli_renderer_v8_tests"})


class MeasurementError(RuntimeError):
    pass


def utc_now() -> str:
    return dt.datetime.now(dt.timezone.utc).isoformat().replace("+00:00", "Z")


@dataclasses.dataclass(frozen=True)
class ProcessIdentity:
    pid: int
    start_time_ticks: int

    @classmethod
    def from_stat(cls, content: str) -> "ProcessIdentity":
        opening = content.find("(")
        closing = content.rfind(")")
        if opening <= 0 or closing <= opening:
            raise MeasurementError("malformed_proc_stat")
        try:
            pid = int(content[:opening].strip())
            fields = content[closing + 1 :].strip().split()
            # fields starts at proc field 3 (state); starttime is field 22.
            start_time_ticks = int(fields[19])
        except (ValueError, IndexError) as error:
            raise MeasurementError("malformed_proc_stat") from error
        if pid <= 0 or start_time_ticks < 0:
            raise MeasurementError("malformed_proc_stat")
        return cls(pid=pid, start_time_ticks=start_time_ticks)

    @classmethod
    def from_proc(cls, pid: int) -> "ProcessIdentity":
        try:
            content = Path(f"/proc/{pid}/stat").read_text(encoding="utf-8")
        except OSError as error:
            raise MeasurementError("missing_proc_stat") from error
        identity = cls.from_stat(content)
        if identity.pid != pid:
            raise MeasurementError("process_identity_changed")
        return identity


@dataclasses.dataclass(frozen=True)
class CompilerRecord:
    invocation_id: str
    pid: int
    start_time_ticks: int
    target: str
    renderer_related: bool
    command_digest: str
    started_at: str
    finished_at: str | None
    exit_status: int | None
    peak_rss_bytes: int
    cgroup_identity: str

    @classmethod
    def from_mapping(cls, value: object) -> "CompilerRecord":
        if not isinstance(value, dict):
            raise MeasurementError("malformed_compiler_record")
        expected = {field.name for field in dataclasses.fields(cls)}
        if set(value) != expected:
            raise MeasurementError("malformed_compiler_record")
        try:
            return cls(**value)
        except TypeError as error:
            raise MeasurementError("malformed_compiler_record") from error


@dataclasses.dataclass(frozen=True)
class Evaluation:
    passed: bool
    reason: str
    audited_records: int
    renderer_records: int
    renderer_peak_rss_bytes: int


def evaluate(
    *,
    records: Iterable[CompilerRecord],
    max_rss_bytes: int,
    events_before: dict[str, int],
    events_after: dict[str, int],
    expected_cgroup: str | None = None,
    renderer_artifacts_changed: bool = False,
) -> Evaluation:
    items = tuple(records)
    renderer = tuple(item for item in items if item.renderer_related)
    peak = max((item.peak_rss_bytes for item in renderer), default=0)

    def failure(reason: str) -> Evaluation:
        return Evaluation(False, reason, len(items), len(renderer), peak)

    invocation_ids = [item.invocation_id for item in items]
    if len(invocation_ids) != len(set(invocation_ids)):
        return failure("duplicate_invocation_id")
    for item in items:
        if (
            item.finished_at is None
            or item.exit_status is None
            or item.peak_rss_bytes <= 0
            or item.pid <= 0
            or item.start_time_ticks < 0
        ):
            return failure("incomplete_compiler_record")
        if expected_cgroup is not None and item.cgroup_identity != expected_cgroup:
            return failure("compiler_cgroup_mismatch")
    for event in ("oom", "oom_kill", "oom_group_kill"):
        if events_after.get(event, 0) > events_before.get(event, 0):
            return failure("cgroup_oom_increment")
    if renderer_artifacts_changed and not renderer:
        return failure("rustc_wrapper_bypass")
    if any(item.exit_status != 0 for item in renderer):
        return failure("renderer_rustc_failed")
    if peak > max_rss_bytes:
        return failure("renderer_rustc_peak_exceeded")
    return Evaluation(True, "passed", len(items), len(renderer), peak)


def require_same_process(expected: ProcessIdentity, stat_content: str) -> None:
    if ProcessIdentity.from_stat(stat_content) != expected:
        raise MeasurementError("process_identity_changed")


def read_process_rss(identity: ProcessIdentity) -> int | None:
    try:
        stat = Path(f"/proc/{identity.pid}/stat").read_text(encoding="utf-8")
        require_same_process(identity, stat)
        status = Path(f"/proc/{identity.pid}/status").read_text(encoding="utf-8")
    except (FileNotFoundError, ProcessLookupError):
        return None
    except OSError as error:
        raise MeasurementError("malformed_proc_status") from error
    for line in status.splitlines():
        if line.startswith("VmRSS:"):
            fields = line.split()
            if len(fields) != 3 or fields[2] != "kB":
                raise MeasurementError("malformed_proc_status")
            try:
                return int(fields[1]) * 1024
            except ValueError as error:
                raise MeasurementError("malformed_proc_status") from error
    states = [line.split() for line in status.splitlines() if line.startswith("State:")]
    if len(states) == 1 and len(states[0]) >= 2:
        state = states[0][1]
        if state in {"Z", "X", "x"}:
            return None
        if state in {"R", "S", "D", "T", "t", "W", "I", "P"}:
            return 0
    raise MeasurementError("malformed_proc_status")


def read_cgroup_identity(pid: int | str = "self") -> str:
    try:
        lines = Path(f"/proc/{pid}/cgroup").read_text(encoding="utf-8").splitlines()
    except OSError as error:
        raise MeasurementError("missing_cgroup_identity") from error
    unified = [line for line in lines if line.startswith("0::/")]
    if len(unified) != 1:
        raise MeasurementError("missing_cgroup_identity")
    return unified[0]


def cgroup_directory(identity: str) -> Path:
    prefix = "0::"
    if not identity.startswith(prefix):
        raise MeasurementError("invalid_cgroup_identity")
    relative = identity[len(prefix) :]
    path = Path("/sys/fs/cgroup") / relative.lstrip("/")
    if not path.is_dir():
        raise MeasurementError("missing_cgroup_directory")
    return path


def read_key_values(path: Path) -> dict[str, int]:
    try:
        lines = path.read_text(encoding="utf-8").splitlines()
        result = {}
        for line in lines:
            name, value = line.split()
            result[name] = int(value)
        return result
    except (OSError, ValueError) as error:
        raise MeasurementError(f"malformed_{path.name}") from error


def read_scalar(path: Path) -> str:
    try:
        value = path.read_text(encoding="utf-8").strip()
    except OSError as error:
        raise MeasurementError(f"missing_{path.name}") from error
    if not value:
        raise MeasurementError(f"malformed_{path.name}")
    return value


def command_digest(arguments: Iterable[str], workspace: Path | None = None) -> str:
    replacements = []
    if workspace is not None:
        replacements.append((str(workspace.resolve()), "<workspace>"))
    cargo_home = os.environ.get("CARGO_HOME")
    if cargo_home:
        replacements.append((str(Path(cargo_home).resolve()), "<cargo-home>"))
    normalized = []
    for argument in arguments:
        value = argument
        for source, replacement in replacements:
            value = value.replace(source, replacement)
        normalized.append(value)
    payload = json.dumps(normalized, ensure_ascii=True, separators=(",", ":"))
    return hashlib.sha256(payload.encode("utf-8")).hexdigest()


def rustc_target(arguments: list[str]) -> str:
    try:
        return arguments[arguments.index("--crate-name") + 1]
    except (ValueError, IndexError):
        return "unknown"


def is_renderer_related(target: str, arguments: list[str], workspace: Path) -> bool:
    if target in RENDERER_CRATES:
        return True
    owners = (
        str((workspace / "moli-renderer-v8").resolve()) + os.sep,
        str((workspace / "moli-renderer-v8-tests").resolve()) + os.sep,
    )
    for argument in arguments:
        try:
            candidate = str(Path(argument).resolve())
        except (OSError, ValueError):
            continue
        if candidate.startswith(owners):
            return True
    return False


def wait_status_to_exit(status: int) -> int:
    if os.WIFEXITED(status):
        return os.WEXITSTATUS(status)
    if os.WIFSIGNALED(status):
        return -os.WTERMSIG(status)
    raise MeasurementError("missing_final_status")


def measure_spawned_child(
    child: subprocess.Popen[bytes],
    *,
    target: str,
    renderer_related: bool,
    digest: str,
    invocation_id: str,
    cgroup_identity: str,
    started_at: str,
    sample_interval: float,
) -> CompilerRecord:
    identity = ProcessIdentity.from_proc(child.pid)
    sampled_peak = 0
    usage = None
    status = None
    try:
        while status is None:
            waited_pid, waited_status, waited_usage = os.wait4(child.pid, os.WNOHANG)
            if waited_pid == child.pid:
                status = waited_status
                usage = waited_usage
                break
            rss = read_process_rss(identity)
            if rss is not None:
                sampled_peak = max(sampled_peak, rss)
            time.sleep(sample_interval)
    except BaseException:
        child.kill()
        _, _, _ = os.wait4(child.pid, 0)
        child.returncode = -signal.SIGKILL
        raise
    exit_status = wait_status_to_exit(status)
    child.returncode = exit_status
    wait4_peak = int(usage.ru_maxrss) * 1024 if usage is not None else 0
    return CompilerRecord(
        invocation_id=invocation_id,
        pid=identity.pid,
        start_time_ticks=identity.start_time_ticks,
        target=target,
        renderer_related=renderer_related,
        command_digest=digest,
        started_at=started_at,
        finished_at=utc_now(),
        exit_status=exit_status,
        peak_rss_bytes=max(sampled_peak, wait4_peak),
        cgroup_identity=cgroup_identity,
    )


def measure_child_for_test(
    command: list[str], *, target: str, sample_interval: float = 0.005
) -> CompilerRecord:
    started_at = utc_now()
    child = subprocess.Popen(command)
    return measure_spawned_child(
        child,
        target=target,
        renderer_related=target in RENDERER_CRATES,
        digest=command_digest(command),
        invocation_id=str(uuid.uuid4()),
        cgroup_identity=read_cgroup_identity(),
        started_at=started_at,
        sample_interval=sample_interval,
    )


def atomic_json(path: Path, value: object) -> None:
    temporary = path.with_name(f".{path.name}.{uuid.uuid4().hex}.tmp")
    payload = json.dumps(value, indent=2, sort_keys=True) + "\n"
    temporary.write_text(payload, encoding="utf-8")
    os.replace(temporary, path)


def rustc_wrapper(real_rustc: str, rustc_args: list[str], record_dir: Path) -> int:
    invocation_id = str(uuid.uuid4())
    claim = record_dir / f"{invocation_id}.running"
    claim.write_text("running\n", encoding="utf-8")
    target = rustc_target(rustc_args)
    workspace = Path(os.environ[WORKSPACE_ENV])
    started_at = utc_now()
    child = subprocess.Popen([real_rustc, *rustc_args])
    record = measure_spawned_child(
        child,
        target=target,
        renderer_related=is_renderer_related(target, rustc_args, workspace),
        digest=command_digest([real_rustc, *rustc_args], workspace),
        invocation_id=invocation_id,
        cgroup_identity=read_cgroup_identity(child.pid),
        started_at=started_at,
        sample_interval=0.01,
    )
    atomic_json(record_dir / f"{invocation_id}.json", dataclasses.asdict(record))
    claim.unlink()
    if record.exit_status is None:
        raise MeasurementError("missing_final_status")
    if record.exit_status < 0:
        os.kill(os.getpid(), -record.exit_status)
        raise AssertionError("signal delivery returned")
    return record.exit_status


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as source:
        for chunk in iter(lambda: source.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def checked_output(arguments: list[str], cwd: Path) -> str:
    try:
        return subprocess.run(
            arguments,
            cwd=cwd,
            check=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
        ).stdout.strip()
    except subprocess.CalledProcessError as error:
        raise MeasurementError("provenance_command_failed") from error


def load_records(record_dir: Path) -> tuple[CompilerRecord, ...]:
    incomplete = sorted(record_dir.glob("*.running")) + sorted(record_dir.glob("*.tmp"))
    if incomplete:
        raise MeasurementError("incomplete_compiler_record")
    records = []
    for path in sorted(record_dir.glob("*.json")):
        try:
            value = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError) as error:
            raise MeasurementError("malformed_compiler_record") from error
        records.append(CompilerRecord.from_mapping(value))
    return tuple(records)


def renderer_artifact_snapshot(target_dir: Path) -> dict[str, tuple[int, int]]:
    if not target_dir.is_dir():
        return {}
    result = {}
    for path in target_dir.rglob("*"):
        if not path.is_file():
            continue
        name = path.name.replace("-", "_")
        if not any(crate in name for crate in RENDERER_CRATES):
            continue
        try:
            metadata = path.stat()
        except FileNotFoundError:
            continue
        result[str(path.resolve())] = (metadata.st_mtime_ns, metadata.st_size)
    return result


def feature_selection(command: list[str]) -> dict[str, object]:
    features = []
    for index, argument in enumerate(command):
        if argument in {"--features", "-F"} and index + 1 < len(command):
            features.extend(item for item in command[index + 1].split(",") if item)
        elif argument.startswith("--features="):
            features.extend(item for item in argument.split("=", 1)[1].split(",") if item)
    return {
        "all_features": "--all-features" in command,
        "no_default_features": "--no-default-features" in command,
        "features": sorted(set(features)),
    }


def current_source_revision(workspace: Path) -> str:
    revision = checked_output(["git", "rev-parse", "HEAD"], workspace)
    if len(revision) != 40:
        raise MeasurementError("invalid_source_revision")
    return revision


def parse_limit(value: str, name: str) -> int | None:
    if value == "max":
        return None
    try:
        parsed = int(value)
    except ValueError as error:
        raise MeasurementError(f"malformed_{name}") from error
    if parsed < 0:
        raise MeasurementError(f"malformed_{name}")
    return parsed


def run_measurement(max_rss_bytes: int, receipt: Path, command: list[str]) -> int:
    if max_rss_bytes <= 0 or not command:
        raise MeasurementError("invalid_run_arguments")
    workspace = Path.cwd().resolve()
    lockfile = workspace / "Cargo.lock"
    if not lockfile.is_file():
        raise MeasurementError("missing_cargo_lock")
    cgroup_identity = read_cgroup_identity()
    cgroup = cgroup_directory(cgroup_identity)
    source_revision_before = current_source_revision(workspace)
    toolchain_before = checked_output(["rustc", "-Vv"], workspace)
    cargo_version_before = checked_output(["cargo", "-V"], workspace)
    cargo_lock_before = sha256_file(lockfile)
    events_before = read_key_values(cgroup / "memory.events")
    aggregate_peak_before = int(read_scalar(cgroup / "memory.peak"))
    memory_max = read_scalar(cgroup / "memory.max")
    swap_max = read_scalar(cgroup / "memory.swap.max")
    cpu_max = read_scalar(cgroup / "cpu.max")
    if parse_limit(swap_max, "memory_swap_max") != 0:
        raise MeasurementError("swap_allowance")
    filesystem = shutil.disk_usage(workspace)
    if filesystem.free * 50 < filesystem.total:
        raise MeasurementError("filesystem_floor")
    target_dir = Path(os.environ.get("CARGO_TARGET_DIR", workspace / "target")).resolve()
    artifacts_before = renderer_artifact_snapshot(target_dir)

    with tempfile.TemporaryDirectory(prefix="renderer-rustc-records-") as directory:
        record_dir = Path(directory)
        environment = os.environ.copy()
        environment["RUSTC_WRAPPER"] = str(Path(__file__).resolve())
        environment[RECORD_DIR_ENV] = str(record_dir)
        environment[CGROUP_ENV] = cgroup_identity
        environment[WORKSPACE_ENV] = str(workspace)
        completed = subprocess.run(command, cwd=workspace, env=environment)
        records = load_records(record_dir)

    events_after = read_key_values(cgroup / "memory.events")
    aggregate_peak_after = int(read_scalar(cgroup / "memory.peak"))
    memory_max_after = read_scalar(cgroup / "memory.max")
    swap_max_after = read_scalar(cgroup / "memory.swap.max")
    cpu_max_after = read_scalar(cgroup / "cpu.max")
    source_revision_after = current_source_revision(workspace)
    toolchain_after = checked_output(["rustc", "-Vv"], workspace)
    cargo_version_after = checked_output(["cargo", "-V"], workspace)
    cargo_lock_after = sha256_file(lockfile)
    filesystem_after = shutil.disk_usage(workspace)
    artifacts_after = renderer_artifact_snapshot(target_dir)
    artifacts_changed = artifacts_after != artifacts_before
    if read_cgroup_identity() != cgroup_identity:
        raise MeasurementError("cgroup_identity_drift")
    if (
        source_revision_after != source_revision_before
        or toolchain_after != toolchain_before
        or cargo_version_after != cargo_version_before
        or cargo_lock_after != cargo_lock_before
        or memory_max_after != memory_max
        or swap_max_after != swap_max
        or cpu_max_after != cpu_max
    ):
        raise MeasurementError("measurement_provenance_drift")
    if filesystem_after.free * 50 < filesystem_after.total:
        raise MeasurementError("filesystem_floor")
    evaluation = evaluate(
        records=records,
        max_rss_bytes=max_rss_bytes,
        events_before=events_before,
        events_after=events_after,
        expected_cgroup=cgroup_identity,
        renderer_artifacts_changed=artifacts_changed,
    )
    if completed.returncode != 0 and evaluation.passed:
        evaluation = dataclasses.replace(evaluation, passed=False, reason="cargo_failed")

    receipt_value = {
        "schema_version": SCHEMA_VERSION,
        "source_revision": source_revision_before,
        "toolchain": toolchain_before,
        "cargo_version": cargo_version_before,
        "cargo_lock_sha256": cargo_lock_before,
        "command_digest": command_digest(command, workspace),
        "feature_selection": feature_selection(command),
        "cgroup_identity": cgroup_identity,
        "cgroup": {
            "cpu_max": cpu_max,
            "memory_max": memory_max,
            "memory_swap_max": swap_max,
            "memory_events_before": events_before,
            "memory_events_after": events_after,
            "memory_peak_before": aggregate_peak_before,
            "memory_peak_after": aggregate_peak_after,
        },
        "limits": {
            "max_renderer_rustc_rss_bytes": max_rss_bytes,
            "cargo_build_jobs": os.environ.get("CARGO_BUILD_JOBS"),
            "filesystem_total_bytes": filesystem.total,
            "filesystem_free_bytes_before": filesystem.free,
            "filesystem_free_bytes_after": filesystem_after.free,
        },
        "renderer_artifacts_changed": artifacts_changed,
        "result": dataclasses.asdict(evaluation),
        "cargo_exit_status": completed.returncode,
        "compiler_records": [dataclasses.asdict(item) for item in records],
    }
    atomic_json(receipt, receipt_value)
    return 0 if evaluation.passed and completed.returncode == 0 else 1


def parser() -> argparse.ArgumentParser:
    arguments = argparse.ArgumentParser()
    arguments.add_argument("--max-rss-bytes", type=int)
    arguments.add_argument("--receipt", type=Path)
    arguments.add_argument("command", nargs=argparse.REMAINDER)
    return arguments


def main(argv: list[str] | None = None) -> int:
    if os.environ.get(RECORD_DIR_ENV):
        raw = list(sys.argv[1:] if argv is None else argv)
        if not raw:
            raise MeasurementError("missing_real_rustc")
        return rustc_wrapper(raw[0], raw[1:], Path(os.environ[RECORD_DIR_ENV]))

    options = parser().parse_args(argv)
    command = options.command
    if command and command[0] == "--":
        command = command[1:]
    if options.max_rss_bytes is None or options.receipt is None:
        raise MeasurementError("run_requires_limits_and_receipt")
    return run_measurement(options.max_rss_bytes, options.receipt, command)


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except MeasurementError as error:
        print(json.dumps({"ok": False, "error": str(error)}, sort_keys=True), file=sys.stderr)
        raise SystemExit(2)
