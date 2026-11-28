#!/usr/bin/env python3
"""Capture and compare the renderer test inventory deterministically."""

import argparse
from dataclasses import dataclass
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
from typing import Any, Mapping, Sequence, TextIO


@dataclass(frozen=True)
class TestIdentity:
    package: str
    binary: str
    module: str
    function: str
    source: str
    cfg: str
    platform: str
    fixtures: tuple[str, ...]
    skipped: bool = False

    @property
    def stable_id(self) -> str:
        qualified_name = "::".join(part for part in (self.module, self.function) if part)
        return f"{self.package}::{self.binary}::{qualified_name}"

    def to_json(self) -> dict[str, Any]:
        return {
            "binary": self.binary,
            "cfg": self.cfg,
            "fixtures": list(self.fixtures),
            "function": self.function,
            "module": self.module,
            "package": self.package,
            "platform": self.platform,
            "skipped": self.skipped,
            "source": self.source,
        }


@dataclass(frozen=True)
class Inventory:
    schema_version: int
    source_revision: str
    rust_version: str
    cargo_lock_sha256: str
    tests: tuple[TestIdentity, ...]

    def to_json(self) -> dict[str, Any]:
        return {
            "cargo_lock_sha256": self.cargo_lock_sha256,
            "rust_version": self.rust_version,
            "schema_version": self.schema_version,
            "source_revision": self.source_revision,
            "tests": [test.to_json() for test in sorted(self.tests, key=lambda item: item.stable_id)],
        }


@dataclass(frozen=True)
class Comparison:
    ok: bool
    accounted: int
    missing: tuple[str, ...]
    duplicates: tuple[str, ...]
    feature_drift: tuple[str, ...]
    unlisted_new: tuple[str, ...]
    skipped: tuple[str, ...]

    def to_json(self) -> dict[str, Any]:
        return {
            "accounted": self.accounted,
            "duplicates": list(self.duplicates),
            "feature_drift": list(self.feature_drift),
            "missing": list(self.missing),
            "ok": self.ok,
            "skipped": list(self.skipped),
            "unlisted_new": list(self.unlisted_new),
        }


_INVENTORY_FIELDS = {
    "cargo_lock_sha256",
    "rust_version",
    "schema_version",
    "source_revision",
    "tests",
}
_TEST_FIELDS = {
    "binary",
    "cfg",
    "fixtures",
    "function",
    "module",
    "package",
    "platform",
    "skipped",
    "source",
}


def _reject_unknown_fields(value: Mapping[str, Any], allowed: set[str], context: str) -> None:
    unknown = sorted(set(value) - allowed)
    if unknown:
        raise ValueError(f"{context} has unknown fields: {', '.join(unknown)}")


def load_inventory(path: Path) -> Inventory:
    try:
        payload = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as error:
        raise ValueError(f"cannot read inventory {path}: {error}") from error
    if not isinstance(payload, dict):
        raise ValueError("inventory root must be an object")
    _reject_unknown_fields(payload, _INVENTORY_FIELDS, "inventory")
    missing = sorted(_INVENTORY_FIELDS - set(payload))
    if missing:
        raise ValueError(f"inventory is missing fields: {', '.join(missing)}")
    if payload["schema_version"] != 1:
        raise ValueError("unsupported inventory schema_version")
    if not isinstance(payload["tests"], list):
        raise ValueError("inventory tests must be an array")

    tests: list[TestIdentity] = []
    for index, item in enumerate(payload["tests"]):
        if not isinstance(item, dict):
            raise ValueError(f"test {index} must be an object")
        _reject_unknown_fields(item, _TEST_FIELDS, f"test {index}")
        item_missing = sorted(_TEST_FIELDS - set(item))
        if item_missing:
            raise ValueError(f"test {index} is missing fields: {', '.join(item_missing)}")
        fixtures = item["fixtures"]
        if not isinstance(fixtures, list) or not all(isinstance(value, str) for value in fixtures):
            raise ValueError(f"test {index} fixtures must be an array of strings")
        tests.append(
            TestIdentity(
                package=_required_string(item, "package", index),
                binary=_required_string(item, "binary", index),
                module=_string(item, "module", index),
                function=_required_string(item, "function", index),
                source=_string(item, "source", index),
                cfg=_string(item, "cfg", index),
                platform=_string(item, "platform", index),
                fixtures=tuple(sorted(fixtures)),
                skipped=_bool(item, "skipped", index),
            )
        )
    return Inventory(
        schema_version=1,
        source_revision=_root_string(payload, "source_revision"),
        rust_version=_root_string(payload, "rust_version"),
        cargo_lock_sha256=_root_string(payload, "cargo_lock_sha256"),
        tests=tuple(sorted(tests, key=lambda item: item.stable_id)),
    )


def _root_string(item: Mapping[str, Any], field: str) -> str:
    value = item[field]
    if not isinstance(value, str):
        raise ValueError(f"inventory field {field} must be a string")
    return value


