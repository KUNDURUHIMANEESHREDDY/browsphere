//! Independent browser navigation, search, and submit postconditions.
//! These checks consume observed native DOM state; dispatch alone is never success.
use super::{normalized, web_url, GroundedFinding, VerificationReport};
use crate::agent::dom_extractor::DomSnapshot;
use crate::agent::orchestrator::SourceEvidence;
use crate::agent::policy::BrowserAction;
use url::Url;

/// Navigation dispatch is not completion: require the requested URL and
/// actual document evidence (text or meaningful title) from a later WebView snapshot.
/// Google can add presentation/analytics parameters to a search URL without
/// changing the requested public query. Require the same Google search path and
/// decoded q value, a readable real page, and no challenge/error page. This
/// narrows the special case to the exact user-requested read-only search.
pub fn check_google_query_navigation(requested: &str, after: &DomSnapshot) -> Result<(), String> {
    let wanted = url::Url::parse(requested).map_err(|_| "Invalid Google search URL")?;
    let actual =
        url::Url::parse(&after.origin).map_err(|_| "Google search destination not loaded")?;
    if wanted.scheme() != "https"
        || actual.scheme() != "https"
        || wanted.host_str() != Some("www.google.com")
        || !matches!(actual.host_str(), Some("www.google.com" | "google.com"))
        || wanted.path() != "/search"
        || actual.path() != "/search"
        || !wanted
            .query_pairs()
            .any(|(k, v)| k == "q" && !v.trim().is_empty())
    {
        return Err("Navigation is not a public Google search".into());
    }
    let q = wanted
        .query_pairs()
        .find(|(k, _)| k == "q")
        .map(|(_, v)| v.into_owned());
    let actual_q = actual
        .query_pairs()
        .filter(|(k, _)| k == "q")
        .map(|(_, v)| v.into_owned())
        .collect::<Vec<_>>();
    if actual_q.len() != 1 || q.as_deref() != actual_q.first().map(String::as_str) {
        return Err("The observed Google results query differs from the user's request".into());
    }
    if crate::agent::search_discovery::human_verification(
        &after.origin,
        &after.title,
        &after.text_excerpt,
    ) || crate::agent::deliberation::error_page(after)
    {
        return Err("Google results are blocked by a challenge or an error page".into());
    }
    if after.title.trim().chars().count() < 4 && after.text_excerpt.trim().chars().count() < 30 {
        return Err("Google results are not yet readable".into());
    }
    Ok(())
}

/// YouTube may append display/tracking parameters to public search results.
/// Require the exact delegated term, public host and readable native page.
pub fn check_youtube_music_search_navigation(
    requested: &str,
    after: &DomSnapshot,
) -> Result<(), String> {
    let want = Url::parse(requested).map_err(|_| "Invalid delegated YouTube search URL")?;
    let actual = Url::parse(&after.origin).map_err(|_| "YouTube search destination not loaded")?;
    if want.scheme() != "https"
        || actual.scheme() != "https"
        || want.host_str() != Some("www.youtube.com")
        || actual.host_str() != Some("www.youtube.com")
        || want.path() != "/results"
        || actual.path() != "/results"
    {
        return Err("Opened page is not a public YouTube results page".into());
    }
    let query = want
        .query_pairs()
        .find(|(k, _)| k == "search_query")
        .map(|(_, v)| v.into_owned())
        .filter(|q| !q.trim().is_empty())
        .ok_or("Missing delegated music query")?;
    let actual_terms: Vec<_> = actual
        .query_pairs()
        .filter(|(k, _)| k == "search_query")
        .map(|(_, v)| v.into_owned())
        .collect();
    if actual_terms != vec![query] {
        return Err("YouTube displayed different results than the delegated query".into());
    }
    let title = after.title.to_ascii_lowercase();
    let excerpt = after.text_excerpt.to_ascii_lowercase();
    let challenged = [
        "verify you're human",
        "verify you are human",
        "are you a robot",
        "unusual traffic",
        "captcha",
        "checking your browser",
        "sign in to confirm",
    ];
    if crate::agent::deliberation::error_page(after)
        || crate::agent::search_discovery::human_verification(
            &after.origin,
            &after.title,
            &after.text_excerpt,
        )
        || challenged
            .iter()
            .any(|s| title.contains(s) || excerpt.starts_with(s))
        || excerpt.starts_with("please complete this verification challenge")
        || (after.title.trim().chars().count() < 4
            && after.text_excerpt.trim().chars().count() < 30)
    {
        return Err("YouTube results are unavailable, blocked or unreadable".into());
    }
    Ok(())
}

