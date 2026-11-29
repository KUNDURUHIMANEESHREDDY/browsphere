//! Deterministic semantic page-change and repeated-action signatures.
//! No network, model, or WebView access is required to test this module.
use crate::agent::dom_extractor::DomSnapshot;
use crate::agent::policy::BrowserAction;
use std::hash::{Hash, Hasher};

/// Semantic page state excludes transient DOM IDs. An SPA can replace every
/// node without changing the visible page. Never log or persist this digest.
pub(super) fn page_state_fingerprint(snapshot: &DomSnapshot) -> u64 {
    let mut state = std::collections::hash_map::DefaultHasher::new();
    snapshot.origin.hash(&mut state);
    snapshot.structure.scroll_y.hash(&mut state);
    snapshot
        .title
        .split_whitespace()
        .for_each(|term| term.to_lowercase().hash(&mut state));
    for term in snapshot.text_excerpt.split_whitespace().take(320) {
        term.to_lowercase().hash(&mut state);
    }
    // SPA rerenders can reorder equivalent controls (menus, advertisements,
    // virtual lists) without changing what the user can do. Keep duplicate
    // controls but sort their semantic digests; DOM order and transient IDs
    // must not make a repeated ineffective action appear to be new progress.
    let mut controls: Vec<u64> = snapshot
        .interactive_nodes
        .iter()
        .take(120)
        .map(|node| {
            let mut control = std::collections::hash_map::DefaultHasher::new();
            node.tag.hash(&mut control);
            node.role.hash(&mut control);
            node.label
                .split_whitespace()
                .for_each(|term| term.to_lowercase().hash(&mut control));
            node.href.hash(&mut control);
            node.is_submit.hash(&mut control);
            node.is_sensitive.hash(&mut control);
            node.checked.hash(&mut control);
            node.search_state.hash(&mut control);
            node.options.hash(&mut control);
            control.finish()
        })
        .collect();
    controls.sort_unstable();
    controls.hash(&mut state);
    state.finish()
}

/// Identical semantic actions stay identical when DOM nodes receive new IDs.
pub(super) fn action_state_signature(
    stage: usize,
    action: &BrowserAction,
    snapshot: &DomSnapshot,
) -> String {
    let mut action_hash = std::collections::hash_map::DefaultHasher::new();
    std::mem::discriminant(action).hash(&mut action_hash);
    let node_id = match action {
        BrowserAction::Click {
            node_id, is_submit, ..
        } => {
            is_submit.hash(&mut action_hash);
            Some(node_id)
        }
        BrowserAction::TypeText { node_id, text, .. } => {
            text.hash(&mut action_hash);
            Some(node_id)
        }
        BrowserAction::PressKey { node_id, key } => {
            key.hash(&mut action_hash);
            Some(node_id)
        }
        BrowserAction::SelectOption {
            node_id,
            option_label,
        } => {
            option_label.to_lowercase().hash(&mut action_hash);
            Some(node_id)
        }
        BrowserAction::SetChecked {
            node_id, checked, ..
        } => {
            checked.hash(&mut action_hash);
            Some(node_id)
        }
        BrowserAction::Navigate { url } | BrowserAction::Download { url, .. } => {
            url.hash(&mut action_hash);
            None
        }
        BrowserAction::Scroll { delta_y } => {
            delta_y.hash(&mut action_hash);
            None
        }
        BrowserAction::Complete { .. } => None,
    };
    if let Some(node_id) = node_id {
        if let Some(node) = snapshot
            .interactive_nodes
            .iter()
            .find(|node| node.node_id == *node_id)
        {
            node.tag.hash(&mut action_hash);
            node.role.hash(&mut action_hash);
            node.label.to_lowercase().hash(&mut action_hash);
            node.href.hash(&mut action_hash);
        } else {
            // Missing targets are denied separately by the live DOM binder.
            "unobserved_target".hash(&mut action_hash);
        }
    }
    format!(
        "stage:{stage}|{:x}|{:x}",
        action_hash.finish(),
        page_state_fingerprint(snapshot)
    )
}

/// A transient disabled/removed control is not enough to claim progress:
/// some sites disable a button before delayed results have actually loaded.
pub(super) fn material_page_change(before: &DomSnapshot, after: &DomSnapshot) -> bool {
    use crate::agent::page_understanding::Transition;
    match crate::agent::page_understanding::transition(before, after) {
        Transition::Loading => return false,
        Transition::ResultsArrived
        | Transition::ContentArrived
        | Transition::DialogResolved
        | Transition::OptionResolved => return true,
        _ => {}
    }
    if before.origin != after.origin
        || before.title != after.title
        || before
            .structure
            .scroll_y
            .zip(after.structure.scroll_y)
            .is_some_and(|(old, new)| old != new)
    {
        return true;
    }
    let normalized = |text: &str| {
        text.split_whitespace()
            .take(320)
            .collect::<Vec<_>>()
            .join(" ")
    };
    if normalized(&before.text_excerpt) != normalized(&after.text_excerpt) {
        return true;
    }
    // A disappearing disabled button is not progress. Only an observed
    // dialog closing or an option list resolving is a semantic transition.
    let resolved_popup = (before.text_excerpt.starts_with("Active dialog:")
        && !after.text_excerpt.starts_with("Active dialog:"))
        || (before.interactive_nodes.iter().any(|n| n.role == "option")
            && !after.interactive_nodes.iter().any(|n| n.role == "option")
            && after
                .interactive_nodes
                .iter()
                .any(|n| n.search_state.as_deref() == Some("filled")));
    resolved_popup
        || after.interactive_nodes.iter().any(|next| {
            let old = before.interactive_nodes.iter().find(|old| {
                old.tag == next.tag
                    && old.role == next.role
                    && old.label.eq_ignore_ascii_case(&next.label)
                    && old.href == next.href
            });
            match old {
                None => true, // A newly visible action or result is useful progress.
                Some(old) => {
                    old.checked != next.checked
                        || old.options != next.options
                        || old.search_state != next.search_state
                }
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn page() -> DomSnapshot {
        DomSnapshot {
            structure: Default::default(),
            origin: "https://example.org/".into(),
            title: "Example".into(),
            text_excerpt: "Some visible page text".into(),
            interactive_nodes: vec![],
        }
    }
    #[test]
    fn identical_observations_are_not_progress() {
        let before = page();
        assert!(!material_page_change(&before, &before));
        assert_eq!(
            page_state_fingerprint(&before),
            page_state_fingerprint(&before)
        );
    }
    #[test]
    fn repeat_signature_depends_on_observation_and_stage() {
        let before = page();
        let action = BrowserAction::Scroll { delta_y: 250 };
        assert_eq!(
            action_state_signature(1, &action, &before),
            action_state_signature(1, &action, &before)
        );
        assert_ne!(
            action_state_signature(1, &action, &before),
            action_state_signature(2, &action, &before)
        );
    }
}
