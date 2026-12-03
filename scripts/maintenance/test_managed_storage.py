"""Windows acceptance tests for managed storage (not browser autonomy tests)."""
import importlib.util
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("managed", Path(__file__).with_name("run-managed.py"))
managed = importlib.util.module_from_spec(spec)
spec.loader.exec_module(managed)
r = managed.r


class ManagedTests(unittest.TestCase):
    def test_all_powershell_run_entrypoints_resolve(self):
        paths = list((r.ROOT / "tests/e2e").glob("run-*.ps1"))
        self.assertGreaterEqual(len(paths), 22)
        for path in paths:
            self.assertEqual(managed.command_for("test", [path.name])[-1], str(path))

    def test_path_traversal_rejected(self):
        with self.assertRaises(ValueError):
            managed.command_for("test", ["../run-lucia-cross-site-live.ps1"])

    def test_independent_process_lock(self):
        command = [sys.executable, str(Path(r.__file__)), "--build"]
        with r.maintenance_lock():
            result = subprocess.run(command, capture_output=True, text=True, timeout=15)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("Storage lock busy", result.stderr)
        with r.maintenance_lock():
            pass

    def test_lock_released_after_owner_termination(self):
        child_code = """
import importlib.util, time
s=importlib.util.spec_from_file_location('r',%r)
r=importlib.util.module_from_spec(s); s.loader.exec_module(r)
with r.maintenance_lock():
    print('LOCKED',flush=True)
    time.sleep(30)
""" % str(Path(r.__file__))
        child = subprocess.Popen([sys.executable, "-u", "-c", child_code],
                                 stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        try:
            self.assertEqual(child.stdout.readline().strip(), "LOCKED")
            with self.assertRaisesRegex(RuntimeError, "Storage lock busy"):
                with r.maintenance_lock():
                    pass
        finally:
            child.terminate()
            child.wait(timeout=10)
            child.stdout.close()
            child.stderr.close()
        with r.maintenance_lock():
            pass

    def test_owned_profile_measurement_three_runs(self):
        with tempfile.TemporaryDirectory() as directory:
            helper = r.ROOT / "scripts/maintenance/test-profile-storage.ps1"
            command = r"""
$ErrorActionPreference='Stop'
. '%s'
$p=Join-Path $env:TEMP ('browsphere-retention-fixture-'+[Guid]::NewGuid().ToString('N'))
$cache=Join-Path $p 'WebView2\EBWebView\Default\Cache'
$logs=Join-Path $p 'Local\BrowsphereAI\logs'
New-Item -ItemType Directory -Force $cache,$logs|Out-Null
[IO.File]::WriteAllBytes((Join-Path $cache 'payload.bin'),(New-Object byte[] 65536))
[IO.File]::WriteAllText((Join-Path $logs 'result.jsonl'),'evidence')
Initialize-BrowsphereTestStorage $p
Complete-BrowsphereTestStorage $p $null '%s'
""" % (helper, r.ROOT)
            cmd = ["powershell.exe", "-NoProfile", "-Command", command]
            with patch.dict(os.environ, {"TEMP": directory}), patch.object(managed, "command_for", return_value=cmd):
                records = managed.run("test", ["fixture"], 3, False)
            self.assertEqual(len(records), 3)
            for record in records:
                self.assertEqual(record["exit_code"], 0)
                self.assertEqual(len(record["profile_cleanup"]), 1)
                result = record["profile_cleanup"][0]
                self.assertEqual(result["cache_bytes_removed"], 65536)
                self.assertEqual(result["profile_bytes_before"]-result["profile_bytes_after"], 65536)
                self.assertEqual(result["errors"], [])
                self.assertEqual((Path(directory)/result["profile"]/"Local/BrowsphereAI/logs/result.jsonl").read_text(), "evidence")
            print("3 fixture runs: 196608 logical cache bytes removed, evidence intact",flush=True)

    def test_native_python_profile_marker_and_cleanup(self):
        helper = r.ROOT / "tests/e2e/test_profile_storage.py"
        spec = importlib.util.spec_from_file_location("profile_storage", helper)
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        with tempfile.TemporaryDirectory() as directory:
            token = "b"*32
            with patch.dict(os.environ, {"BROWSPHERE_STORAGE_RUN_ID": token}), patch.object(module.tempfile, "gettempdir", return_value=directory):
                profile = module.create_profile("browsphere-toolbar-")
                self.assertEqual((profile / ".browsphere-storage-run").read_text(), token)
                cache = profile / "WebView2/EBWebView/Default/Cache"
                cache.mkdir(parents=True)
                (cache / "data").write_bytes(b"cache")
                evidence = profile / "native.log"
                evidence.write_text("evidence")
                module.finish_profile(profile)
                self.assertTrue(cache.exists())  # managed parent owns cleanup
                with r.maintenance_lock():
                    result = managed.clean_owned(token, Path(directory))
                self.assertEqual(result[0]["cache_bytes_removed"], 5)
                self.assertTrue(evidence.exists())

    def test_resource_gate_does_not_launch(self):
        with patch.object(managed, "preflight", return_value=512), patch.object(managed, "command_for", return_value=["invalid-executable"]):
            records = managed.run("test", ["fixture"], 3, True)
        self.assertTrue(all(x["status"]=="resource_blocked" and not x["launched"] for x in records))


if __name__ == "__main__":
    unittest.main()