/// A clicked, observed YouTube watch link may gain benign URL parameters.
/// Verify the same exact video ID and readable native watch document; this
/// is *not* proof of playing audio (the media clock verifies that separately).
pub fn check_youtube_observed_watch_navigation(
    requested: &str,
    after: &DomSnapshot,
) -> Result<(), String> {
    let want = Url::parse(requested).map_err(|_| "Malformed observed YouTube video link")?;
    let actual = Url::parse(&after.origin).map_err(|_| "YouTube watch destination not loaded")?;
    if want.scheme() != "https"
        || actual.scheme() != "https"
        || want.host_str() != Some("www.youtube.com")
        || actual.host_str() != Some("www.youtube.com")
        || want.path() != "/watch"
        || actual.path() != "/watch"
    {
        return Err("Observed destination is not a public YouTube watch page".into());
    }
    let requested_ids: Vec<_> = want
        .query_pairs()
        .filter(|(k, _)| k == "v")
        .map(|(_, v)| v.into_owned())
        .collect();
    let observed_ids: Vec<_> = actual
        .query_pairs()
        .filter(|(k, _)| k == "v")
        .map(|(_, v)| v.into_owned())
        .collect();
    if requested_ids.len() != 1 || requested_ids[0].is_empty() || observed_ids != requested_ids {
        return Err("Opened a different YouTube video than the clicked link".into());
    }
    if crate::agent::deliberation::error_page(after)
        || crate::agent::search_discovery::human_verification(
            &after.origin,
            &after.title,
            &after.text_excerpt,
        )
        || after.title.trim().chars().count() < 4
    {
        return Err("YouTube watch page has not loaded a readable title".into());
    }
    Ok(())
}

pub fn check_navigation_result(requested: &str, after: &DomSnapshot) -> Result<(), String> {
    let target = web_url(requested).ok_or("Invalid navigation target")?;
    let actual = web_url(&after.origin).ok_or("Destination has not loaded")?;
    // Many public homepages canonicalize a bare host to its www subdomain.
    // Accept only that exact www/no-www alias with the same scheme, port,
    // path and query. Do not accept unrelated redirects or lookalike domains.
    fn normalize_www(host: &str) -> &str {
        host.strip_prefix("www.").unwrap_or(host)
    }
    let same_origin = target.scheme() == actual.scheme()
        && target.port_or_known_default() == actual.port_or_known_default()
        && target
            .host_str()
            .zip(actual.host_str())
            .is_some_and(|(wanted, got)| normalize_www(wanted) == normalize_www(got));
    if !same_origin
        || target.path().trim_end_matches('/') != actual.path().trim_end_matches('/')
        || target.query() != actual.query()
    {
        return Err(format!(
            "Opened {actual}, not the requested destination {target}"
        ));
    }
    if crate::agent::deliberation::error_page(after) {
        return Err("Destination displayed an error or access restriction".into());
    }
    let title = after.title.trim().to_lowercase();
    let text = after.text_excerpt.trim().to_lowercase();
    // A real native DOM title also proves that a document was observed, even
    // when a JS-heavy home page initially has no body text.
    let browser_error = [
        "site can't be reached",
        "site can’t be reached",
        "this page isn't working",
        "privacy error",
        "err_connection",
        "dns_probe_finished",
        "page not found",
        "404 not found",
    ];
    if browser_error
        .iter()
        .any(|bad| title.contains(bad) || text.contains(bad))
    {
        return Err("Destination displayed a browser/network error page".into());
    }
    let meaningful_title = title.chars().count() >= 4
        && title != "new tab"
        && title != "loading..."
        && title != "about:blank";
    if after.text_excerpt.trim().chars().count() < 12 && !meaningful_title {
        return Err("Destination has neither readable text nor a loaded document title".into());
    }
    Ok(())
}

