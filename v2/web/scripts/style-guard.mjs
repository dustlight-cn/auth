#!/usr/bin/env node
// Fails the build when a page or component sets its own margins, paddings or any other
// inline style. Layout decisions belong to the design system (src/styles/app.css) and the
// primitives in src/components, not to individual pages.
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative } from "node:path";

const ROOT = new URL("../src", import.meta.url).pathname;
const RULES = [
  { name: "static inline style", pattern: /\sstyle="/g },
  { name: "bound inline style", pattern: /\s:style="/g },
];

function walk(dir, files = []) {
  for (const entry of readdirSync(dir)) {
    const full = join(dir, entry);
    if (statSync(full).isDirectory()) walk(full, files);
    else if (entry.endsWith(".vue")) files.push(full);
  }
  return files;
}

const violations = [];
for (const file of walk(ROOT)) {
  const source = readFileSync(file, "utf8");
  for (const rule of RULES) {
    const matches = source.match(rule.pattern);
    if (matches) {
      const line = source.slice(0, source.search(rule.pattern)).split("\n").length;
      violations.push({ file: relative(ROOT, file), line, rule: rule.name, count: matches.length });
    }
  }
}

if (violations.length > 0) {
  console.error("\n  style guard: inline styles are not allowed\n");
  for (const violation of violations) {
    console.error(`   ${violation.file}:${violation.line}  ${violation.rule} (${violation.count})`);
  }
  console.error("\n  Use the layout primitives (stack/cluster/split/grow), <AppPage>, <SectionCard>,");
  console.error("  <InfoRow>, <EmptyState> or add a class to src/styles/app.css instead.\n");
  process.exit(1);
}
console.log("style guard: ok (no inline styles)");