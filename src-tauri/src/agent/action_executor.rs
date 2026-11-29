use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tauri::{Emitter, Manager};
use tokio::sync::{oneshot, Mutex};
use uuid::Uuid;

use crate::agent::policy::BrowserAction;
use crate::privacy::downloads::DownloadManager;
use crate::privacy::itp::ItpEngine;
use crate::storage::sqlite_wal::BrowserDatabase;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionResult {
    pub success: bool,
    pub detail: String,
}

// WebView2 calls the native navigation callback for top-level navigation
// starts, including redirects. Keep this exact allowlist for the active
// task's lifetime, not merely until the JavaScript click returns.
type ResearchNavScopes = std::collections::HashMap<String, (Uuid, std::collections::BTreeSet<String>)>;
static RESEARCH_NAV_SCOPES: std::sync::LazyLock<std::sync::Mutex<ResearchNavScopes>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(ResearchNavScopes::new()));

pub(crate) struct ResearchNavigationGuard {
    tab: String,
    token: Uuid,
}
impl ResearchNavigationGuard {
    pub(crate) fn acquire(tab: &str, hops: std::collections::BTreeSet<String>) -> Option<Self> {
        if hops.is_empty() { return None; }
        let mut scopes = RESEARCH_NAV_SCOPES.lock().ok()?;
        if scopes.contains_key(tab) { return None; }
        let token = Uuid::new_v4();
        scopes.insert(tab.to_owned(), (token, hops));
        Some(Self { tab: tab.to_owned(), token })
    }
}
impl Drop for ResearchNavigationGuard {
    fn drop(&mut self) {
        if let Ok(mut scopes) = RESEARCH_NAV_SCOPES.lock() {
            if scopes.get(&self.tab).is_some_and(|(token, _)| *token == self.token) {
                scopes.remove(&self.tab);
            }
        }
    }
}
pub(crate) fn research_download_allowed(tab: &str) -> bool {
    RESEARCH_NAV_SCOPES.lock().is_ok_and(|scopes| !scopes.contains_key(tab))
}

pub(crate) fn research_navigation_allowed(tab: &str, url: &url::Url) -> bool {
    let Ok(scopes) = RESEARCH_NAV_SCOPES.lock() else { return false; };
    scopes.get(tab).is_none_or(|(_, hops)| hops.contains(url.as_str()))
}

fn build_click_script(request_id: Uuid, node_id: &str) -> String {
    build_click_script_at(request_id, node_id, None)
}

fn build_click_script_at(
    request_id: Uuid,
    node_id: &str,
    point: Option<&super::multimodal_perception::GroundedPoint>,
) -> String {
    let id_json = serde_json::to_string(node_id).unwrap_or_else(|_| "\"\"".to_string());
    let point_json = serde_json::to_string(&point).unwrap_or_else(|_| "null".into());
    format!(
        r#"(function() {{
  const REQUEST_ID = "{request_id}";
  const TARGET_ID = {id_json};
  const VISUAL = {point_json};

  function postResult(success, detail) {{
    // The trusted host receives this value from WebView2 ExecuteScript.
    return {{ success, detail }};
  }}

  function findByAetherId(root, id) {{
    if (!root) return null;
    const direct = root.querySelector(`[data-aether-id="${{CSS.escape(id)}}"]`);
    if (direct) return direct;
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT);
    let node = walker.nextNode();
    while (node) {{
      if (node.shadowRoot) {{
        const found = findByAetherId(node.shadowRoot, id);
        if (found) return found;
      }}
      node = walker.nextNode();
    }}
    return null;
  }}

  try {{
    const el = findByAetherId(document, TARGET_ID);
    if (!el) {{
      return postResult(false, `Element ${{TARGET_ID}} not found in DOM`);
      return;
    }}
    // A disabled control ignores .click(), which must not count as success.
    // Check immediately before dispatch because the DOM may have changed
    // since the model's last observation.
    if (!el.isConnected || el.matches(":disabled")
        || el.getAttribute("aria-disabled") === "true") {{
      return postResult(false, `Control ${{TARGET_ID}} is detached or disabled`);
    }}
    // Never dispatch an empty site-search form. Small local models may click
    // Search before filling its observed query input; avoid a blank navigation
    // while preserving ordinary search-openers (buttons without a form).
    const form = el.form || el.closest('form');
    const type = (el.getAttribute('type') || '').toLowerCase();
    const submit = (el.tagName === 'BUTTON' && (type === 'submit' || (type === '' && !!form)))
      || (el.tagName === 'INPUT' && (type === 'submit' || type === 'image'));
    if (submit && form) {{
      const searchFields = Array.from(form.querySelectorAll(
        'input[type="search"], input[role="searchbox"], input[name="search"], input[name="search_query"], input[aria-label*="Search"], input[placeholder*="Search"]'
      )).filter(field => !field.disabled && field.type !== 'hidden');
      if (searchFields.length && searchFields.every(field => !String(field.value || '').trim())) {{
        return postResult(false, 'Search form has no query; enter the requested search text first');
      }}
    }}
    const style = getComputedStyle(el);
    const bounds = el.getBoundingClientRect();
    if (style.display === "none" || style.visibility === "hidden"
        || bounds.width < 2 || bounds.height < 2) {{
      return postResult(false, `Control ${{TARGET_ID}} is not currently visible`);
    }}
    let cx, cy;
    if (VISUAL) {{
      const v=VISUAL.viewport, b=VISUAL.bounds, p=VISUAL.point;
      if (location.href!==v.origin || innerWidth!==v.width || innerHeight!==v.height ||
          scrollX!==v.scroll_x || scrollY!==v.scroll_y || devicePixelRatio!==v.scale ||
          Math.abs(bounds.left-b.x)>0.5 || Math.abs(bounds.top-b.y)>0.5 ||
          Math.abs(bounds.width-b.width)>0.5 || Math.abs(bounds.height-b.height)>0.5 ||
          submit || el.closest('form') || el.closest('[contenteditable=true]') ||
          el.matches('input,textarea,select,iframe,canvas,[download]')) {{
        return postResult(false,'Visual point stale or unsupported');
      }}
      cx=p.x*innerWidth/1000; cy=p.y*innerHeight/1000;
      if (!(cx>=bounds.left && cx<bounds.right && cy>=bounds.top && cy<bounds.bottom)) {{
        return postResult(false,'Visual point outside bound control');
      }}
      let hit=document.elementFromPoint(cx,cy);
      while(hit && hit.shadowRoot && hit.shadowRoot.elementFromPoint) {{
        const deeper=hit.shadowRoot.elementFromPoint(cx,cy);
        if(!deeper || deeper===hit)break;
        hit=deeper;
      }}
      // Reject occlusion and nested interactive controls. Only the already
      // policy-bound control can receive this event, never an arbitrary hit.
      let cursor=hit;
      while(cursor && cursor!==el) {{
        if(cursor.matches('a,button,input,select,textarea,iframe,canvas,[role],[contenteditable],[tabindex],[data-aether-id]')) {{
          return postResult(false,'Visual point hits a different control');
        }}
        cursor=cursor.parentElement || cursor.getRootNode().host || null;
      }}
      if(cursor!==el)return postResult(false,'Visual point is occluded');
    }} else {{
      el.scrollIntoView({{ block: "center", inline: "nearest", behavior: "instant" }});
      const rect = el.getBoundingClientRect();
      cx = Math.round(rect.left + rect.width / 2);
      cy = Math.round(rect.top + rect.height / 2);
    }}

    const common = {{ bubbles: true, cancelable: true, clientX: cx, clientY: cy, button: 0 }};
    el.dispatchEvent(new PointerEvent("pointerdown", common));
    el.dispatchEvent(new MouseEvent("mousedown", common));
    el.dispatchEvent(new PointerEvent("pointerup", common));
    el.dispatchEvent(new MouseEvent("mouseup", common));
    if (VISUAL) {{
      el.dispatchEvent(new MouseEvent("click",common));
      return postResult(true,"Visual coordinate click dispatched");
    }}
    el.click();

    return postResult(true, `Clicked ${{el.tagName.toLowerCase()}} (${{TARGET_ID}})`);
  }} catch (err) {{
    return postResult(false, `Click error: ${{String(err)}}`);
  }}
}})();"#,
        request_id = request_id,
        id_json = id_json,
        point_json = point_json
    )
}

