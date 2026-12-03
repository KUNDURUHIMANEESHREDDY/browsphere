"""Native toolbar smoke test using an isolated Windows profile and upstream Playwright.

Run from repository root: python tests/e2e/native-toolbar-controls.py
Requires Python Playwright and a built Tauri executable. No local model is used.
"""
import ctypes
import json
import os
import socket
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path
from test_profile_storage import create_profile, finish_profile

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[2]
EXE = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else ROOT / "target/debug/browsphere-core.exe"


def wait_for(predicate, description, timeout=15):
    deadline = time.monotonic() + timeout
    last = None
    while time.monotonic() < deadline:
        try:
            if predicate():
                return
        except Exception as exc:
            last = exc
        time.sleep(0.25)
    raise AssertionError(f"Timed out: {description}; last error: {last}")


def visible_windows(pid):
    user32 = ctypes.windll.user32
    windows = {}
    callback_type = ctypes.WINFUNCTYPE(ctypes.c_bool, ctypes.c_void_p, ctypes.c_void_p)

    @callback_type
    def callback(hwnd, _):
        owner = ctypes.c_ulong()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value == pid and user32.IsWindowVisible(hwnd):
            length = user32.GetWindowTextLengthW(hwnd)
            if length:
                text = ctypes.create_unicode_buffer(length + 1)
                user32.GetWindowTextW(hwnd, text, length + 1)
                windows[text.value] = hwnd
        return True

    user32.EnumWindows(callback, 0)
    return windows


def run():
    if os.name != "nt":
        raise RuntimeError("This test requires Windows")
    if not EXE.is_file():
        raise FileNotFoundError(EXE)
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        port = listener.getsockname()[1]
    profile = create_profile("browsphere-toolbar-")
    env = os.environ.copy()
    for key, name in [("APPDATA", "Roaming"), ("LOCALAPPDATA", "Local"),
                      ("WEBVIEW2_USER_DATA_FOLDER", "WebView2")]:
        folder = profile / name
        folder.mkdir()
        env[key] = str(folder)
    env.pop("BROWSPHERE_E2E_CDP", None)
    env["WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS"] = (
        f"--remote-debugging-port={port} --remote-debugging-address=127.0.0.1"
    )
    env["LUCIA_CDP_PORT"] = str(port)
    endpoint = f"http://127.0.0.1:{port}"
    print(f"Isolated test profile: {profile}", flush=True)
    with (profile / "native.log").open("wb") as log:
        proc = subprocess.Popen([str(EXE)], cwd=ROOT, env=env,
                                stdout=log, stderr=subprocess.STDOUT)
        try:
            def ready():
                with urllib.request.urlopen(endpoint + "/json/list", timeout=1) as response:
                    return any("tauri.localhost" in p.get("url", "") for p in json.load(response))

            wait_for(ready, "isolated Tauri target", 25)
            with sync_playwright() as playwright:
                browser = playwright.chromium.connect_over_cdp(endpoint, timeout=10000)
                page = next(p for c in browser.contexts for p in c.pages if "tauri.localhost" in p.url)
                errors = []
                page.on("pageerror", lambda exc: errors.append(str(exc)))
                wait_for(lambda: page.evaluate(
                    "() => !!(window.aetherBridge?.isNative && document.querySelector('.tt-tab'))"),
                    "native shell")
                print("PASS native shell", flush=True)

                def click(action):
                    page.locator(f'header [data-action="{action}"]').first.click(timeout=5000)

                click("toggle-sidebar")
                assert "collapsed" in page.locator("#leftSidebar").get_attribute("class")
                click("toggle-sidebar")
                old_theme = page.locator("html").get_attribute("data-theme")
                click("toggle-theme")
                assert old_theme != page.locator("html").get_attribute("data-theme")
                old_count = page.locator(".tt-tab").count()
                click("new-tab")
                assert page.locator(".tt-tab").count() == old_count + 1
                page.locator(".tt-tab").first.click()
                assert page.locator(".tt-tab").first.get_attribute("aria-selected") == "true"
                print("PASS sidebar, theme, tab creation and switching", flush=True)

                user32 = ctypes.windll.user32
                main = next(h for title, h in visible_windows(proc.pid).items() if "Browsphere" in title)
                page.locator('[data-window-action="maximize"]').click()
                wait_for(lambda: bool(user32.IsZoomed(main)), "maximize", 5)
                page.locator('[data-window-action="maximize"]').click()
                wait_for(lambda: not user32.IsZoomed(main), "restore", 5)
                print("PASS Win32 maximize and restore", flush=True)

                for target in ["sharePopover", "downloadsPopover", "privacyPopover"]:
                    button = page.locator(f'header [data-target="{target}"]')
                    button.click(timeout=5000)
                    assert "popover-closed" not in page.locator("#" + target).get_attribute("class")
                    button.click(timeout=5000)
                    assert "popover-closed" in page.locator("#" + target).get_attribute("class")
                print("PASS share, downloads and privacy panels", flush=True)

                page.locator("#omnibarInput").fill("https://github.com/")
                page.locator("#omnibarInput").press("Enter")
                wait_for(lambda: page.evaluate(
                    "() => (document.querySelector('.tt-tab.is-active .tt-favicon-img')?.naturalWidth || 0)>0"),
                    "real GitHub favicon", 25)
                wait_for(lambda: page.evaluate(
                    "async () => (await window.__TAURI__.core.invoke('capture_live_snapshot'))?.origin?.includes('github.com')"),
                    "real native GitHub page", 25)
                print("PASS actual GitHub page and favicon", flush=True)

                click("open-settings")
                assert page.locator("#browsphereSettingsModal").is_visible()
                page.locator('[data-action="close-settings"]').click()
                assert not page.locator("#browsphereSettingsModal").is_visible()
                click("toggle-private")
                page.locator("#omnibarInput").fill("https://github.com/")
                page.locator("#omnibarInput").press("Enter")
                assert page.locator(".tt-tab.is-active img").count() == 0
                click("toggle-private")
                click("go-home")
                print("PASS settings and private favicon suppression", flush=True)

                # Test the native window lifecycle with an actual Lucia companion.
                page.locator("#aiChatTriggerBtn").click(timeout=5000)
                wait_for(lambda: "Lucia" in visible_windows(proc.pid), "Lucia companion", 15)
                print("PASS Lucia companion visibly opened", flush=True)
                page.locator('[data-window-action="minimize"]').click(timeout=5000)
                wait_for(lambda: bool(user32.IsIconic(main)), "minimize", 5)
                wait_for(lambda: "Lucia" not in visible_windows(proc.pid), "hide Lucia on minimize", 5)
                user32.ShowWindow(main, 9)
                wait_for(lambda: not user32.IsIconic(main), "restore after minimize", 5)
                page.locator("#aiChatTriggerBtn").click(timeout=5000)
                wait_for(lambda: "Lucia" in visible_windows(proc.pid), "reopen Lucia", 10)
                print("PASS native minimize hides companion and it reopens", flush=True)
                assert not errors, errors
                page.locator('[data-window-action="close"]').click(timeout=5000, no_wait_after=True)
                proc.wait(timeout=10)
                assert proc.returncode == 0, proc.returncode
                print("PASS native close with Lucia open; no JavaScript errors", flush=True)
        finally:
            if proc.poll() is None:
                proc.terminate()
                try:
                    proc.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait()
            finish_profile(profile)


if __name__ == "__main__":
    run()
