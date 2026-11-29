'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const root = path.resolve(__dirname, '..');
const local = fs.readFileSync(path.join(root, 'tests/e2e/run-lucia-unfamiliar-reliability.ps1'), 'utf8');
const native = fs.readFileSync(path.join(root, 'tests/e2e/lucia-unfamiliar-source-acceptance.cjs'), 'utf8');

test('local repeatability uses the same independent evidence gate as hosted Windows', () => {
  assert.match(local, /lucia-unfamiliar-source-acceptance\.cjs/);
  assert.doesNotMatch(local, /& node ['"]tests\\e2e\\lucia-orchestrator-unfamiliar-live\.cjs/);
  assert.match(native, /genuineResearchSelections\.length>0/);
  assert.match(native, /report\?\.findings/);
  assert.match(native, /evidence_checked/);
  assert.match(native, /finalStatus==='completed'/);
});
test('local run records model browser actions separately from genuine passage selection', () => {
  assert.match(local, /model_actions=.+\$result\.genuineModelActions/);
  assert.match(local, /qwen_research_selections=.+\$result\.genuineResearchSelections/);
  assert.match(local, /\$result\.genuineModelUsed -eq \$true/);
  assert.match(local, /\$result\.genuineResearchSelections -ge 1/);
});
test('local repeated live checks use a fresh WebView2 profile and reject resource blocks', () => {
  assert.match(local, /NewGuid\(\)/);
  assert.match(local, /WEBVIEW2_USER_DATA_FOLDER/);
  assert.match(local, /resource_blocked/);
  assert.match(local, /if\(-not \$report\.all_passed\)\{exit 1\}/);
});