fn build_type_script(request_id: Uuid, node_id: &str, text: &str) -> String {
    let id_json = serde_json::to_string(node_id).unwrap_or_else(|_| "\"\"".to_string());
    let text_json = serde_json::to_string(text).unwrap_or_else(|_| "\"\"".to_string());
    format!(
        r#"(function() {{
  const REQUEST_ID = "{request_id}";
  const TARGET_ID = {id_json};
  const VALUE = {text_json};

  function postResult(success, detail) {{
    // The trusted host receives this value from WebView2 ExecuteScript.
    return {{ success, detail }};
  }}

  function findByAetherId(root, id) {{
    if (!root) return null;
    const direct = root.querySelector(`[data-aether-id="${{CSS.escape(id)}}"]`);
    if (direct) return direct;
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT);
    let node = walker.nextNode();
    while (node) {{
      if (node.shadowRoot) {{
        const found = findByAetherId(node.shadowRoot, id);
        if (found) return found;
      }}
      node = walker.nextNode();
    }}
    return null;
  }}

  try {{
    const el = findByAetherId(document, TARGET_ID);
    if (!el) {{
      return postResult(false, `Input ${{TARGET_ID}} not found in DOM`);
      return;
    }}
    if (!el.isConnected || el.matches(":disabled")
        || el.getAttribute("aria-disabled") === "true"
        || el.hasAttribute("readonly") || el.readOnly) {{
      return postResult(false, `Input ${{TARGET_ID}} is detached, disabled or read-only`);
    }}
    if (!el.isContentEditable && el.tagName !== "INPUT" && el.tagName !== "TEXTAREA") {{
      return postResult(false, `Control ${{TARGET_ID}} is not an editable text field`);
    }}
    el.scrollIntoView({{ block: "center", inline: "nearest", behavior: "instant" }});
    el.focus();

    if (el.isContentEditable) {{
      el.textContent = VALUE;
      el.dispatchEvent(new InputEvent("input", {{ bubbles: true, data: VALUE, inputType: "insertText" }}));
      el.dispatchEvent(new Event("change", {{ bubbles: true }}));
      if (el.textContent !== VALUE) {{
        return postResult(false, `Editable control ${{TARGET_ID}} rejected the requested value`);
      }}
      return postResult(true, `Typed into contenteditable (${{TARGET_ID}})`);
      return;
    }}

    const proto = el.tagName === "TEXTAREA"
      ? window.HTMLTextAreaElement.prototype
      : window.HTMLInputElement.prototype;
    const setter = Object.getOwnPropertyDescriptor(proto, "value")?.set;
    if (setter) {{
      setter.call(el, VALUE);
    }} else {{
      el.value = VALUE;
    }}
    el.dispatchEvent(new Event("input", {{ bubbles: true }}));
    el.dispatchEvent(new Event("change", {{ bubbles: true }}));
    if (el.value !== VALUE) {{
      return postResult(false, `Text field ${{TARGET_ID}} rejected the requested value`);
    }}
    return postResult(true, `Typed ${{VALUE.length}} chars into ${{el.tagName.toLowerCase()}} (${{TARGET_ID}})`);
  }} catch (err) {{
    return postResult(false, `Type error: ${{String(err)}}`);
  }}
}})();"#,
        request_id = request_id,
        id_json = id_json,
        text_json = text_json
    )
}

/// Read only a boolean from the already observed public query control.
/// No actual field value or page exception is returned, logged or persisted.
fn build_public_query_readback(origin: &str, node_id: &str, expected: &str) -> String {
    let scope = serde_json::json!([origin, node_id, expected]).to_string();
    format!(
        r#"(function() {{
      const [origin,id,expected]={scope};
      try {{
        if (location.href!==origin) return null;
        const matches=[];
        const visit=root=>{{
          for(const el of root.querySelectorAll('*')) {{
            if(el.getAttribute('data-aether-id')===id) matches.push(el);
            if(el.shadowRoot) visit(el.shadowRoot);
          }}
        }};
        visit(document);
        if(matches.length!==1) return null;
        const el=matches[0];
        if(!el.isConnected||el.disabled||el.readOnly||el.getAttribute('aria-disabled')==='true')return null;
        if(!el.matches('input[type="search"],input[role="searchbox"],input[name="search"],input[name="search_query"],input[name="q"],input[placeholder*="search" i],input[aria-label*="search" i],textarea[role="searchbox"],textarea[name="q"]'))return null;
        const protectedField=/password|passwd|passcode|otp|one[-_]?time|cvv|cvc|card|cc[-_]|ssn|secret|api[-_]?key|token|email|phone|address|login/i;
        const attributes=n=>[n.name,n.id,n.type,n.autocomplete,n.placeholder,n.getAttribute('aria-label')].join(' ');
        if(protectedField.test(attributes(el))||!['INPUT','TEXTAREA'].includes(el.tagName))return null;
        if(el.form&&Array.from(el.form.elements).some(n=>protectedField.test(attributes(n))))return null;
        if(el.tagName==='INPUT'&&!['search','text'].includes(el.type))return null;
        const style=getComputedStyle(el),rect=el.getBoundingClientRect();
        if(style.display==='none'||style.visibility!=='visible'||rect.width<2||rect.height<2)return null;
        const proto=el.tagName==='TEXTAREA'?HTMLTextAreaElement.prototype:HTMLInputElement.prototype;
        const getter=Object.getOwnPropertyDescriptor(proto,'value')?.get;
        return getter ? getter.call(el)===expected : null;
      }} catch(_) {{return null;}}
    }})()"#
    )
}

