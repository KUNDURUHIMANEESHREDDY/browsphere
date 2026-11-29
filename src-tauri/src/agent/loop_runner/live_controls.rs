//! Live WebView2 control identity and policy-safe binding.
//! This module never dispatches a browser action.
use crate::agent::dom_extractor::DomSnapshot;
use crate::agent::policy::{BrowserAction, PolicyDecision};

/// Keep small local models within a useful control-context budget. The full
/// freshly observed DOM is retained for binding and policy validation: this
/// only selects which *observed* controls to describe to the model.
pub(super) fn controls_for_model(
    snapshot: &DomSnapshot,
    goal: &str,
) -> Vec<crate::agent::dom_extractor::DomNodeSummary> {
    const MAX_MODEL_CONTROLS: usize = 36;
    let g = goal.to_ascii_lowercase();
    if crate::agent::deliberation::read_only(goal)
        || [
            "fill ",
            "select ",
            "choose ",
            "filter ",
            "book ",
            "write ",
            "draft ",
            "search for ",
            "find trains",
            "find hotels",
        ]
        .iter()
        .any(|term| g.contains(term))
    {
        return crate::agent::semantic_core::rank(snapshot, goal, MAX_MODEL_CONTROLS);
    }
    let intent = goal.to_lowercase();
    let terms: Vec<String> = intent
        .split(|c: char| !c.is_alphanumeric())
        .filter(|token| {
            token.len() >= 4
                && !matches!(
                    *token,
                    "please"
                        | "then"
                        | "from"
                        | "with"
                        | "this"
                        | "that"
                        | "page"
                        | "website"
                        | "first"
                        | "open"
                        | "click"
                        | "into"
                )
        })
        .map(str::to_string)
        .collect();
    let mut scored: Vec<_> = snapshot
        .interactive_nodes
        .iter()
        .enumerate()
        .map(|(index, node)| {
            let label = node.label.to_lowercase();
            let mut score = terms
                .iter()
                .filter(|term| label.contains(term.as_str()))
                .take(4)
                .count() as i32
                * 5;
            if (intent.contains("search") || intent.contains("play") || intent.contains("find"))
                && (label.contains("search")
                    || matches!(node.role.as_str(), "searchbox" | "combobox"))
            {
                score += 12;
            }
            if matches!(node.tag.as_str(), "input" | "textarea") {
                score += 3;
            }
            if (intent.contains("write ") || intent.contains("draft "))
                && !node.is_sensitive
                && (node.tag == "textarea" || node.role == "textbox")
                && node
                    .bbox
                    .as_ref()
                    .is_some_and(|b| b.in_viewport && b.height >= 72.0)
            {
                score += 70;
            }
            if node.role == "option" {
                score += 25;
            }
            if node.search_state.as_deref() == Some("read_only") {
                score += 8;
            }
            if node.bbox.as_ref().is_some_and(|rect| rect.in_viewport) {
                score += 2;
            }
            if node.href.is_some() && (intent.contains("open") || intent.contains("click")) {
                score += 2;
            }
            (index, score, node)
        })
        .collect();
    scored.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    scored.truncate(MAX_MODEL_CONTROLS);
    // Preserve website reading order among chosen controls (important for
    // "first result" and step-by-step forms); prioritization happens only at
    // selection time, not by scrambling the underlying document structure.
    scored.sort_by_key(|(index, _, _)| *index);
    scored
        .into_iter()
        .map(|(_, _, node)| node.clone())
        .collect()
}

