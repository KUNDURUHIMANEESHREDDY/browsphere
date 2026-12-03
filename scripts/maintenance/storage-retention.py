"""Conservative local retention. No release, model, source or evidence deletion."""
import argparse
from contextlib import contextmanager, ExitStack
import json
import os
from pathlib import Path
import re
import shutil
import stat
import subprocess
import sys
import time

GIB = 1024**3
DAY = 86400
CACHES = (
    "Default/Cache", "Default/Code Cache", "Default/GPUCache",
    "Default/DawnGraphiteCache", "Default/DawnWebGPUCache",
    "GPUPersistentCache", "ShaderCache",
)
PROFILE = re.compile(r"^(?:browsphere|lucia)-[a-z0-9-]+-[0-9a-f]{32}$", re.I)
ROOT = Path(__file__).absolute().parents[2]
# Cargo 1.99 host-profile lock order. Never remove the lock files or directory.
CARGO_LOCKS = (".cargo-build-lock", ".cargo-lock", ".cargo-artifact-lock")
CARGO_CACHE_ENTRIES = (".fingerprint", "build", "deps", "examples", "incremental")


def linked(path):
    s = path.lstat()
    return stat.S_ISLNK(s.st_mode) or bool(
        getattr(s, "st_file_attributes", 0) & 0x400
    )


def safe_path(path):
    return all(not linked(p) for p in (path, *path.parents))


@contextmanager
def maintenance_lock(root=ROOT):
    """One OS-held lock per checkout; released automatically on process exit."""
    if os.name != "nt":
        raise RuntimeError("Windows maintenance lock required")
    import msvcrt
    if not safe_path(root):
        raise RuntimeError("Linked repository")
    directory = root / "artifacts"
    directory.mkdir(exist_ok=True)
    if not safe_path(directory):
        raise RuntimeError("Linked lock directory")
    path = directory / ".storage-retention.lock"
    if path.exists() and (not path.is_file() or linked(path)):
        raise RuntimeError("Unsafe lock file")
    with path.open("a+b") as lock:
        lock.seek(0)
        try:
            msvcrt.locking(lock.fileno(), msvcrt.LK_NBLCK, 1)
        except OSError as exc:
            raise RuntimeError("Storage lock busy; another managed operation is running") from exc
        try:
            yield
        finally:
            lock.seek(0)
            msvcrt.locking(lock.fileno(), msvcrt.LK_UNLCK, 1)


@contextmanager
def cargo_debug_lock(debug):
    """Coordinate with native Cargo, without a PATH shim or compiler wrapper.

    Missing/unknown layouts are intentionally not pruned. The lock files
    remain in place, so blocked Cargo processes keep the same lock identity.
    """
    if os.name != "nt" or not debug.is_dir() or not safe_path(debug):
        raise RuntimeError("Expected a plain Windows Cargo debug directory")
    import msvcrt
    with ExitStack() as stack:
        for name in CARGO_LOCKS:
            path = debug / name
            if not path.is_file() or not safe_path(path):
                raise RuntimeError(f"Missing or unsafe Cargo lock: {name}")
            handle = stack.enter_context(path.open("r+b"))
            handle.seek(0)
            try:
                msvcrt.locking(handle.fileno(), msvcrt.LK_NBLCK, 1)
            except OSError as exc:
                raise RuntimeError(f"Native Cargo lock busy: {name}") from exc
            def unlock(f=handle):
                f.seek(0)
                msvcrt.locking(f.fileno(), msvcrt.LK_UNLCK, 1)
            stack.callback(unlock)
        yield


def prune_debug_caches(debug, expected, guard, tracked_check):
    """Only prune known cache entries under the native Cargo lock."""
    with cargo_debug_lock(debug):
        if inventory(debug) != expected:
            raise ValueError("Debug changed during lock acquisition")
        guard()
        tracked_check(debug)
        removed = 0
        for name in CARGO_CACHE_ENTRIES:
            path = debug / name
            if not path.exists():
                continue
            if not safe_path(path):
                raise ValueError(f"Unsafe Cargo cache: {name}")
            if path.is_dir():
                size, _ = inventory(path)
                shutil.rmtree(path)
            elif path.is_file():
                size = path.stat().st_size
                path.unlink()
            else:
                raise ValueError(f"Unexpected cache entry: {name}")
            removed += size
        return removed