/// A deliberately narrow, site-independent result-title request:
/// "search for X and open ... report its page title". No broad search or
/// research task can take this deterministic completion path.
pub fn requested_named_result_title(goal: &str) -> Option<String> {
    let lowered = goal.to_lowercase();
    if !title_only_goal(&lowered) {
        return None;
    }
    let begin = lowered.find("search for ")? + "search for ".len();
    let rest = goal.get(begin..)?;
    let end = rest.to_lowercase().find(" and open")?;
    let subject = rest.get(..end)?.trim();
    let subject = ["the word ", "the planet ", "the term ", "the article "]
        .iter()
        .find_map(|prefix| {
            subject
                .get(..prefix.len())
                .filter(|s| s.eq_ignore_ascii_case(prefix))
                .and_then(|_| subject.get(prefix.len()..))
        })
        .unwrap_or(subject);
    if !(3..=100).contains(&subject.chars().count()) || !subject.chars().any(char::is_alphanumeric)
    {
        return None;
    }
    Some(subject.to_string())
}

/// A machine-observed URL, page title, and a matching saved WebView snapshot
/// prove only that a named page was opened and its title was read, NOT the
/// correctness of the page's claims. Callers must also require an executed
/// real browser action before using this verification path.
pub fn verify_observed_named_result_title(
    goal: &str,
    starting_origin: &str,
    after: &DomSnapshot,
    observations: &[SourceEvidence],
) -> Result<VerificationReport, String> {
    let wanted =
        requested_named_result_title(goal).ok_or("Not a narrow named-result page-title request")?;
    let url = web_url(&after.origin).ok_or("Opened page has no valid web URL")?;
    if web_url(starting_origin).is_none_or(|start| start.origin() != url.origin()) {
        return Err("Named search result must remain on the observed website".into());
    }
    if after.origin == starting_origin {
        return Err("The requested result page has not been opened".into());
    }
    let expected = normalized(&wanted);
    let title = normalized(&after.title);
    let last_path = url
        .path_segments()
        .and_then(|mut parts| parts.next_back())
        .ok_or("The destination has no named article path")?
        .replace('_', " ")
        .replace('-', " ");
    let slug = normalized(&last_path);
    if !title.starts_with(&expected)
        || !slug.contains(&expected)
        || title.contains("search results")
        || title.contains("search for")
        || after.text_excerpt.trim().chars().count() < 40
    {
        return Err("The observed title and article path do not match the requested result".into());
    }
    if !observations.iter().any(|record| {
        record.url == after.origin
            && record.title == after.title
            && !record.excerpt.trim().is_empty()
    }) {
        return Err("No independently saved live WebView evidence for the result page".into());
    }
    Ok(VerificationReport {
        status: "evidence_checked",
        summary: format!("Opened a page titled {}.", after.title.trim()),
        findings: vec![GroundedFinding {
            claim: "The named result page was opened in the browser".into(),
            url: after.origin.clone(),
            quote: format!("Observed document title: {}", after.title.trim()),
        }],
        limitations: "This verifies the observed page URL and title only; it does not fact-check webpage claims.".into(),
    })
}

/// A narrowly scoped, read-only link-and-title task such as
/// "click the Tutorial link ... report the page title". Do not use this for
/// forms, purchases, arbitrary navigation, or tasks without a named link.
// A leading site description is context, not an action verb. Keep all
// other restrictions on the original goal, including consequential actions.
pub(crate) fn title_task_action_text(g: &str) -> &str {
    g.strip_prefix("on this ")
        .and_then(|v| v.split_once(" page, "))
        .filter(|(site, task)| {
            !site.is_empty()
                && site
                    .chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '_' | '-'))
                && (task.starts_with("click ")
                    || task.starts_with("search for ")
                    || task.starts_with("open "))
        })
        .map(|(_, task)| task)
        .unwrap_or(g)
}
fn title_only_goal(lower: &str) -> bool {
    let g = lower.trim().trim_end_matches(['.', '!', '?']).trim();
    let g = g
        .strip_suffix(". do not navigate to unrelated pages")
        .unwrap_or(g);
    [
        "report its page title",
        "report the page title",
        "report page title",
        "report its title",
        "report the title",
    ]
    .iter()
    .any(|s| g.ends_with(s))
        && ![
            "meaning",
            "explain",
            "summarize",
            "compare",
            "extract",
            "purchase",
            "buy ",
            "submit",
            "pay ",
            "download",
            "publish",
            "register",
            "send ",
        ]
        .iter()
        .any(|s| g.contains(s))
        && !crate::agent::browser_skills::phrase(title_task_action_text(g), "book")
}
pub fn requested_named_link_title(goal: &str) -> Option<String> {
    let lower = goal.to_ascii_lowercase();
    if !title_only_goal(&lower) {
        return None;
    }
    // Narrow generic reference discovery: the requested document category
    // must occur in the user goal, and a unique live link must still match.
    if let Some(rest) = lower.strip_prefix("find the ") {
        if let Some((description, tail)) = rest.split_once(" on this ") {
            let ending = tail.trim_end_matches(['.', '!', '?']).trim();
            if [
                "open it and report its page title",
                "open it and report the page title",
                "open it and report its title",
                "open it and report the title",
            ]
            .iter()
            .any(|phrase| ending.ends_with(phrase))
            {
                let kind = description.split(" for ").next()?.trim();
                let kind = kind
                    .strip_prefix("introductory ")
                    .or_else(|| kind.strip_prefix("beginner "))
                    .unwrap_or(kind);
                if matches!(
                    kind,
                    "tutorial" | "guide" | "manual" | "reference" | "documentation"
                ) && tail
                    .split('.')
                    .next()
                    .is_some_and(|v| v.ends_with("website") || v.ends_with("page"))
                {
                    return Some(kind.to_string());
                }
            }
        }
    }
    let (start, via_visible) = if let Some(i) = lower.find("click the ") {
        (i + "click the ".len(), false)
    } else if let Some(i) = lower.find("click ") {
        (i + "click ".len(), false)
    } else if let Some(i) = lower.find("open the ") {
        (i + "open the ".len(), true)
    } else {
        return None;
    };
    let suffix = goal.get(start..)?;
    let end = if via_visible {
        suffix
            .to_ascii_lowercase()
            .find(" using its visible link")?
    } else {
        suffix.to_ascii_lowercase().find(" link")?
    };
    let label = suffix.get(..end)?.trim();
    if !(3..=64).contains(&label.chars().count())
        || !label
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == ' ' || c == '-')
        || label.split_whitespace().count() > 7
    {
        return None;
    }
    Some(label.to_string())
}

