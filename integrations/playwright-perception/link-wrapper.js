// Browsphere wrapper. Only bounded, already-visible links enter upstream role/name resolution.
// No selector execution, navigation, click, model or network operations are exposed.
const cache = new WeakMap();
let budget = 120;
const normalize = value => typeof value === 'string' ? value.replace(/\s+/g,' ').trim() : '';
return function playwrightLinkSemantics(el) {
  if (!el || el.tagName !== 'A' || !el.hasAttribute('href') || el.hasAttribute('download')) return null;
  if (cache.has(el)) return cache.get(el);
  if (budget-- <= 0) return null;
  let result = null;
  try {
    // Never derive a name from embedded forms, hidden references, or shadow content.
    if (el.closest('form,[hidden],[inert],[aria-hidden="true"],[contenteditable]') ||
        !el.checkVisibility?.({checkOpacity:true,checkVisibilityCSS:true}) ||
        el.hasAttribute('aria-labelledby') || el.hasAttribute('aria-owns') ||
        el.shadowRoot || el.querySelector('input,textarea,select,button,[contenteditable],[aria-labelledby],[aria-owns],iframe')) return null;
    const children = el.querySelectorAll('*');
    if (children.length > 32 || Array.from(children).some(n => n.shadowRoot)) return null;
    const role = getAriaRole(el);
    if (role !== 'link') return null;
    // Only names grounded in already observable text or ordinary link labels
    // can be emitted. CSS attr(), hidden references and input values cannot
    // introduce new data through the upstream accessibility algorithm.
    const visible = normalize(el.innerText);
    const sources = [visible, normalize(el.getAttribute('aria-label')), normalize(el.getAttribute('title'))];
    const alts = Array.from(el.querySelectorAll('img[alt]')).filter(img => img.checkVisibility?.({checkOpacity:true,checkVisibilityCSS:true})).map(img => normalize(img.getAttribute('alt'))).filter(Boolean);
    sources.push(...alts, normalize(alts.join(' ')+' '+visible), normalize(visible+' '+alts.join(' ')));
    const name = normalize(getElementAccessibleNameText(el,false));
    result = {role, name: name && name.length <= 120 && sources.includes(name) && !/SafeValue must use|<\/?(?:body|html|div|h[1-6]|span|p)(?:\s|>)/i.test(name) ? name : null};
  } catch (_) { /* Existing native serializer remains a safe fallback. */ }
  cache.set(el,result);
  return result;
};