def _required_string(item: Mapping[str, Any], field: str, index: int) -> str:
    value = _string(item, field, index)
    if not value:
        raise ValueError(f"test {index} field {field} must not be empty")
    return value


def _string(item: Mapping[str, Any], field: str, index: int) -> str:
    value = item[field]
    if not isinstance(value, str):
        raise ValueError(f"test {index} field {field} must be a string")
    return value


def _bool(item: Mapping[str, Any], field: str, index: int) -> bool:
    value = item[field]
    if not isinstance(value, bool):
        raise ValueError(f"test {index} field {field} must be a boolean")
    return value


def compare_inventory(
    baseline: Inventory,
    candidate: Inventory,
    migrations: Mapping[str, object],
) -> Comparison:
    baseline_by_id = _group_by_id(baseline.tests)
    candidate_by_id = _group_by_id(candidate.tests)

    duplicate_values = {
        stable_id for stable_id, tests in baseline_by_id.items() if len(tests) != 1
    }
    duplicate_values.update(
        stable_id for stable_id, tests in candidate_by_id.items() if len(tests) > 1
    )

    migration_destinations: dict[str, list[str]] = {}
    for source, migration in migrations.items():
        destination = _migration_destination(migration)
        migration_destinations.setdefault(destination, []).append(source)
    duplicate_values.update(
        destination
        for destination, sources in migration_destinations.items()
        if len(sources) > 1
    )

    expected_destinations = {
        source: _migration_destination(migrations.get(source, source))
        for source in baseline_by_id
    }
    registered_migration_sources = {
        source
        for source, destination in expected_destinations.items()
        if source != destination and source in candidate_by_id and destination in candidate_by_id
    }
    duplicate_values.update(registered_migration_sources)
    missing: set[str] = set()
    feature_drift: set[str] = set()
    skipped: set[str] = set()
    accounted = 0
    for source, destination in expected_destinations.items():
        sources = baseline_by_id[source]
        destinations = candidate_by_id.get(destination, [])
        if len(sources) != 1:
            continue
        if len(destinations) != 1:
            if not destinations:
                missing.add(source)
            continue
        baseline_test = sources[0]
        candidate_test = destinations[0]
        expected_fixtures = _migration_fixtures(
            migrations.get(source, source), baseline_test.fixtures
        )
        if (baseline_test.cfg, baseline_test.platform, expected_fixtures) != (
            candidate_test.cfg,
            candidate_test.platform,
            candidate_test.fixtures,
        ):
            feature_drift.add(source)
            continue
        if candidate_test.skipped:
            skipped.add(destination)
            continue
        accounted += 1

    expected_ids = set(expected_destinations.values())
    unlisted_new = set(candidate_by_id) - expected_ids - registered_migration_sources
    duplicate_values.update(set(migrations) - set(baseline_by_id))

    result_fields = (
        tuple(sorted(missing)),
        tuple(sorted(duplicate_values)),
        tuple(sorted(feature_drift)),
        tuple(sorted(unlisted_new)),
        tuple(sorted(skipped)),
    )
    return Comparison(
        ok=not any(result_fields),
        accounted=accounted,
        missing=result_fields[0],
        duplicates=result_fields[1],
        feature_drift=result_fields[2],
        unlisted_new=result_fields[3],
        skipped=result_fields[4],
    )


def _migration_destination(value: object) -> str:
    if isinstance(value, str) and value:
        return value
    if isinstance(value, Mapping):
        destination = value.get("destination")
        if isinstance(destination, str) and destination:
            return destination
    raise ValueError("migration destination must be nonempty")


def _migration_fixtures(value: object, fixtures: tuple[str, ...]) -> tuple[str, ...]:
    if isinstance(value, str):
        return fixtures
    if not isinstance(value, Mapping):
        raise ValueError("migration must be a destination string or object")
    fixture_map = value.get("fixtures", {})
    if not isinstance(fixture_map, Mapping):
        raise ValueError("migration fixtures must be an object")
    if any(not isinstance(source, str) or not isinstance(destination, str)
           or not source or not destination
           for source, destination in fixture_map.items()):
        raise ValueError("migration fixtures must map nonempty strings")
    if set(fixture_map) - set(fixtures):
        return ("<invalid-extra-fixture-mapping>",)
    return tuple(sorted(str(fixture_map.get(fixture, fixture)) for fixture in fixtures))


def merge_inventories(values: Sequence[Inventory]) -> Inventory:
    if not values:
        raise ValueError("cannot merge an empty inventory set")
    first = values[0]
    provenance = (
        first.schema_version,
        first.source_revision,
        first.rust_version,
        first.cargo_lock_sha256,
    )
    tests: list[TestIdentity] = []
    for value in values:
        if (
            value.schema_version,
            value.source_revision,
            value.rust_version,
            value.cargo_lock_sha256,
        ) != provenance:
            raise ValueError("inventory provenance drift")
        tests.extend(value.tests)
    grouped = _group_by_id(tuple(tests))
    duplicates = sorted(stable_id for stable_id, items in grouped.items() if len(items) != 1)
    if duplicates:
        raise ValueError(f"duplicate stable test identity: {', '.join(duplicates)}")
    return Inventory(
        schema_version=first.schema_version,
        source_revision=first.source_revision,
        rust_version=first.rust_version,
        cargo_lock_sha256=first.cargo_lock_sha256,
        tests=tuple(sorted(tests, key=lambda item: item.stable_id)),
    )