/// Verify a *real* previously clicked link opened a matching readable page.
/// The caller separately requires a successful observed non-submit click.
/// A matching URL/title alone cannot authorize browser actions.
pub fn verify_observed_named_link_title(
    goal: &str,
    starting_origin: &str,
    after: &DomSnapshot,
    observations: &[SourceEvidence],
) -> Result<VerificationReport, String> {
    let label = requested_named_link_title(goal).ok_or("Not a named-link page-title request")?;
    let url = web_url(&after.origin).ok_or("The destination is not a web page")?;
    if web_url(starting_origin).is_none_or(|start| start.origin() != url.origin()) {
        return Err("Named link destination changed origin".into());
    }
    if starting_origin == after.origin {
        return Err("The requested link did not open a new page".into());
    }
    let expected = normalized(&label);
    let title = normalized(&after.title);
    let path = normalized(&url.path().replace(['-', '_', '/'], " "));
    if !title.contains(&expected)
        || !path.contains(&expected)
        || after.text_excerpt.trim().chars().count() < 40
        || title.contains("search results")
        || title.contains("not found")
    {
        return Err("Destination title and path do not match the clicked link".into());
    }
    if !observations.iter().any(|item| {
        item.url == after.origin && item.title == after.title && !item.excerpt.trim().is_empty()
    }) {
        return Err("Missing fresh recorded WebView evidence for the opened link".into());
    }
    Ok(VerificationReport {
        status: "evidence_checked",
        summary: format!("Opened a page titled {}.", after.title.trim()),
        findings: vec![GroundedFinding {
            claim: "The named link destination was opened".into(),
            url: after.origin.clone(),
            quote: format!("Observed document title: {}", after.title.trim()),
        }],
        limitations:
            "This confirms the observed destination URL and title, not the truth of page claims."
                .into(),
    })
}

/// For explicitly requested named-article searches, a search control can
/// navigate without producing a form-submission confirmation message.
/// This is a *navigation* postcondition and never permits claiming a purchase,
/// registration, application, or other consequential form was submitted.
pub fn check_named_search_transition(
    goal: &str,
    before: &DomSnapshot,
    after: &DomSnapshot,
) -> Result<(), String> {
    let subject = requested_named_result_title(goal)
        .ok_or("The user did not request a narrow named-result page title search")?;
    let from = web_url(&before.origin).ok_or("The search source was not a web page")?;
    let to = web_url(&after.origin).ok_or("No observed destination URL")?;
    if from.scheme() != to.scheme()
        || from.host_str() != to.host_str()
        || from.port_or_known_default() != to.port_or_known_default()
        || from.path() == to.path() && from.query() == to.query()
    {
        return Err("The search did not navigate to a new page on the observed site".into());
    }
    check_navigation_result(to.as_str(), after)?;
    if after.text_excerpt.trim().chars().count() < 40 {
        return Err("Search destination has insufficient readable page evidence".into());
    }
    let needle = normalized(&subject);
    let displayed = normalized(&format!("{} {}", after.title, after.text_excerpt));
    let location = normalized(&format!(
        "{} {}",
        to.path().replace('_', " ").replace('-', " "),
        to.query_pairs()
            .map(|(_, v)| v.into_owned())
            .collect::<Vec<_>>()
            .join(" ")
    ));
    if !displayed.contains(&needle) && !location.contains(&needle) {
        return Err("The observed destination does not show the requested search subject".into());
    }
    Ok(())
}