/// Never let a model-provided label or sensitivity flag lower the policy risk.
/// Only fresh, observed DOM controls are eligible for click/type actions.
pub(super) fn bind_action_to_live_dom(
    action: &mut BrowserAction,
    snapshot: &DomSnapshot,
    fresh: bool,
) -> Result<(), String> {
    match action {
        BrowserAction::Click {
            node_id,
            element_label,
            is_submit,
        } => {
            if !fresh {
                return Err("Cannot click using a stale DOM snapshot".into());
            }
            let node = snapshot
                .interactive_nodes
                .iter()
                .find(|n| n.node_id == *node_id)
                .ok_or("Click target is not present in the freshly observed DOM")?;
            if node.search_state.as_deref() == Some("blocked_submit") {
                return Err(
                    "Search form has no query; enter search text into the observed field first"
                        .into(),
                );
            }
            if node.label.trim().is_empty() {
                return Err("Unlabelled click target requires manual interaction".into());
            }
            *element_label = node.label.chars().take(160).collect();
            // A model can mislabel a Search opener link as a form submission.
            // Submission semantics come exclusively from the live DOM, never
            // from the model's untrusted is_submit claim in either direction.
            *is_submit = node.is_submit;
        }
        BrowserAction::SetChecked {
            node_id,
            checked,
            element_label,
        } => {
            if !fresh {
                return Err("Cannot toggle a control using a stale DOM".into());
            }
            let node = snapshot
                .interactive_nodes
                .iter()
                .find(|n| n.node_id == *node_id)
                .ok_or("Toggle target is not present in freshly observed DOM")?;
            if node.checked.is_none()
                || node.is_sensitive
                || !matches!(node.role.as_str(), "checkbox" | "radio" | "switch")
            {
                return Err("Only observed non-sensitive checkbox, switch, or radio controls may be toggled".into());
            }
            if node.role == "radio" && !*checked {
                return Err("A radio option can only be selected, not unchecked".into());
            }
            if node.label.trim().is_empty() {
                return Err("Unlabelled toggle requires manual interaction".into());
            }
            *element_label = node.label.chars().take(160).collect();
        }
        BrowserAction::SelectOption {
            node_id,
            option_label,
        } => {
            if !fresh {
                return Err("Cannot choose an option from a stale DOM".into());
            }
            let node = snapshot
                .interactive_nodes
                .iter()
                .find(|n| n.node_id == *node_id)
                .ok_or("Select control was not found in the freshly observed DOM")?;
            if node.tag != "select" || node.is_sensitive {
                return Err(
                    "Option selection requires a non-sensitive native select control".into(),
                );
            }
            let matches = node
                .options
                .iter()
                .filter(|label| label.eq_ignore_ascii_case(option_label.trim()))
                .count();
            if matches != 1 {
                return Err("Requested option was not uniquely observed on the select".into());
            }
        }
        BrowserAction::PressKey { node_id, key } => {
            if !fresh {
                return Err("Cannot press a key on a stale DOM control".into());
            }
            let node = snapshot
                .interactive_nodes
                .iter()
                .find(|node| node.node_id == *node_id)
                .ok_or("Key target was not observed in the current DOM")?;
            if key == "Enter" {
                let is_search = (node.tag == "input"
                    || node.tag == "textarea"
                    || node.role == "searchbox"
                    || node.role == "combobox")
                    && (node.role == "searchbox" || node.label.to_lowercase().contains("search"));
                if !is_search || node.is_sensitive {
                    return Err("Enter is restricted to non-sensitive search controls".into());
                }
                if node.search_state.as_deref() == Some("empty") {
                    return Err(
                        "Search field is empty; type the query before pressing Enter".into(),
                    );
                }
            } else if key != "Escape" {
                return Err("Only Enter and Escape are supported".into());
            }
        }
        BrowserAction::TypeText {
            node_id,
            text,
            is_sensitive,
        } => {
            if !fresh {
                return Err("Cannot type using a stale DOM snapshot".into());
            }
            let node = snapshot
                .interactive_nodes
                .iter()
                .find(|n| n.node_id == *node_id)
                .ok_or("Input target is not present in the freshly observed DOM")?;
            if node.search_state.as_deref() == Some("read_only") {
                return Err(
                    "Read-only control: click to open the observed picker, do not type into it"
                        .into(),
                );
            }
            // Reject model instructions copied into the field as literal search text.
            // These are not concrete queries and must never be executed.
            let search_field = node.role.eq_ignore_ascii_case("searchbox")
                || node.label.to_ascii_lowercase().contains("search");
            if search_field && crate::agent::action_intelligence::invalid_search_payload(text) {
                return Err("Search text is a model instruction, not a concrete query; replan with an actual user-relevant search term".into());
            }
            if !matches!(node.tag.to_ascii_lowercase().as_str(), "input" | "textarea")
                && !node.role.eq_ignore_ascii_case("textbox")
                && !node.role.eq_ignore_ascii_case("searchbox")
            {
                return Err("Selected DOM control is not a text input".into());
            }
            *is_sensitive |= node.is_sensitive;
        }
        _ => {}
    }
    Ok(())
}

/// Before executing a model-selected DOM action, resolve the Playwright-MCP-style
/// snapshot reference once more against the *current* native WebView2 DOM.
/// Stable IDs alone do not prove that a SPA did not repurpose an element.
/// This is a rejection-only gate; it never chooses, dispatches, or approves an action.
pub(super) fn current_control_matches_observed_action(
    action: &BrowserAction,
    before: &DomSnapshot,
    now: &DomSnapshot,
) -> Result<(), &'static str> {
    let id = match action {
        BrowserAction::Click { node_id, .. }
        | BrowserAction::TypeText { node_id, .. }
        | BrowserAction::PressKey { node_id, .. }
        | BrowserAction::SelectOption { node_id, .. }
        | BrowserAction::SetChecked { node_id, .. } => node_id,
        _ => return Ok(()),
    };
    if before.origin != now.origin {
        return Err("The page changed during model inference; re-observe before acting");
    }
    let mut before_nodes = before
        .interactive_nodes
        .iter()
        .filter(|node| node.node_id == *id);
    let Some(original) = before_nodes.next() else {
        return Err("Selected reference was absent from the model's page snapshot");
    };
    if before_nodes.next().is_some() {
        return Err("Selected reference was ambiguous in the model's page snapshot");
    }
    let mut current_nodes = now
        .interactive_nodes
        .iter()
        .filter(|node| node.node_id == *id);
    let Some(current) = current_nodes.next() else {
        return Err("Selected reference is stale in the current page snapshot");
    };
    if current_nodes.next().is_some() {
        return Err("Selected reference is ambiguous in the current page snapshot");
    }
    // Compare identity and all relevant safety/interaction properties, not
    // volatile screen coordinates or surrounding page text.
    if original.tag != current.tag
        || original.role != current.role
        || original.label != current.label
        || original.href != current.href
        || original.is_submit != current.is_submit
        || original.is_sensitive != current.is_sensitive
        || original.search_state != current.search_state
        || original.checked != current.checked
        || original.options != current.options
    {
        return Err("Selected control changed while the model was deciding");
    }
    Ok(())
}

