//! Lossless provider-output decoding for Lucia's single, native action contract.
//! Recognizes envelopes, not permissions: only schema/alias/policy/verifier may
//! authorize actions. Never repair malformed JSON into state-changing commands.
use serde_json::{json, Value};

const MAX_OUTPUT_BYTES: usize = 12_000;
const MAX_DEPTH: u8 = 6;
const FENCE: &str = "\u{60}\u{60}\u{60}";

fn parse_text(raw: &str, depth: u8) -> Option<Value> {
    if raw.len() > MAX_OUTPUT_BYTES || depth > MAX_DEPTH {
        return None;
    }
    let mut text = raw.trim();
    if let Some(rest) = text.strip_prefix("<think>") {
        let (_, after) = rest.split_once("</think>")?;
        text = after.trim();
    }
    if let Some(fence) = text.strip_prefix(FENCE) {
        let (language, body) = fence.split_once('\n')?;
        if !language.trim().is_empty() && language.trim() != "json" {
            return None;
        }
        text = body.trim_end().strip_suffix(FENCE)?.trim();
    }
    normalize(serde_json::from_str(text).ok()?, depth + 1)
}

fn normalise_explicit_type(action: &mut Value) -> Option<()> {
    let fields = action.as_object_mut()?;
    let mut kind = fields.get("type").and_then(Value::as_str);
    for alternate in ["kind", "action_type"] {
        if let Some(other) = fields.get(alternate) {
            let other = other.as_str()?;
            if kind.is_some_and(|current| current != other) {
                return None;
            }
            kind = Some(other);
        }
    }
    let kind = kind?.to_owned();
    fields.insert("type".into(), json!(kind));
    Some(())
}

fn one_tool_call(call: &Value, depth: u8) -> Option<Value> {
    let (name, args) = if let Some(function) = call.get("function") {
        (function.get("name")?.as_str()?, function.get("arguments")?)
    } else if let Some(tool) = call.get("toolUse") {
        (tool.get("name")?.as_str()?, tool.get("input")?)
    } else {
        (call.get("name")?.as_str()?, call.get("arguments")?)
    };
    if !matches!(
        name,
        "browser_action" | "propose_browser_action" | "lucia_browser_action"
    ) {
        return None;
    }
    match args {
        Value::String(s) => parse_text(s, depth + 1),
        Value::Object(_) => normalize(args.clone(), depth + 1),
        _ => None,
    }
}