def _group_by_id(tests: tuple[TestIdentity, ...]) -> dict[str, list[TestIdentity]]:
    grouped: dict[str, list[TestIdentity]] = {}
    for test in tests:
        grouped.setdefault(test.stable_id, []).append(test)
    return grouped


_NEXTEST_ROOT_FIELDS = {"rust-build-meta", "rust-suites", "test-count"}
_SUITE_FIELDS = {
    "binary-id",
    "binary-name",
    "binary-path",
    "build-platform",
    "cwd",
    "kind",
    "package-id",
    "package-name",
    "status",
    "testcases",
}
_TESTCASE_FIELDS = {"filter-match", "ignored", "kind"}


def capture_inventory(
    nextest_path: Path,
    source_revision: str,
    repo_root: Path,
    rust_version: str,
) -> Inventory:
    payload = _load_nextest(nextest_path)
    build_meta = payload["rust-build-meta"]
    if not isinstance(build_meta, dict):
        raise ValueError("nextest rust-build-meta must be an object")
    triple = _host_triple(build_meta)
    suites = payload["rust-suites"]
    if not isinstance(suites, dict):
        raise ValueError("nextest rust-suites must be an object")

    tests: list[TestIdentity] = []
    for suite_id, suite in sorted(suites.items()):
        if not isinstance(suite_id, str) or not isinstance(suite, dict):
            raise ValueError("nextest suites must map string ids to objects")
        _reject_unknown_fields(suite, _SUITE_FIELDS, f"nextest suite {suite_id}")
        suite_missing = sorted(_SUITE_FIELDS - set(suite))
        if suite_missing:
            raise ValueError(
                f"nextest suite {suite_id} is missing fields: {', '.join(suite_missing)}"
            )
        package = _nextest_string(suite, "package-name", suite_id)
        kind = _nextest_string(suite, "kind", suite_id)
        binary = "lib" if kind == "lib" else _nextest_string(
            suite, "binary-name", suite_id
        )
        build_platform = _nextest_string(suite, "build-platform", suite_id)
        suite_status = _nextest_string(suite, "status", suite_id)
        testcases = suite["testcases"]
        if not isinstance(testcases, dict):
            raise ValueError(f"nextest suite {suite_id} testcases must be an object")
        for qualified_name, testcase in sorted(testcases.items()):
            if not isinstance(qualified_name, str) or not isinstance(testcase, dict):
                raise ValueError(
                    f"nextest suite {suite_id} testcases must map names to objects"
                )
            _reject_unknown_fields(
                testcase,
                _TESTCASE_FIELDS,
                f"nextest testcase {suite_id}::{qualified_name}",
            )
            testcase_missing = sorted(_TESTCASE_FIELDS - set(testcase))
            if testcase_missing:
                raise ValueError(
                    f"nextest testcase {suite_id}::{qualified_name} is missing fields: "
                    f"{', '.join(testcase_missing)}"
                )
            if "::" not in qualified_name:
                module, function = "", qualified_name
            else:
                module, function = qualified_name.rsplit("::", 1)
            source, cfg, fixtures = _source_metadata(
                repo_root, package, module, function
            )
            filter_match = testcase["filter-match"]
            if not isinstance(filter_match, dict) or not isinstance(
                filter_match.get("status"), str
            ):
                raise ValueError(
                    f"nextest testcase {suite_id}::{qualified_name} has malformed filter-match"
                )
            tests.append(
                TestIdentity(
                    package=package,
                    binary=binary,
                    module=module,
                    function=function,
                    source=source,
                    cfg=cfg,
                    platform=f"{build_platform}:{triple}",
                    fixtures=fixtures,
                    skipped=(
                        suite_status != "listed"
                        or filter_match["status"] != "matches"
                    ),
                )
            )
    reported_count = payload["test-count"]
    if not isinstance(reported_count, int) or isinstance(reported_count, bool):
        raise ValueError("nextest test-count must be an integer")
    if reported_count != len(tests):
        raise ValueError(
            f"nextest test-count mismatch: reported {reported_count}, parsed {len(tests)}"
        )
    lock_path = repo_root / "Cargo.lock"
    try:
        lock_digest = hashlib.sha256(lock_path.read_bytes()).hexdigest()
    except OSError as error:
        raise ValueError(f"cannot read {lock_path}: {error}") from error
    return Inventory(
        schema_version=1,
        source_revision=source_revision,
        rust_version=rust_version,
        cargo_lock_sha256=lock_digest,
        tests=tuple(sorted(tests, key=lambda item: item.stable_id)),
    )


