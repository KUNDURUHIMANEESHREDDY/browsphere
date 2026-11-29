"""Development-only, one-request native scheduler interface. No browser authority."""
import importlib.metadata
import json
import sys
from pathlib import Path
# Python -I excludes the script directory; explicitly add only this trusted repository directory.
sys.path.insert(0,str(Path(__file__).resolve().parent))
if importlib.metadata.version("langgraph") != "1.2.20":raise SystemExit(2)
from schedule import schedule

def main():
    raw=sys.stdin.buffer.read(32769)
    if len(raw)>32768:raise ValueError("Graph input too large")
    print(json.dumps(schedule(json.loads(raw)),separators=(",",":")))
if __name__=="__main__":main()