pub fn public_query_readback_eligible(
    page: &super::dom_extractor::DomSnapshot,
    action: &BrowserAction,
) -> bool {
    let BrowserAction::TypeText {
        node_id,
        is_sensitive: false,
        ..
    } = action
    else {
        return false;
    };
    let mut candidates = page
        .interactive_nodes
        .iter()
        .filter(|n| n.node_id == *node_id);
    let Some(node) = candidates.next() else {
        return false;
    };
    candidates.next().is_none()
        && !node.is_sensitive
        && !node.is_submit
        && matches!(node.search_state.as_deref(), Some("empty" | "filled"))
        && matches!(node.tag.as_str(), "input" | "textarea")
        && (node.role == "searchbox" || node.label.to_ascii_lowercase().contains("search"))
        && super::multimodal_perception::independent_discovery_allowed(page)
}

pub async fn public_query_matches(
    app: &tauri::AppHandle,
    tab: &str,
    page: &super::dom_extractor::DomSnapshot,
    action: &BrowserAction,
) -> Option<bool> {
    let BrowserAction::TypeText {
        node_id,
        text,
        is_sensitive: false,
    } = action
    else {
        return None;
    };
    if !public_query_readback_eligible(page, action) {
        return None;
    }
    let result = super::native_eval::eval_json(
        app,
        tab,
        build_public_query_readback(&page.origin, node_id, text),
        1500,
    )
    .await
    .ok()?;
    result.as_bool()
}

fn build_key_script(node_id: &str, key: &str) -> String {
    build_key_script_mode(node_id, key, None)
}
fn build_key_script_mode(node_id: &str, key: &str, native_scope: Option<(&str, &str)>) -> String {
    let scope = serde_json::to_string(&native_scope).unwrap_or_else(|_| "null".into());
    let id_json = serde_json::to_string(node_id).unwrap_or_else(|_| "\"\"".into());
    let key_json = serde_json::to_string(key).unwrap_or_else(|_| "\"\"".into());
    format!(
        r#"(function() {{
      const target = {id_json};
      const key = {key_json};
      const scope = {scope};
      function find(root) {{
        if (!root) return null;
        const here = root.querySelector('[data-aether-id="' + CSS.escape(target) + '"]');
        if (here) return here;
        const walker = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT);
        let el;
        while ((el = walker.nextNode())) {{
          if (el.shadowRoot) {{
            const result = find(el.shadowRoot);
            if (result) return result;
          }}
        }}
        return null;
      }}
      const fail = detail => ({{ success: false, detail }});
      try {{
        if (key !== "Enter" && key !== "Escape") return fail("Unsupported key");
        const el = find(document);
        if (!el || !el.isConnected || el.matches(":disabled") ||
            el.getAttribute("aria-disabled") === "true") return fail("Key target unavailable");
        const box = el.getBoundingClientRect();
        const style = getComputedStyle(el);
        if (box.width < 2 || box.height < 2 || style.display === "none" ||
            style.visibility === "hidden") return fail("Key target is hidden");
        if (key === "Enter") {{
          const tag = el.tagName.toLowerCase();
          const role = (el.getAttribute("role") || "").toLowerCase();
          const hint = [el.getAttribute("aria-label"), el.getAttribute("placeholder"),
            el.getAttribute("name")].join(" ").toLowerCase();
          const kind = (el.getAttribute("type") || "").toLowerCase();
          if (tag !== "input" && tag !== "textarea" && !el.isContentEditable)
            return fail("Enter requires a text input");
          if (kind === "password" || kind === "hidden" || el.readOnly)
            return fail("Restricted input");
          if (role !== "searchbox" && role !== "combobox" && kind !== "search" &&
              !hint.includes("search")) return fail("Not a search field");
          // A synthetic Enter must never submit a blank search query.
          if (!String(el.value || el.textContent || "").trim())
            return fail("Search field is empty; enter the requested query first");
          const form = el.closest("form");
          if (form) {{
            if (form.querySelector('input[type="password"],input[autocomplete^="cc-"],input[name*="secret"]'))
              return fail("Sensitive search form");
            const otherInputs = Array.from(form.querySelectorAll("input, textarea, select"))
              .filter(field => field !== el && field.type !== "hidden" && field.type !== "submit");
            if (otherInputs.length) return fail("Search form has additional fields");
            const action = new URL(form.getAttribute("action") || location.href, location.href);
            if (action.origin !== location.origin) return fail("Cross-origin search form blocked");
            if (/\b(payment|checkout|purchase|delete account|transfer|contract)\b/i.test(form.innerText || ""))
              return fail("Consequential search form blocked");
          }}
          if(scope){{
            if(location.href!==scope[0]||String(el.value||"")!==scope[1])return fail("Catalog search query or destination changed");
            if(el.isContentEditable||!["input","textarea"].includes(tag))return fail("Native catalog Enter requires a native input");
            el.focus();
            const active=el.getRootNode().activeElement;
            const r=el.getBoundingClientRect();
            const x=Math.max(0,Math.min(innerWidth-1,r.left+r.width/2)),y=Math.max(0,Math.min(innerHeight-1,r.top+r.height/2));
            let hit=document.elementFromPoint(x,y);
            while(hit?.shadowRoot?.elementFromPoint){{const next=hit.shadowRoot.elementFromPoint(x,y);if(!next||next===hit)break;hit=next;}}
            if(active!==el||hit!==el)return fail("Search input not focused or obstructed");
            return {{success:true,detail:"Native search input validated; dispatch pending"}};
          }}
          el.focus();
          const proceed = el.dispatchEvent(new KeyboardEvent("keydown",
            {{ key: "Enter", code: "Enter", bubbles: true, cancelable: true }}));
          el.dispatchEvent(new KeyboardEvent("keyup",
            {{ key: "Enter", code: "Enter", bubbles: true }}));
          if (proceed && form && typeof form.requestSubmit === "function")
            form.requestSubmit();
          return {{ success: true, detail: "Enter dispatched to observed search control" }};
        }}
        const dialog = el.tagName === "DIALOG" && el.open ? el
          : el.closest("dialog[open]");
        if (dialog && dialog.open) {{
          // A synthetic Escape does not trigger WebView2's native dialog
          // default action. Close only this freshly observed DOM dialog.
          if (!dialog.dispatchEvent(new Event("cancel", {{ cancelable: true }})))
            return fail("Dialog prevented Escape cancellation");
          dialog.close();
          if (dialog.open) return fail("Dialog is still open after Escape");
          return {{ success: true, detail: "Observed native dialog closed with Escape" }};
        }}
        el.focus();
        el.dispatchEvent(new KeyboardEvent("keydown",
          {{ key: "Escape", code: "Escape", bubbles: true, cancelable: true }}));
        el.dispatchEvent(new KeyboardEvent("keyup",
          {{ key: "Escape", code: "Escape", bubbles: true }}));
        return {{ success: true, detail: "Escape dispatched to observed control" }};
      }} catch (error) {{
        return fail("Key action failed: " + String(error).slice(0, 120));
      }}
    }})();"#,
        id_json = id_json,
        key_json = key_json,
        scope = scope
    )
}