def capture_source_inventory(
    *,
    repo_root: Path,
    package: str,
    binary: str,
    source_revision: str,
    rust_version: str,
    root_source: Path | None = None,
) -> Inventory:
    package_root = repo_root / package
    root_source = root_source or package_root / "src" / "lib.rs"
    source_root = root_source.parent
    if not root_source.is_file():
        raise ValueError(f"source root does not exist: {root_source}")
    scanner = _RustTestScanner(repo_root, package_root, package, binary, rust_version)
    scanner.scan_file(root_source, (), (), source_root)
    try:
        lock_digest = hashlib.sha256((repo_root / "Cargo.lock").read_bytes()).hexdigest()
    except OSError as error:
        raise ValueError(f"cannot read {repo_root / 'Cargo.lock'}: {error}") from error
    return Inventory(
        schema_version=1,
        source_revision=source_revision,
        rust_version=rust_version,
        cargo_lock_sha256=lock_digest,
        tests=tuple(sorted(scanner.tests, key=lambda item: item.stable_id)),
    )


class _RustTestScanner:
    def __init__(
        self,
        repo_root: Path,
        package_root: Path,
        package: str,
        binary: str,
        rust_version: str,
    ) -> None:
        self.repo_root = repo_root.resolve()
        self.package_root = package_root.resolve()
        self.package = package
        self.binary = binary
        self.platform = f"target:{_rust_host(rust_version)}"
        self.tests: list[TestIdentity] = []
        self._visited: set[tuple[Path, tuple[str, ...]]] = set()

    def scan_file(
        self,
        path: Path,
        module: tuple[str, ...],
        inherited_cfg: tuple[str, ...],
        module_dir: Path,
    ) -> None:
        resolved = path.resolve()
        visit = (resolved, module)
        if visit in self._visited:
            raise ValueError(
                f"module source visited twice: {resolved.relative_to(self.repo_root)} as {'::'.join(module)}"
            )
        self._visited.add(visit)
        try:
            source = resolved.read_text(encoding="utf-8")
        except OSError as error:
            raise ValueError(f"cannot read module source {resolved}: {error}") from error
        masked = _mask_rust(source)
        self._scan_scope(
            resolved,
            source,
            masked,
            0,
            len(source),
            module,
            inherited_cfg,
            module_dir.resolve(),
        )

    def _scan_scope(
        self,
        path: Path,
        source: str,
        masked: str,
        start: int,
        end: int,
        module: tuple[str, ...],
        inherited_cfg: tuple[str, ...],
        module_dir: Path,
    ) -> None:
        position = start
        pending_attributes: list[str] = []
        fixture_constants: dict[str, tuple[str, ...]] = {}
        while position < end:
            if masked[position].isspace() or masked[position] == ";":
                if masked[position] == ";":
                    pending_attributes.clear()
                position += 1
                continue
            if masked.startswith("#[", position):
                attribute_end = _matching_delimiter(masked, position + 1, "[", "]")
                if attribute_end >= end:
                    raise ValueError(f"unterminated attribute in {path}")
                pending_attributes.append(source[position : attribute_end + 1])
                position = attribute_end + 1
                continue

            const_match = re.match(
                r"(?:(?:pub(?:\s*\([^)]*\))?)\s+)?const\s+(?!fn\b)([A-Za-z_][A-Za-z0-9_]*)\b",
                masked[position:end],
            )
            if const_match:
                const_end = masked.find(";", position + const_match.end(), end)
                if const_end < 0:
                    raise ValueError(f"unterminated const {const_match.group(1)} in {path}")
                fixtures = _fixture_paths(
                    self.repo_root,
                    self.package_root,
                    path,
                    source[position : const_end + 1],
                )
                if fixtures:
                    fixture_constants[const_match.group(1)] = fixtures
                position = const_end + 1
                pending_attributes.clear()
                continue

            module_match = re.match(
                r"(?:(?:pub(?:\s*\([^)]*\))?)\s+)?mod\s+([A-Za-z_][A-Za-z0-9_]*)\b",
                masked[position:end],
            )
            if module_match:
                child = module_match.group(1)
                after_name = position + module_match.end()
                after_name = _skip_space(masked, after_name, end)
                attributes = "\n".join(pending_attributes)
                child_cfg = inherited_cfg + _normalized_cfgs(attributes)
                child_module = module + (child,)
                if after_name < end and masked[after_name] == ";":
                    child_path = self._external_module_path(
                        path, module_dir, child, attributes
                    )
                    child_dir = (
                        child_path.parent
                        if child_path.name == "mod.rs"
                        else child_path.parent / child_path.stem
                    )
                    self.scan_file(child_path, child_module, child_cfg, child_dir)
                    position = after_name + 1
                    pending_attributes.clear()
                    continue
                if after_name < end and masked[after_name] == "{":
                    close = _matching_delimiter(masked, after_name, "{", "}")
                    if close >= end:
                        raise ValueError(f"unterminated inline module {child} in {path}")
                    self._scan_scope(
                        path,
                        source,
                        masked,
                        after_name + 1,
                        close,
                        child_module,
                        child_cfg,
                        module_dir / child,
                    )
                    position = close + 1
                    pending_attributes.clear()
                    continue

            function_match = re.match(
                r"(?:(?:pub(?:\s*\([^)]*\))?)\s+)?(?:async\s+)?fn\s+([A-Za-z_][A-Za-z0-9_]*)\b",
                masked[position:end],
            )
            if function_match:
                function = function_match.group(1)
                attributes = "\n".join(pending_attributes)
                body_start = _find_item_body(masked, position + function_match.end(), end)
                if body_start is None:
                    raise ValueError(f"function {function} has no body in {path}")
                body_end = _matching_delimiter(masked, body_start, "{", "}")
                if body_end >= end:
                    raise ValueError(f"unterminated function {function} in {path}")
                if _is_test_attribute(attributes):
                    cfg = inherited_cfg + _normalized_cfgs(attributes)
                    body = source[body_start : body_end + 1]
                    fixture_set = set(_fixture_paths(
                        self.repo_root,
                        self.package_root,
                        path,
                        body,
                    ))
                    for name, fixtures in fixture_constants.items():
                        if re.search(rf"\b{re.escape(name)}\b", body):
                            fixture_set.update(fixtures)
                    self.tests.append(
                        TestIdentity(
                            package=self.package,
                            binary=self.binary,
                            module="::".join(module),
                            function=function,
                            source=path.relative_to(self.repo_root).as_posix(),
                            cfg=" && ".join(dict.fromkeys(cfg)),
                            platform=self.platform,
                            fixtures=tuple(sorted(fixture_set)),
                            skipped=False,
                        )
                    )
                position = body_end + 1
                pending_attributes.clear()
                continue

            if masked[position] == "{":
                position = _matching_delimiter(masked, position, "{", "}") + 1
                pending_attributes.clear()
                continue
            if masked[position] == "}":
                return
            if not masked[position].isspace() and masked[position] not in "#":
                pending_attributes.clear()
            position += 1

    def _external_module_path(
        self, current_file: Path, module_dir: Path, child: str, attributes: str
    ) -> Path:
        path_match = re.search(r"#\[path\s*=\s*\"([^\"]+)\"\]", attributes)
        if path_match:
            candidates = {
                (current_file.parent / path_match.group(1)).resolve(),
                (module_dir / path_match.group(1)).resolve(),
            }
            existing = sorted(candidate for candidate in candidates if candidate.is_file())
            if len(existing) != 1:
                rendered = ", ".join(str(candidate) for candidate in sorted(candidates))
                raise ValueError(
                    f"path module {child} must resolve to exactly one source, tried: {rendered}"
                )
            return existing[0]
        candidates = (module_dir / f"{child}.rs", module_dir / child / "mod.rs")
        existing = [candidate for candidate in candidates if candidate.is_file()]
        if len(existing) != 1:
            rendered = ", ".join(str(candidate) for candidate in candidates)
            raise ValueError(
                f"module {child} must resolve to exactly one source, tried: {rendered}"
            )
        return existing[0]


