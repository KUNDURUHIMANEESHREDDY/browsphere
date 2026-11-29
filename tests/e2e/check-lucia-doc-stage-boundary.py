"""Low-memory smoke test of the ACTUAL Rust first-documentation-stage source guard.

Compiles the extracted production helper with minimal substitute types and cached
URL crate; it does not replace full cargo tests or native WebView2 trials.
"""
from pathlib import Path
from tempfile import TemporaryDirectory
import subprocess

root = Path(__file__).resolve().parents[2]
source = (root / "src-tauri/src/agent/loop_runner.rs").read_text(encoding="utf-8")
marker = "fn starting_documentation_stage_action_allowed("
start = source.index(marker)
opening = source.index("{", start)
depth = 0
for offset in range(opening, len(source)):
    depth += (source[offset] == "{") - (source[offset] == "}")
    if depth == 0:
        helper = source[start : offset + 1]
        break
else:
    raise SystemExit("Rust source helper has no matching closing brace")

scaffold = r"""
extern crate url;
#[derive(Clone, Copy, PartialEq, Eq)]
enum Specialist { Browser, Research }
struct DomNodeSummary { node_id: String, href: Option<String> }
struct DomSnapshot { interactive_nodes: Vec<DomNodeSummary> }
enum BrowserAction { Navigate { url: String }, Click { node_id: String, is_submit: bool }, Scroll }
"""
cases = r"""
#[test]
fn verified_entry_stage_host_restrictions() {
    let goal="Starting from the official Python documentation homepage, find the relevant Python list comprehensions reference and the MDN JavaScript Array.map reference.";
    let entry="https://docs.python.org/3/";
    let page=DomSnapshot {interactive_nodes:vec![
        DomNodeSummary {node_id:"docs".into(),href:Some("https://docs.python.org/3/tutorial/datastructures.html".into())},
        DomNodeSummary {node_id:"brand".into(),href:Some("https://www.python.org/".into())},
    ]};
    let nav=|url:&str| BrowserAction::Navigate{url:url.into()};
    let click=|id:&str| BrowserAction::Click{node_id:id.into(),is_submit:false};
    let check=|stage, specialist, action| starting_documentation_stage_action_allowed(goal,entry,stage,specialist,&page,&action);
    assert!(check(0,Specialist::Browser,click("docs")));
    assert!(check(0,Specialist::Browser,nav("https://docs.python.org/3/tutorial/datastructures.html")));
    assert!(!check(0,Specialist::Browser,click("brand")));
    assert!(!check(0,Specialist::Browser,nav("https://www.python.org/")));
    assert!(!check(0,Specialist::Browser,nav("https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Global_Objects/Array/map")));
    assert!(check(1,Specialist::Browser,nav("https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Global_Objects/Array/map")));
    assert!(check(0,Specialist::Research,nav("https://developer.mozilla.org/")));
    assert!(starting_documentation_stage_action_allowed("Explore documentation",entry,0,Specialist::Browser,&page,&nav("https://developer.mozilla.org/")));
    assert!(check(0,Specialist::Browser,BrowserAction::Scroll));
}
"""
with TemporaryDirectory(prefix="lucia-doc-stage-") as temp:
    source_file = Path(temp) / "smoke.rs"
    binary = Path(temp) / "smoke.exe"
    source_file.write_text(scaffold + helper + cases, encoding="utf-8")
    libraries = list((root / "target/debug/deps").glob("liburl-*.rlib"))
    if not libraries:
        raise SystemExit("No cached URL crate; no smoke-test result")
    for library in libraries:
        command = ["rustc","--edition=2021","--test",str(source_file),"-o",str(binary),
                   "--extern",f"url={library}","-L",f"dependency={library.parent}"]
        result = subprocess.run(command,capture_output=True,text=True)
        if result.returncode == 0:
            break
    else:
        raise SystemExit("Rust compilation failed: "+result.stderr[-1600:])
    result = subprocess.run([str(binary)],capture_output=True,text=True)
    print(result.stdout+result.stderr)
    raise SystemExit(result.returncode)
