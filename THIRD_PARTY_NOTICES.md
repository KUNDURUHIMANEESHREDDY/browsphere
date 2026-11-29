# Third-party notices for Browsphere

## agent-browser — Vercel Labs

Upstream project: https://github.com/vercel-labs/agent-browser  
Upstream code reviewed: `cli/src/native/snapshot.rs`  
License: Apache License, Version 2.0  
License text: `third_party/licenses/agent-browser-APACHE-2.0.txt`

The Browsphere WebView2 native snapshot adapter in `src-tauri/src/agent/dom_extractor.rs` incorporates the interactive ARIA role taxonomy and adapts the upstream link-first accessibility snapshot strategy for bounded, user-authorized guide-lesson discovery. The transport and element binding are implemented against Browsphere's existing native WebView2 serializer; the upstream CDP daemon and Chrome launcher are not bundled. Browser actions remain subject to Browsphere's native policy, security checks, source routing limits, and independent evidence verifier.

Upstream copyright remains with its respective owners. The added adapter implementation and its modifications belong to Browsphere's project code subject to the terms and notices applicable to the incorporated upstream material. Retain this notice and the Apache-2.0 license copy when distributing these components.

No code from Stagehand, browser-use, or Microsoft Playwright MCP was copied as part of this adaptation.