fn build_select_script(node_id: &str, option_label: &str) -> String {
    let id_json = serde_json::to_string(node_id).unwrap_or_else(|_| "\"\"".into());
    let label_json = serde_json::to_string(option_label).unwrap_or_else(|_| "\"\"".into());
    format!(
        r#"(function() {{
      const targetId = {id_json}, requestedLabel = {label_json}.trim().toLowerCase();
      const fail = detail => ({{success:false,detail}});
      function find(root) {{
        if (!root) return null;
        const direct = root.querySelector('[data-aether-id="' + CSS.escape(targetId) + '"]');
        if (direct) return direct;
        const walker = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT);
        let el;
        while ((el = walker.nextNode())) {{
          if (el.shadowRoot) {{
            const nested = find(el.shadowRoot);
            if (nested) return nested;
          }}
        }}
        return null;
      }}
      try {{
        const el = find(document);
        if (!el || el.tagName !== "SELECT" || !el.isConnected ||
            el.disabled || el.matches(":disabled") || el.getAttribute("aria-disabled") === "true")
          return fail("Select target unavailable or disabled");
        const rect = el.getBoundingClientRect(), style = getComputedStyle(el);
        if (rect.width < 2 || rect.height < 2 || style.display === "none" ||
            style.visibility === "hidden") return fail("Select is hidden");
        const options = Array.from(el.options).filter(o =>
          !o.disabled && !o.parentElement?.disabled &&
          (o.textContent || "").replace(/\s+/g, " ").trim().toLowerCase() === requestedLabel);
        if (options.length !== 1) return fail("Option missing or ambiguous");
        const option = options[0];
        if (el.multiple) return fail("Multi-select must be handled separately");
        const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value")?.set;
        if (setter) setter.call(el, option.value);
        else el.value = option.value;
        el.dispatchEvent(new Event("input", {{bubbles:true}}));
        el.dispatchEvent(new Event("change", {{bubbles:true}}));
        const chosen = el.selectedOptions[0];
        if (chosen !== option) return fail("Select did not accept requested option");
        return {{success:true,detail:"Selected an observed dropdown option"}};
      }} catch (err) {{
        return fail("Select action failed: " + String(err).slice(0, 120));
      }}
    }})();"#,
        id_json = id_json,
        label_json = label_json
    )
}

fn build_checked_script(node_id: &str, expected: bool) -> String {
    let id_json = serde_json::to_string(node_id).unwrap_or_else(|_| "\"\"".into());
    format!(
        r#"(function() {{
      const targetId = {id_json}, expected = {expected};
      const fail = detail => ({{success:false,detail}});
      function find(root) {{
        if (!root) return null;
        const direct = root.querySelector('[data-aether-id="' + CSS.escape(targetId) + '"]');
        if (direct) return direct;
        const walker = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT);
        let el;
        while ((el = walker.nextNode())) {{
          if (el.shadowRoot) {{
            const child = find(el.shadowRoot);
            if (child) return child;
          }}
        }}
        return null;
      }}
      try {{
        const el = find(document);
        if (!el || !el.isConnected || el.matches(":disabled") ||
            el.getAttribute("aria-disabled") === "true") return fail("Toggle unavailable");
        const style = getComputedStyle(el), rect = el.getBoundingClientRect();
        if (rect.width < 2 || rect.height < 2 || style.display === "none" ||
            style.visibility === "hidden") return fail("Toggle is hidden");
        const native = el.tagName === "INPUT" && ["checkbox","radio"].includes(el.type);
        const role = native ? el.type : (el.getAttribute("role") || "").toLowerCase();
        if (!["checkbox","radio","switch"].includes(role)) return fail("Not a toggle");
        if (role === "radio" && !expected) return fail("Radio options cannot be unchecked");
        const current = native ? el.checked
          : el.getAttribute("aria-checked") === "true" ? true
          : el.getAttribute("aria-checked") === "false" ? false : null;
        if (current === null) return fail("Toggle has no observable checked state");
        if (current === expected) return {{success:true,detail:"Toggle already in requested state"}};
        el.scrollIntoView({{block:"center",inline:"nearest",behavior:"instant"}});
        el.click();
        const after = native ? el.checked : el.getAttribute("aria-checked") === "true";
        if (after !== expected) return fail("Toggle state did not change as requested");
        return {{success:true,detail:"Observed toggle state changed"}};
      }} catch (error) {{
        return fail("Toggle action failed: " + String(error).slice(0,120));
      }}
    }})();"#,
        id_json = id_json,
        expected = expected
    )
}

fn build_scroll_script(request_id: Uuid, delta_y: i32) -> String {
    format!(
        r#"(function() {{
  const REQUEST_ID = "{request_id}";
  function postResult(success, detail) {{
    // The trusted host receives this value from WebView2 ExecuteScript.
    return {{ success, detail }};
  }}
  try {{
    const before = window.scrollY;
    window.scrollBy({{ top: {delta_y}, left: 0, behavior: "instant" }});
    const after = window.scrollY;
    if (after === before) return postResult(false, `Scroll did not change viewport (scrollY=${{Math.round(after)}})`);
    return postResult(true, `Observed scroll changed viewport from ${{Math.round(before)}} to ${{Math.round(after)}}`);
  }} catch (err) {{
    return postResult(false, `Scroll error: ${{String(err)}}`);
  }}
}})();"#,
        request_id = request_id,
        delta_y = delta_y
    )
}

