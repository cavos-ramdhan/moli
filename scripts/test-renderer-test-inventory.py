import importlib.util
import io
import json
from pathlib import Path
import tempfile
import unittest


SCRIPT = Path(__file__).with_name("renderer-test-inventory.py")
SPEC = importlib.util.spec_from_file_location("renderer_test_inventory", SCRIPT)
inventory = importlib.util.module_from_spec(SPEC)
assert SPEC.loader is not None
SPEC.loader.exec_module(inventory)


class RendererTestInventoryTests(unittest.TestCase):
    def test_identity_is_stable_and_keeps_feature_platform_metadata(self):
        test = self._identity(
            "moli-renderer-v8::lib::script_vm::tests::opens",
            cfg='all(feature = "devtools", target_os = "linux")',
            platform="x86_64-unknown-linux-gnu",
        )

        self.assertEqual(
            test.stable_id,
            "moli-renderer-v8::lib::script_vm::tests::opens",
        )
        self.assertEqual(test.cfg, 'all(feature = "devtools", target_os = "linux")')
        self.assertEqual(test.platform, "x86_64-unknown-linux-gnu")

    def test_changed_prefix_requires_exactly_one_mapping(self):
        old = "moli-renderer-v8::lib::script_vm::tests::opens"
        new = "moli-renderer-v8-tests::script-vm-web-api::browser_api::opens"

        result = inventory.compare_inventory(
            baseline=self.inventory(old),
            candidate=self.inventory(new),
            migrations={old: new},
        )

        self.assertTrue(result.ok)
        self.assertEqual(result.accounted, 1)

    def test_migrated_source_and_destination_registered_together_are_duplicate(self):
        old = "moli-renderer-v8::lib::script_vm::tests::opens"
        new = "moli-renderer-v8-tests::script-vm-web-api::browser_api::opens"

        result = inventory.compare_inventory(
            baseline=self.inventory(old),
            candidate=self.inventory(old, new),
            migrations={old: new},
        )

        self.assertFalse(result.ok)
        self.assertEqual(result.duplicates, (old,))

    def test_duplicate_baseline_identity_fails(self):
        stable_id = "moli-renderer-v8::lib::script_vm::tests::opens"
        baseline = self.inventory(stable_id, stable_id)

        result = inventory.compare_inventory(baseline, self.inventory(stable_id), {})

        self.assertFalse(result.ok)
        self.assertEqual(result.duplicates, (stable_id,))

    def test_missing_candidate_identity_fails(self):
        stable_id = "moli-renderer-v8::lib::script_vm::tests::opens"

        result = inventory.compare_inventory(
            self.inventory(stable_id), self.inventory(), {}
        )

        self.assertFalse(result.ok)
        self.assertEqual(result.missing, (stable_id,))

    def test_duplicate_destination_mapping_fails(self):
        old_a = "moli-renderer-v8::lib::script_vm::tests::opens"
        old_b = "moli-renderer-v8::lib::script_vm::tests::closes"
        new = "moli-renderer-v8-tests::script-vm-web-api::browser_api::opens"

        result = inventory.compare_inventory(
            self.inventory(old_a, old_b),
            self.inventory(new),
            {old_a: new, old_b: new},
        )

        self.assertFalse(result.ok)
        self.assertEqual(result.duplicates, (new,))

    def test_unlisted_candidate_test_fails(self):
        old = "moli-renderer-v8::lib::script_vm::tests::opens"
        unexpected = "moli-renderer-v8-tests::script-vm-web-api::browser_api::extra"

        result = inventory.compare_inventory(
            self.inventory(old), self.inventory(old, unexpected), {}
        )

        self.assertFalse(result.ok)
        self.assertEqual(result.unlisted_new, (unexpected,))

    def test_changed_feature_condition_fails(self):
        stable_id = "moli-renderer-v8::lib::script_vm::tests::opens"
        baseline = self.inventory(stable_id, cfg='feature = "devtools"')
        candidate = self.inventory(stable_id, cfg='feature = "molio"')

        result = inventory.compare_inventory(baseline, candidate, {})

        self.assertFalse(result.ok)
        self.assertEqual(result.feature_drift, (stable_id,))

    def test_changed_platform_condition_fails(self):
        stable_id = "moli-renderer-v8::lib::script_vm::tests::opens"
        baseline = self.inventory(stable_id, platform="x86_64-unknown-linux-gnu")
        candidate = self.inventory(stable_id, platform="aarch64-unknown-linux-gnu")

        result = inventory.compare_inventory(baseline, candidate, {})

        self.assertFalse(result.ok)
        self.assertEqual(result.feature_drift, (stable_id,))

    def test_required_feature_skip_fails(self):
        stable_id = "moli-renderer-v8::lib::script_vm::tests::opens"
        baseline = self.inventory(stable_id)
        candidate = self.inventory(stable_id, skipped=True)

        result = inventory.compare_inventory(baseline, candidate, {})

        self.assertFalse(result.ok)
        self.assertEqual(result.skipped, (stable_id,))

    def test_fixture_drift_fails(self):
        stable_id = "moli-renderer-v8::lib::script_vm::tests::opens"
        baseline = self.inventory(stable_id, fixtures=("fixtures/open.html",))
        candidate = self.inventory(stable_id, fixtures=("fixtures/other.html",))

        result = inventory.compare_inventory(baseline, candidate, {})

        self.assertFalse(result.ok)
        self.assertEqual(result.feature_drift, (stable_id,))

    def test_explicit_fixture_migration_preserves_accounting(self):
        old = "moli-renderer-v8::lib::script_vm::tests::opens"
        new = "moli-renderer-v8-tests::script-vm-web-api::browser_api::opens"
        result = inventory.compare_inventory(
            self.inventory(old, fixtures=("moli-renderer-v8/tests/fixtures/open.js",)),
            self.inventory(new, fixtures=("moli-renderer-v8-tests/tests/fixtures/open.js",)),
            {
                old: {
                    "destination": new,
                    "fixtures": {
                        "moli-renderer-v8/tests/fixtures/open.js":
                            "moli-renderer-v8-tests/tests/fixtures/open.js"
                    },
                }
            },
        )

        self.assertTrue(result.ok)
        self.assertEqual(result.accounted, 1)

    def test_fixture_migration_rejects_unmapped_candidate_fixture(self):
        old = "moli-renderer-v8::lib::script_vm::tests::opens"
        new = "moli-renderer-v8-tests::script-vm-web-api::browser_api::opens"
        result = inventory.compare_inventory(
            self.inventory(old, fixtures=("moli-renderer-v8/tests/fixtures/open.js",)),
            self.inventory(new, fixtures=("moli-renderer-v8-tests/tests/fixtures/other.js",)),
            {
                old: {
                    "destination": new,
                    "fixtures": {
                        "moli-renderer-v8/tests/fixtures/open.js":
                            "moli-renderer-v8-tests/tests/fixtures/open.js"
                    },
                }
            },
        )

        self.assertFalse(result.ok)
        self.assertEqual(result.feature_drift, (old,))

    def test_merge_inventories_requires_matching_provenance_and_unique_ids(self):
        first = self.inventory("moli-renderer-v8::lib::tests::retained")
        second = self.inventory(
            "moli-renderer-v8-tests::script-vm-web-api::browser_api::migrated"
        )

        merged = inventory.merge_inventories((first, second))

        self.assertEqual(len(merged.tests), 2)
        self.assertEqual(merged.source_revision, first.source_revision)
        with self.assertRaisesRegex(ValueError, "duplicate stable test identity"):
            inventory.merge_inventories((first, first))
        with self.assertRaisesRegex(ValueError, "inventory provenance drift"):
            inventory.merge_inventories(
                (first, inventory.Inventory(**{**second.__dict__, "source_revision": "other"}))
            )

    def test_merge_cli_writes_one_provenance_bound_inventory(self):
        with tempfile.TemporaryDirectory() as temp_dir:
            root = Path(temp_dir)
            first = root / "first.json"
            second = root / "second.json"
            output = root / "merged.json"
            first.write_text(
                json.dumps(self.inventory("moli-renderer-v8::lib::tests::retained").to_json()),
                encoding="utf-8",
            )
            second.write_text(
                json.dumps(
                    self.inventory(
                        "moli-renderer-v8-tests::script-vm-web-api::browser_api::migrated"
                    ).to_json()
                ),
                encoding="utf-8",
            )
            stdout = io.StringIO()
            stderr = io.StringIO()

            code = inventory.main(
                [
                    "merge",
                    "--input",
                    str(first),
                    "--input",
                    str(second),
                    "--output",
                    str(output),
                ],
                stdout=stdout,
                stderr=stderr,
            )

            self.assertEqual(code, 0, stderr.getvalue())
            self.assertEqual(len(inventory.load_inventory(output).tests), 2)

    def test_capture_reads_nextest_and_source_metadata(self):
        nextest_payload = {
            "rust-build-meta": {
                "platforms": {
                    "host": {
                        "platform": {
                            "triple": "x86_64-unknown-linux-gnu",
                            "target-features": "unknown",
                        },
                        "libdir": {"status": "available", "path": "/toolchain/lib"},
                    },
                    "targets": [],
                },
                "target-directory": "/target",
                "build-directory": "/target",
                "base-output-directories": ["debug"],
                "non-test-binaries": {},
                "build-script-out-dirs": {},
                "build-script-info": {},
                "linked-paths": [],
                "target-platforms": [
                    {
                        "triple": "x86_64-unknown-linux-gnu",
                        "target-features": "unknown",
                    }
                ],
                "target-platform": None,
            },
            "test-count": 1,
            "rust-suites": {
                "moli-renderer-v8": {
                    "package-name": "moli-renderer-v8",
                    "binary-id": "moli-renderer-v8",
                    "binary-name": "moli_renderer_v8",
                    "package-id": "path+file:///repo/moli-renderer-v8#0.1.0",
                    "kind": "lib",
                    "binary-path": "/target/debug/moli_renderer_v8",
                    "build-platform": "target",
                    "cwd": "/repo/moli-renderer-v8",
                    "status": "listed",
                    "testcases": {
                        "script_vm::tests::browser_api::opens": {
                            "kind": "test",
                            "ignored": False,
                            "filter-match": {"status": "matches"},
                        }
                    },
                }
            },
        }

        with tempfile.TemporaryDirectory() as temp_dir:
            root = Path(temp_dir)
            source = root / "moli-renderer-v8/src/script_vm/tests/browser_api.rs"
            source.parent.mkdir(parents=True)
            source.write_text(
                '#[cfg(feature = "devtools")]\n'
                "#[test]\n"
                "fn opens() {\n"
                '    let _ = include_str!("fixtures/open.html");\n'
                "}\n",
                encoding="utf-8",
            )
            (source.parent / "fixtures").mkdir()
            (source.parent / "fixtures/open.html").write_text(
                "<!doctype html>\n", encoding="utf-8"
            )
            (root / "Cargo.lock").write_text("lock fixture\n", encoding="utf-8")
            nextest = root / "nextest.json"
            nextest.write_text(json.dumps(nextest_payload), encoding="utf-8")

            captured = inventory.capture_inventory(
                nextest,
                source_revision="a" * 40,
                repo_root=root,
                rust_version="rustc 1.96.1",
            )

        self.assertEqual(len(captured.tests), 1)
        test = captured.tests[0]
        self.assertEqual(
            test.stable_id,
            "moli-renderer-v8::lib::script_vm::tests::browser_api::opens",
        )
        self.assertEqual(
            test.source,
            "moli-renderer-v8/src/script_vm/tests/browser_api.rs",
        )
        self.assertEqual(test.cfg, 'feature = "devtools"')
        self.assertEqual(test.platform, "target:x86_64-unknown-linux-gnu")
        self.assertEqual(
            test.fixtures,
            ("moli-renderer-v8/src/script_vm/tests/fixtures/open.html",),
        )

    def test_source_capture_walks_inline_external_and_path_modules(self):
        with tempfile.TemporaryDirectory() as temp_dir:
            root = Path(temp_dir)
            source_root = root / "moli-renderer-v8/src"
            (source_root / "tests/fixtures").mkdir(parents=True)
            (root / "Cargo.lock").write_text("lock fixture\n", encoding="utf-8")
            (source_root / "lib.rs").write_text(
                "// mod ghost;\n"
                "const TEXT: &str = r#\"mod also_ghost { #[test] fn no() {} }\"#;\n"
                "pub fn initialize<'s>(value: &'s str) -> &'s str { value }\n"
                "mod helper;\n"
                "#[cfg(test)]\n"
                "mod tests {\n"
                "    #[test]\n"
                "    fn inline_case() {}\n"
                "    #[cfg(feature = \"devtools\")]\n"
                "    mod external;\n"
                "    #[path = \"split.rs\"]\n"
                "    mod split;\n"
                "}\n",
                encoding="utf-8",
            )
            (source_root / "tests/external.rs").write_text(
                "#[test]\n"
                "fn external_case() {\n"
                "    let brace = '{';\n"
                '    let _ = include_str!("fixtures/probe.html");\n'
                "    assert_eq!(brace, '{');\n"
                "}\n",
                encoding="utf-8",
            )
            (source_root / "tests/fixtures/probe.html").write_text(
                "<!doctype html>\n", encoding="utf-8"
            )
            (source_root / "tests/split.rs").write_text(
                "#[tokio::test]\nasync fn split_case() {}\n", encoding="utf-8"
            )
            (source_root / "helper_parts").mkdir()
            (source_root / "helper.rs").write_text(
                '#[path = "helper_parts/special.rs"]\nmod special;\n',
                encoding="utf-8",
            )
            (source_root / "helper_parts/special.rs").write_text(
                "#[test]\nfn path_from_file_case() {}\n", encoding="utf-8"
            )

            captured = inventory.capture_source_inventory(
                repo_root=root,
                package="moli-renderer-v8",
                binary="lib",
                source_revision="a" * 40,
                rust_version="rustc 1.96.1\nhost: x86_64-unknown-linux-gnu",
            )

        by_id = {test.stable_id: test for test in captured.tests}
        self.assertEqual(
            sorted(by_id),
            [
                "moli-renderer-v8::lib::helper::special::path_from_file_case",
                "moli-renderer-v8::lib::tests::external::external_case",
                "moli-renderer-v8::lib::tests::inline_case",
                "moli-renderer-v8::lib::tests::split::split_case",
            ],
        )
        external = by_id[
            "moli-renderer-v8::lib::tests::external::external_case"
        ]
        self.assertEqual(external.cfg, 'feature = "devtools"')
        self.assertEqual(
            external.fixtures,
            ("moli-renderer-v8/src/tests/fixtures/probe.html",),
        )
        self.assertEqual(
            by_id["moli-renderer-v8::lib::tests::split::split_case"].source,
            "moli-renderer-v8/src/tests/split.rs",
        )

    def test_load_inventory_rejects_unknown_fields(self):
        payload = self.inventory(
            "moli-renderer-v8::lib::script_vm::tests::opens"
        ).to_json()
        payload["tests"][0]["surprise"] = True

        with tempfile.TemporaryDirectory() as temp_dir:
            path = Path(temp_dir) / "inventory.json"
            path.write_text(json.dumps(payload), encoding="utf-8")

            with self.assertRaisesRegex(ValueError, "unknown fields"):
                inventory.load_inventory(path)

    def test_check_cli_returns_one_with_stable_mismatch_json(self):
        stable_id = "moli-renderer-v8::lib::script_vm::tests::opens"
        with tempfile.TemporaryDirectory() as temp_dir:
            root = Path(temp_dir)
            baseline = root / "baseline.json"
            candidate = root / "candidate.json"
            migrations = root / "migrations.json"
            baseline.write_text(
                json.dumps(self.inventory(stable_id).to_json()), encoding="utf-8"
            )
            candidate.write_text(
                json.dumps(self.inventory().to_json()), encoding="utf-8"
            )
            migrations.write_text("{}\n", encoding="utf-8")
            stdout = io.StringIO()
            stderr = io.StringIO()

            code = inventory.main(
                [
                    "check",
                    "--baseline",
                    str(baseline),
                    "--candidate",
                    str(candidate),
                    "--migrations",
                    str(migrations),
                ],
                stdout=stdout,
                stderr=stderr,
            )

        self.assertEqual(code, 1)
        self.assertEqual(stderr.getvalue(), "")
        self.assertEqual(
            json.loads(stdout.getvalue()),
            {
                "accounted": 0,
                "duplicates": [],
                "feature_drift": [],
                "missing": [stable_id],
                "ok": False,
                "skipped": [],
                "unlisted_new": [],
            },
        )
        self.assertEqual(
            stdout.getvalue(),
            json.dumps(json.loads(stdout.getvalue()), sort_keys=True) + "\n",
        )

    def test_check_cli_returns_two_for_malformed_inventory(self):
        with tempfile.TemporaryDirectory() as temp_dir:
            root = Path(temp_dir)
            baseline = root / "baseline.json"
            candidate = root / "candidate.json"
            migrations = root / "migrations.json"
            baseline.write_text("[]\n", encoding="utf-8")
            candidate.write_text(
                json.dumps(self.inventory().to_json()), encoding="utf-8"
            )
            migrations.write_text("{}\n", encoding="utf-8")
            stdout = io.StringIO()
            stderr = io.StringIO()

            code = inventory.main(
                [
                    "check",
                    "--baseline",
                    str(baseline),
                    "--candidate",
                    str(candidate),
                    "--migrations",
                    str(migrations),
                ],
                stdout=stdout,
                stderr=stderr,
            )

        self.assertEqual(code, 2)
        self.assertEqual(stdout.getvalue(), "")
        error = json.loads(stderr.getvalue())
        self.assertEqual(error["ok"], False)
        self.assertIn("inventory root must be an object", error["error"])

    def test_source_capture_cli_writes_generated_inventory(self):
        with tempfile.TemporaryDirectory() as temp_dir:
            root = Path(temp_dir)
            source_root = root / "moli-renderer-v8/src"
            source_root.mkdir(parents=True)
            (root / "Cargo.lock").write_text("lock fixture\n", encoding="utf-8")
            (source_root / "lib.rs").write_text(
                "#[cfg(test)]\nmod tests { #[test] fn one() {} }\n",
                encoding="utf-8",
            )
            output = root / "baseline.json"
            stdout = io.StringIO()
            stderr = io.StringIO()

            code = inventory.main(
                [
                    "capture-source",
                    "--repo-root",
                    str(root),
                    "--package",
                    "moli-renderer-v8",
                    "--binary",
                    "lib",
                    "--source-revision",
                    "a" * 40,
                    "--rust-version",
                    "rustc 1.96.1\nhost: x86_64-unknown-linux-gnu",
                    "--output",
                    str(output),
                ],
                stdout=stdout,
                stderr=stderr,
            )

            captured = inventory.load_inventory(output)

        self.assertEqual(code, 0)
        self.assertEqual(stderr.getvalue(), "")
        self.assertEqual(len(captured.tests), 1)
        self.assertEqual(
            captured.tests[0].stable_id,
            "moli-renderer-v8::lib::tests::one",
        )
        self.assertEqual(json.loads(stdout.getvalue())["test_count"], 1)

    def test_source_capture_reads_explicit_integration_target_root(self):
        with tempfile.TemporaryDirectory() as temp_dir:
            root = Path(temp_dir)
            package = root / "moli-renderer-v8-tests"
            target = package / "tests" / "script_vm_web_api.rs"
            target.parent.mkdir(parents=True)
            (root / "Cargo.lock").write_text("lock fixture\n", encoding="utf-8")
            target.write_text(
                "#[path = \"script_vm_web_api/dictionary.rs\"] mod dictionary;\n",
                encoding="utf-8",
            )
            module = target.parent / "script_vm_web_api" / "dictionary.rs"
            module.parent.mkdir()
            module.write_text("#[test] fn converts_dictionary() {}\n", encoding="utf-8")

            captured = inventory.capture_source_inventory(
                repo_root=root,
                package="moli-renderer-v8-tests",
                binary="script-vm-web-api",
                source_revision="revision",
                rust_version="rustc 1.96.1\nhost: x86_64-unknown-linux-gnu",
                root_source=target,
            )

        self.assertEqual(
            captured.tests[0].stable_id,
            "moli-renderer-v8-tests::script-vm-web-api::dictionary::converts_dictionary",
        )

    def test_source_capture_attributes_constant_backed_fixture_to_test(self):
        with tempfile.TemporaryDirectory() as temp_dir:
            root = Path(temp_dir)
            source_root = root / "moli-renderer-v8/src"
            fixture = source_root / "tests/message_port_lifecycle.js"
            fixture.parent.mkdir(parents=True)
            fixture.write_text("globalThis.probe = true;\n", encoding="utf-8")
            (root / "Cargo.lock").write_text("lock fixture\n", encoding="utf-8")
            (source_root / "lib.rs").write_text(
                "#[cfg(test)]\n"
                "mod tests {\n"
                "    const fn helper() -> bool { true }\n"
                "    const LIFECYCLE_PROBE: &str = include_str!(\"tests/message_port_lifecycle.js\");\n"
                "    #[test]\n"
                "    fn uses_probe() { assert!(helper()); let _ = LIFECYCLE_PROBE; }\n"
                "}\n",
                encoding="utf-8",
            )

            captured = inventory.capture_source_inventory(
                repo_root=root,
                package="moli-renderer-v8",
                binary="lib",
                source_revision="revision",
                rust_version="rustc 1.96.1\nhost: x86_64-unknown-linux-gnu",
            )

        self.assertEqual(
            captured.tests[0].fixtures,
            ("moli-renderer-v8/src/tests/message_port_lifecycle.js",),
        )

    def test_source_capture_rejects_missing_fixture(self):
        with tempfile.TemporaryDirectory() as temp_dir:
            root = Path(temp_dir)
            source_root = root / "moli-renderer-v8/src"
            source_root.mkdir(parents=True)
            (root / "Cargo.lock").write_text("lock fixture\n", encoding="utf-8")
            (source_root / "lib.rs").write_text(
                "#[cfg(test)]\n"
                "mod tests {\n"
                "    #[test]\n"
                "    fn missing_probe() { let _ = include_str!(\"missing.js\"); }\n"
                "}\n",
                encoding="utf-8",
            )

            with self.assertRaisesRegex(ValueError, "missing fixture"):
                inventory.capture_source_inventory(
                    repo_root=root,
                    package="moli-renderer-v8",
                    binary="lib",
                    source_revision="revision",
                    rust_version="rustc 1.96.1\nhost: x86_64-unknown-linux-gnu",
                )

    def inventory(
        self, *stable_ids, cfg="", platform="", fixtures=(), skipped=False
    ):
        return inventory.Inventory(
            schema_version=1,
            source_revision="a" * 40,
            rust_version="rustc 1.96.1",
            cargo_lock_sha256="b" * 64,
            tests=tuple(
                self._identity(
                    stable_id,
                    cfg=cfg,
                    platform=platform,
                    fixtures=fixtures,
                    skipped=skipped,
                )
                for stable_id in stable_ids
            ),
        )

    def _identity(
        self, stable_id, cfg="", platform="", fixtures=(), skipped=False
    ):
        package, binary, qualified_name = stable_id.split("::", 2)
        module, function = qualified_name.rsplit("::", 1)
        return inventory.TestIdentity(
            package=package,
            binary=binary,
            module=module,
            function=function,
            source="moli-renderer-v8/src/script_vm/tests.rs",
            cfg=cfg,
            platform=platform,
            fixtures=tuple(fixtures),
            skipped=skipped,
        )


if __name__ == "__main__":
    unittest.main()
