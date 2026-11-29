# LangGraph receipt replay

Actual upstream `langgraph==1.2.20`, used as an optional independent scheduling/checkpoint auditor of native Lucia workflow graph events. The native Rust workflow remains the only execution authority. The adapter reads only bounded graph metadata, strips all other node fields and uses an in-memory checkpointer; it does not start an LLM, issue browser actions, access MCP or persist private page content. Completed receipts are replayed in dependency order across LangGraph interrupts. A pending or active stage cannot acquire a completion receipt through this adapter. A matching receipt proves graph consistency only, not factual truth or successful live task completion. The adapter always returns `task_verified: false`.

Install pinned dependencies in an isolated development environment, not the shipped installer. Run:

```
python -m unittest discover -s integrations/langgraph-receipts -p test_audit.py -v
python integrations/langgraph-receipts/audit.py logs/hackathon-bing-snapshot-live-20261128/run-20261128T161952639668Z/compose-two-sources-attempt-1.log
```

2026-11-28: actual LangGraph 1.2.20 tests 6/6. Replayed an existing real native Python/MDN failure trace: accepted internal stage IDs 0 and 1, resumed once, stage 2 active, stages 2 and 3 incomplete. Receipt consistency true; task_verified false. No new live run. This is not an implementation of LangGraph-based runtime planning or crash-safe resume of live browser actions. Native checkpoint and recovery scheduler remain authoritative.

## Single-decision scheduler

`schedule.py` uses actual LangGraph StateGraph to return one revision-bound start/resume/stop/review proposal from the validated native graph snapshot. A completed graph requests review, not task completion. It does not execute or mutate native graph state. It remains a development adapter: native scheduler integration and live failure recovery validation pending. Run `python -m unittest discover -s integrations/langgraph-receipts -p 'test_*.py' -v`.

## Packaging preparation

`lock_windows_wheels.py` resolves the installed LangGraph 1.2.20 dependency closure including requested extras and obtains exact compatible non-yanked wheel hashes from official PyPI release metadata. Target Windows AMD64 Python 3.11.9. It creates a reviewed hash lock, not an installer; no arbitrary source distributions or installs. Initial installed-dependency inspection found 38 packages; the lock generator itself has not yet been executed. Release activation still requires actual wheel download/hash verification, isolated interpreter packaging, dependency/security/license review, measured process startup and clean Windows install tests. The existing debug native subprocess integration passed its dedicated test (two stage starts, 5.86s total), not an autonomous website task. Do not enable production via arbitrary global Python.