fn message(value: &Value, depth: u8) -> Option<Value> {
    let calls = value.get("tool_calls").and_then(Value::as_array);
    let old_call = value.get("function_call");
    let content = value.get("content");
    let has_content = content.is_some_and(|v| match v {
        Value::String(s) => !s.trim().is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Null => false,
        _ => true,
    });
    if calls.is_some() || old_call.is_some() {
        if has_content || (calls.is_some() && old_call.is_some()) {
            return None;
        }
        return if let Some(calls) = calls {
            (calls.len() == 1)
                .then(|| &calls[0])
                .and_then(|c| one_tool_call(c, depth + 1))
        } else {
            one_tool_call(old_call?, depth + 1)
        };
    }
    match content? {
        Value::String(s) => parse_text(s, depth + 1),
        Value::Array(parts) if parts.len() == 1 => {
            let part = &parts[0];
            if let Some(tool) = part.get("toolUse") {
                one_tool_call(&json!({"toolUse": tool}), depth + 1)
            } else if part.get("type").and_then(Value::as_str) == Some("text")
                || part.get("text").is_some()
            {
                parse_text(part.get("text")?.as_str()?, depth + 1)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn normalize(mut v: Value, depth: u8) -> Option<Value> {
    if depth > MAX_DEPTH {
        return None;
    }
    if let Value::String(s) = &v {
        return parse_text(s, depth + 1);
    }
    let object = v.as_object_mut()?;
    // Provider envelopes are mutually exclusive. Selecting the first of
    // two competing carriers would make action choice depend on key order.
    let carriers = [
        "action",
        "actions",
        "result",
        "choices",
        "output",
        "message",
        "response",
        "content",
        "tool_calls",
        "function_call",
    ];
    let count = carriers
        .iter()
        .filter(|key| object.contains_key(**key))
        .count();
    if count > 1
        || (count > 0
            && ["type", "kind", "action_type"]
                .iter()
                .any(|key| object.contains_key(*key)))
    {
        return None;
    }
    if let Some(mut action) = object.remove("action") {
        if object.contains_key("actions")
            || object.contains_key("tool_calls")
            || object.contains_key("result")
            || object.contains_key("choices")
        {
            return None;
        }
        normalise_explicit_type(&mut action)?;
        let thought = object.get("thought").and_then(Value::as_str).unwrap_or("");
        return Some(json!({"thought": thought, "action": action}));
    }
    if object.contains_key("type")
        || object.contains_key("kind")
        || object.contains_key("action_type")
    {
        normalise_explicit_type(&mut v)?;
        return Some(json!({"action": v}));
    }
    if let Some(actions) = object.get("actions").and_then(Value::as_array) {
        return (actions.len() == 1)
            .then(|| actions[0].clone())
            .and_then(|item| normalize(item, depth + 1));
    }
    if let Some(result) = object.get("result") {
        return normalize(result.clone(), depth + 1);
    }
    if let Some(choices) = object.get("choices").and_then(Value::as_array) {
        return (choices.len() == 1)
            .then(|| &choices[0])
            .and_then(|choice| choice.get("message"))
            .and_then(|m| message(m, depth + 1));
    }
    if let Some(output) = object.get("output") {
        return normalize(output.clone(), depth + 1);
    }
    if let Some(m) = object.get("message") {
        return message(m, depth + 1);
    }
    if let Some(response) = object.get("response") {
        return normalize(response.clone(), depth + 1);
    }
    if object.contains_key("tool_calls")
        || object.contains_key("function_call")
        || object.contains_key("content")
    {
        return message(&v, depth + 1);
    }
    None
}

/// One explicit action in canonical shape, or fail closed on ambiguity.
pub(super) fn canonical_action(raw: &str) -> Option<Value> {
    parse_text(raw, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equivalent_output_formats_are_canonical() {
        let action = r#"{"type":"click","node_id":"c2"}"#;
        let variants = [
            action.to_owned(),
            format!(r#"{{"action":{action}}}"#),
            format!("{FENCE}json\n{action}\n{FENCE}"),
            format!("<think>Evaluate controls</think>\n{action}"),
            format!(r#"{{"result":{{"action":{action}}}}}"#),
            format!(r#"{{"actions":[{action}]}}"#),
            format!(
                r#"{{"choices":[{{"message":{{"content":"{}"}}}}]}}"#,
                action.replace('"', "\\\"")
            ),
            format!(
                r#"{{"choices":[{{"message":{{"content":null,"tool_calls":[{{"function":{{"name":"browser_action","arguments":"{}"}}}}]}}}}]}}"#,
                action.replace('"', "\\\"")
            ),
            format!(
                r#"{{"output":{{"message":{{"content":[{{"toolUse":{{"name":"browser_action","input":{action}}}}}]}}}}}}"#
            ),
            r#"{"action":{"kind":"click","node_id":"c2"}}"#.to_owned(),
            r#"{"action":{"action_type":"click","node_id":"c2"}}"#.to_owned(),
        ];
        for variant in variants {
            let got = canonical_action(&variant).expect("expected explicit action");
            assert_eq!(got["action"]["type"], "click", "{variant}");
            assert_eq!(got["action"]["node_id"], "c2", "{variant}");
        }
    }

    #[test]
    fn ambiguity_and_untrusted_alternatives_fail_closed() {
        for raw in [
            r#"{"actions":[{"type":"click","node_id":"c1"},{"type":"click","node_id":"c2"}]}"#,
            r#"{"action":{"type":"click","node_id":"c1"},"actions":[{"type":"click","node_id":"c2"}]}"#,
            r#"{"result":{"type":"click","node_id":"c1"},"actions":[{"type":"click","node_id":"c2"}]}"#,
            r#"{"action":{"type":"click","node_id":"c1"},"response":"{\"type\":\"click\",\"node_id\":\"c2\"}"}"#,
            r#"{"action":{"type":"click","kind":"navigate","node_id":"c1"}}"#,
            r#"{"choices":[{"message":{"content":null,"tool_calls":[{"function":{"name":"exec","arguments":"{}"}}]}}]}"#,
            r#"{"choices":[{"message":{"content":"{\"type\":\"click\",\"node_id\":\"c1\"}","tool_calls":[{"function":{"name":"browser_action","arguments":"{}"}}]}}]}"#,
            r#"{"choices":[{"message":{"tool_calls":[{"function":{"name":"browser_action","arguments":"{}"}},{"function":{"name":"browser_action","arguments":"{}"}}]}}]}"#,
            "I suggest clicking c1",
            r#"{"type":"click","node_id":"c1",}"#,
            "<think>unclear",
        ] {
            assert!(canonical_action(raw).is_none(), "accepted invalid: {raw}");
        }
        assert!(canonical_action(&" ".repeat(MAX_OUTPUT_BYTES + 1)).is_none());
    }
}
