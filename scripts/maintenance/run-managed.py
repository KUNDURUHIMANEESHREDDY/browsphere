"""Run repository tests or Cargo under a shared storage-maintenance lock."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time
import uuid

spec = importlib.util.spec_from_file_location("retention", Path(__file__).with_name("storage-retention.py"))
r = importlib.util.module_from_spec(spec)
spec.loader.exec_module(r)


def command_for(kind, arguments):
    if kind == "cargo":
        if not arguments:
            raise ValueError("Cargo arguments required")
        return ["cargo", *arguments]
    if not arguments:
        raise ValueError("Test runner name required")
    name, *args = arguments
    if Path(name).name != name:
        raise ValueError("Use a runner filename, not a path")
    path = r.ROOT / "tests" / "e2e" / name
    if not path.is_file() or not r.safe_path(path):
        raise ValueError("Unknown runner")
    if name.startswith("run-") and name.endswith(".ps1"):
        return ["powershell.exe", "-NoProfile", "-File", str(path), *args]
    if name.startswith("native-") and name.endswith(".py"):
        return [sys.executable, str(path), *args]
    if name.endswith((".cjs", ".mjs")):
        return ["node", str(path), *args]
    raise ValueError("Not a supported test entry point")


def clean_owned(run_id, temp_root):
    results = []
    for p in temp_root.iterdir():
        try:
            if not r.PROFILE.fullmatch(p.name) or not p.is_dir() or not r.safe_path(p):
                continue
            marker = p / ".browsphere-storage-run"
            if not marker.is_file() or r.linked(marker) or marker.read_text(encoding="ascii") != run_id:
                continue
        except (OSError, UnicodeError):
            continue
        try:
            r.validate_profile(p, temp_root)
            r.process_guard(p)
            profile_before, _ = r.inventory(p)
            actions, skipped = r.make_plan(r.ROOT, time.time(), 12*r.GIB, 7, profile=p)
            before = sum(x[1] for x in actions)
            r.process_guard(p)
            removed, errors = r.apply_plan(actions, r.ROOT, r.process_guard, r.ensure_untracked)
            profile_after, _ = r.inventory(p)
            results.append(dict(profile=p.name, profile_bytes_before=profile_before,
                                profile_bytes_after=profile_after, cache_bytes_before=before,
                                cache_bytes_removed=removed, skipped=skipped, errors=errors))
        except (OSError, RuntimeError, ValueError, subprocess.SubprocessError) as exc:
            results.append(dict(profile=p.name, errors=[str(exc)]))
    return results


def preflight():
    cmd = "(Get-CimInstance Win32_OperatingSystem -ErrorAction Stop).FreePhysicalMemory"
    return int(subprocess.check_output(["powershell.exe", "-NoProfile", "-Command", cmd], text=True).strip()) // 1024


def run(kind, arguments, repeat, real_site_gate):
    cmd = command_for(kind, arguments)
    records = []
    with r.maintenance_lock():
        if kind == "cargo":
            try:
                r.main(["--build", "--apply"])
            except (OSError, RuntimeError, ValueError, subprocess.SubprocessError) as exc:
                print(f"Pre-build retention deferred: {exc}", file=sys.stderr)
        for n in range(1, repeat+1):
            available = preflight() if real_site_gate else None
            if available is not None and available < 3072:
                records.append(dict(run=n, status="resource_blocked", available_mib=available,
                                    required_mib=3072, launched=False))
                continue
            token = uuid.uuid4().hex
            env = os.environ.copy()
            env["BROWSPHERE_STORAGE_RUN_ID"] = token
            before = shutil.disk_usage(r.ROOT).free
            start = time.monotonic()
            result = subprocess.run(cmd, cwd=r.ROOT, env=env)
            try:
                cleanup = clean_owned(token, Path(os.environ["TEMP"]).absolute())
            except (OSError, RuntimeError, ValueError, subprocess.SubprocessError) as exc:
                cleanup = [{"errors": [str(exc)]}]
            records.append(dict(run=n, status="process_completed", launched=True,
                                exit_code=result.returncode, seconds=round(time.monotonic()-start,2),
                                free_before_bytes=before, free_after_bytes=shutil.disk_usage(r.ROOT).free,
                                profile_cleanup=cleanup))
        if kind == "cargo":
            try:
                r.main(["--build", "--apply"])
            except (OSError, RuntimeError, ValueError, subprocess.SubprocessError) as exc:
                print(f"Post-build retention deferred: {exc}", file=sys.stderr)
    return records


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--report", type=Path, help="New JSON report file; never overwrite")
    parser.add_argument("--repeat", type=int, default=1)
    parser.add_argument("--real-site-gate", action="store_true")
    parser.add_argument("kind", choices=("cargo", "test"))
    parser.add_argument("arguments", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    if not 1 <= args.repeat <= 10 or (args.real_site_gate and args.kind != "test"):
        parser.error("repeat 1..10; real-site gate applies to tests only")
    records = run(args.kind, args.arguments, args.repeat, args.real_site_gate)
    payload = json.dumps({"kind": args.kind, "records": records}, indent=2)
    print(payload, flush=True)
    if args.report:
        with args.report.open("x", encoding="utf-8") as f:
            f.write(payload + chr(10))
    return 0 if all(x.get("exit_code")==0 for x in records) else 2


if __name__ == "__main__":
    sys.exit(main())
