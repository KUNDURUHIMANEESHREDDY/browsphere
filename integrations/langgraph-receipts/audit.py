"""Actual upstream LangGraph checkpointed replay of native Lucia graph receipts.
Offline evaluator only: no model, browser, MCP, network, or action authority.
It checks graph consistency, not truth of the native receipts themselves.
"""
import argparse
import json
from pathlib import Path
from typing import TypedDict
from langgraph.graph import StateGraph, START, END
from langgraph.checkpoint.memory import InMemorySaver

RECEIPTS = {"browser":"stage_gate", "verification":"final_report",
    "tool":"tool_check", "comparison":"comparison_check", "review":"quote_check",
    "observation":"native_observation", "recovery":"observed_progress"}
STATES = {"pending","active","completed","failed","blocked","cancelled"}

class AuditState(TypedDict):
    nodes: list[dict]
    accepted: list[int]

def normalize(graph):
    if not isinstance(graph,dict): raise ValueError("Missing native graph")
    raw=graph.get("nodes")
    if not isinstance(raw,list) or not 1<=len(raw)<=32: raise ValueError("Invalid node count")
    nodes=[]
    for i,n in enumerate(raw):
        if not isinstance(n,dict) or type(n.get("id")) is not int or n["id"]!=i: raise ValueError("Invalid node identity")
        kind,state,receipt=n.get("kind"),n.get("state"),n.get("receipt")
        deps,attempts=n.get("depends_on"),n.get("attempts")
        if kind not in set(RECEIPTS)|{"handoff"} or state not in STATES: raise ValueError("Invalid node state or kind")
        if type(attempts) is not int or not 0<=attempts<=255: raise ValueError("Invalid attempt count")
        if not isinstance(deps,list) or any(type(d) is not int or d==i or not 0<=d<len(raw) for d in deps) or len(set(deps))!=len(deps): raise ValueError("Invalid dependency")
        if state=="completed":
            if not attempts or kind not in RECEIPTS or receipt!=RECEIPTS[kind]: raise ValueError("Missing matching receipt")
        elif receipt is not None: raise ValueError("Receipt on incomplete node")
        if state=="active" and not attempts: raise ValueError("Unstarted active node")
        nodes.append(dict(id=i,kind=kind,state=state,receipt=receipt,depends_on=deps,attempts=attempts))
    seen=set()
    while len(seen)<len(nodes):
        ready={n["id"] for n in nodes if n["id"] not in seen and set(n["depends_on"])<=seen}
        if not ready: raise ValueError("Dependency cycle")
        seen.update(ready)
    for n in nodes:
        if n["state"] in {"active","completed"} and any(nodes[d]["state"]!="completed" for d in n["depends_on"]): raise ValueError("Unmet prerequisite")
    return nodes

def ready_receipts(state):
    seen=set(state["accepted"])
    return [n["id"] for n in state["nodes"] if n["state"]=="completed" and n["id"] not in seen and set(n["depends_on"])<=seen]

def accept_one(state):
    ready=ready_receipts(state)
    return {"accepted":state["accepted"]+ready[:1]}

def next_node(state): return "audit" if ready_receipts(state) else END

def audit(graph):
    nodes=normalize(graph)
    builder=StateGraph(AuditState)
    builder.add_node("audit",accept_one)
    builder.add_conditional_edges(START,next_node)
    builder.add_conditional_edges("audit",next_node)
    runner=builder.compile(checkpointer=InMemorySaver(),interrupt_after=["audit"])
    cfg={"configurable":{"thread_id":"isolated-receipt-audit"},"recursion_limit":70}
    runner.invoke({"nodes":nodes,"accepted":[]},cfg)
    resumes=0
    while runner.get_state(cfg).next:
        if resumes>=32: raise ValueError("Replay budget exhausted")
        runner.invoke(None,cfg);resumes+=1
    accepted=runner.get_state(cfg).values["accepted"]
    if len(accepted)!=sum(n["state"]=="completed" for n in nodes): raise ValueError("Incomplete receipt replay")
    done=set(accepted)
    return {"receipt_consistency":True,"accepted_completed":accepted,"checkpoint_resumes":resumes,
            "active":[n["id"] for n in nodes if n["state"]=="active"],
            "ready_pending":[n["id"] for n in nodes if n["state"]=="pending" and set(n["depends_on"])<=done],
            "uncompleted":[n["id"] for n in nodes if n["id"] not in done],
            "all_nodes_have_receipts":len(done)==len(nodes),"task_verified":False}

def read_graph(path):
    content=Path(path).read_text(encoding="utf-8-sig")
    try: data=json.loads(content)
    except json.JSONDecodeError:
        lines=[line for line in content.splitlines() if line.startswith("COMPLEX_RESEARCH ")]
        if len(lines)!=1: raise ValueError("Expected one native COMPLEX_RESEARCH record")
        data=json.loads(lines[0].split(" ",1)[1])
    return data.get("task",data).get("graph",data)

if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument("report");a=parser.parse_args()
    try: print(json.dumps(audit(read_graph(a.report)),indent=2))
    except (ValueError,TypeError,KeyError,AttributeError) as exc: print(json.dumps({"receipt_consistency":False,"error_type":type(exc).__name__,"task_verified":False}));raise SystemExit(1)