async fn eval_in_active_tab(
    app: &tauri::AppHandle,
    webview_label: &str,
    _pending_results: &Arc<Mutex<HashMap<Uuid, oneshot::Sender<ActionResult>>>>,
    script: String,
    _request_id: Uuid,
    timeout_ms: u64,
) -> ActionResult {
    // Untrusted websites are not allowed to invoke Tauri commands.
    // Capture this action's return value via the native WebView2 callback.
    match crate::agent::native_eval::eval_json(app, webview_label, script, timeout_ms).await {
        Ok(value) => serde_json::from_value::<ActionResult>(value).unwrap_or(ActionResult {
            success: false,
            detail: "WebView2 returned no valid action acknowledgement".into(),
        }),
        Err(problem) => ActionResult {
            success: false,
            detail: format!("WebView2 action result unavailable: {problem}"),
        },
    }
}

/// Only for ordinary, already policy-approved, freshly bound clicks.
pub async fn execute_visual_click(
    app: &tauri::AppHandle,
    label: &str,
    node_id: &str,
    point: &super::multimodal_perception::GroundedPoint,
) -> ActionResult {
    let script = build_click_script_at(Uuid::new_v4(), node_id, Some(point));
    match crate::agent::native_eval::eval_json(app, label, script, 1800).await {
        Ok(value) => serde_json::from_value(value).unwrap_or(ActionResult {
            success: false,
            detail: "No visual click acknowledgement".into(),
        }),
        Err(_) => ActionResult {
            success: false,
            detail: "Visual click acknowledgement unavailable".into(),
        },
    }
}

/// The workflow graph supplies a freshly bound, explicitly approved same-origin
/// anchor. Revalidate href, label, visibility and hit testing atomically at
/// dispatch. No page-supplied URL can replace the approved destination.
pub(super) fn workflow_link_script(node_id: &str, source: &str, dest: &str, label: &str) -> String {
    let data = serde_json::json!({"id":node_id,"source":source,"dest":dest,"label":label});
    format!(
        r#"(function(){{
      const expected={data};
      const stop=()=>({{success:false,detail:"Workflow link no longer matches approved visible anchor"}});
      if(location.href!==expected.source)return stop();
      const nodes=document.querySelectorAll('[data-aether-id="'+CSS.escape(expected.id)+'"]');
      if(nodes.length!==1)return stop();
      const el=nodes[0];
      const normal=s=>String(s||"").replace(/\s+/g," ").trim();
      if(el.tagName!=="A"||!el.isConnected||el.href!==expected.dest||
        el.hasAttribute("download")||el.hasAttribute("onclick")||
        (el.target&&el.target.toLowerCase()!=="_self")||
        el.closest('form,[contenteditable=true],[hidden],[aria-hidden=true]')||
        el.matches(':disabled,[aria-disabled=true]')||
        ![normal(el.innerText),normal(el.getAttribute("aria-label")),normal(el.title)].includes(expected.label))return stop();
      const r=el.getBoundingClientRect(),style=getComputedStyle(el);
      if(style.visibility!=="visible"||style.display==="none"||style.pointerEvents==="none"||r.width<2||r.height<2)return stop();
      const x=Math.max(0,r.left)+(Math.min(innerWidth,r.right)-Math.max(0,r.left))/2;
      const y=Math.max(0,r.top)+(Math.min(innerHeight,r.bottom)-Math.max(0,r.top))/2;
      if(!(x>=0&&x<innerWidth&&y>=0&&y<innerHeight&&x>=r.left&&x<r.right&&y>=r.top&&y<r.bottom))return stop();
      const hit=document.elementFromPoint(x,y);
      if(!hit||!(hit===el||el.contains(hit))||(hit!==el&&hit.closest('a,button,input,select,textarea,[role],[tabindex]')!==el))return stop();
      el.click();
      return {{success:true,detail:"Approved native workflow link dispatched; destination not yet verified"}};
    }})()"#
    )
}
/// Reuse the workflow executor's exact href, visibility and hit-test checks.
/// Additionally compare every visible same-label anchor's raw destination in
/// the same synchronous dispatch. Do not export raw hrefs or query strings.
/// Authored directly: patching a different script by string replacement would
/// silently drift if the base script changed.
fn research_link_script(node_id: &str, source: &str, dest: &str, label: &str, requested_label: &str, approved_hrefs: &[String]) -> String {
    let data = serde_json::json!({"id":node_id,"source":source,"dest":dest,"label":label,"requested_label":requested_label,"approved_hrefs":approved_hrefs});
    format!(
        r#"(function(){{
      const expected={data};
      const stop=()=>({{success:false,detail:"Named research link no longer matches the approved visible anchor"}});
      if(location.href!==expected.source)return stop();
      const nodes=document.querySelectorAll('[data-aether-id="'+CSS.escape(expected.id)+'"]');
      if(nodes.length!==1)return stop();
      const el=nodes[0];
      const normal=s=>String(s||"").replace(/\s+/g," ").trim();
      const fold=s=>normal(s).toLowerCase();
      // Recheck the ENTIRE host-approved label class, including numbered
      // documentation labels and the generic " documentation" suffix.
      const requested=fold(expected.requested_label);
      const requestedMatch=t=>{{
        const value=fold(t);
        const ordinal=value.match(/^([0-9]+(?:\.[0-9]+)*\.) (.+)$/);
        const labels=ordinal&&ordinal[1].length<=17?[value,ordinal[2]]:[value];
        const base=requested.endsWith(" documentation")?requested.slice(0,-14):"";
        return labels.some(v=>v===requested||(base.length>=3&&v===base));
      }};
      const elementApproved=()=>el.tagName==="A"&&el.isConnected&&el.href===expected.dest&&
        !el.hasAttribute("download")&&!el.hasAttribute("onclick")&&
        (!el.target||el.target.toLowerCase()==="_self")&&
        !el.closest('form,[contenteditable=true],[hidden],[aria-hidden=true],[inert]')&&
        !el.matches(':disabled,[aria-disabled=true]')&&
        [normal(el.innerText),normal(el.getAttribute("aria-label")),normal(el.title)]
          .some(t=>fold(t)===fold(expected.label));
      const visible=a=>{{
        const b=a.getBoundingClientRect(),s=getComputedStyle(a);
        return b.width>=2&&b.height>=2&&s.display!=="none"&&s.visibility==="visible"&&
          !a.closest('[hidden],[aria-hidden="true"],[inert]');
      }};
      const approvedClass=()=>{{
        const candidates=Array.from(document.querySelectorAll('a')).filter(a=>
          visible(a)&&[a.innerText,a.getAttribute("aria-label"),a.title].some(requestedMatch));
        const liveHrefs=new Set(candidates.map(a=>a.href));
        return candidates.includes(el)&&liveHrefs.size===expected.approved_hrefs.length&&
          !expected.approved_hrefs.some(h=>!liveHrefs.has(h))&&
          !candidates.some(a=>!expected.approved_hrefs.includes(a.href)||
            a.hasAttribute("download")||a.hasAttribute("onclick")||
            (a.target&&a.target.toLowerCase()!=="_self")||
            a.closest('form,[contenteditable=true]')||a.matches('[aria-disabled=true]'));
      }};
      if(!elementApproved()||!approvedClass())return stop();
      const initial=el.getBoundingClientRect(),initialStyle=getComputedStyle(el);
      if(initialStyle.visibility!=="visible"||initialStyle.display==="none"||
        initialStyle.pointerEvents==="none"||initial.width<2||initial.height<2)return stop();

      // Handle both window scrolling and independently scrollable documentation
      // sidebars. Revalidate the exact element and the whole approved label
      // equivalence class after any synchronous scroll handlers run.
      el.scrollIntoView({{block:"center",inline:"nearest",behavior:"instant"}});
      if(location.href!==expected.source||!elementApproved()||!approvedClass())return stop();
      const r=el.getBoundingClientRect(),style=getComputedStyle(el);
      if(style.visibility!=="visible"||style.display==="none"||style.pointerEvents==="none"||r.width<2||r.height<2)return stop();
      const x=Math.max(0,r.left)+(Math.min(innerWidth,r.right)-Math.max(0,r.left))/2;
      const y=Math.max(0,r.top)+(Math.min(innerHeight,r.bottom)-Math.max(0,r.top))/2;
      if(!(x>=0&&x<innerWidth&&y>=0&&y<innerHeight&&x>=r.left&&x<r.right&&y>=r.top&&y<r.bottom))return stop();
      const hit=document.elementFromPoint(x,y);
      if(!hit||!(hit===el||el.contains(hit))||(hit!==el&&hit.closest('a,button,input,select,textarea,[role],[tabindex]')!==el))return stop();
      el.click();
      return {{success:true,detail:"Approved named research link dispatched; destination not yet verified"}};
    }})()"#
    )
}
pub async fn execute_research_link(
    app: &tauri::AppHandle,
    tab: &str,
    node_id: &str,
    source: &str,
    dest: &str,
    label: &str,
    requested_label: &str,
    approved_hrefs: &[String],
) -> ActionResult {
    match crate::agent::native_eval::eval_json(
        app,
        tab,
        research_link_script(node_id, source, dest, label, requested_label, approved_hrefs),
        3000,
    )
    .await
    {
        Ok(v) => serde_json::from_value(v).unwrap_or(ActionResult {
            success: false,
            detail: "Named link acknowledgement unavailable".into(),
        }),
        Err(_) => ActionResult {
            success: false,
            detail: "Named link dispatch uncertain; reobserve rather than replay".into(),
        },
    }
}

