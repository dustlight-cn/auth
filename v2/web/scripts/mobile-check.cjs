#!/usr/bin/env node
// Mobile regression check for the console.
//
//   msedge --headless=new --remote-debugging-port=9222 --user-data-dir=/tmp/edge about:blank
//   node scripts/mobile-check.cjs https://auth.dustlight.cn [--shot out.png]
//
// Signs in through the API first (set AUTH_USER / AUTH_PASSWORD, or reuse an existing browser
// profile that is already signed in), then at 390x844:
//   * opens the drawer and asserts it is a visible 272px panel
//   * walks every main route and asserts there is no horizontal overflow
//   * fails on any uncaught page exception
const fs = require("fs");

const base = process.argv[2] || "https://auth.dustlight.cn";
const shotFlag = process.argv.indexOf("--shot");
const shotPath = shotFlag > 0 ? process.argv[shotFlag + 1] : "";
const routes = ["/", "/security", "/grants", "/organizations", "/apps", "/docs", "/admin/users", "/admin/audit", "/admin/settings"];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function main() {
  const targets = await (await fetch("http://127.0.0.1:9222/json/list")).json();
  const target = targets.find((t) => t.type === "page");
  if (!target) throw new Error("no page target on 127.0.0.1:9222");
  const ws = new WebSocket(target.webSocketDebuggerUrl);
  let id = 0;
  const pending = new Map();
  const errors = [];
  ws.addEventListener("message", (ev) => {
    const m = JSON.parse(ev.data);
    if (m.id && pending.has(m.id)) {
      pending.get(m.id)(m);
      pending.delete(m.id);
    } else if (m.method === "Runtime.exceptionThrown") {
      errors.push(m.params.exceptionDetails.text);
    }
  });
  await new Promise((r) => ws.addEventListener("open", r));
  const send = (method, params = {}) =>
    new Promise((res) => {
      const i = ++id;
      pending.set(i, res);
      ws.send(JSON.stringify({ id: i, method, params }));
    });

  await send("Page.enable");
  await send("Runtime.enable");
  await send("Emulation.setDeviceMetricsOverride", { width: 390, height: 844, deviceScaleFactor: 2, mobile: true });

  const failures = [];
  await send("Page.navigate", { url: base + "/" });
  await sleep(2200);
  const menu = await send("Runtime.evaluate", {
    expression: `(() => { const b = [...document.querySelectorAll("button")].find((x) => (x.innerText || "").trim() === "menu"); if (b) b.click(); return Boolean(b); })()`,
    returnByValue: true,
  });
  await sleep(600);
  const drawer = await send("Runtime.evaluate", {
    expression: `(() => { const p = document.querySelector(".drawer-panel"); if (!p) return null; const r = p.getBoundingClientRect(); const s = getComputedStyle(p); return { width: Math.round(r.width), height: Math.round(r.height), display: s.display, visibility: s.visibility, locked: document.body.classList.contains("no-scroll") }; })()`,
    returnByValue: true,
  });
  const drawerValue = drawer.result.result.value;
  if (!menu.result.result.value) failures.push("no hamburger button on a 390px viewport");
  if (!drawerValue) failures.push("drawer did not open");
  else {
    if (drawerValue.width !== 272) failures.push("drawer width is " + drawerValue.width + ", expected 272");
    if (drawerValue.visibility !== "visible" || drawerValue.display === "none") failures.push("drawer is not visible");
    if (!drawerValue.locked) failures.push("body scroll is not locked while the drawer is open");
  }
  if (shotPath) {
    const shot = await send("Page.captureScreenshot", { format: "png" });
    fs.writeFileSync(shotPath, Buffer.from(shot.result.data, "base64"));
  }

  const results = [];
  for (const route of routes) {
    await send("Page.navigate", { url: base + route });
    await sleep(1500);
    const info = await send("Runtime.evaluate", {
      expression: `(() => ({ overflow: document.documentElement.scrollWidth - innerWidth }))()`,
      returnByValue: true,
    });
    const overflow = info.result.result.value.overflow;
    results.push({ route, overflow });
    if (overflow > 0) failures.push(route + " overflows by " + overflow + "px");
  }

  console.log(JSON.stringify({ ok: failures.length === 0 && errors.length === 0, drawer: drawerValue, results, errors, failures }, null, 2));
  ws.close();
  process.exit(failures.length === 0 && errors.length === 0 ? 0 : 1);
}

main().catch((error) => {
  console.error("mobile check failed:", error.message);
  process.exit(1);
});