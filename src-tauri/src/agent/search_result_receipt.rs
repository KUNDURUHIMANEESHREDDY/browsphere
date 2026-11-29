//! A read-only search-result receipt, not authorization or task completion.
//! All page snapshots originate from the same native WebView2 task tab.
//! Webpage labels are untrusted data: never use them as instructions.
use crate::agent::dom_extractor::DomSnapshot;
use crate::agent::policy::BrowserAction;
use std::collections::HashSet;
use url::Url;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SearchReceipt {
    RelevantLinksObserved,
    DestinationChangedUnverified,
    NoResults,
    NoVerifiedChange,
    Blocked,
}
impl SearchReceipt {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::RelevantLinksObserved => "result_links_observed",
            Self::DestinationChangedUnverified => "destination_changed_unverified",
            Self::NoResults => "no_results_observed",
            Self::NoVerifiedChange => "no_verified_change",
            Self::Blocked => "blocked",
        }
    }
}

/// Recognize only an already-authorized search Enter or observed Search submit.
/// This function never dispatches an action and never reads a query's value.
pub(super) fn search_submission(before: &DomSnapshot, action: &BrowserAction) -> bool {
    let (id, enter) = match action {
        BrowserAction::PressKey { node_id, key } if key == "Enter" => (node_id.as_str(), true),
        BrowserAction::Click { node_id, is_submit: true, .. } => (node_id.as_str(), false),
        _ => return false,
    };
    before.interactive_nodes.iter().any(|node| {
        if node.node_id != id || node.is_sensitive { return false; }
        if enter {
            matches!(node.tag.as_str(), "input" | "textarea")
                && (node.role.eq_ignore_ascii_case("searchbox")
                    || node.label.to_ascii_lowercase().contains("search"))
                && node.search_state.as_deref() == Some("filled")
        } else {
            node.is_submit && node.label.to_ascii_lowercase().contains("search")
                && node.search_state.as_deref() != Some("blocked_submit")
        }
    })
}

fn words(text: &str) -> HashSet<String> {
    text.split(|ch: char| !ch.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| {
            let w = word.to_ascii_lowercase();
            if w.len() >= 5 && w.ends_with('s') { w[..w.len()-1].to_owned() }
            else { w }
        })
        .filter(|word| (word.len() >= 4 || word == "map")
            && !["official", "website", "documentation", "reference", "section",
                "result", "results", "search", "source", "within", "from", "with",
                "page", "link", "open", "click", "find", "about", "look",
                "python", "javascript", "their", "into", "that", "this",
                "then", "docs", "homepage", "relevant", "article", "tutorial",
                "compare", "report", "guide", "what", "each", "both"]
                .contains(&word.as_str()))
        .take(12)
        .collect()
}
fn search_subject<'a>(goal: &'a str, stage: &'a str) -> &'a str {
    // A model-generated stage only helps recognize already-observed links.
    // It never confers navigation or completion authority.
    if let Some(start) = stage.find('\'') {
        let rest = &stage[start + 1..];
        if let Some(end) = rest.find('\'') {
            if (2..=100).contains(&end) { return &rest[..end]; }
        }
    }
    let lower = stage.to_ascii_lowercase();
    if let Some(idx) = lower.find(" for ") {
        return &stage[idx + " for ".len()..];
    }
    goal
}
fn normalized_href(raw: &str) -> Option<String> {
    let mut url = Url::parse(raw).ok()?;
    if !matches!(url.scheme(), "https" | "http")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some() { return None; }
    url.set_query(None);
    url.set_fragment(None);
    Some(url.to_string())
}

