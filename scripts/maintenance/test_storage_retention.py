import importlib.util
from pathlib import Path
import os
import subprocess
import tempfile
import time
import unittest
from unittest.mock import patch
from contextlib import redirect_stdout
import io
import json

spec = importlib.util.spec_from_file_location("retention", Path(__file__).with_name("storage-retention.py"))
retention = importlib.util.module_from_spec(spec)
spec.loader.exec_module(retention)


class RetentionTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        self.now = time.time()
        self.profile = self.root / "artifacts/temp-test-archive" / ("browsphere-cross-site-" + "a"*32)
        self.cache = self.profile / "WebView2/EBWebView/Default/Cache"
        self.cache.mkdir(parents=True)
        self.data = self.cache / "data"
        self.data.write_bytes(b"cache")
        self.evidence = self.profile / "Local/BrowsphereAI/logs/results.jsonl"
        self.evidence.parent.mkdir(parents=True)
        self.evidence.write_text("evidence")
        self.debug = self.root / "target/debug"
        self.debug.mkdir(parents=True)
        (self.debug / "deps").write_bytes(b"debug")
        for name in retention.CARGO_LOCKS:
            (self.debug / name).touch()
        for p in (self.cache, self.data, self.debug, self.debug / "deps", *(self.debug / n for n in retention.CARGO_LOCKS)):
            old = self.now - 8 * retention.DAY
            os.utime(p, (old, old))
        for name in ("dist", "target/release", "src-tauri/bundled-ai"):
            p = self.root / name
            p.mkdir(parents=True)
            (p / "keep").write_text("keep")

    def tearDown(self):
        self.temp.cleanup()

    def plan(self, **kwargs):
        return retention.make_plan(self.root, self.now, 1, 7, **kwargs)

    def test_automatic_build_retention_keeps_shared_debug(self):
        (self.root / "Cargo.toml").write_text("[workspace]")
        (self.root / "src-tauri").mkdir(exist_ok=True)
        output = io.StringIO()
        with patch.object(retention, "ROOT", self.root), patch.object(retention, "process_guard"), patch.object(retention, "ensure_untracked"), redirect_stdout(output):
            self.assertEqual(retention.main(["--build", "--apply", "--debug-budget-gib", "0.000000001"]), 0)
        self.assertTrue(self.debug.exists())
        self.assertFalse(self.cache.exists())
        self.assertIn("explicit idle-only", output.getvalue())

    def test_opt_in_prunes_stale_debug(self):
        (self.root / "Cargo.toml").write_text("[workspace]")
        (self.root / "src-tauri").mkdir(exist_ok=True)
        with patch.object(retention, "ROOT", self.root), patch.object(retention, "process_guard"), patch.object(retention, "ensure_untracked"), redirect_stdout(io.StringIO()):
            self.assertEqual(retention.main(["--build", "--apply", "--prune-debug", "--debug-budget-gib", "0.000000001"]), 0)
        self.assertTrue(self.debug.exists())
        self.assertFalse((self.debug / "deps").exists())
        self.assertTrue(all((self.debug / name).exists() for name in retention.CARGO_LOCKS))
        self.assertTrue(self.evidence.exists())

    def test_archive_scope(self):
        actions, _ = self.plan()
        self.assertEqual([p for p, _, _ in actions], [self.cache])
        self.assertTrue(self.evidence.exists())
        self.assertTrue(self.data.exists())

    def test_build_budget(self):
        actions, _ = self.plan(build=True)
        self.assertEqual({p for p, _, _ in actions}, {self.cache, self.debug})
        self.assertNotIn(self.root / "target/release", [p for p, _, _ in actions])

    def test_recent_debug_is_retained(self):
        os.utime(self.debug / "deps", None)
        actions, skipped = self.plan(build=True)
        self.assertNotIn(self.debug, [p for p, _, _ in actions])
        self.assertTrue(skipped)

    def test_under_budget(self):
        actions, _ = retention.make_plan(self.root, self.now, 100, 7, build=True)
        self.assertNotIn(self.debug, [p for p, _, _ in actions])

    def test_owned_profile_requires_marker(self):
        with self.assertRaises(ValueError):
            retention.validate_profile(self.profile, self.profile.parent)
        (self.profile / ".browsphere-disposable-profile").write_text("browsphere-test-v1", encoding="ascii")
        retention.validate_profile(self.profile, self.profile.parent)

    def test_profile_immediate_cache_plan(self):
        os.utime(self.data, None)
        actions, _ = self.plan(profile=self.profile)
        self.assertEqual([p for p, _, _ in actions], [self.cache])

    def test_unrecognized_profile_ignored(self):
        self.profile.rename(self.profile.with_name("ordinary-profile"))
        self.assertEqual(self.plan()[0], [])

    def test_apply_preserves_evidence_and_release(self):
        actions, _ = self.plan(build=True)
        removed, errors = retention.apply_plan(actions, self.root, lambda: None, lambda _: None)
        self.assertEqual(removed, 10)
        self.assertEqual(errors, [])
        self.assertFalse(self.cache.exists())
        self.assertTrue(self.debug.exists())
        self.assertFalse((self.debug / "deps").exists())
        self.assertTrue(all((self.debug / name).exists() for name in retention.CARGO_LOCKS))
        for p in (self.evidence, self.root / "dist/keep", self.root / "target/release/keep",
                  self.root / "src-tauri/bundled-ai/keep"):
            self.assertTrue(p.exists())

    def test_changed_cache_not_deleted(self):
        actions, _ = self.plan()
        self.data.write_bytes(b"changed")
        removed, errors = retention.apply_plan(actions, self.root, lambda: None, lambda _: None)
        self.assertEqual(removed, 0)
        self.assertTrue(errors)
        self.assertTrue(self.data.exists())

    def test_tracked_content_refused(self):
        actions, _ = self.plan()
        def tracked(_):
            raise RuntimeError("tracked")
        removed, errors = retention.apply_plan(actions, self.root, lambda: None, tracked)
        self.assertEqual(removed, 0)
        self.assertTrue(errors)
        self.assertTrue(self.data.exists())

    def test_busy_debug_not_deleted(self):
        actions, _ = self.plan(build=True)
        def busy():
            raise RuntimeError("active build")
        removed, errors = retention.apply_plan(actions, self.root, busy, lambda _: None)
        self.assertEqual(removed, 5)
        self.assertTrue(errors)
        self.assertTrue(self.debug.exists())

    def test_missing_native_lock_refuses_cleanup(self):
        (self.debug / retention.CARGO_LOCKS[0]).unlink()
        actions, _ = self.plan(build=True)
        # Directory mtime changed; make it eligible again.
        old = self.now - 8 * retention.DAY
        os.utime(self.debug, (old, old))
        actions, _ = self.plan(build=True)
        removed, errors = retention.apply_plan(actions, self.root, lambda: None, lambda _: None)
        self.assertEqual(removed, 5)
        self.assertTrue(errors)
        self.assertTrue((self.debug / "deps").exists())

    def test_unknown_debug_content_preserved(self):
        evidence = self.debug / "manual-evidence.txt"
        evidence.write_text("keep")
        old = self.now - 8 * retention.DAY
        os.utime(evidence, (old, old))
        os.utime(self.debug, (old, old))
        actions, _ = self.plan(build=True)
        removed, errors = retention.apply_plan(actions, self.root, lambda: None, lambda _: None)
        self.assertEqual(removed, 10)
        self.assertEqual(errors, [])
        self.assertEqual(evidence.read_text(), "keep")

    def test_linked_cache_not_admitted(self):
        target = self.root / "outside"
        target.mkdir()
        try:
            (self.cache / "link").symlink_to(target, target_is_directory=True)
        except OSError:
            if os.name != "nt":
                raise
            result = subprocess.run(["cmd.exe", "/c", "mklink", "/J", str(self.cache / "link"), str(target)],
                                    capture_output=True)
            if result.returncode:
                self.skipTest("Symlink/junction unavailable")
        self.assertEqual(self.plan()[0], [])
        self.assertTrue(target.exists())


if __name__ == "__main__":
    unittest.main()