def _rust_host(rust_version: str) -> str:
    match = re.search(r"^host:\s*(\S+)\s*$", rust_version, re.MULTILINE)
    if not match:
        raise ValueError("rustc provenance has no host triple")
    return match.group(1)


def _normalized_cfgs(attributes: str) -> tuple[str, ...]:
    normalized: list[str] = []
    for expression in _cfg_expressions(attributes):
        value = expression.strip()
        if value == "test":
            continue
        all_match = re.fullmatch(r"all\(\s*test\s*,\s*(.*)\)", value)
        if all_match:
            value = all_match.group(1).strip()
        normalized.append(value)
    return tuple(normalized)


def _is_test_attribute(attributes: str) -> bool:
    return bool(
        re.search(
            r"#\[(?:(?:tokio|async_std)::)?test(?:\s*\([^\]]*\))?\s*\]",
            attributes,
        )
    )


def _skip_space(source: str, position: int, end: int) -> int:
    while position < end and source[position].isspace():
        position += 1
    return position


def _find_item_body(source: str, position: int, end: int) -> int | None:
    parentheses = 0
    brackets = 0
    while position < end:
        character = source[position]
        if character == "(":
            parentheses += 1
        elif character == ")":
            parentheses -= 1
        elif character == "[":
            brackets += 1
        elif character == "]":
            brackets -= 1
        elif character == "{" and parentheses == 0 and brackets == 0:
            return position
        elif character == ";" and parentheses == 0 and brackets == 0:
            return None
        position += 1
    return None


def _matching_delimiter(
    source: str, start: int, opening: str, closing: str
) -> int:
    if start >= len(source) or source[start] != opening:
        raise ValueError(f"expected {opening} at offset {start}")
    depth = 0
    for position in range(start, len(source)):
        character = source[position]
        if character == opening:
            depth += 1
        elif character == closing:
            depth -= 1
            if depth == 0:
                return position
    return len(source)


