# Maintenance scripts

`scripts/maintenance/` contains one-off Python source migration and inspection utilities. These are **not** standard build commands, and some are intentionally tied to a particular prior source layout; review their preconditions before running them.

Windows installer/build entry points remain at the repository root to preserve documented commands and `$PSScriptRoot`-based file paths.


## Local storage retention (Windows)

- The real cross-site runner prunes only known WebView2 cache directories after its disposable instance stops. All profile logs, databases, screenshots, checkpoints and other evidence remain.
- The two Windows installer entry points run best-effort retention before compiling. Archived test-profile caches must be at least seven days old. The workspace debug tree is reported if it exceeds 12 GiB and every entry is at least seven days old; automatic maintenance does not remove it. A recent or active build is retained, so this is a soft retention budget, not a hard disk quota.
- Release output, distribution packages, models, source files and arbitrary alternate target trees are never selected. Tracked content and reparse points are rejected. Active or ambiguous processes defer cleanup. Avoid starting another build while maintenance runs; the process check is not a cross-process lock.
- Python 3.9+ and Git are required. No scheduled system task is installed. Other direct Cargo/test entry points are not automatically covered.

Preview (no changes):

    python scripts/maintenance/storage-retention.py --build

Apply while builds and tests are idle:

    python scripts/maintenance/storage-retention.py --build --apply

Override the soft budget and minimum age:

    python scripts/maintenance/storage-retention.py --build --debug-budget-gib 16 --min-age-days 14

Run retention fixture tests:

    python scripts/maintenance/test_storage_retention.py


### Managed workflow and measurements

Use the managed entry point for any tests/e2e/run-*.ps1, native-*.py,
or top-level .cjs/.mjs test, or any Cargo subcommand:

    python scripts/maintenance/run-managed.py cargo check --workspace
    python scripts/maintenance/run-managed.py test run-lucia-cross-site-live.ps1 -OnlyWikipedia

The managed process holds an OS byte-range lock for the entire child
workflow. Concurrent maintenance and other managed workflows fail closed.
The lock is released on process exit, including abnormal termination.
Existing unmanaged commands are not intercepted: use the wrapper for the
whole workflow, and do not start raw Cargo or tests concurrently.
The standalone process guard is defense in depth, not a guarantee against
uncooperative processes. GUID-profile PowerShell and Python native runners use shared cleanup or a fallback after their existing whole-profile cleanup. The managed wrapper serializes those runners but does not claim
to prune unowned profiles or installed-app data.

Measure repeated real-site execution without lowering the native memory gate:

    python scripts/maintenance/run-managed.py --repeat 3 --real-site-gate --report logs/storage-real-site.json test run-lucia-cross-site-live.ps1 -OnlyWikipedia

A record with resource_blocked is not an executed browser test. Each
launched run records the child exit code, elapsed time, drive free bytes
and, for marked profiles, logical profile/cache bytes before and after
cleanup. Disk free space can change because of other applications. A
zero child exit code is not independent proof of agent task completion.


### Raw Cargo safety

Plain Cargo is not intercepted or replaced. Workspace dev/test profiles use
line-table debug info and disable incremental compilation to reduce build
storage, at the cost of less debugger detail and slower incremental rebuilds.
Automatic maintenance never recursively removes the shared debug target.
The 12 GiB budget is advisory. Explicit pruning takes Cargo's native
Windows host-debug locks in Cargo's own order and deletes only its known
cache entries, retaining lock files, the debug directory, top-level
executables and unrelated evidence. If a lock is missing or busy, cleanup
fails closed. This guards ordinary Cargo build/check/test contention on
the default layout; custom target/build directories are not pruned.
Cargo's full-directory clean does not necessarily acquire these locks.
Do not run full cargo clean or other external filesystem mutations
concurrently. For intentional pruning, stop all builds/tests, preview
with --build, then explicitly opt in:

    python scripts/maintenance/storage-retention.py --build --apply --prune-debug

Managed commands still serialize with maintenance. Native locking is
not a mandatory wrapper for every raw Cargo command. No machine-global Cargo
shim, system PATH changes, or scheduled task is installed.
