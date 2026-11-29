"""Fail-closed audit of existing phase3 research reports; does not execute Lucia."""
import argparse
import hashlib
import importlib.util
import json
import re
from pathlib import Path

REQUIRED = (
    "runtimeRevision", "runnerExit", "structuredResult", "casePassed",
    "completed", "independentlyVerified", "correctPythonSource",
    "correctJavaScriptSource", "distinctTechnicalFindings",
    "genuineMultiStepModelActions", "nativeObservedProgress",
    "distinctVerifiedSources", "independentComplexVerifier",
    "independentPythonFact", "independentJavaScriptFact",
    "independentResearchDistinctions", "independentModelActionCount",
    "independentObservedPageChange", "noUnexpectedApproval",
)

def load_evaluator():
    spec = importlib.util.spec_from_file_location("lucia_phase3_evaluator", Path(__file__).with_name("run-lucia-phase3.py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def evidence_digest(evidence):
    return hashlib.sha256(json.dumps(evidence, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode("utf-8")).hexdigest()


def replay_attempt(path, row, model, module, seen_logs, seen_evidence):
    attempt = row.get("attempt")
    if type(attempt) is not int or not 1 <= attempt <= 5:
        raise ValueError("Invalid attempt number")
    expected = f"compose-two-sources-attempt-{attempt}.log"
    if row.get("log") != expected:
        raise ValueError("Invalid attempt log filename")
    log_path = path.parent / expected
    if log_path.is_symlink() or not log_path.is_file() or log_path.stat().st_size > 16 * 1024 * 1024:
        raise ValueError("Missing or oversized original execution log")
    raw = log_path.read_bytes()
    log_digest = hashlib.sha256(raw).hexdigest()
    if log_digest in seen_logs:
        raise ValueError("Duplicate execution log content")
    seen_logs.add(log_digest)
    log = raw.decode("utf-8", errors="replace")
    marker = "COMPLEX_RESEARCH "
    if sum(line.startswith(marker) for line in log.splitlines()) != 1:
        raise ValueError("Expected one original research terminal record")
    if f"MODEL_ROUTE local:{model}" not in log.splitlines():
        raise ValueError("Missing expected actual local model route")
    case = dict(next(c for c in module.CASES if c["id"] == "compose-two-sources"), action_model=model)
    status, checks, _, evidence = module.evaluate(case, log, row.get("exitCode"))
    if evidence != row.get("evidence"):
        raise ValueError("Report differs from execution log evidence")
    digest = evidence_digest(evidence)
    if digest in seen_evidence:
        raise ValueError("Duplicate terminal evidence")
    seen_evidence.add(digest)
    if status != row.get("status") or checks != row.get("checks"):
        raise ValueError("Independent replay disagrees with report status/checks")
    return status, checks


def audit(paths, models, sha, repeats):
    errors, counts, seen = [], {m: 0 for m in models}, set()
    totals = {"passed": 0, "failed": 0, "blocked": 0}
    fixed_roles = None
    evaluator = load_evaluator()
    seen_logs, seen_evidence = set(), set()
    for path in paths:
        path = path.resolve()
        if path in seen:
            errors.append(f"{path}: duplicate report")
            continue
        seen.add(path)
        try:
            doc = json.loads(path.read_text(encoding="utf-8-sig"))
            if doc.get("executableSha256", "").lower() != sha:
                errors.append(f"{path}: different executable SHA")
            if doc.get("complete") is not True:
                errors.append(f"{path}: incomplete report")
            roles = doc["models"]
            model = roles["LUCIA_TEST_LOCAL_MODEL"]
            fixed = tuple(sorted((k, v) for k, v in roles.items()
                                 if k != "LUCIA_TEST_LOCAL_MODEL"))
            if fixed_roles is None:
                fixed_roles = fixed
            elif fixed != fixed_roles:
                errors.append(f"{path}: planner/supervisor/other roles differ")
            if model not in counts:
                errors.append(f"{path}: unexpected action model {model}")
            rows = [r for r in doc["results"] if r["id"] == "compose-two-sources"]
            planned = [r["attempt"] for r in doc["planned"] if r["id"] == "compose-two-sources"]
            if not rows or sorted(r["attempt"] for r in rows) != sorted(set(planned)) or len(planned) != len(set(planned)):
                errors.append(f"{path}: missing or duplicate planned attempts")
            for row in rows:
                status = row["status"]
                if status not in totals:
                    errors.append(f"{path}: unknown status {status}")
                    continue
                totals[status] += 1
                if status != "passed":
                    errors.append(f"{path} attempt {row['attempt']}: {status}")
                    continue
                # Only a claimed pass can count; re-evaluate the original log
                # instead of trusting editable report flags or copied reports.
                _, checks = replay_attempt(path, row, model, evaluator, seen_logs, seen_evidence)
                missing = [k for k in REQUIRED if checks.get(k) is not True]
                if missing or row.get("exitCode") != 0 or row.get("agentStatus") != "completed":
                    errors.append(f"{path}: unsupported pass; missing {missing}")
                    continue
                if model in counts:
                    counts[model] += 1
        except (OSError, ValueError, TypeError, KeyError, AttributeError) as exc:
            errors.append(f"{path}: invalid report: {exc}")
    for model, count in counts.items():
        if count < repeats:
            errors.append(f"{model}: {count}/{repeats} verified repetitions")
    return {"gate": "PASS" if not errors else "NOT_DONE",
            "reported_status_counts": totals, "verified_report_passes": counts,
            "errors": errors, "scope": "original log replay and report consistency only; not new live execution or signed provenance"}

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--sha", required=True)
    p.add_argument("--model", action="append", required=True)
    p.add_argument("--repeats", type=int, default=3)
    p.add_argument("reports", nargs="+", type=Path)
    args = p.parse_args()
    if not re.fullmatch(r"[a-fA-F0-9]{64}", args.sha) or args.repeats < 3 or len(set(args.model)) != len(args.model):
        p.error("valid SHA256, unique models and at least three repetitions required")
    result = audit(args.reports, args.model, args.sha.lower(), args.repeats)
    print(json.dumps(result, indent=2))
    return 0 if result["gate"] == "PASS" else 1

if __name__ == "__main__":
    raise SystemExit(main())