def inventory(path):
    """Return logical bytes and newest mtime; reject any reparse point."""
    if not path.is_dir() or not safe_path(path):
        raise ValueError(f"Not a plain directory: {path}")
    size, newest = 0, path.stat().st_mtime
    def fail(err):
        raise err
    for current, dirs, files in os.walk(path, onerror=fail):
        for name in dirs + files:
            p = Path(current) / name
            if linked(p):
                raise ValueError(f"Linked entry: {p}")
            s = p.stat()
            newest = max(newest, s.st_mtime)
            if name in files:
                size += s.st_size
    return size, newest


def cache_candidates(profile):
    base = profile / "WebView2" / "EBWebView"
    for name in CACHES:
        p = base / name
        if p.exists():
            yield p


def archive_profiles(root):
    archive = root / "artifacts" / "temp-test-archive"
    if archive.is_dir() and safe_path(archive):
        for p in archive.iterdir():
            if p.is_dir() and not linked(p) and PROFILE.fullmatch(p.name):
                yield p


def make_plan(root, now, budget, days, profile=None, build=False):
    actions, skipped = [], []
    if profile is not None:
        profiles = [profile]
    else:
        profiles = list(archive_profiles(root))
    for p in profiles:
        for cache in cache_candidates(p):
            try:
                size, newest = inventory(cache)
                if profile is not None or now - newest >= days * DAY:
                    actions.append((cache, size, newest))
            except (OSError, ValueError) as exc:
                skipped.append(str(exc))
    debug = root / "target" / "debug"
    if build and debug.exists():
        try:
            size, newest = inventory(debug)
            if size > budget and now - newest >= days * DAY:
                # Only stale dev build output, never release or arbitrary targets.
                actions.append((debug, size, newest))
            elif size > budget:
                skipped.append(f"Debug exceeds budget ({size} bytes), but is recent; retained")
        except (OSError, ValueError) as exc:
            skipped.append(str(exc))
    return actions, skipped


def process_guard(profile=None):
    """Fail closed if process enumeration fails. Never kill a process."""
    if os.name != "nt":
        raise RuntimeError("Deletion is supported on Windows only")
    query = (
        "$ErrorActionPreference='Stop'; "
        "@(Get-CimInstance Win32_Process | "
        "Select-Object Name,ProcessId,ParentProcessId,CommandLine) | "
        "ConvertTo-Json -Compress"
    )
    rows = json.loads(subprocess.check_output(
        ["powershell.exe", "-NoProfile", "-NonInteractive", "-Command", query],
        text=True, timeout=30
    ))
    if isinstance(rows, dict):
        rows = [rows]
    # Ignore this maintenance command and its ancestor shell chain.
    ancestors = {os.getpid()}
    by_pid = {r["ProcessId"]: r for r in rows}
    pid = os.getpid()
    while pid in by_pid:
        pid = by_pid[pid]["ParentProcessId"]
        if pid in ancestors:
            break
        ancestors.add(pid)
    profile_text = str(profile).lower() if profile else None
    blocked = []
    for row in rows:
        if row["ProcessId"] in ancestors:
            continue
        name = (row["Name"] or "").lower()
        command = (row["CommandLine"] or "").lower()
        if profile_text:
            busy = profile_text in command
            # Missing command line for a WebView2 process is ambiguous.
            busy |= name == "msedgewebview2.exe" and not command
        else:
            busy = (
                name.startswith(("cargo", "rustc", "browsphere", "lucia"))
                or name in {"msbuild.exe", "link.exe", "cl.exe", "tauri.exe"}
                or "temp-test-archive" in command
                or ("browsphere" in command and ("target" in command or "tests\\e2e" in command))
            )
        if busy:
            blocked.append(f"{name}:{row['ProcessId']}")
    if blocked:
        raise RuntimeError("Active or ambiguous process(es): " + ", ".join(blocked))