pub async fn execute_workflow_link(
    app: &tauri::AppHandle,
    tab: &str,
    node_id: &str,
    source: &str,
    dest: &str,
    label: &str,
) -> ActionResult {
    match crate::agent::native_eval::eval_json(
        app,
        tab,
        workflow_link_script(node_id, source, dest, label),
        1800,
    )
    .await
    {
        Ok(value) => serde_json::from_value(value).unwrap_or(ActionResult {
            success: false,
            detail: "Workflow link acknowledgement unavailable".into(),
        }),
        Err(_) => ActionResult {
            success: false,
            detail: "Workflow link result unavailable; do not retry uncertain dispatch".into(),
        },
    }
}

/// Native keyboard events, only after policy-bound input and exact public
/// catalog query have been revalidated. A dispatch is not a search receipt.
#[cfg(windows)]
async fn catalog_key_event(app: &tauri::AppHandle, label: &str, event: &str) -> Result<(), String> {
    use std::sync::{Arc, Mutex};
    use tauri::Manager;
    use tokio::sync::oneshot;
    use webview2_com::{CallDevToolsProtocolMethodCompletedHandler, CoTaskMemPWSTR};
    let view = app.get_webview(label).ok_or("Task tab unavailable")?;
    let (tx, rx) = oneshot::channel::<Result<(), String>>();
    let output = Arc::new(Mutex::new(Some(tx)));
    let payload=serde_json::json!({"type":event,"key":"Enter","code":"Enter","windowsVirtualKeyCode":13,"nativeVirtualKeyCode":13,"text":if event=="keyDown"{"\r"}else{""}}).to_string();
    view.with_webview(move |native| {
        let finish = |result| {
            if let Some(tx) = output.lock().unwrap().take() {
                let _ = tx.send(result);
            }
        };
        let core = match unsafe { native.controller().CoreWebView2() } {
            Ok(c) => c,
            Err(e) => {
                finish(Err(e.to_string()));
                return;
            }
        };
        let o = output.clone();
        let handler =
            CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |status, _| {
                if let Some(tx) = o.lock().unwrap().take() {
                    let _ = tx.send(status.map_err(|e| e.to_string()));
                }
                Ok(())
            }));
        let method = CoTaskMemPWSTR::from("Input.dispatchKeyEvent");
        let params = CoTaskMemPWSTR::from(payload.as_str());
        if let Err(e) = unsafe {
            core.CallDevToolsProtocolMethod(
                *method.as_ref().as_pcwstr(),
                *params.as_ref().as_pcwstr(),
                &handler,
            )
        } {
            finish(Err(e.to_string()));
        }
    })
    .map_err(|e| e.to_string())?;
    tokio::time::timeout(std::time::Duration::from_secs(3), rx)
        .await
        .map_err(|_| "Native keyboard timeout".to_string())?
        .map_err(|_| "Native keyboard callback closed".to_string())?
}
#[cfg(windows)]
pub async fn execute_catalog_enter(
    app: &tauri::AppHandle,
    label: &str,
    node_id: &str,
    origin: &str,
    query: &str,
) -> ActionResult {
    let script = build_key_script_mode(node_id, "Enter", Some((origin, query)));
    let prepared = match crate::agent::native_eval::eval_json(app, label, script, 1800).await {
        Ok(v) => match serde_json::from_value::<ActionResult>(v) {
            Ok(r) => r,
            Err(_) => {
                return ActionResult {
                    success: false,
                    detail: "Native search preparation returned invalid acknowledgement".into(),
                }
            }
        },
        Err(_) => {
            return ActionResult {
                success: false,
                detail: "Native search preparation script unavailable".into(),
            }
        }
    };
    if !prepared.success {
        return prepared;
    }
    if let Err(e) = catalog_key_event(app, label, "keyDown").await {
        return ActionResult {
            success: false,
            detail: format!("Native Enter failed: {e}"),
        };
    }
    let _ = catalog_key_event(app, label, "keyUp").await;
    ActionResult {
        success: true,
        detail: "Native Enter dispatched; search result not yet verified".into(),
    }
}
#[cfg(not(windows))]
pub async fn execute_catalog_enter(
    _: &tauri::AppHandle,
    _: &str,
    _: &str,
    _: &str,
    _: &str,
) -> ActionResult {
    ActionResult {
        success: false,
        detail: "Native catalog keyboard is unavailable".into(),
    }
}

