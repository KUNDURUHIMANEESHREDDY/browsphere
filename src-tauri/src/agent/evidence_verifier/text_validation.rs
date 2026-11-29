//! Pure text and URL validation primitives for source evidence.
use std::collections::HashSet;
use url::Url;

pub(super) fn normalized(input: &str) -> String {
    input
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
pub(super) fn terms(input: &str) -> HashSet<String> {
    input
        .split(|ch: char| !ch.is_alphanumeric())
        .map(str::to_lowercase)
        .filter(|s| s.chars().count() >= 4)
        .collect()
}
pub(super) fn numbers(input: &str) -> HashSet<String> {
    input
        .split(|ch: char| !ch.is_ascii_digit() && ch != '.' && ch != '%')
        .map(|s| s.trim_matches(|ch: char| ch == '.' || ch == '%'))
        .filter(|s| s.chars().any(|c| c.is_ascii_digit()))
        .map(str::to_owned)
        .collect()
}
/// Minimal suffix folding so "supports"/"support" and "included"/"includes"
/// compare as the same content word. Only used for polarity agreement.
pub(super) fn stem(word: &str) -> String {
    for suffix in ["ing", "ed", "es", "s"] {
        if word.len() > suffix.len() + 3 && word.ends_with(suffix) {
            return word[..word.len() - suffix.len()].to_string();
        }
    }
    word.to_string()
}
pub(super) fn words(input: &str) -> Vec<String> {
    input
        .replace(['\'', '\u{2019}'], "")
        .split(|ch: char| !ch.is_alphanumeric())
        .map(str::to_lowercase)
        .filter(|w| !w.is_empty())
        .collect()
}
/// Content words that a negation cue actually governs. A cue applies to the
/// next content word, skipping auxiliaries and adverbs, so "does not support"
/// marks `support` but an unrelated "does not include a charger" elsewhere in
/// the passage marks only `include`.
pub(super) fn negated_terms(input: &str) -> HashSet<String> {
    const CUES: [&str; 18] = [
        "not", "no", "never", "none", "cannot", "nor", "without", "doesnt", "dont", "didnt",
        "isnt", "arent", "cant", "wont", "couldnt", "shouldnt", "wouldnt", "unable",
    ];
    const SKIP: [&str; 24] = [
        "be", "is", "are", "was", "were", "has", "have", "had", "do", "does", "did", "can",
        "could", "will", "would", "should", "may", "might", "must", "the", "a", "an", "any",
        "also",
    ];
    let words = words(input);
    let mut out = HashSet::new();
    for (i, word) in words.iter().enumerate() {
        if !CUES.contains(&word.as_str()) {
            continue;
        }
        if let Some(next) = words
            .iter()
            .skip(i + 1)
            .take(4)
            .find(|w| !SKIP.contains(&w.as_str()))
        {
            out.insert(stem(next));
        }
    }
    out
}
/// A claim may not assert what its quote negates, or negate what its quote
/// asserts. Only shared content words are compared, so a correct claim is not
/// invalidated by a caveat about something else in the same passage.
pub(super) fn polarity_conflict(claim: &str, quote: &str) -> Option<String> {
    let claimed_terms: HashSet<String> = terms(claim).into_iter().map(|w| stem(&w)).collect();
    let quoted_terms: HashSet<String> = terms(quote).into_iter().map(|w| stem(&w)).collect();
    let shared: HashSet<String> = claimed_terms.intersection(&quoted_terms).cloned().collect();
    let claimed = negated_terms(claim);
    let quoted = negated_terms(quote);
    shared
        .into_iter()
        .find(|term| claimed.contains(term) != quoted.contains(term))
}
pub(super) fn web_url(raw: &str) -> Option<Url> {
    let url = Url::parse(raw).ok()?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    Some(url)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mismatched_negation_is_not_grounded() {
        assert!(polarity_conflict(
            "This service does not support exports",
            "This service supports exports"
        )
        .is_some());
        assert!(polarity_conflict(
            "This service supports exports",
            "This service supports exports"
        )
        .is_none());
    }
    #[test]
    fn source_url_rejects_credentials_and_non_web_protocols() {
        assert!(web_url("https://example.org/docs").is_some());
        assert!(web_url("file:///etc/passwd").is_none());
        assert!(web_url("https://user:secret@example.org/").is_none());
    }
}