def validate_profile(profile, temp_root):
    if (profile.parent != temp_root or not PROFILE.fullmatch(profile.name)
            or not profile.is_dir() or not safe_path(profile)):
        raise ValueError("Expected a generated disposable test profile directly under TEMP")
    marker = profile / ".browsphere-disposable-profile"
    if not marker.is_file() or linked(marker) or marker.read_text(encoding="ascii") != "browsphere-test-v1":
        raise ValueError("Disposable-profile ownership marker missing")


def apply_plan(actions, root, guard, tracked_check):
    removed = 0
    errors = []
    for path, size, newest in actions:
        try:
            if inventory(path) != (size, newest):
                raise ValueError("Changed during scan")
            tracked_check(path)
            if path == root / "target" / "debug":
                guard()
                removed += prune_debug_caches(path, (size, newest), guard, tracked_check)
            else:
                shutil.rmtree(path)
                removed += size
        except (OSError, ValueError, RuntimeError) as exc:
            errors.append(f"{path}: {exc}")
    return removed, errors


def ensure_untracked(path):
    if not path.is_relative_to(ROOT):
        return  # External TEMP profile, separately ownership-validated.
    relative = path.relative_to(ROOT).as_posix()
    tracked = subprocess.check_output(
        ["git", "-C", str(ROOT), "ls-files", "-z", "--", relative], timeout=15
    )
    if tracked:
        raise RuntimeError("Refusing to remove tracked content")


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--apply", action="store_true", help="Actually remove eligible caches")
    parser.add_argument("--build", action="store_true", help="Also enforce stale debug-build budget")
    parser.add_argument("--prune-debug", action="store_true", help="Explicitly prune stale debug caches with native Cargo locks; keep all workflows idle")
    parser.add_argument("--debug-budget-gib", type=float, default=12)
    parser.add_argument("--min-age-days", type=float, default=7)
    parser.add_argument("--profile", type=Path, help="Only clean an owned, completed TEMP test profile")
    args = parser.parse_args(argv)
    if args.debug_budget_gib <= 0 or args.min_age_days < 1 or (args.profile and args.build):
        parser.error("positive budget, age >= 1 day; --profile and --build are exclusive")
    if args.prune_debug and not (args.build and args.apply):
        parser.error("--prune-debug requires --build --apply")
    if not (ROOT / "Cargo.toml").is_file() or not (ROOT / "src-tauri").is_dir() or not safe_path(ROOT):
        raise RuntimeError("Invalid or linked repository")
    profile = args.profile.absolute() if args.profile else None
    if profile:
        validate_profile(profile, Path(os.environ["TEMP"]).absolute())
    if args.apply:
        process_guard(profile)
    actions, skipped = make_plan(ROOT, time.time(), args.debug_budget_gib * GIB, args.min_age_days, profile, args.build)
    if args.apply and not args.prune_debug:
        debug = ROOT / "target" / "debug"
        if any(x[0] == debug for x in actions):
            skipped.append("Debug exceeds retention budget; explicit idle-only --prune-debug required")
            actions = [x for x in actions if x[0] != debug]
    if args.apply and actions:
        process_guard(profile)  # Recheck after potentially lengthy inventory.
    removed, errors = (apply_plan(actions, ROOT, process_guard, ensure_untracked)
                       if args.apply else (0, []))
    print(json.dumps({
        "mode": "apply" if args.apply else "dry-run",
        "candidates": len(actions),
        "candidate_bytes": sum(x[1] for x in actions),
        "removed_bytes": removed,
        "skipped": skipped,
        "errors": errors,
    }, indent=2))
    return int(bool(errors))


if __name__ == "__main__":
    with maintenance_lock():
        sys.exit(main())
