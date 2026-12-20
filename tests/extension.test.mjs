import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const source = readFileSync(new URL("../extension/background.js", import.meta.url), "utf8");
function browser(settings = {}, firefox = false) {
  const listeners = {}, calls = [], messages = [], queries = [];
  const event = name => ({ addListener: fn => { listeners[name] = fn; } });
  const port = {
    onMessage: event("response"), onDisconnect: event("disconnect"),
    postMessage(msg) {
      messages.push(msg);
      queueMicrotask(() => listeners.response({
        id: msg.id, ok: !settings.offline,
        data: msg.op === "capture_download" ? { download: { id: "1", fileName: "file.zip" } } : {},
      }));
    },
  };
  const api = {
    runtime: {
      id: "test", getURL: name => "chrome-extension://test/" + name,
      connectNative: () => port, onMessage: event("message"), onInstalled: event("install"), onStartup: event("startup"),
    },
    contextMenus: { onClicked: event("context") }, alarms: { onAlarm: event("alarm") },
    storage: { local: { get: async () => ({ bdmCaptureSettings: settings }) } },
    notifications: { create() {} }, action: { setBadgeText() {}, setBadgeBackgroundColor() {} },
    webRequest: { onHeadersReceived: event("headers") },
    downloads: {
      ...(firefox ? { onCreated: event("created") } : { onDeterminingFilename: event("filename") }),
      pause: async () => calls.push("pause"), cancel: async () => calls.push("cancel"),
      erase: async () => calls.push("erase"), resume: async () => calls.push("resume"),
      search: async () => [{ state: "complete", bytesReceived: 123, totalBytes: 123, filename: "form.pdf" }],
    },
    cookies: { getAll: async (query) => {
      queries.push(query);
      return ["/", "/files"].map(path => ({ name: "session", value: "example", domain: new URL(query.url).hostname, path, hostOnly: true, secure: true }));
    } },
  };
  const ctx = vm.createContext({ URL, chrome: api, crypto: globalThis.crypto, navigator: { userAgent: "Test" }, setTimeout, clearTimeout });
  vm.runInContext(source, ctx);
  const run = async (item = {}) => {
    const details = { id: 1, filename: "file.zip", url: "https://example.test/files/file.zip", ...item };
    if (firefox) listeners.created(details);
    else await new Promise(resolve => assert.equal(listeners.filename(details, resolve), true));
    await new Promise(resolve => setImmediate(resolve));
  };
  return { run, calls, listeners, messages, queries };
}
test("startup settings, exclusions, type wildcard, MIME and minimum size", async () => {
  for (const [settings, item] of [
    [{ autoCapture: false }, {}], [{ excludedDomains: ["example.test"] }, { finalUrl: "https://cdn.test/download" }],
    [{ excludedAddresses: ["*://example.test/files/*"] }, {}], [{ fileTypes: ["*.mp*"] }, {}],
    [{ minSizeBytes: 10 }, { totalBytes: 8 }], [{ captureViewable: false }, { mime: "application/pdf" }],
    [{}, { incognito: true }], [{}, { url: "ftp://example.test/file" }],
  ]) {
    const b = browser(settings);
    await b.run(item);
    assert.deepEqual(b.calls, []);
    assert.equal(b.queries.length, 0);
  }
  const b = browser({ fileTypes: ["*.z*"] });
  await b.run();
  assert.deepEqual(b.calls, ["pause", "cancel", "erase"]);
});
test("Alt-click bypass is one use and content scripts cannot execute commands", async () => {
  const b = browser();
  const sender = { id: "test", tab: { id: 3 }, url: "https://example.test" };
  assert.equal(b.listeners.message({ type: "open_file" }, sender, () => {}), false);
  b.listeners.message({ type: "bypass_once", url: "https://example.test/files/file.zip#fragment" }, sender, () => {});
  await b.run();
  assert.deepEqual(b.calls, []);
  await b.run({ id: 2 });
  assert.deepEqual(b.calls, ["pause", "cancel", "erase"]);
});
test("cross-site handoff requests only target cookies and keeps duplicate names by path", async () => {
  const b = browser();
  const target = "https://cdn.test/files/download";
  await b.run({ finalUrl: target, referrer: "https://example.test/private?token=secret" });
  assert.ok(b.queries.every(q => q.url === target));
  const { payload } = b.messages.find(m => m.op === "capture_download");
  assert.equal(payload.cookieJar.length, 2);
  assert.equal(payload.referrer, "https://example.test/");
  assert.equal(payload.cookies, undefined);
  const off = browser({ forwardCookies: false });
  await off.run({ referrer: "https://example.test" });
  assert.equal(off.queries.length, 0);
  assert.equal(off.messages.find(m => m.op === "capture_download").payload.referrer, null);
});
test("failed handoff resumes the browser and Firefox uses the creation event", async () => {
  const b = browser({ offline: true });
  await b.run();
  assert.deepEqual(b.calls, ["pause", "resume"]);
  const ff = browser({}, true);
  await ff.run();
  assert.deepEqual(ff.calls, ["pause", "cancel", "erase"]);
});
test("POST responses are tracked without copying request bodies or replaying requests", async () => {
  const b = browser();
  const url = "https://example.test/form";
  b.listeners.headers({ method: "POST", url });
  await b.run({ url });
  assert.deepEqual(b.calls, []);
  assert.equal(b.queries.length, 0);
  assert.ok(!b.messages.some(m => m.op === "capture_download"));
  const msg = b.messages.find(m => m.op === "browser_start");
  assert.equal(msg.payload.status, "complete");
  assert.equal(msg.payload.url, undefined);
});

test("only explicit popup selections promote a playlist to a video", async () => {
  const b = browser();
  const url = "https://example.test/stream.m3u8?signature=example";
  await b.run({ url, filename: "stream.m3u8" });
  const sender = { id: "test", url: "chrome-extension://test/popup.html?tab=capture" };
  const send = (value) => new Promise(resolve => b.listeners.message(value, sender, resolve));
  assert.equal((await send({ type: "add_url", url, media: true })).ok, true);
  assert.equal((await send({ type: "add_url", url: "https://example.test/regular.zip", media: true })).ok, true);
  const choices = b.messages.filter(m => m.op === "capture_download").map(m => m.payload.media);
  assert.deepEqual(choices, [false, true, false]);
  assert.equal(b.listeners.message({ type: "add_url", url }, { ...sender, url: "https://example.test" }, () => {}), false);
});
