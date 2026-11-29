"""Register official Google Calendar MCP endpoint without changing existing servers.

Does not grant OAuth access. Use Browsphere Settings to authorize the exact URL.
"""
import json
import os
from pathlib import Path

def main():
    root = Path(os.environ["LOCALAPPDATA"]) / "BrowsphereAI"
    root.mkdir(parents=True, exist_ok=True)
    path = root / "mcp-servers.json"
    config = json.loads(path.read_text(encoding="utf-8")) if path.exists() else {}
    if not isinstance(config, dict):
        raise ValueError("Invalid existing MCP configuration; unchanged")
    calendar = {
        "url": "https://calendarmcp.googleapis.com/mcp/v1self",
        "read_only_tools": ["get_event"],
        "calendar": {
            "provider": "google",
            "create_tool": "create_event",
            "get_tool": "get_event",
            "timezone_offset": "+05:30",
        },
    }
    older = json.loads(json.dumps(calendar))
    del older["calendar"]["timezone_offset"]
    if "calendar" in config and config["calendar"] not in (calendar, older):
        raise ValueError("An existing calendar server is configured; refusing to overwrite it")
    if config.get("calendar") == calendar:
        print("Google Calendar MCP configuration already registered; OAuth may still be required")
        return
    config["calendar"] = calendar
    data = json.dumps(config, indent=2, ensure_ascii=False)
    if len(data) > 65536:
        raise ValueError("MCP configuration limit exceeded; unchanged")
    tmp = path.with_name(path.name + ".setup.tmp")
    try:
        tmp.write_text(data, encoding="utf-8")
        os.replace(tmp, path)
    finally:
        tmp.unlink(missing_ok=True)
    print("Google Calendar MCP endpoint registered without granting access")
    print("Next: authorize Google with the calendar.events scope in Browsphere Settings")

if __name__ == "__main__":
    main()
