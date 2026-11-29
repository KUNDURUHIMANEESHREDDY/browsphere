//! Stage-scoped recovery scheduler. No browser or policy authority lives here.
//! Design informed by the independent researcher state in Open Deep Research
//! and explicit query/research-goal pairing in GPT Researcher. Original Rust;
//! no upstream Python code or additional runtime dependencies are included.
use super::{
    control, docs_waypoint, off_topic, phrase, public_query, recovery_reopens_current_resource,
    relevant_navigation, search_field, BrowserAction, DomSnapshot, ObjectiveLedger,
};
use crate::agent::{deliberation, semantic_core};
use std::collections::{HashMap, HashSet};

const STAGE_BUDGET: usize = 40;
#[derive(Default)]
struct StageState {
    // A navigation is one attempt per destination, not per source page.
    attempted: HashSet<String>,
    typed: Option<(String, String)>,
    proposed_query: Option<String>,
}
#[derive(Default)]
pub struct ReplacementPlanner {
    stages: HashMap<usize, StageState>,
    stage: usize,
}
impl ReplacementPlanner {
    pub fn set_stage(&mut self, stage: usize) {
        if self.stage != stage {
            // Attempts survive revisits; live form acknowledgements do not.
            if let Some(previous) = self.stages.get_mut(&self.stage) {
                previous.typed = None;
                previous.proposed_query = None;
            }
            if let Some(next) = self.stages.get_mut(&stage) {
                next.typed = None;
                next.proposed_query = None;
            }
            self.stage = stage;
        }
    }
    pub fn note(&mut self, goal: &str, before: &DomSnapshot, action: &BrowserAction, ok: bool) {
        let state = self.stages.entry(self.stage).or_default();
        if !ok {
            return;
        }
        if let BrowserAction::TypeText {
            node_id,
            text,
            is_sensitive: false,
        } = action
        {
            if state.proposed_query.as_ref() == Some(text)
                || public_query(goal).as_ref() == Some(text)
            {
                if let Some(n) = control(before, node_id) {
                    state.typed = Some((before.origin.clone(), n.label.clone()));
                }
            }
        }
        if matches!(action,BrowserAction::PressKey{key,..} if key=="Enter") {
            state.typed = None;
        }
    }
    pub fn next(
        &mut self,
        goal: &str,
        page: &DomSnapshot,
        ledger: &ObjectiveLedger,
        routes: &semantic_core::RouteLedger,
    ) -> Option<BrowserAction> {
        self.next_for_stage(goal, goal, page, ledger, routes)
    }
    pub fn next_for_stage(
        &mut self,
        goal: &str,
        objective: &str,
        page: &DomSnapshot,
        ledger: &ObjectiveLedger,
        routes: &semantic_core::RouteLedger,
    ) -> Option<BrowserAction> {
        if !deliberation::read_only(goal)
            || ledger.active()
            || crate::agent::prerequisites::route_values(goal).is_some()
            || crate::agent::prerequisites::filter_constraints(goal).is_some()
            || deliberation::error_page(page)
            || crate::agent::recovery::authentication_gate(page)
            || page.text_excerpt.starts_with("Active dialog:")
        {
            return None;
        }
        let state = self.stages.entry(self.stage).or_default();
        if state.attempted.len() >= STAGE_BUDGET {
            return None;
        }
        let focus = semantic_core::stage_focus(goal, objective);
        let strict = !focus.is_empty() && focus != semantic_core::objective_words(goal);
        // Derive a query only from original-goal text. Never substitute a
        // completed source's query into a different research topic.
        let query = objective
            .split_once('\'')
            .and_then(|(_, rest)| rest.split_once('\'').map(|(q, _)| q))
            .filter(|q| {
                !q.is_empty()
                    && q.len() <= 100
                    && goal.to_lowercase().contains(&q.to_lowercase())
                    && q.chars()
                        .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '/' | '.'))
            })
            .map(str::to_owned)
            .or_else(|| {
                public_query(goal)
                    .filter(|q| !strict || semantic_core::stage_relevance(goal, objective, q) > 0)
            });
        if state.proposed_query != query {
            state.typed = None;
        }
        state.proposed_query = query.clone();
        let mut proposals = Vec::<(i32, String, BrowserAction)>::new();
        for n in semantic_core::rank_for_stage(page, goal, objective, page.interactive_nodes.len())
        {
            if n.is_sensitive || n.is_submit || off_topic(goal, &n.label) {
                continue;
            }
            if let Some(q) = query.as_ref() {
                if search_field(&n) {
                    let key = format!("{}:{}", page.origin, n.label);
                    if state
                        .typed
                        .as_ref()
                        .is_some_and(|(origin, label)| origin == &page.origin && label == &n.label)
                        && n.search_state.as_deref() == Some("filled")
                    {
                        proposals.push((
                            95,
                            format!("enter:{key}"),
                            BrowserAction::PressKey {
                                node_id: n.node_id.clone(),
                                key: "Enter".into(),
                            },
                        ));
                    } else if n.search_state.as_deref() == Some("empty") {
                        proposals.push((
                            90,
                            format!("type:{key}"),
                            BrowserAction::TypeText {
                                node_id: n.node_id.clone(),
                                text: q.clone(),
                                is_sensitive: false,
                            },
                        ));
                    }
                } else if n.href.is_none()
                    && matches!(n.role.as_str(), "button" | "link")
                    && phrase(&n.label, "search")
                {
                    proposals.push((
                        65,
                        format!("search:{}:{}", page.origin, n.label),
                        BrowserAction::Click {
                            node_id: n.node_id.clone(),
                            element_label: n.label.clone(),
                            is_submit: false,
                        },
                    ));
                }
            }
            let Some(url) = n.href.as_ref() else {
                continue;
            };
            if recovery_reopens_current_resource(&page.origin, url)
                || !routes.allowed(url)
                || !relevant_navigation(goal, page, url)
            {
                continue;
            }
            let path = url::Url::parse(url)
                .ok()
                .map(|u| u.path().replace(['-', '_', '/'], " "))
                .unwrap_or_default();
            let identity = format!("{} {path}", n.label);
            let context = semantic_core::result_context(page, &n).unwrap_or_default();
            let stage_score =
                semantic_core::stage_relevance(goal, objective, &format!("{identity} {context}"))
                    as i32;
            let contextual = semantic_core::reference_result_score(goal, objective, page, &n);
            // No broad-goal fallback to another stage's subject. An observed
            // reference snippet is advisory and remains subject to final gates.
            if contextual.is_some_and(|s| s < 80)
                || (strict && stage_score == 0 && contextual.is_none())
            {
                continue;
            }
            let relevance = semantic_core::relevance(goal, &identity) as i32;
            let exact = query.as_ref().is_some_and(|q| phrase(&identity, q));
            let score = contextual.unwrap_or(if exact {
                110
            } else {
                relevance * 20
                    + stage_score * 35
                    + if !strict && docs_waypoint(goal, &n.label, url) {
                        35
                    } else {
                        0
                    }
            });
            if score >= 20 {
                proposals.push((
                    score,
                    format!("link:{url}"),
                    BrowserAction::Navigate { url: url.clone() },
                ));
            }
        }
        proposals.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        for (_, key, action) in proposals {
            if state.attempted.insert(key) {
                return Some(action);
            }
        }
        None
    }
}
