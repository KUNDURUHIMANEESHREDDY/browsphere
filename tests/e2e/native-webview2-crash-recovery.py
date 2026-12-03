"""Verify installed Browsphere survives an isolated WebView2 renderer crash."""
import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path
from test_profile_storage import create_profile, finish_profile

import psutil
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[2]
EXE = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else Path(os.environ["LOCALAPPDATA"]) / "Browsphere" / "browsphere-core.exe"


def wait_for(fn, label, timeout=15):
    deadline = time.monotonic() + timeout
    last = None
    while time.monotonic() < deadline:
        try:
            if fn():
                return
        except Exception as exc:
            last = exc
        time.sleep(0.2)
    raise AssertionError(f"Timed out: {label}; last={last}")


def json_lines(path):
    if not path.exists():
        return []
    out = []
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        try:
            out.append(json.loads(line))
        except json.JSONDecodeError:
            pass
    return out


def isolated_renderers(profile):
    needle = str(profile).lower()
    result = []
    for proc in psutil.process_iter(["pid", "name", "cmdline"]):
        try:
            if (proc.info["name"] or "").lower() != "msedgewebview2.exe":
                continue
            cmd = " ".join(proc.info["cmdline"] or [])
            if "--type=renderer" in cmd and needle in cmd.lower():
                result.append(proc)
        except (psutil.NoSuchProcess, psutil.AccessDenied):
            pass
    return result


def run():
    if not EXE.is_file():
        raise FileNotFoundError(EXE)
    profile = create_profile("browsphere-crash-recovery-")
    roaming, local, webview = (profile / "Roaming", profile / "Local", profile / "WebView2")
    for folder in (roaming, local, webview):
        folder.mkdir()
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        port = listener.getsockname()[1]
    env = os.environ.copy()
    env["APPDATA"] = str(roaming)
    env["LOCALAPPDATA"] = str(local)
    env["WEBVIEW2_USER_DATA_FOLDER"] = str(webview)
    env["WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS"] = f"--remote-debugging-port={port} --remote-debugging-address=127.0.0.1"
    env["BROWSPHERE_E2E_CDP"] = "1"
    env["LUCIA_CDP_PORT"] = str(port)
    endpoint = f"http://127.0.0.1:{port}"
    crash_log = local / "BrowsphereAI" / "logs" / "crash.jsonl"
    runtime_log = local / "BrowsphereAI" / "logs" / "runtime.jsonl"
    proc = subprocess.Popen([str(EXE)], cwd=ROOT, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    passed = False
    print(f"Isolated crash test profile: {profile}", flush=True)
    try:
        def chrome_target():
            with urllib.request.urlopen(endpoint + "/json/list", timeout=1) as response:
                return any("tauri.localhost" in item.get("url", "") for item in json.load(response))

        wait_for(chrome_target, "initial chrome CDP target", 25)
        wait_for(lambda: len(isolated_renderers(webview)) > 0, "isolated WebView2 renderer", 15)

        chrome_failed = False
        for _ in range(4):
            renderers = isolated_renderers(webview)
            if not renderers:
                time.sleep(0.5)
                continue
            victim = renderers[0]
            print(f"KILL_RENDERER={victim.pid}", flush=True)
            victim.kill()
            try:
                victim.wait(3)
            except psutil.Error:
                pass
            time.sleep(0.8)
            events = json_lines(crash_log)
            chrome_failed = any(
                event.get("event") == "webview_process_failed"
                and event.get("fields", {}).get("component") == "chrome"
                for event in events
            )
            if chrome_failed:
                break
            if proc.poll() is not None:
                raise AssertionError(f"Browsphere exited after renderer kill: {proc.returncode}")

        assert chrome_failed, "No chrome ProcessFailed diagnostic was recorded"

        def reload_confirmed():
            return any(
                event.get("event") == "webview_reload_requested"
                and event.get("fields", {}).get("component") == "chrome"
                and event.get("fields", {}).get("outcome") is True
                for event in json_lines(runtime_log)
            )

        wait_for(reload_confirmed, "accepted chrome reload request", 10)

        def recovery_verified():
            if any(event.get("event") == "webview_recovery_exhausted"
                   and event.get("fields", {}).get("component") == "chrome"
                   for event in json_lines(local / "BrowsphereAI" / "logs" / "errors.jsonl")):
                return False
            return any(event.get("event") == "webview_recovery_verified"
                       and event.get("fields", {}).get("component") == "chrome"
                       and event.get("fields", {}).get("outcome") is True
                       for event in json_lines(runtime_log))

        # A successful HRESULT is NOT a recovered renderer. Require native
        # readback of the trusted chrome and then independently test CDP.
        wait_for(recovery_verified, "native verified chrome recovery", 30)
        reloads = [event for event in json_lines(runtime_log)
                   if event.get("event") == "webview_reload_requested"
                   and event.get("fields", {}).get("component") == "chrome"]
        assert 1 <= len(reloads) <= 2, "Recovery must be bounded to two reload requests"
        wait_for(chrome_target, "recovered chrome CDP target", 25)
        with sync_playwright() as playwright:
            browser = playwright.chromium.connect_over_cdp(endpoint, timeout=10000)
            page = next(p for c in browser.contexts for p in c.pages if "tauri.localhost" in p.url)
            wait_for(lambda: page.evaluate(
                "() => !!(window.aetherBridge?.isNative && document.querySelector('.tt-tab'))"),
                "recovered interactive application chrome", 15)
        assert proc.poll() is None, f"Browsphere exited during renderer recovery: {proc.returncode}"
        passed = True
        print("WEBVIEW2_RENDERER_RECOVERY=PASS", flush=True)
    finally:
        if proc.poll() is None:
            proc.terminate()
            try:
                proc.wait(5)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait()
        if passed:
            shutil.rmtree(profile, ignore_errors=True)
        else:
            finish_profile(profile)
            print(f"CRASH_DIAGNOSTICS_RETAINED={profile}", flush=True)


if __name__ == "__main__":
    run()
