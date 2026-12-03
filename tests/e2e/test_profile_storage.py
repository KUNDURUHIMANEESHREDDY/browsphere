"""Owned temporary profiles for Windows native tests; never touch personal data."""
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import uuid

REPO = Path(__file__).resolve().parents[2]


def create_profile(prefix):
    if not re.fullmatch(r"(?:browsphere|lucia)-[a-z0-9-]+-", prefix):
        raise ValueError("Invalid test profile prefix")
    profile = Path(tempfile.gettempdir()) / (prefix + uuid.uuid4().hex)
    profile.mkdir()
    (profile / ".browsphere-disposable-profile").write_text("browsphere-test-v1", encoding="ascii")
    token = os.environ.get("BROWSPHERE_STORAGE_RUN_ID", "")
    if re.fullmatch(r"[0-9a-f]{32}", token):
        (profile / ".browsphere-storage-run").write_text(token, encoding="ascii")
    return profile


def finish_profile(profile):
    """Best effort; preserve test exit status and evidence."""
    if not profile.exists():
        return
    if re.fullmatch(r"[0-9a-f]{32}", os.environ.get("BROWSPHERE_STORAGE_RUN_ID", "")):
        return  # Managed parent owns the lock and will prune marked caches.
    try:
        result = subprocess.run(
            [sys.executable, str(REPO / "scripts/maintenance/storage-retention.py"),
             "--profile", str(profile), "--apply"], timeout=120
        )
        if result.returncode:
            print("Profile cache retention deferred", file=sys.stderr)
    except (OSError, subprocess.SubprocessError) as exc:
        print(f"Profile cache retention deferred: {exc}", file=sys.stderr)