def _mask_rust(source: str) -> str:
    output = list(source)
    position = 0
    length = len(source)
    while position < length:
        if source.startswith("//", position):
            end = source.find("\n", position)
            if end == -1:
                end = length
            _blank(output, position, end)
            position = end
            continue
        if source.startswith("/*", position):
            depth = 1
            end = position + 2
            while end < length and depth:
                if source.startswith("/*", end):
                    depth += 1
                    end += 2
                elif source.startswith("*/", end):
                    depth -= 1
                    end += 2
                else:
                    end += 1
            if depth:
                raise ValueError("unterminated Rust block comment")
            _blank(output, position, end)
            position = end
            continue
        raw_match = re.match(r"(?:b)?r(#+)?\"", source[position:])
        if raw_match:
            hashes = raw_match.group(1) or ""
            terminator = '"' + hashes
            content_start = position + raw_match.end()
            end = source.find(terminator, content_start)
            if end == -1:
                raise ValueError("unterminated Rust raw string")
            end += len(terminator)
            _blank(output, position, end)
            position = end
            continue
        char_start = position + 1 if source.startswith("b'", position) else position
        if char_start < length and source[char_start] == "'":
            value_start = char_start + 1
            char_end = None
            if value_start < length and source[value_start] == "\\":
                cursor = value_start + 1
                escaped = False
                while cursor < length and source[cursor] != "\n":
                    character = source[cursor]
                    cursor += 1
                    if escaped:
                        escaped = False
                    elif character == "\\":
                        escaped = True
                    elif character == "'":
                        char_end = cursor
                        break
            elif value_start + 1 < length and source[value_start + 1] == "'":
                char_end = value_start + 2
            if char_end is not None:
                _blank(output, position, char_end)
                position = char_end
                continue
        prefix_length = 2 if source.startswith('b"', position) else 1
        if source[position] == '"' or source.startswith('b"', position):
            end = position + prefix_length
            escaped = False
            while end < length:
                character = source[end]
                end += 1
                if escaped:
                    escaped = False
                elif character == "\\":
                    escaped = True
                elif character == '"':
                    break
            else:
                raise ValueError("unterminated Rust string")
            _blank(output, position, end)
            position = end
            continue
        position += 1
    return "".join(output)


def _blank(output: list[str], start: int, end: int) -> None:
    for position in range(start, end):
        if output[position] != "\n":
            output[position] = " "


def _load_nextest(path: Path) -> dict[str, Any]:
    try:
        raw = path.read_text(encoding="utf-8")
    except OSError as error:
        raise ValueError(f"cannot read nextest output {path}: {error}") from error
    try:
        payload = json.loads(raw)
    except json.JSONDecodeError:
        values = []
        try:
            for line in raw.splitlines():
                if line.strip():
                    values.append(json.loads(line))
        except json.JSONDecodeError as error:
            raise ValueError(f"malformed nextest JSON: {error}") from error
        if len(values) != 1:
            raise ValueError("nextest JSON must contain exactly one inventory object")
        payload = values[0]
    if not isinstance(payload, dict):
        raise ValueError("nextest output root must be an object")
    _reject_unknown_fields(payload, _NEXTEST_ROOT_FIELDS, "nextest output")
    missing = sorted(_NEXTEST_ROOT_FIELDS - set(payload))
    if missing:
        raise ValueError(f"nextest output is missing fields: {', '.join(missing)}")
    return payload


def _host_triple(build_meta: Mapping[str, Any]) -> str:
    try:
        triple = build_meta["platforms"]["host"]["platform"]["triple"]
    except (KeyError, TypeError) as error:
        raise ValueError("nextest build metadata has no host triple") from error
    if not isinstance(triple, str) or not triple:
        raise ValueError("nextest host triple must be a nonempty string")
    return triple


def _nextest_string(item: Mapping[str, Any], field: str, suite_id: str) -> str:
    value = item[field]
    if not isinstance(value, str) or not value:
        raise ValueError(f"nextest suite {suite_id} field {field} must be nonempty")
    return value


def _source_metadata(
    repo_root: Path, package: str, module: str, function: str
) -> tuple[str, str, tuple[str, ...]]:
    package_root = repo_root / package
    source_root = package_root / "src"
    if not source_root.is_dir():
        raise ValueError(f"source root does not exist for package {package}")
    module_parts = tuple(part for part in module.split("::") if part)
    candidates: list[Path] = []
    for length in range(len(module_parts), -1, -1):
        relative_parts = module_parts[:length]
        if relative_parts:
            candidates.extend(
                (
                    source_root.joinpath(*relative_parts).with_suffix(".rs"),
                    source_root.joinpath(*relative_parts, "mod.rs"),
                )
            )
        else:
            candidates.append(source_root / "lib.rs")
    function_pattern = re.compile(
        rf"\b(?:async\s+)?fn\s+{re.escape(function)}\s*(?:<[^>]*>)?\s*\("
    )
    matches = [
        path
        for path in candidates
        if path.is_file() and function_pattern.search(path.read_text(encoding="utf-8"))
    ]
    if not matches:
        for path in source_root.rglob("*.rs"):
            if function_pattern.search(path.read_text(encoding="utf-8")):
                matches.append(path)
    unique_matches = sorted(set(matches), key=lambda path: (-len(path.parts), str(path)))
    if len(unique_matches) != 1:
        rendered = ", ".join(str(path.relative_to(repo_root)) for path in unique_matches)
        raise ValueError(
            f"test source for {package}::{module}::{function} is not unique: {rendered}"
        )
    source_path = unique_matches[0]
    source_text = source_path.read_text(encoding="utf-8")
    function_match = function_pattern.search(source_text)
    assert function_match is not None
    attributes = _preceding_attributes(source_text, function_match.start())
    cfg_values = list(_cfg_expressions(attributes))
    cfg_values.extend(
        _module_cfg_expressions(source_root, module_parts, source_path)
    )
    fixtures = _fixture_paths(repo_root, package_root, source_path, source_text)
    return (
        source_path.relative_to(repo_root).as_posix(),
        " && ".join(dict.fromkeys(cfg_values)),
        fixtures,
    )


