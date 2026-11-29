"""Validate a single upstream structured proposal, never execute browser actions."""
from pydantic import ConfigDict, create_model
from upstream_models import ActionModel, ClickElementAction

# Restrict the upstream shape to a single index-based click. No raw code,
# coordinates, credentials, form submissions, downloads, or new tabs.
class ObservedClick(ClickElementAction):
    model_config = ConfigDict(extra="forbid", strict=True)

Proposal = create_model("LuciaBrowserUseProposal", __base__=ActionModel, click=(ObservedClick, ...))

def normalize_click(raw, controls):
    if not isinstance(raw,dict) or set(raw)!={"click"}:raise ValueError("Expected one click")
    if not isinstance(raw["click"],dict) or set(raw["click"])!={"index"}:raise ValueError("Only an observed index is permitted")
    action=Proposal.model_validate(raw)
    index=action.get_index()
    if type(index) is not int or not 1<=index<=len(controls)<=120:raise ValueError("Unknown observation index")
    selected=controls[index-1]
    node_id=selected.get("node_id")
    if not isinstance(node_id,str) or not node_id or len(node_id)>300 or sum(n.get("node_id")==node_id for n in controls)!=1:raise ValueError("Ambiguous observation identity")
    if selected.get("is_sensitive") is not False or selected.get("is_submit") is not False or selected.get("tag")!="a" or selected.get("role") not in {"a","link"}:raise ValueError("Not an eligible public link proposal")
    return {"type":"click","node_id":node_id,"element_label":str(selected.get("label", ""))[:120],"is_submit":False}