/// A deterministic verifier is more reliable than an LLM quote-generation pass
/// for the narrow task of opening an explicitly named website.
/// Validate the article requested by the user using a fresh, matching
/// native WebView snapshot and the independent saved source observation.
/// A successful navigation dispatch alone does not prove the article exists.
pub fn verify_wikipedia_article(
    goal: &str,
    after: &DomSnapshot,
    sources: &[SourceEvidence],
) -> Result<VerificationReport, String> {
    let target = crate::agent::policy::requested_wikipedia_article_url(goal)
        .ok_or("No explicit Wikipedia article request")?;
    check_navigation_result(target.as_str(), after)?;
    let subject = target
        .path_segments()
        .and_then(|mut path| path.next_back())
        .ok_or("Missing Wikipedia article slug")?
        .replace('_', " ");
    let title = after.title.trim();
    let title_lower = title.to_ascii_lowercase();
    let expected = subject.to_ascii_lowercase();
    if !title_lower.starts_with(&expected)
        || !title_lower.contains("wikipedia")
        || !title_lower.get(expected.len()..).is_some_and(|rest| {
            rest.starts_with(" - ") || rest.starts_with(" — ") || rest.starts_with(" – ")
        })
        || after.text_excerpt.trim().chars().count() < 80
    {
        return Err("Live Wikipedia page title and article content were not verified".into());
    }
    if !sources.iter().any(|s| {
        s.url == after.origin && s.title == after.title && s.excerpt.trim().chars().count() >= 80
    }) {
        return Err("No independent saved live Wikipedia article observation".into());
    }
    Ok(VerificationReport{
        status:"evidence_checked",
        summary:format!("Wikipedia article title: {title}. Source URL: {}",after.origin),
        findings:vec![GroundedFinding{
            claim:format!("The requested {subject} article was opened on Wikipedia"),
            url:after.origin.clone(),
            quote:format!("Observed document title: {title}")
        }],
        limitations:"Confirmed the native article URL, document title and readable page; not an independent fact-check of article contents.".into()
    })
}

pub fn verify_direct_navigation(
    requested: &str,
    after: &DomSnapshot,
) -> Result<VerificationReport, String> {
    check_navigation_result(requested, after)?;
    let url = web_url(&after.origin).ok_or("Invalid observed destination")?;
    let quote = if after.text_excerpt.trim().chars().count() >= 12 {
        after.text_excerpt.trim().chars().take(140).collect()
    } else {
        format!(
            "Observed document title: {}",
            after.title.trim().chars().take(100).collect::<String>()
        )
    };
    Ok(VerificationReport {
        status: "evidence_checked",
        summary: format!("Verified: opened {} in the browser.", url.origin().ascii_serialization()),
        findings: vec![GroundedFinding {
            claim: "The requested website loaded in the native browser".into(),
            url: url.to_string(),
            quote,
        }],
        limitations: "Verification confirms the observed destination and document evidence, not the accuracy of external website content.".into(),
    })
}