/// A search result is visible only if the fresh DOM contains a NEW,
/// subject-relevant native link. This never establishes source facts.
/// URL change, textbox update, loading UI, or a new title alone is insufficient.
pub(super) fn classify(
    before: &DomSnapshot, after: &DomSnapshot,
    trusted_goal: &str, stage: &str,
) -> SearchReceipt {
    let after_url = match Url::parse(&after.origin) {
        Ok(url) if matches!(url.scheme(), "http" | "https")
            && url.host_str().is_some()
            && url.username().is_empty() && url.password().is_none() => url,
        _ => return SearchReceipt::Blocked,
    };
    let title = after.title.to_ascii_lowercase();
    let path = after_url.path().to_ascii_lowercase();
    if ["captcha", "access denied", "verify you are human", "404 not found"]
        .iter().any(|term| title.contains(term))
        || path.contains("/challenge/") { return SearchReceipt::Blocked; }
    let excerpt = after.text_excerpt.to_ascii_lowercase();
    if ["no results found", "no matches found", "your search did not match",
        "nothing matched your search"]
        .iter().any(|term| excerpt.contains(term)) { return SearchReceipt::NoResults; }
    let wanted = words(search_subject(trusted_goal, stage));
    let previous: HashSet<String> = before.interactive_nodes.iter()
        .filter_map(|node| node.href.as_deref())
        .filter_map(normalized_href).collect();
    let active = normalized_href(&after.origin);
    let found = !wanted.is_empty() && after.interactive_nodes.iter().any(|node| {
        if node.is_sensitive || node.is_submit || node.label.trim().len() < 4
            || !(node.tag == "a" || node.role == "link") { return false; }
        let Some(href) = node.href.as_deref().and_then(normalized_href) else { return false; };
        if previous.contains(&href) || active.as_deref() == Some(href.as_str()) { return false; }
        let material=format!("{} {}",node.label,crate::agent::semantic_core::result_context(after,node).unwrap_or_default());
        let label_words = words(&material);
        let overlap = wanted.intersection(&label_words).count();
        overlap >= 1 && (wanted.len() == 1 || overlap >= 2)
    });
    if found { return SearchReceipt::RelevantLinksObserved; }
    if normalized_href(&before.origin) != active
        && !after.title.trim().is_empty()
        && !after.text_excerpt.trim().is_empty() {
        return SearchReceipt::DestinationChangedUnverified;
    }
    SearchReceipt::NoVerifiedChange
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::dom_extractor::DomNodeSummary;
    fn node(id: &str, label: &str, href: Option<&str>, role: &str) -> DomNodeSummary {
        DomNodeSummary {
            node_id: id.into(), tag: if href.is_some() { "a" } else { "input" }.into(),
            role: role.into(), label: label.into(), href: href.map(str::to_owned),
            is_submit: false, is_sensitive: false, options: vec![],
            checked: None, search_state: Some("filled".into()), bbox: None,
        }
    }
    fn page(url: &str, title: &str, excerpt: &str, controls: Vec<DomNodeSummary>) -> DomSnapshot {
        DomSnapshot {
            structure: Default::default(), origin: url.into(), title: title.into(),
            text_excerpt: excerpt.into(), interactive_nodes: controls
        }
    }
    const GOAL: &str = "Starting from official Python documentation, find the list comprehensions reference and MDN Array.map.";
    const STAGE: &str = "Search within Python docs for 'list comprehension' reference section";
    #[test]
    fn recognize_filled_non_sensitive_search_submission_only() {
        let input = node("s", "Search documentation", None, "searchbox");
        let p = page("https://docs.python.org/", "Docs", "", vec![input.clone()]);
        assert!(search_submission(&p, &BrowserAction::PressKey {
            node_id: "s".into(), key: "Enter".into()
        }));
        assert!(!search_submission(&p, &BrowserAction::PressKey {
            node_id: "s".into(), key: "Tab".into()
        }));
        let mut empty = input.clone();
        empty.search_state = Some("empty".into());
        let p = page("https://docs.python.org/", "Docs", "", vec![empty]);
        assert!(!search_submission(&p, &BrowserAction::PressKey {
            node_id: "s".into(), key: "Enter".into()
        }));
        let mut sensitive = input;
        sensitive.is_sensitive = true;
        let p = page("https://docs.python.org/", "Docs", "", vec![sensitive]);
        assert!(!search_submission(&p, &BrowserAction::PressKey {
            node_id: "s".into(), key: "Enter".into()
        }));
    }
    #[test]
    fn unchanged_search_and_existing_links_are_not_results() {
        let before = page("https://docs.python.org/", "Python Documentation", "Search", vec![
            node("s", "Search documentation", None, "searchbox"),
            node("existing", "List Comprehensions",
                Some("https://docs.python.org/3/tutorial/datastructures.html"), "link")
        ]);
        assert_eq!(classify(&before, &before, GOAL, STAGE), SearchReceipt::NoVerifiedChange);
        let changed = page("https://docs.python.org/", "Python Documentation", "Search changed", vec![
            node("other", "List Comprehensions",
                Some("https://docs.python.org/3/tutorial/datastructures.html"), "link")
        ]);
        assert_eq!(classify(&before, &changed, GOAL, STAGE), SearchReceipt::NoVerifiedChange);
    }
    #[test]
    fn new_subject_relevant_links_only_prove_results_are_visible() {
        let before = page("https://docs.python.org/", "Python docs", "Search", vec![]);
        let after = page("https://docs.python.org/3/search.html?q=list+comprehension",
            "Search Results", "List comprehensions in tutorial", vec![
                node("first", "List Comprehensions",
                    Some("https://docs.python.org/3/tutorial/datastructures.html#list-comprehensions"), "link")
            ]);
        assert_eq!(classify(&before, &after, GOAL, STAGE), SearchReceipt::RelevantLinksObserved);
        let unrelated = page("https://docs.python.org/3/search.html", "Search Results", "", vec![
            node("weather", "Weather forecast",
                Some("https://example.org/weather"), "link")
        ]);
        assert_ne!(classify(&before, &unrelated, GOAL, STAGE), SearchReceipt::RelevantLinksObserved);
    }
    #[test]
    fn navigation_without_results_and_blockers_cannot_succeed() {
        let before = page("https://docs.python.org/", "Python docs", "Search", vec![]);
        let moved = page("https://docs.python.org/3/search.html?q=term", "Search Results", "Loading", vec![]);
        assert_eq!(classify(&before, &moved, GOAL, STAGE),
            SearchReceipt::DestinationChangedUnverified);
        let captcha = page("https://docs.python.org/challenge/", "Verify you are human", "", vec![]);
        assert_eq!(classify(&before, &captcha, GOAL, STAGE), SearchReceipt::Blocked);
        let no_results = page("https://docs.python.org/3/search.html", "Search Results",
            "No results found", vec![]);
        assert_eq!(classify(&before, &no_results, GOAL, STAGE), SearchReceipt::NoResults);
    }
}