def _preceding_attributes(source: str, function_start: int) -> str:
    prefix = source[:function_start]
    lines = prefix.splitlines()
    selected: list[str] = []
    balance = 0
    while lines:
        line = lines.pop()
        stripped = line.strip()
        if not stripped and not selected:
            continue
        if stripped.startswith("#[") or balance > 0 or stripped.endswith("]"):
            selected.append(stripped)
            balance += stripped.count("]") - stripped.count("[")
            continue
        break
    return "\n".join(reversed(selected))


def _cfg_expressions(attributes: str) -> tuple[str, ...]:
    return tuple(
        " ".join(match.group(1).split())
        for match in re.finditer(r"#\[cfg\((.*?)\)\]", attributes, re.DOTALL)
    )


def _module_cfg_expressions(
    source_root: Path, module_parts: tuple[str, ...], source_path: Path
) -> tuple[str, ...]:
    expressions: list[str] = []
    for index, child in enumerate(module_parts):
        parent_parts = module_parts[:index]
        if parent_parts:
            parent_candidates = (
                source_root.joinpath(*parent_parts).with_suffix(".rs"),
                source_root.joinpath(*parent_parts, "mod.rs"),
            )
        else:
            parent_candidates = (source_root / "lib.rs",)
        parent = next((path for path in parent_candidates if path.is_file()), None)
        if parent is None or parent == source_path:
            continue
        text = parent.read_text(encoding="utf-8")
        declaration = re.search(
            rf"(?P<attrs>(?:\s*#\[[^\]]+\]\s*)*)"
            rf"(?:pub(?:\([^)]*\))?\s+)?mod\s+{re.escape(child)}\s*;",
            text,
        )
        if declaration:
            expressions.extend(_cfg_expressions(declaration.group("attrs")))
    return tuple(expressions)


def _fixture_paths(
    repo_root: Path, package_root: Path, source_path: Path, source_text: str
) -> tuple[str, ...]:
    fixtures: set[str] = set()
    for match in re.finditer(
        r"include_(?:str|bytes)!\(\s*\"([^\"]+)\"\s*\)", source_text
    ):
        resolved = (source_path.parent / match.group(1)).resolve()
        try:
            relative = resolved.relative_to(repo_root.resolve()).as_posix()
        except ValueError:
            raise ValueError(f"fixture escapes repository: {match.group(1)}") from None
        if not resolved.is_file():
            raise ValueError(f"missing fixture: {relative}")
        fixtures.add(relative)
    for match in re.finditer(
        r"include_(?:str|bytes)!\(\s*concat!\(\s*env!\(\"CARGO_MANIFEST_DIR\"\)\s*,\s*\"([^\"]+)\"\s*\)\s*\)",
        source_text,
    ):
        resolved = package_root / match.group(1).lstrip("/")
        try:
            resolved.resolve().relative_to(repo_root.resolve())
            relative = resolved.relative_to(repo_root).as_posix()
        except ValueError:
            raise ValueError(f"fixture escapes repository: {match.group(1)}") from None
        if not resolved.is_file():
            raise ValueError(f"missing fixture: {relative}")
        fixtures.add(relative)
    return tuple(sorted(fixtures))


def load_migrations(path: Path) -> dict[str, object]:
    try:
        payload = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as error:
        raise ValueError(f"cannot read migrations {path}: {error}") from error
    if not isinstance(payload, dict):
        raise ValueError("migrations root must be an object")
    migrations: dict[str, object] = {}
    for source, migration in payload.items():
        if not isinstance(source, str) or not source:
            raise ValueError("migration sources must be nonempty strings")
        destination = _migration_destination(migration)
        if isinstance(migration, Mapping):
            unknown = sorted(set(migration) - {"destination", "fixtures"})
            if unknown:
                raise ValueError(
                    f"migration {source} has unknown fields: {', '.join(unknown)}"
                )
            _migration_fixtures(migration, tuple(migration.get("fixtures", ())))
        if not destination:
            raise ValueError(f"migration destination for {source} must be nonempty")
        migrations[source] = migration
    return migrations


