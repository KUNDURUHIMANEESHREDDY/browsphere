"""Actual LangGraph routing of candidate recovery tactics from coarse native metadata.
The host creates and checks candidate plans; this graph cannot grant new actions.
"""
from typing import TypedDict
from langgraph.graph import StateGraph,START,END

PAGES={'blocked','dialog','loading','autocomplete','transport_results','empty_results','product_listing','product_detail','search_results','documentation','article','search_form','unknown'}
TACTICS={'control','page','model'}
class TacticState(TypedDict):
    page_kind:str
    choices:list[str]
    chosen:str|None

def route(state):
    kind=state['page_kind']; choices=state['choices']
    if kind in {'blocked','dialog','loading'}:return 'stop'
    if kind in {'autocomplete','search_form','empty_results'}:order=('page','control','model')
    elif kind=='unknown':order=('model','control','page')
    else:order=('control','model','page')
    return next((k for k in order if k in choices),'stop')

def control(state):return {'chosen':'control'}
def page(state):return {'chosen':'page'}
def model(state):return {'chosen':'model'}
def stop(state):return {'chosen':None}
builder=StateGraph(TacticState)
for name,fn in [('control',control),('page',page),('model',model),('stop',stop)]:
    builder.add_node(name,fn);builder.add_edge(name,END)
builder.add_conditional_edges(START,route,{k:k for k in ('control','page','model','stop')})
TACTIC=builder.compile()

def choose_tactic(req):
    if not isinstance(req,dict) or set(req)!={'revision','page_kind','choices'}:raise ValueError('Invalid tactic request')
    rev,kind,choices=req['revision'],req['page_kind'],req['choices']
    if type(rev) is not int or not 0<=rev<=2**32-1 or kind not in PAGES or not isinstance(choices,list) or len(choices)>3 or any(type(c) is not str or c not in TACTICS for c in choices) or len(set(choices))!=len(choices):raise ValueError('Invalid tactic metadata')
    out=TACTIC.invoke({'page_kind':kind,'choices':choices,'chosen':None},{'recursion_limit':5})['chosen']
    return {'revision':rev,'tactic':out,'task_verified':False}
