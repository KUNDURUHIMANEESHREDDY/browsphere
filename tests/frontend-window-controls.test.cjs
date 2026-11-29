'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const controls = require('../ui/public/src/window-controls.js');

test('native controls invoke the matching Tauri 2 window operation', async () => {
  const actions = [];
  const windowApi = {
    close: async () => actions.push('close'),
    minimize: async () => actions.push('minimize'),
    toggleMaximize: async () => actions.push('maximize')
  };
  assert.equal(await controls.perform(windowApi, 'close'), true);
  assert.equal(await controls.perform(windowApi, 'minimize'), true);
  assert.equal(await controls.perform(windowApi, 'maximize'), true);
  assert.deepEqual(actions, ['close', 'minimize', 'maximize']);
});

test('unknown actions and absent native windows fail closed', async () => {
  assert.equal(await controls.perform(null, 'close'), false);
  assert.equal(await controls.perform({close: () => { throw Error('must not call'); }}, 'erase-files'), false);
  assert.equal(controls.nativeWindow({}), null);
  assert.equal(controls.nativeWindow({__TAURI__: {window: {getCurrentWindow: () => { throw Error('not ready'); }}}}), null);
});

function fakeButton(action) {
  const handlers = new Map();
  return {
    title: action,
    disabled: false,
    handlers,
    getAttribute: name => name === 'data-window-action' ? action : null,
    addEventListener: (name, callback) => handlers.set(name, callback)
  };
}

test('buttons dispatch native operations and prevent default click action', async () => {
  const buttons = ['close', 'minimize', 'maximize'].map(fakeButton);
  const actions = [];
  const native = {
    close: async () => actions.push('close'),
    minimize: async () => actions.push('minimize'),
    toggleMaximize: async () => actions.push('maximize')
  };
  const doc = {querySelectorAll: () => buttons};
  controls.bind(doc, {__TAURI__: {window: {getCurrentWindow: () => native}}});
  for (const btn of buttons) {
    let prevented = false;
    btn.handlers.get('click')({preventDefault: () => { prevented = true; }});
    assert.equal(prevented, true);
  }
  await new Promise(resolve => setImmediate(resolve));
  assert.deepEqual(actions, ['close', 'minimize', 'maximize']);
});

test('web preview disables controls instead of pretending to minimize or close', () => {
  const buttons = ['close', 'minimize', 'maximize'].map(fakeButton);
  controls.bind({querySelectorAll: () => buttons}, {});
  for (const btn of buttons) {
    assert.equal(btn.disabled, true);
    assert.match(btn.title, /desktop app only/);
    assert.equal(btn.handlers.has('click'), false);
  }
});

test('failed native operation is reported without unhandled rejection', async () => {
  const btn = fakeButton('minimize');
  const classes = [];
  const status = {
    textContent: '',
    classList: { remove: value => classes.push('remove ' + value),
                 add: value => classes.push('add ' + value) }
  };
  const errors = [];
  const doc = {querySelectorAll: () => [btn], getElementById: () => status};
  controls.bind(doc, {
    __TAURI__: {window: {getCurrentWindow: () => ({
      minimize: async () => { throw Error('native failure'); }
    })}},
    console: {error: error => errors.push(error)},
    setTimeout: callback => callback()
  });
  btn.handlers.get('click')({preventDefault: () => {}});
  await new Promise(resolve => setImmediate(resolve));
  assert.match(status.textContent, /Unable to minimize window/);
  assert.deepEqual(classes, ['remove opacity-0', 'add opacity-0']);
  assert.equal(errors.length, 1);
});

test('HTML shell and Tauri permissions are wired to native controls', () => {
  const fs = require('node:fs');
  const path = require('node:path');
  const html = fs.readFileSync(path.join(__dirname, '../ui/public/index.html'), 'utf8');
  const tauri = JSON.parse(fs.readFileSync(path.join(__dirname, '../src-tauri/tauri.conf.json'), 'utf8'));
  const cap = JSON.parse(fs.readFileSync(path.join(__dirname, '../src-tauri/capabilities/default.json'), 'utf8'));
  for (const action of ['close', 'minimize', 'maximize']) {
    assert.match(html, new RegExp('data-window-action="' + action + '"'));
  }
  assert.match(html, /<script src="\.\/src\/window-controls\.js"><\/script>/);
  assert.match(html, /data-tauri-drag-region/);
  assert.match(html, /role="status" aria-live="polite"/);
  assert.doesNotMatch(html, /Window closed \(simulated\)|Window minimized to Dock/);
  assert.equal(tauri.app.withGlobalTauri, true);
  for (const permission of ['core:window:allow-close', 'core:window:allow-minimize',
    'core:window:allow-toggle-maximize', 'core:window:allow-start-dragging']) {
    assert.ok(cap.permissions.includes(permission), permission);
  }
});

test('native bridge observes the actual settings modal and excludes tabs from dragging', () => {
  const fs = require('node:fs');
  const path = require('node:path');
  const bridge = fs.readFileSync(path.join(__dirname, '../ui/public/src/tauri-bridge.js'), 'utf8');
  const html = fs.readFileSync(path.join(__dirname, '../ui/public/index.html'), 'utf8');
  assert.match(html, /id="browsphereSettingsModal"/);
  assert.doesNotMatch(bridge, /safariSettingsModal/);
  assert.equal((bridge.match(/'browsphereSettingsModal'/g) || []).length, 2);
  assert.match(bridge, /closest\('[^']*\[data-action\][^']*\[role=tab\]/);
  assert.doesNotMatch(bridge, /btns\[\d\]\.addEventListener\('click'/);
  for (const action of ['close', 'minimize', 'maximize']) {
    assert.match(html, new RegExp('data-window-action="' + action + '"[^>]*>\\s*<svg'));
  }
});

test('window controls prefer coordinated Rust lifecycle commands', async () => {
  const calls = [];
  const native = controls.nativeWindow({__TAURI__: {
    core: {invoke: async name => calls.push(name)},
    window: {getCurrentWindow: () => { throw Error('generic window API must not be used'); }}
  }});
  for (const action of ['minimize', 'maximize', 'close']) {
    assert.equal(await controls.perform(native, action), true);
  }
  assert.deepEqual(calls, ['window_minimize', 'window_toggle_maximize', 'window_close']);
});