def _write_json(stream: TextIO, payload: Mapping[str, Any]) -> None:
    stream.write(json.dumps(payload, sort_keys=True) + "\n")


def _write_inventory(path: Path, value: Inventory) -> None:
    payload = value.to_json()
    lines = [
        "{",
        f'  "cargo_lock_sha256": {json.dumps(payload["cargo_lock_sha256"])},',
        f'  "rust_version": {json.dumps(payload["rust_version"])},',
        f'  "schema_version": {payload["schema_version"]},',
        f'  "source_revision": {json.dumps(payload["source_revision"])},',
        '  "tests": [',
    ]
    tests = payload["tests"]
    for index, test in enumerate(tests):
        suffix = "," if index + 1 < len(tests) else ""
        lines.append(
            "    "
            + json.dumps(test, separators=(",", ":"), sort_keys=True)
            + suffix
        )
    lines.extend(("  ]", "}"))
    serialized = "\n".join(lines) + "\n"
    try:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(serialized, encoding="utf-8")
    except OSError as error:
        raise ValueError(f"cannot write inventory {path}: {error}") from error


def _rust_version() -> str:
    try:
        process = subprocess.run(
            ["rustc", "-Vv"],
            check=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )
    except (OSError, subprocess.CalledProcessError) as error:
        raise ValueError(f"cannot read rustc provenance: {error}") from error
    return process.stdout.strip()


def _parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description="Capture and compare renderer test inventories"
    )
    subparsers = parser.add_subparsers(dest="command", required=True)
    capture = subparsers.add_parser("capture")
    capture.add_argument("--nextest", type=Path, required=True)
    capture.add_argument("--source-revision", required=True)
    capture.add_argument("--output", type=Path, required=True)
    capture.add_argument("--repo-root", type=Path, default=Path.cwd())
    capture_source = subparsers.add_parser("capture-source")
    capture_source.add_argument("--repo-root", type=Path, default=Path.cwd())
    capture_source.add_argument("--package", required=True)
    capture_source.add_argument("--binary", required=True)
    capture_source.add_argument("--source-revision", required=True)
    capture_source.add_argument("--rust-version")
    capture_source.add_argument("--root-source", type=Path)
    capture_source.add_argument("--output", type=Path, required=True)
    merge = subparsers.add_parser("merge")
    merge.add_argument("--input", type=Path, action="append", required=True)
    merge.add_argument("--output", type=Path, required=True)
    check = subparsers.add_parser("check")
    check.add_argument("--baseline", type=Path, required=True)
    check.add_argument("--candidate", type=Path, required=True)
    check.add_argument("--migrations", type=Path, required=True)
    return parser


def main(
    argv: Sequence[str] | None = None,
    *,
    stdout: TextIO = sys.stdout,
    stderr: TextIO = sys.stderr,
) -> int:
    try:
        arguments = _parser().parse_args(argv)
        if arguments.command == "capture":
            captured = capture_inventory(
                arguments.nextest,
                source_revision=arguments.source_revision,
                repo_root=arguments.repo_root.resolve(),
                rust_version=_rust_version(),
            )
            _write_inventory(arguments.output, captured)
            _write_json(
                stdout,
                {
                    "cargo_lock_sha256": captured.cargo_lock_sha256,
                    "ok": True,
                    "output": str(arguments.output),
                    "source_revision": captured.source_revision,
                    "test_count": len(captured.tests),
                },
            )
            return 0
        if arguments.command == "capture-source":
            captured = capture_source_inventory(
                repo_root=arguments.repo_root.resolve(),
                package=arguments.package,
                binary=arguments.binary,
                source_revision=arguments.source_revision,
                rust_version=arguments.rust_version or _rust_version(),
                root_source=arguments.root_source,
            )
            _write_inventory(arguments.output, captured)
            _write_json(
                stdout,
                {
                    "cargo_lock_sha256": captured.cargo_lock_sha256,
                    "mode": "source-graph",
                    "ok": True,
                    "output": str(arguments.output),
                    "source_revision": captured.source_revision,
                    "test_count": len(captured.tests),
                },
            )
            return 0
        if arguments.command == "merge":
            merged = merge_inventories(
                tuple(load_inventory(path) for path in arguments.input)
            )
            _write_inventory(arguments.output, merged)
            _write_json(
                stdout,
                {
                    "input_count": len(arguments.input),
                    "ok": True,
                    "output": str(arguments.output),
                    "test_count": len(merged.tests),
                },
            )
            return 0
        if arguments.command == "check":
            comparison = compare_inventory(
                load_inventory(arguments.baseline),
                load_inventory(arguments.candidate),
                load_migrations(arguments.migrations),
            )
            _write_json(stdout, comparison.to_json())
            return 0 if comparison.ok else 1
        raise ValueError(f"unsupported command: {arguments.command}")
    except ValueError as error:
        _write_json(stderr, {"error": str(error), "ok": False})
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