/// Executes an approved `BrowserAction` directly against the `active-tab` child WebView2
/// without stealing OS window focus.
pub async fn execute_browser_action(
    app: &tauri::AppHandle,
    webview_label: &str,
    active_url: &Arc<Mutex<String>>,
    pending_results: &Arc<Mutex<HashMap<Uuid, oneshot::Sender<ActionResult>>>>,
    itp: &Arc<ItpEngine>,
    downloads: &Arc<DownloadManager>,
    db: &Arc<Mutex<BrowserDatabase>>,
    action: &BrowserAction,
) -> ActionResult {
    match action {
        BrowserAction::Navigate { url } => {
            let parsed = match url::Url::parse(url) {
                Ok(u) => u,
                Err(e) => {
                    return ActionResult {
                        success: false,
                        detail: format!("Invalid URL: {e}"),
                    };
                }
            };
            let target = parsed.to_string();
            if !itp.allow_navigation(&parsed) {
                return ActionResult {
                    success: false,
                    detail: format!("Navigation blocked by privacy or URL scheme policy: {target}"),
                };
            }

            if let Some(tab_wv) = app.get_webview(webview_label) {
                if let Err(e) = tab_wv.navigate(parsed) {
                    return ActionResult {
                        success: false,
                        detail: format!("Navigation failed: {e}"),
                    };
                }
                *active_url.lock().await = target.clone();
                let itp_verdict = itp.check_url(&target);
                {
                    let mut guard = db.lock().await;
                    let _ = guard.record_visit(&target, None, itp_verdict.blocked_trackers);
                }
                let _ = app.emit("agent:tab_navigated", &target);
                ActionResult {
                    success: true,
                    detail: format!("Navigated child WebView2 to {target}"),
                }
            } else {
                ActionResult {
                    success: false,
                    detail: "Child WebView2 tab not open yet".to_string(),
                }
            }
        }
        BrowserAction::Click { node_id, .. } => {
            let req_id = Uuid::new_v4();
            let script = build_click_script(req_id, node_id);
            eval_in_active_tab(app, webview_label, pending_results, script, req_id, 1800).await
        }
        BrowserAction::TypeText { node_id, text, .. } => {
            let req_id = Uuid::new_v4();
            let script = build_type_script(req_id, node_id, text);
            eval_in_active_tab(app, webview_label, pending_results, script, req_id, 1800).await
        }
        BrowserAction::SetChecked {
            node_id, checked, ..
        } => {
            let req_id = Uuid::new_v4();
            let script = build_checked_script(node_id, *checked);
            eval_in_active_tab(app, webview_label, pending_results, script, req_id, 1800).await
        }
        BrowserAction::SelectOption {
            node_id,
            option_label,
        } => {
            let req_id = Uuid::new_v4();
            let script = build_select_script(node_id, option_label);
            eval_in_active_tab(app, webview_label, pending_results, script, req_id, 1800).await
        }
        BrowserAction::PressKey { node_id, key } => {
            let req_id = Uuid::new_v4();
            let script = build_key_script(node_id, key);
            let result =
                eval_in_active_tab(app, webview_label, pending_results, script, req_id, 2200).await;
            if result.success && key == "Escape" {
                // Native HTMLDialogElement.close() updates its open flag
                // immediately, but close event handlers run in a later task.
                // Allow page handlers to settle before the next observation.
                tokio::time::sleep(std::time::Duration::from_millis(180)).await;
            }
            result
        }
        BrowserAction::Scroll { delta_y } => {
            let req_id = Uuid::new_v4();
            let script = build_scroll_script(req_id, *delta_y);
            eval_in_active_tab(app, webview_label, pending_results, script, req_id, 1500).await
        }
        BrowserAction::Download {
            url,
            suggested_filename,
        } => {
            match downloads
                .start_streaming_download(
                    app.clone(),
                    db.clone(),
                    itp.clone(),
                    url.clone(),
                    suggested_filename.clone(),
                )
                .await
            {
                Ok(record) => {
                    let _ = app.emit("agent:download_queued", &record);
                    ActionResult {
                        success: true,
                        detail: format!(
                            "Streaming download '{}' -> {}",
                            record.filename, record.saved_path
                        ),
                    }
                }
                Err(err) => ActionResult {
                    success: false,
                    detail: format!("Download failed to start: {err}"),
                },
            }
        }
        BrowserAction::Complete { summary } => {
            // Completion is announced only by loop_runner after the independent
            // evidence verifier has accepted the final source-backed report.
            ActionResult {
                success: true,
                detail: format!("COMPLETED: {summary}"),
            }
        }
    }
}

#[cfg(test)]
mod failure_recovery_execution_tests {
    use super::*;

    #[test]
    fn click_script_blocks_blank_search_forms_before_dispatch() {
        let script = build_click_script(Uuid::new_v4(), "search_submit");
        assert!(script.contains("if (submit && form)"));
        assert!(script.contains("input[name=\"search\"]"));
        assert!(script.contains("searchFields.every(field => !String(field.value || '').trim())"));
        assert!(script.contains("Search form has no query; enter the requested search text first"));
        assert!(
            script.find("Search form has no query").unwrap() < script.find("el.click()").unwrap()
        );
    }

    #[test]
    fn enter_script_rejects_blank_search_before_request_submit() {
        let script = build_key_script("search_input", "Enter");
        let blank = script
            .find("Search field is empty; enter the requested query first")
            .unwrap();
        let submission = script.find("form.requestSubmit()").unwrap();
        assert!(blank < submission);
        assert!(script.contains("!String(el.value || el.textContent || \"\").trim()"));
    }

