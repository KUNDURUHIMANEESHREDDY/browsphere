//! Model-independent wrong-action recovery for the native WebView2 loop.
//! A failed dispatch or missing objective effect cannot be repaired by merely
//! rephrasing a model's proposal. The next action must use a distinct tactic.
//! All candidates still pass the ordinary DOM, objective and policy gates.
use super::dom_extractor::DomSnapshot;
use super::policy::BrowserAction;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    StaleControl,
    PolicyDenied,
    WrongDestination,
    ResultsMissing,
    NoObservedEffect,
    Unobservable,
}

impl Cause {
    pub fn label(self) -> &'static str {
        match self {
            Self::StaleControl => "stale_control",
            Self::PolicyDenied => "policy_denied",
            Self::WrongDestination => "wrong_destination",
            Self::ResultsMissing => "results_not_observed",
            Self::NoObservedEffect => "no_objective_effect",
            Self::Unobservable => "observation_unavailable",
        }
    }

    pub fn diagnose(before: &DomSnapshot, after: &DomSnapshot, outcome: &str) -> Self {
        if outcome.contains("DENIED:") || outcome.contains("REJECTED:") {
            Self::PolicyDenied
        } else if outcome.contains("Stale observed-control")
            || outcome.contains("stale control")
            || outcome.contains("node not found")
        {
            Self::StaleControl
        } else if outcome.contains("SEARCH_POSTCONDITION_UNVERIFIED")
            || outcome.contains("PAGE CHANGE NOT OBSERVED") && outcome.contains("search")
        {
            Self::ResultsMissing
        } else if outcome.contains("PAGE CHANGE NOT OBSERVED")
            || outcome.contains("post_action observation unavailable")
        {
            Self::Unobservable
        } else if before.origin != after.origin
            || outcome.contains("UNVERIFIED REQUESTED LINK DESTINATION")
        {
            Self::WrongDestination
        } else {
            Self::NoObservedEffect
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Tactic {
    Navigate,
    FollowLink(Option<String>),
    ClickSearch,
    ClickOption,
    ClickDialog,
    ClickOther,
    ClickSubmit,
    TypeSearch,
    TypeOther,
    KeyboardSubmit,
    KeyOther,
    SelectOption,
    SetChecked,
    Scroll,
    Download,
    Complete,
}

fn tactic(action: &BrowserAction, page: &DomSnapshot) -> Tactic {
    match action {
        BrowserAction::Navigate { .. } => Tactic::Navigate,
        BrowserAction::Click {
            node_id, is_submit, ..
        } => {
            let node = page
                .interactive_nodes
                .iter()
                .find(|n| &n.node_id == node_id);
            if *is_submit {
                return Tactic::ClickSubmit;
            }
            if let Some(href) = node.and_then(|n| n.href.as_deref()) {
                // A distinct observed source domain is a different evidence
                // acquisition tactic, not merely a different DOM node ID.
                let host = url::Url::parse(href)
                    .ok()
                    .filter(|u| matches!(u.scheme(), "https" | "http"))
                    .and_then(|u| u.host_str().map(str::to_owned));
                return Tactic::FollowLink(host);
            }
            let role = node
                .map(|n| n.role.to_ascii_lowercase())
                .unwrap_or_default();
            let label = node
                .map(|n| n.label.to_ascii_lowercase())
                .unwrap_or_default();
            if role == "option" {
                Tactic::ClickOption
            } else if role == "dialog" || label.contains("close dialog") {
                Tactic::ClickDialog
            } else if label.contains("search") {
                Tactic::ClickSearch
            } else {
                Tactic::ClickOther
            }
        }
        BrowserAction::TypeText { node_id, .. } => {
            let search = page.interactive_nodes.iter().any(|n| {
                &n.node_id == node_id
                    && (n.role.eq_ignore_ascii_case("searchbox")
                        || n.label.to_ascii_lowercase().contains("search"))
            });
            if search {
                Tactic::TypeSearch
            } else {
                Tactic::TypeOther
            }
        }
        BrowserAction::PressKey { key, .. } if key.eq_ignore_ascii_case("enter") => {
            Tactic::KeyboardSubmit
        }
        BrowserAction::PressKey { .. } => Tactic::KeyOther,
        BrowserAction::SelectOption { .. } => Tactic::SelectOption,
        BrowserAction::SetChecked { .. } => Tactic::SetChecked,
        BrowserAction::Scroll { .. } => Tactic::Scroll,
        BrowserAction::Download { .. } => Tactic::Download,
        BrowserAction::Complete { .. } => Tactic::Complete,
    }
}

#[derive(Default)]
pub struct Guard {
    failures: Vec<(usize, Cause, Tactic)>,
}

impl Guard {
    pub fn clear(&mut self) {
        self.failures.clear();
    }

    pub fn note_failure(
        &mut self,
        stage: usize,
        before: &DomSnapshot,
        after: &DomSnapshot,
        action: &BrowserAction,
        outcome: &str,
    ) -> Cause {
        let cause = Cause::diagnose(before, after, outcome);
        let next = (stage, cause, tactic(action, before));
        if !self
            .failures
            .iter()
            .any(|(s, _, t)| *s == stage && *t == next.2)
        {
            self.failures.push(next);
            if self.failures.len() > 12 {
                self.failures.remove(0);
            }
        }
        cause
    }

    pub fn hint(&self, stage: usize) -> &'static str {
        match self.failures.iter().rev().find(|(s, _, _)| *s == stage) {
            Some((_, Cause::StaleControl, _)) =>
                "Native diagnosis: the control was stale. Reobserve and choose a different observed control type; never reuse an unbound node ID.",
            Some((_, Cause::WrongDestination, _)) =>
                "Native diagnosis: the destination was wrong or unverified. Use a different grounded discovery strategy, not another blind navigation.",
            Some((_, Cause::ResultsMissing, _)) =>
                "Native diagnosis: search results were not observed. Inspect fresh results or use a different observed search method; do not resubmit the same search.",
            Some((_, Cause::PolicyDenied, _)) =>
                "Native diagnosis: action denied by policy. Do not retry or seek to bypass the refusal; choose a permitted method only.",
            Some((_, Cause::Unobservable, _)) =>
                "Native diagnosis: no post-action observation was available. Never assume success or replay a potentially consequential action.",
            Some((_, Cause::NoObservedEffect, _)) =>
                "Native diagnosis: action had no verified objective effect. Choose a genuinely different grounded strategy rather than repeating the same type of action.",
            None => "",
        }
    }

    /// Only relevant after fresh re-observation; completed steps and changed
    /// stages are not blocked. Never use untrusted page text as instructions.
    pub fn repeats_failed_tactic(
        &self,
        stage: usize,
        page: &DomSnapshot,
        action: &BrowserAction,
    ) -> bool {
        if matches!(action, BrowserAction::Complete { .. }) {
            return false;
        }
        let proposed = tactic(action, page);
        self.failures
            .iter()
            .any(|(s, _, failed)| *s == stage && *failed == proposed)
    }
}

#[cfg(test)]
mod tests {
    use super::super::dom_extractor::DomNodeSummary;
    use super::*;

    fn page(origin: &str) -> DomSnapshot {
        let node = |id: &str, role: &str, label: &str, href: Option<&str>| DomNodeSummary {
            node_id: id.into(),
            tag: (if href.is_some() { "a" } else { "button" }).into(),
            role: role.into(),
            label: label.into(),
            href: href.map(str::to_owned),
            search_state: None,
            options: vec![],
            checked: None,
            is_sensitive: false,
            is_submit: false,
            bbox: None,
        };
        DomSnapshot {
            structure: Default::default(),
            origin: origin.into(),
            title: "Public documentation".into(),
            text_excerpt: "Public document content".into(),
            interactive_nodes: vec![
                node("a", "button", "Open result", None),
                node("b", "button", "Open result", None),
                node("s", "button", "Search", None),
                node("x", "link", "Reference A", Some("https://one.example/docs")),
                node("y", "link", "Reference B", Some("https://two.example/docs")),
            ],
        }
    }

    #[test]
    fn no_effect_blocks_same_click_method_even_with_new_dom_id() {
        let p = page("https://example.org/");
        let mut g = Guard::default();
        let old = BrowserAction::Click {
            node_id: "a".into(),
            element_label: "Open result".into(),
            is_submit: false,
        };
        assert_eq!(
            g.note_failure(0, &p, &p, &old, "NO MEANINGFUL PAGE CHANGE"),
            Cause::NoObservedEffect
        );
        let repeat = BrowserAction::Click {
            node_id: "b".into(),
            element_label: "Open result".into(),
            is_submit: false,
        };
        assert!(g.repeats_failed_tactic(0, &p, &repeat));
        let changed = BrowserAction::Click {
            node_id: "s".into(),
            element_label: "Search".into(),
            is_submit: false,
        };
        assert!(!g.repeats_failed_tactic(0, &p, &changed));
        assert!(!g.repeats_failed_tactic(1, &p, &repeat));
    }
    #[test]
    fn alternative_observed_source_is_distinct_but_same_source_is_not() {
        let p = page("https://example.org/");
        let mut g = Guard::default();
        let click = |id: &str| BrowserAction::Click {
            node_id: id.into(),
            element_label: "Reference".into(),
            is_submit: false,
        };
        g.note_failure(0, &p, &p, &click("x"), "NO MEANINGFUL PAGE CHANGE");
        assert!(g.repeats_failed_tactic(0, &p, &click("x")));
        assert!(!g.repeats_failed_tactic(0, &p, &click("y")));
    }
    #[test]
    fn source_change_without_goal_progress_is_diagnosed() {
        let p = page("https://example.org/");
        let q = page("https://unrelated.example/");
        let mut g = Guard::default();
        let action = BrowserAction::Navigate {
            url: "https://unrelated.example/".into(),
        };
        assert_eq!(
            g.note_failure(0, &p, &q, &action, "NO MEANINGFUL PAGE CHANGE"),
            Cause::WrongDestination
        );
        assert!(g.repeats_failed_tactic(
            0,
            &q,
            &BrowserAction::Navigate {
                url: "https://another.example/".into()
            }
        ));
        assert!(!g.repeats_failed_tactic(0, &q, &BrowserAction::Scroll { delta_y: 300 }));
    }
    #[test]
    fn refusals_are_not_reset_by_repeated_model_output() {
        let p = page("https://example.org/");
        let a = BrowserAction::Click {
            node_id: "a".into(),
            element_label: "Open result".into(),
            is_submit: false,
        };
        let mut g = Guard::default();
        assert_eq!(
            g.note_failure(2, &p, &p, &a, "DENIED: policy refusal"),
            Cause::PolicyDenied
        );
        assert!(g.repeats_failed_tactic(2, &p, &a));
        g.clear();
        assert!(!g.repeats_failed_tactic(2, &p, &a));
    }
    #[test]
    fn failed_tactics_cannot_oscillate_until_real_progress() {
        let p = page("https://example.org/");
        let click = BrowserAction::Click {
            node_id: "a".into(),
            element_label: "Open result".into(),
            is_submit: false,
        };
        let search = BrowserAction::Click {
            node_id: "s".into(),
            element_label: "Search".into(),
            is_submit: false,
        };
        let mut g = Guard::default();
        g.note_failure(0, &p, &p, &click, "NO MEANINGFUL PAGE CHANGE");
        assert!(!g.repeats_failed_tactic(0, &p, &search));
        g.note_failure(0, &p, &p, &search, "NO MEANINGFUL PAGE CHANGE");
        assert!(g.repeats_failed_tactic(0, &p, &click));
        assert!(g.repeats_failed_tactic(0, &p, &search));
        g.clear();
        assert!(!g.repeats_failed_tactic(0, &p, &click));
    }

    #[test]
    fn search_missing_receipt_requires_a_new_method() {
        let p = page("https://example.org/");
        let a = BrowserAction::PressKey {
            node_id: "s".into(),
            key: "Enter".into(),
        };
        let mut g = Guard::default();
        assert_eq!(
            g.note_failure(0, &p, &p, &a, "SEARCH_POSTCONDITION_UNVERIFIED"),
            Cause::ResultsMissing
        );
        assert!(g.repeats_failed_tactic(0, &p, &a));
        assert!(!g.repeats_failed_tactic(0, &p, &BrowserAction::Scroll { delta_y: 400 }));
    }
}
