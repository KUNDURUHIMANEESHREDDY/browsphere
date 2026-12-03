"""Native Cargo interop acceptance on Windows, using a throwaway library."""
import importlib.util
import os
from pathlib import Path
import subprocess
import tempfile
import time
import unittest

spec = importlib.util.spec_from_file_location("retention", Path(__file__).with_name("storage-retention.py"))
r = importlib.util.module_from_spec(spec)
spec.loader.exec_module(r)


@unittest.skipUnless(os.name == "nt", "Windows Cargo lock test")
class NativeCargoLockTests(unittest.TestCase):
    def test_profile_compilation_and_native_contention(self):
        with tempfile.TemporaryDirectory(prefix="browsphere-cargo-interop-") as directory:
            root = Path(directory)
            (root / "src").mkdir()
            profiles = (r.ROOT / "Cargo.toml").read_text().split("[profile.dev]", 1)[1]
            (root / "Cargo.toml").write_text(
                '[package]\nname="retention-probe"\nversion="0.1.0"\nedition="2021"\n[profile.dev]' + profiles
            )
            (root / "src/lib.rs").write_text("pub fn probe() -> u32 { 42 }\n#[test] fn works() { assert_eq!(probe(),42); }\n")
            env = os.environ.copy()
            for name in ("CARGO_TARGET_DIR", "CARGO_BUILD_BUILD_DIR", "RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS"):
                env.pop(name, None)
            def cargo(*args):
                return subprocess.run(["cargo", *args, "--offline", "-j", "1", "-v"],
                                      cwd=root, env=env, capture_output=True, text=True, timeout=45)
            for args in (("build", "--lib"), ("check", "--tests")):
                result = cargo(*args)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertIn("debuginfo=line-tables-only", result.stderr)
                self.assertNotIn("-C incremental=", result.stderr)
            debug = root / "target/debug"
            locks_before = {name: (debug / name).stat().st_ino for name in r.CARGO_LOCKS}
            with r.cargo_debug_lock(debug):
                child = subprocess.Popen(["cargo", "build", "--lib", "--offline", "-j", "1"],
                                         cwd=root, env=env, stdout=subprocess.PIPE,
                                         stderr=subprocess.PIPE, text=True)
                try:
                    time.sleep(2)
                    self.assertIsNone(child.poll(), "Plain Cargo did not wait for maintenance")
                except BaseException:
                    child.kill()
                    child.communicate()
                    raise
            out, err = child.communicate(timeout=30)
            self.assertEqual(child.returncode, 0, err)
            self.assertIn("Blocking waiting for file lock", err)
            # A real Cargo-created cache can be pruned without replacing lock files.
            expected = r.inventory(debug)
            removed = r.prune_debug_caches(debug, expected, lambda: None, lambda _: None)
            self.assertGreater(removed, 0)
            self.assertEqual({name: (debug / name).stat().st_ino for name in r.CARGO_LOCKS}, locks_before)
            self.assertEqual(cargo("build", "--lib").returncode, 0)
            print("Raw Cargo contention, cache prune, and subsequent compilation passed", flush=True)


if __name__ == "__main__":
    unittest.main()
