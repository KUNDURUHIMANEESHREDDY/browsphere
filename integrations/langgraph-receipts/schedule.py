"""LangGraph conditional routing for Lucia's serial stage/recovery DAG.
No browser actions or evidence authority. Each invocation selects one transition
from a fresh native graph revision. Native receipts are the only progress input.
"""
from typing import TypedDict
from langgraph.graph import StateGraph, START, END
from audit import normalize

class ScheduleState(TypedDict):
    nodes: list[dict]
    decision: dict

def ready(nodes):
    return [n for n in nodes if n["state"]=="pending" and all(nodes[d]["state"]=="completed" for d in n["depends_on"])]

def route(state):
    nodes=state["nodes"]
    active=[n for n in nodes if n["state"]=="active"]
    if any(n["state"] in {"failed","blocked","cancelled"} for n in nodes):return "stop"
    if len(active)>1:return "ambiguous"
    if active:return "resume"
    if all(n["state"]=="completed" for n in nodes):return "review"
    pending=ready(nodes)
    if len(pending)>1:return "ambiguous"
    if not pending:return "stop"
    return {"observation":"observe","recovery":"recover"}.get(pending[0]["kind"],"stage")

def decision(kind,node=None):
    return {"decision":{"kind":kind,"node_id":node,"task_verified":False}}

def start_kind(state,expected_route):
    if route(state)!=expected_route:raise ValueError("Route changed")
    return decision("start",ready(state["nodes"])[0]["id"])

def observe(state):return start_kind(state,"observe")
def recover(state):return start_kind(state,"recover")
def stage(state):return start_kind(state,"stage")
def resume(state):return decision("resume",next(n["id"] for n in state["nodes"] if n["state"]=="active"))
def review(state):return decision("review")
def stop(state):return decision("stop")
def ambiguous(state):return decision("ambiguous")

builder=StateGraph(ScheduleState)
for name,fn in [("observe",observe),("recover",recover),("stage",stage),("resume",resume),("review",review),("stop",stop),("ambiguous",ambiguous)]:
    builder.add_node(name,fn);builder.add_edge(name,END)
builder.add_conditional_edges(START,route,{name:name for name in ["observe","recover","stage","resume","review","stop","ambiguous"]})
SCHEDULER=builder.compile()

def schedule(graph):
    nodes=normalize(graph);revision=graph.get("revision")
    if type(revision) is not int or not 0<=revision<=2**32-1:raise ValueError("Invalid revision")
    result=SCHEDULER.invoke({"nodes":nodes,"decision":{}},{"recursion_limit":5})["decision"]
    return dict(result,revision=revision)