    #[test]
    fn native_catalog_key_preparation_requires_exact_query_and_unobstructed_focus() {
        let script = build_key_script_mode(
            "search",
            "Enter",
            Some(("https://www.croma.com/", "apple macbook air m4")),
        );
        let bound = script
            .find("Catalog search query or destination changed")
            .unwrap();
        let hit = script
            .find("Search input not focused or obstructed")
            .unwrap();
        let dispatch = script.find("const proceed = el.dispatchEvent").unwrap();
        assert!(bound < hit && hit < dispatch);
        assert!(script.contains("location.href!==scope[0]"));
    }
    #[test]
    fn research_navigation_scope_blocks_unproven_hops_and_releases_on_drop() {
        let tab = format!("test-research-{}", Uuid::new_v4());
        let other = format!("test-other-{}", Uuid::new_v4());
        let raw = url::Url::parse("https://example.org/guide/alias.html").unwrap();
        let canonical = url::Url::parse("https://example.org/guide/target/").unwrap();
        let unrelated = url::Url::parse("https://example.org/guide/unrelated/").unwrap();
        let offsite = url::Url::parse("https://other.example.org/guide/target/").unwrap();
        let hops = [raw.to_string(),canonical.to_string()].into_iter().collect();
        let guard = ResearchNavigationGuard::acquire(&tab, hops).unwrap();
        assert!(research_navigation_allowed(&tab, &raw));
        assert!(research_navigation_allowed(&tab, &canonical));
        assert!(!research_navigation_allowed(&tab, &unrelated));
        assert!(!research_navigation_allowed(&tab, &offsite));
        assert!(!research_download_allowed(&tab));
        assert!(research_navigation_allowed(&other, &offsite));
        assert!(research_download_allowed(&other));
        assert!(ResearchNavigationGuard::acquire(&tab, [unrelated.to_string()].into_iter().collect()).is_none());
        drop(guard);
        assert!(research_navigation_allowed(&tab, &offsite));
        assert!(research_download_allowed(&tab));
    }

    #[test]
    fn research_link_script_is_constructed_without_string_replacement() {
        let script = research_link_script(
            "link",
            "https://example.org/guide/",
            "https://example.org/guide/images/",
            "Informative Images",
            "Informative Images documentation",
            &["https://example.org/guide/images/".to_string()],
        );
        assert!(
            !script.contains(r#".replace(".includes(expected.label)"#),
            "the guarded script must be authored directly, not patched by string replacement"
        );
        assert!(
            !script.contains(r#".replace("el.click();"#),
            "the guarded script must not be built by replacing the click call"
        );
        assert!(script.contains("fold(t)===fold(expected.label)"));
        assert!(script.contains("el.href!==expected.dest"));
        assert!(script.contains("candidates.some(a=>!expected.approved_hrefs.includes(a.href)"));
        assert!(script.contains("expected.approved_hrefs.some(h=>!liveHrefs.has(h))"));
        assert!(script.contains("some(requestedMatch)"));
        assert!(script.contains("expected.requested_label"));
        assert!(script.contains("ordinal[1].length<=17"));
        assert!(script.contains("document.elementFromPoint"));
        assert!(script.contains("location.href!==expected.source"));
        assert!(script.contains("success:true"));
        let reveal = script.find("el.scrollIntoView").expect("exact link reveal missing");
        let hit = script.find("document.elementFromPoint").expect("post-reveal hit test missing");
        let click = script.find("el.click()").expect("final exact link click missing");
        assert!(reveal < hit && hit < click, "scroll/revalidate/hit-test must precede click");
        assert!(script.matches("approvedClass()").count() >= 2,
            "the approved same-label href class must be checked before and after scrolling");
    }

    #[test]
    fn public_query_readback_returns_only_equality_and_requires_unique_scoped_control() {
        let script =
            build_public_query_readback("https://example.org/search", "query", "example query");
        assert!(script.contains("location.href!==origin"));
        assert!(script.contains("matches.length!==1"));
        assert!(script.contains("protectedField.test(attributes(el))"));
        assert!(script.contains("getter.call(el)===expected"));
        assert!(!script.contains("return el.value"));
        assert!(!script.contains("dispatchEvent"));
    }
    #[test]
    fn type_script_refuses_noneditable_or_readonly_controls() {
        let script = build_type_script(Uuid::new_v4(), "search", "NASA Artemis");
        assert!(script.contains("el.hasAttribute(\"readonly\")"));
        assert!(script.contains("el.isContentEditable"));
        assert!(script.contains("el.tagName !== \"INPUT\""));
        assert!(script.contains("el.value !== VALUE"));
        assert!(
            script.find("el.value !== VALUE").unwrap()
                < script.rfind("return postResult(true, `Typed").unwrap()
        );
        assert!(
            script.find("el.textContent !== VALUE").unwrap()
                < script
                    .find("return postResult(true, `Typed into contenteditable")
                    .unwrap()
        );
    }

    #[test]
    fn scroll_script_requires_actual_viewport_movement() {
        let script = build_scroll_script(Uuid::new_v4(), 650);
        let before = script
            .find("const before = window.scrollY")
            .expect("pre-scroll viewport capture missing");
        let dispatch = script
            .find("window.scrollBy")
            .expect("scroll dispatch missing");
        let after = script
            .find("const after = window.scrollY")
            .expect("post-scroll viewport capture missing");
        let no_change = script
            .find("after === before")
            .expect("no-change rejection missing");
        let success = script
            .find("Observed scroll changed viewport")
            .expect("verified scroll result missing");
        assert!(before < dispatch && dispatch < after && after < no_change && no_change < success);
    }

    #[test]
    fn click_script_checks_disabled_controls_before_claiming_success() {
        let script = build_click_script(Uuid::new_v4(), "n_2");
        let guard = script
            .find("el.matches(\":disabled\")")
            .expect("Disabled-control guard missing");
        let click = script
            .find("el.click();")
            .expect("Click implementation missing");
        let success = script
            .rfind("return postResult(true,")
            .expect("Successful DOM click result missing");
        let visual_click = script
            .find("el.dispatchEvent(new MouseEvent(\"click\",common))")
            .expect("Visual click implementation missing");
        let visual_success = script
            .find("return postResult(true,\"Visual coordinate click dispatched\")")
            .expect("Successful visual click result missing");
        let pointer_down = script
            .find("el.dispatchEvent(new PointerEvent(\"pointerdown\", common))")
            .expect("Pointer dispatch missing");
        assert!(guard < pointer_down && guard < click && click < success &&
            guard < visual_click && visual_click < visual_success,
            "Disabled controls must be rejected before either click branch dispatches events or reports success");
        assert!(script.contains("aria-disabled"));
    }
}
