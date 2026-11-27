/**
 * Browser level smoke test for the auth UI, driven through the Chrome DevTools Protocol.
 *
 * It logs in with a real browser (headless Edge/Chrome), walks the main pages and fails when
 * a page produces a 5xx API response, an uncaught exception, or never reaches the logged-in state.
 *
 *   1. start a browser with remote debugging:
 *        msedge --headless=new --remote-debugging-port=9222 \
 *               --user-data-dir=%TEMP%\auth-cdp about:blank
 *   2. run:
 *        node tests/ui_cdp.mjs http://<host>:<port> [username] [password] [outDir]
 *
 * Exit code 0 = all checks passed. Screenshots are written to <outDir> (default: ./cdp-shots).
 */
import { mkdirSync, writeFileSync } from "node:fs";

const CDP = process.env.CDP_URL || "http://127.0.0.1:9222";
const BASE = (process.argv[2] || "http://127.0.0.1:8080").replace(/\/+$/, "");
const USER = process.argv[3] || "root";
const PASS = process.argv[4] || "123456";
const OUT = process.argv[5] || "cdp-shots";
const CONSOLE_IGNORE = [/\/v1\/users\/\d+\/avatar$/, /\/v1\/clients\/[^/]+\/logo$/];

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const failures = [];

async function main() {
  mkdirSync(OUT, { recursive: true });
  const target = await (await fetch(`${CDP}/json/new?about:blank`, { method: "PUT" })).json();
  const ws = new WebSocket(target.webSocketDebuggerUrl);
  const pending = new Map();
  let seq = 0;
  let api = [];
  let errors = [];

  ws.addEventListener("message", (e) => {
    const m = JSON.parse(e.data);
    if (m.id) {
      const cb = pending.get(m.id);
      if (cb) { pending.delete(m.id); cb(m); }
      return;
    }
    const p = m.params;
    if (m.method === "Network.responseReceived" && p.response.url.includes("/v1/")) {
      api.push({ status: p.response.status, url: p.response.url });
    }
    if (m.method === "Log.entryAdded" && p.entry.level === "error") {
      errors.push({ text: p.entry.text, url: p.entry.url || "" });
    }
    if (m.method === "Runtime.exceptionThrown") {
      errors.push({ text: "EXCEPTION: " + p.exceptionDetails.text, url: "" });
    }
  });
  await new Promise((res, rej) => {
    ws.addEventListener("open", res);
    ws.addEventListener("error", rej);
  });

  const send = (method, params = {}) =>
    new Promise((res, rej) => {
      const id = ++seq;
      pending.set(id, (m) => (m.error ? rej(new Error(JSON.stringify(m.error))) : res(m.result)));
      ws.send(JSON.stringify({ id, method, params }));
    });
  const js = async (expression) => {
    const r = await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.text);
    return r.result.value;
  };
  const shot = async (name) => {
    const { data } = await send("Page.captureScreenshot", { format: "png" });
    writeFileSync(`${OUT}/${name}.png`, Buffer.from(data, "base64"));
  };

  await send("Page.enable");
  await send("Runtime.enable");
  await send("Log.enable");
  await send("Network.enable");
  await send("Network.setCacheDisabled", { cacheDisabled: true });

  // ---------------------------------------------------------------- login
  await send("Page.navigate", { url: `${BASE}/login?t=${Date.now()}` });
  await sleep(5000);
  const captcha = await js(`JSON.stringify({grecaptcha: typeof window.grecaptcha, iframes: document.querySelectorAll('iframe[src*="recaptcha"]').length})`);
  await shot("01-login");
  const filled = await js(`(() => {
    const form = [...document.querySelectorAll('form')].find(f => f.offsetWidth || f.offsetHeight);
    if (!form) return 'no visible form';
    const pwd = form.querySelector('input[type=password]');
    const acc = form.querySelector('input[aria-label="账号"]') || [...form.querySelectorAll('input')].find(i => i !== pwd);
    if (!pwd || !acc) return 'inputs missing';
    const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
    const fire = (el, v) => { setter.call(el, v); el.dispatchEvent(new Event('input', {bubbles:true})); };
    fire(acc, ${JSON.stringify(USER)}); fire(pwd, ${JSON.stringify(PASS)});
    const btn = [...form.querySelectorAll('button')].find(b => /登录|sign in|login/i.test(b.innerText||''));
    (btn || form).click();
    return 'submitted';
  })()`);
  await sleep(7000);
  const session = JSON.parse(await js(`JSON.stringify({
    url: location.href,
    token: !!localStorage.getItem('token'),
    user: (localStorage.getItem('user') || '').slice(0, 120)
  })`));
  await shot("02-home");
  if (filled !== "submitted") failures.push(`login form: ${filled}`);
  if (!session.token) failures.push(`login failed (url=${session.url})`);
  console.log(`login: captcha=${captcha} session=${JSON.stringify(session)}`);

  // ---------------------------------------------------------------- pages
  const routes = [
    ["/users", "03-users", (b) => b.includes("用户列表")],
    ["/clients", "04-clients", (b) => b.includes("应用")],
    ["/personal-info", "05-personal-info", (b) => b.includes("基本信息")],
    ["/system-settings", "06-settings", (b) => b.includes("授权")],
  ];
  for (const [path, name, check] of routes) {
    api = [];
    errors = [];
    await send("Page.navigate", { url: `${BASE}${path}?t=${Date.now()}` });
    await sleep(4500);
    const dom = JSON.parse(await js(`JSON.stringify({url: location.href, body: document.body.innerText.slice(0, 400)})`));
    await shot(name);
    const bad = api.filter((a) => a.status >= 500);
    const unexpected = errors.filter((e) => !CONSOLE_IGNORE.some((re) => re.test(e.url)) && !CONSOLE_IGNORE.some((re) => re.test(e.text)));
    const rendered = check(dom.body);
    if (!rendered) failures.push(`${path}: expected content not rendered`);
    if (bad.length) failures.push(`${path}: 5xx ${JSON.stringify(bad)}`);
    if (unexpected.length) failures.push(`${path}: console errors ${JSON.stringify(unexpected)}`);
    console.log(`${path}: rendered=${rendered} api=${api.length} (5xx=${bad.length}) consoleErrors=${unexpected.length}`);
  }

  ws.close();
  if (failures.length) {
    console.error("\nFAILURES:\n - " + failures.join("\n - "));
    process.exit(1);
  }
  console.log("\nUI CDP TEST: OK");
}

main().catch((e) => {
  console.error("CDP TEST FAILED:", e.message);
  process.exit(1);
});