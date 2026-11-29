//! Destination resolution for an observed public search-result link.
//!
//! Public result pages wrap destinations in a redirector (Bing's `/ck/a?...&u=a1<base64url>`,
//! `target=_blank`). The native popup policy denies new windows, so a wrapped
//! result could not be opened at all in the recorded 28 November trial.
//!
//! Decision (recorded, not yet wired into navigation): resolve exactly one
//! allow-listed hop inside the allow-listed host, and never decode arbitrary
//! redirect parameters. Resolution is a *destination candidate*; it does not
//! permit a popup, does not authorize a navigation, and does not verify a fact.
//! Every input that is not a recognisable single-hop wrapper stays refused.
use url::Url;

pub enum Resolution {
    /// The wrapper's observed destination. Still subject to navigation policy.
    Destination(String),
    Refused(&'static str),
}

/// Hosts whose result redirector is the single allow-listed hop.
const RESULT_HOSTS: [&str; 2] = ["www.bing.com", "bing.com"];
/// The only redirector path this resolver understands.
const RESULT_PATH: &str = "/ck/a";
const HTTPS_MARKER: &str = "a1";

/// Resolve one allow-listed hop. Anything unrecognised stays refused; the
/// caller still applies navigation policy to the returned candidate.
pub fn resolve_observed_result(href: &str) -> Resolution {
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use base64::Engine;
    let Ok(url) = Url::parse(href) else {
        return Resolution::Refused("unparseable result link");
    };
    if url.scheme() != "https" {
        return Resolution::Refused("result wrapper must be https");
    }
    if !url
        .host_str()
        .is_some_and(|host| RESULT_HOSTS.contains(&host))
    {
        return Resolution::Refused("result wrapper is not on the allow-listed host");
    }
    if url.path() != RESULT_PATH {
        return Resolution::Refused("only the allow-listed single-hop result path is resolved");
    }
    let mut values = url
        .query_pairs()
        .filter(|(key, _)| key == "u")
        .map(|(_, value)| value.to_string());
    let Some(value) = values.next() else {
        return Resolution::Refused("no destination parameter");
    };
    if values.next().is_some() {
        return Resolution::Refused("ambiguous destination parameters");
    }
    let Some(encoded) = value.strip_prefix(HTTPS_MARKER) else {
        return Resolution::Refused("unsupported destination marker");
    };
    let Ok(bytes) = URL_SAFE_NO_PAD.decode(encoded) else {
        return Resolution::Refused("undecodable destination");
    };
    let Ok(destination) = String::from_utf8(bytes) else {
        return Resolution::Refused("destination is not UTF-8");
    };
    let Ok(destination) = Url::parse(&destination) else {
        return Resolution::Refused("destination is not an absolute URL");
    };
    if destination.scheme() != "https" {
        return Resolution::Refused("destination must be https");
    }
    if !destination.username().is_empty() || destination.password().is_some() {
        return Resolution::Refused("destination must not carry credentials");
    }
    let Some(host) = destination.host_str() else {
        return Resolution::Refused("destination has no host");
    };
    if RESULT_HOSTS.contains(&host) || destination.path().starts_with("/ck/") {
        return Resolution::Refused("destination is another redirect hop");
    }
    Resolution::Destination(destination.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use base64::Engine;

    const DOCS: &str = "https://docs.python.org/3/tutorial/datastructures.html";

    /// A real-shaped Bing result wrapper: `/ck/a` with an opaque blob plus the
    /// `u=a1<base64url>` destination parameter.
    fn wrapper(destination: &str) -> String {
        format!(
            "https://www.bing.com/ck/a?!&&p=9f0d1e2c&u=a1{}&ntb=1",
            URL_SAFE_NO_PAD.encode(destination)
        )
    }

    fn resolved(href: &str) -> Option<String> {
        match resolve_observed_result(href) {
            Resolution::Destination(url) => Some(url),
            Resolution::Refused(_) => None,
        }
    }

    /// The destination of an allow-listed single-hop wrapper is recovered
    /// exactly, without changing the document URL or inventing a path.
    #[test]
    fn allowlisted_single_hop_wrapper_resolves_to_its_observed_destination() {
        assert_eq!(resolved(&wrapper(DOCS)).as_deref(), Some(DOCS));
    }

    /// A wrapper on any other host is not ours to decode.
    #[test]
    fn wrapper_on_another_host_stays_refused() {
        let href = wrapper(DOCS).replace("www.bing.com", "tracker.example");
        assert!(resolved(&href).is_none());
    }

    /// Only Bing's `/ck/a` result redirector is allow-listed; other paths on
    /// the same host are refused.
    #[test]
    fn other_redirect_paths_on_the_allowlisted_host_stay_refused() {
        let href = wrapper(DOCS).replace("/ck/a", "/ck/other");
        assert!(resolved(&href).is_none());
    }

    /// The `a1` marker means https. An `a0` (http) payload must not be decoded
    /// into an insecure destination.
    #[test]
    fn insecure_destination_marker_stays_refused() {
        let encoded = URL_SAFE_NO_PAD.encode(DOCS.replace("https://", "http://"));
        let href = format!("https://www.bing.com/ck/a?!&&u=a0{encoded}&ntb=1");
        assert!(resolved(&href).is_none());
    }

    /// A destination carrying credentials is refused even when the marker says
    /// https, because the resolved URL would be navigated verbatim.
    #[test]
    fn destination_with_credentials_stays_refused() {
        let href = wrapper("https://user:secret@docs.python.org/3/");
        assert!(resolved(&href).is_none());
    }

    /// A second wrapper inside the destination would be a second hop.
    #[test]
    fn nested_wrapper_is_a_second_hop_and_stays_refused() {
        let inner = wrapper(DOCS);
        assert!(resolved(&wrapper(&inner)).is_none());
    }

    /// A missing or duplicated `u` parameter is ambiguous, so it is refused
    /// rather than guessed.
    #[test]
    fn missing_or_duplicated_destination_parameter_stays_refused() {
        assert!(resolved("https://www.bing.com/ck/a?!&&p=9f0d1e2c&ntb=1").is_none());
        let encoded = URL_SAFE_NO_PAD.encode(DOCS);
        let href = format!("https://www.bing.com/ck/a?!&&u=a1{encoded}&u=a1{encoded}&ntb=1");
        assert!(resolved(&href).is_none());
    }

    /// Bytes that are not a decodable https URL are refused, never repaired.
    #[test]
    fn undecodable_or_non_https_destination_stays_refused() {
        assert!(resolved("https://www.bing.com/ck/a?!&&u=a1!!!!&ntb=1").is_none());
        let encoded = URL_SAFE_NO_PAD.encode("ftp://docs.python.org/3/");
        assert!(resolved(&format!("https://www.bing.com/ck/a?!&&u=a1{encoded}&ntb=1")).is_none());
    }

    /// Resolution carries no popup authority: a `target=_blank` result is still
    /// only a destination candidate, never a permission to open a new window.
    #[test]
    fn resolution_does_not_grant_popup_permission() {
        // The API takes the href alone, so window behaviour cannot be inferred
        // from it; the popup denial in the native window handler is untouched.
        assert_eq!(resolved(&wrapper(DOCS)).as_deref(), Some(DOCS));
        assert!(resolved(&wrapper(DOCS).replace("www.bing.com", "evil.example")).is_none());
    }
}