/// Scoped workflow links have a specialized executor. The final policy
/// decision must still be Allow *after* the native pre-dispatch readback.
pub(super) fn child_click_dispatch_allowed(
    is_child: bool,
    action: &BrowserAction,
    decision: &PolicyDecision,
) -> bool {
    !is_child
        || !matches!(action, BrowserAction::Click { .. })
        || matches!(decision, PolicyDecision::Allow)
}

/// Repair a model's stale/invalid node ID only when the live page provides an
/// unambiguous match. Never invent a node or lower its observed sensitivity.
/// This is not a permission bypass: bind_action_to_live_dom and the policy
/// engine still assess the newly selected control before any execution.
pub(super) fn rebind_unambiguous_live_control(
    action: &mut BrowserAction,
    snapshot: &DomSnapshot,
    user_goal: &str,
) -> bool {
    match action {
        BrowserAction::TypeText { node_id, text, .. } => {
            if snapshot.interactive_nodes.iter().any(|n| {
                n.node_id == *node_id
                    && (matches!(n.tag.as_str(), "input" | "textarea")
                        || matches!(n.role.as_str(), "textbox" | "searchbox"))
            }) {
                return false;
            }
            // The model may not invent text to place into an unrelated field.
            // Only repair an explicit search query supplied in the user's goal.
            let requested = user_goal.to_lowercase();
            let value = text.trim().to_lowercase();
            if !requested.contains("search")
                || value.chars().count() < 3
                || !requested.contains(&value)
            {
                return false;
            }
            let candidates: Vec<_> = snapshot
                .interactive_nodes
                .iter()
                .filter(|n| {
                    !n.is_sensitive
                        && matches!(n.tag.as_str(), "input" | "textarea")
                        && n.label.to_lowercase().contains("search")
                })
                .collect();
            if candidates.len() != 1 {
                return false;
            }
            *node_id = candidates[0].node_id.clone();
            true
        }
        BrowserAction::Click {
            node_id,
            element_label,
            ..
        } => {
            if snapshot
                .interactive_nodes
                .iter()
                .any(|n| n.node_id == *node_id)
            {
                return false;
            }
            let label = element_label.trim();
            if label.chars().count() < 3 {
                return false;
            }
            let candidates: Vec<_> = snapshot
                .interactive_nodes
                .iter()
                .filter(|n| {
                    n.label.eq_ignore_ascii_case(label)
                        && (matches!(n.tag.as_str(), "button" | "a" | "summary")
                            || matches!(n.role.as_str(), "button" | "link" | "menuitem" | "tab"))
                })
                .collect();
            if candidates.len() != 1 {
                return false;
            }
            *node_id = candidates[0].node_id.clone();
            true
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn child_click_cannot_bypass_denial_or_approval() {
        let action = BrowserAction::Click {
            node_id: "a".into(),
            element_label: "Open".into(),
            is_submit: false,
        };
        assert!(!child_click_dispatch_allowed(
            true,
            &action,
            &PolicyDecision::Deny {
                reason: "Blocked".into()
            }
        ));
        assert!(!child_click_dispatch_allowed(
            true,
            &action,
            &PolicyDecision::RequireApproval {
                reason: "Approval".into()
            }
        ));
        assert!(child_click_dispatch_allowed(
            true,
            &action,
            &PolicyDecision::Allow
        ));
        assert!(child_click_dispatch_allowed(
            false,
            &action,
            &PolicyDecision::Deny {
                reason: "Blocked".into()
            }
        ));
    }
    #[test]
    fn stale_snapshot_rejects_control_actions() {
        let snapshot = DomSnapshot {
            structure: Default::default(),
            origin: "https://example.com/".into(),
            title: "Example".into(),
            text_excerpt: String::new(),
            interactive_nodes: vec![],
        };
        let mut action = BrowserAction::TypeText {
            node_id: "not-observed".into(),
            text: "hello".into(),
            is_sensitive: false,
        };
        assert!(bind_action_to_live_dom(&mut action, &snapshot, false).is_err());
        assert!(bind_action_to_live_dom(&mut action, &snapshot, true).is_err());
        assert!(!rebind_unambiguous_live_control(
            &mut action,
            &snapshot,
            "type hello"
        ));
    }
}