/// A simple "search YouTube and open the first video" task can be verified
/// deterministically from two independent native page observations. This
/// verifies site navigation, not the contents or factual claims of the video.
pub fn verify_observed_youtube_first_result(
    goal: &str,
    after: &DomSnapshot,
    observed: &[SourceEvidence],
) -> Result<VerificationReport, String> {
    let normalized_goal = goal.trim().to_ascii_lowercase();
    let requested_query = normalized_goal
        .strip_prefix("search youtube for ")
        .and_then(|tail| tail.split_once(" and open the first video result"))
        .map(|(query, _)| query.trim())
        .filter(|query| query.chars().count() >= 3 && query.chars().count() <= 120)
        .ok_or("Not a supported explicit YouTube first-result task")?;

    let watch_url = web_url(&after.origin).ok_or("No observed YouTube video page")?;
    if watch_url.scheme() != "https"
        || watch_url.host_str() != Some("www.youtube.com")
        || watch_url.path() != "/watch"
        || !watch_url
            .query_pairs()
            .any(|(key, value)| key == "v" && !value.is_empty())
    {
        return Err("Observed destination is not a YouTube watch page".into());
    }
    check_navigation_result(after.origin.as_str(), after)?;
    if after.text_excerpt.trim().chars().count() < 40 {
        return Err("Observed video page has insufficient readable evidence".into());
    }

    let watched = observed
        .iter()
        .find(|record| {
            web_url(&record.url).as_ref() == Some(&watch_url)
                && record.excerpt.trim().chars().count() >= 40
        })
        .ok_or("No independent native video-page evidence was recorded")?;

    let searched = observed
        .iter()
        .find(|record| {
            let Some(url) = web_url(&record.url) else {
                return false;
            };
            url.scheme() == "https"
                && url.host_str() == Some("www.youtube.com")
                && url.path() == "/results"
                && url.query_pairs().any(|(key, value)| {
                    key == "search_query"
                        && normalized(value.as_ref()) == normalized(requested_query)
                })
                && record.excerpt.trim().chars().count() >= 30
        })
        .ok_or("No matching YouTube search-results page was observed")?;

    let title = after.title.trim().chars().take(120).collect::<String>();
    let watched_quote = watched.excerpt.trim().chars().take(140).collect::<String>();
    let searched_quote = searched
        .excerpt
        .trim()
        .chars()
        .take(140)
        .collect::<String>();
    Ok(VerificationReport {
        status: "evidence_checked",
        summary: format!(
            "Verified: searched YouTube for '{}' and opened a video watch page ({}).",
            requested_query, title
        ),
        findings: vec![
            GroundedFinding {
                claim: "The requested search results page was observed in the browser".into(),
                url: searched.url.clone(),
                quote: searched_quote,
            },
            GroundedFinding {
                claim: "A YouTube watch page was observed after the search".into(),
                url: watched.url.clone(),
                quote: watched_quote,
            },
        ],
        limitations: "This verifies observed page navigation and text only. It does not verify video accuracy or independently establish ranking beyond the selected on-page link.".into(),
    })
}

/// A submit click acknowledgment is not proof of a received submission.
pub fn check_submission_result(before: &DomSnapshot, after: &DomSnapshot) -> Result<(), String> {
    if before.origin == after.origin
        && normalized(&before.text_excerpt) == normalized(&after.text_excerpt)
    {
        return Err("Submit was clicked, but no page change was observed".into());
    }
    let text = normalized(&after.text_excerpt);
    let earlier_text = normalized(&before.text_excerpt);
    let confirmations = [
        "successfully submitted",
        "submission received",
        "form submitted",
        "application received",
        "application submitted",
        "thank you for submitting",
        "registration complete",
        "order confirmed",
        "confirmation number",
        "feedback sent",
        "feedback received",
        "message sent successfully",
        "changes saved successfully",
        "settings updated successfully",
    ];
    if !confirmations
        .iter()
        .any(|term| text.contains(term) && !earlier_text.contains(term))
    {
        return Err("Page changed, but no visible submission confirmation was found".into());
    }
    Ok(())
}
pub fn requires_post_action_check(action: &BrowserAction) -> bool {
    matches!(
        action,
        BrowserAction::Navigate { .. }
            | BrowserAction::Click {
                is_submit: true,
                ..
            }
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn action_dispatch_does_not_automatically_count_as_completion() {
        assert!(requires_post_action_check(&BrowserAction::Navigate {
            url: "https://example.org".into()
        }));
        assert!(requires_post_action_check(&BrowserAction::Click {
            node_id: "submit".into(),
            element_label: "Submit".into(),
            is_submit: true
        }));
        assert!(!requires_post_action_check(&BrowserAction::TypeText {
            node_id: "input".into(),
            text: "text".into(),
            is_sensitive: false
        }));
    }
    #[test]
    fn redirect_to_unrelated_site_fails_postcondition() {
        let after = DomSnapshot {
            structure: Default::default(),
            origin: "https://unrelated.example/".into(),
            title: "Unrelated page".into(),
            text_excerpt: "A loaded page with content".into(),
            interactive_nodes: vec![],
        };
        assert!(check_navigation_result("https://expected.example/", &after).is_err());
    }
}
