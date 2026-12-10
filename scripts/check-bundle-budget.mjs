#!/usr/bin/env node
// scripts/check-bundle-budget.mjs
//
// Verifies that `UI_UX_Documentation.md` §6.3 (Bundle Size Performance) still
// describes reality — specifically BDL-01 (initial bundle budget) and BDL-02
// (the Three.js chunk loads only when the 3D preview opens).
//
// Why this exists: §6.3 declared six BDL rules and named `rollup-plugin-visualizer`
// as their enforcement, but that plugin was never a dependency and no CI job ran
// it. By the time this check was written, THREE of the six were violated in the
// shipped build:
//
//   BDL-01  initial JS was 460.9 KB gzipped against a 300 KB budget;
//   BDL-02  `three-vendor` (1108 KB) sat in the STARTUP closure — dist/index.html
//           emitted `<link rel="modulepreload">` for it, so 66.6% of everything
//           parsed at launch was 3D code reachable only from Gallery → asset;
//   BDL-03  CreativeLabPanel was a plain static import in src/app/routes.tsx.
//
// BDL-02 stayed invisible because the `React.lazy()` call in AssetDetail.tsx was
// correct — `build.rollupOptions.output.manualChunks` defeated it. Claiming
// `@react-three/fiber` into a named chunk drags its transitives (`scheduler`,
// `react-reconciler`) in with it, and the entry needs `scheduler` via react-dom,
// so Rollup gave the entry a hard STATIC edge to the whole Three.js chunk. A rule
// that nothing checks is documentation of an intention, not a control — the same
// failure class as DEP-06 (see scripts/check-root-layout.mjs). This converts
// BDL-01/02 into a control.
//
// Two assertions, deliberately independent:
//   1. No chunk that CONTAINS Three.js may appear in the startup closure. This
//      fails on the MECHANISM, so it catches a regression even when the total
//      happens to fit the budget. Membership is read from the chunk's content,
//      not its filename (see THREE_MARKERS).
//   2. The gzipped startup closure must fit BUDGET_GZ_KB.
//
// "Startup closure" = the entry chunk plus every chunk reachable from it by
// STATIC import only, in every form Rollup emits (see STATIC_IMPORT). Dynamic
// `import()` edges are excluded — that is the point, since a lazily-loaded chunk
// costs nothing until it is needed.
//
// Usage: node scripts/check-bundle-budget.mjs [--report]   (exit 1 on violation)
//        --report prints the measurement table and never fails.
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { gzipSync } from 'node:zlib';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const DIST = join(ROOT, 'dist');
const ASSETS = join(DIST, 'assets');

// BDL-01 budget, gzipped. §6.3 originally stated "300 KB gzipped" for "the
// initial JS bundle (before code-splitting)" — ambiguous wording that nothing
// could fail against, and which the build violated anyway (457.0 KB measured).
// Restated here as the gzipped sum of the STARTUP CLOSURE, the quantity that
// actually determines launch cost.
//
// Derivation: after ADR-0024 (manualChunks removed) and BDL-03 (the nine
// generate panels lazy-loaded) the measured startup closure is 167.1 KB gzipped.
// The budget is that plus ~10% headroom, so ordinary feature growth fits while a
// regression — e.g. Three.js re-entering the static graph, worth ~310 KB gz —
// fails immediately. Ratchet down; never raise without an ADR.
const BUDGET_GZ_KB = 185;

const REPORT = process.argv.includes('--report');

function fail(msg) {
  console.error(msg);
  process.exit(1);
}

if (!existsSync(join(DIST, 'index.html'))) {
  fail(
    `No build output found at ${DIST}.\nFix: run \`npm run build\` before \`npm run bundle:check\`.`,
  );
}

const html = readFileSync(join(DIST, 'index.html'), 'utf8');
const entryMatch = html.match(/<script[^>]+src="\/assets\/([^"]+\.js)"/);
if (!entryMatch) {
  fail(`Could not find the entry <script> in ${join(DIST, 'index.html')}.`);
}
const entry = entryMatch[1];

const jsFiles = new Set(readdirSync(ASSETS).filter((f) => f.endsWith('.js')));
const rawBytes = (file) => statSync(join(ASSETS, file)).size;
const gzBytes = (file) => gzipSync(readFileSync(join(ASSETS, file))).length;
const kb = (n) => n / 1024;

const sources = new Map();
function source(file) {
  if (!sources.has(file)) sources.set(file, readFileSync(join(ASSETS, file), 'utf8'));
  return sources.get(file);
}

// Only STATIC edges, in all three forms Rollup emits:
//   import{a}from"./chunk.js"    export*from"./chunk.js"    import"./chunk.js"
// The last (a side-effect import) has no `from`, so matching `from` alone would
// drop the whole subtree behind it from both the size sum and the Three.js
// assertion. Dynamic edges look like `import("./chunk.js")`; the `(` keeps them
// out of this match, and they must not count toward startup cost.
const STATIC_IMPORT = /\b(?:from|import)\s*["']\.\/([^"']+\.js)["']/g;

function staticDeps(file) {
  const deps = new Set();
  for (const m of source(file).matchAll(STATIC_IMPORT)) {
    if (jsFiles.has(m[1])) deps.add(m[1]);
  }
  return [...deps];
}

// BDL-02 is asserted on what a chunk CONTAINS, not what it is called. With
// `manualChunks` gone Rollup names a chunk after its facade module, so the 3D
// code ships as `AssetPreview3D-<hash>.js` and a filename test would wave a
// statically imported preview chunk straight through. These markers are written
// by the libraries themselves and survive minification because they are global
// or property names, not local identifiers: three registers `__THREE__` and
// probes `__THREE_DEVTOOLS__` at module top level (side effects, so never
// tree-shaken), and @react-three/fiber tags every scene object with `__r3f`.
// The filename test is kept as a second, cheaper signal.
const THREE_MARKERS = ['__THREE__', '__THREE_DEVTOOLS__', '__r3f'];
function containsThree(file) {
  const src = source(file);
  return /three/i.test(file) || THREE_MARKERS.some((marker) => src.includes(marker));
}

// Walk the static graph from the entry.
const closure = new Set();
const queue = [entry];
while (queue.length > 0) {
  const cur = queue.shift();
  if (closure.has(cur)) continue;
  closure.add(cur);
  for (const dep of staticDeps(cur)) queue.push(dep);
}

const rows = [...closure].map((f) => ({ file: f, raw: rawBytes(f), gz: gzBytes(f) }));
for (const f of readdirSync(ASSETS).filter((n) => n.endsWith('.css'))) {
  rows.push({ file: f, raw: rawBytes(f), gz: gzBytes(f), css: true });
}
rows.sort((a, b) => b.raw - a.raw);

const totalRaw = rows.reduce((a, r) => a + r.raw, 0);
const totalGz = rows.reduce((a, r) => a + r.gz, 0);
const totalJsGz = rows.filter((r) => !r.css).reduce((a, r) => a + r.gz, 0);
const lazyChunks = [...jsFiles].filter((f) => !closure.has(f)).sort();

console.log(`Entry: ${entry}`);
console.log('\nSTARTUP CLOSURE (entry + static imports):');
for (const r of rows) {
  const raw = kb(r.raw).toFixed(1).padStart(8);
  const g = kb(r.gz).toFixed(1).padStart(7);
  console.log(`  ${raw} KB raw  ${g} KB gz   ${r.file}`);
}
console.log(
  `  ${kb(totalRaw).toFixed(1).padStart(8)} KB raw  ${kb(totalGz).toFixed(1).padStart(7)} KB gz   TOTAL (JS gz: ${kb(totalJsGz).toFixed(1)} KB)`,
);
console.log(`\nLAZY (correctly off the startup path): ${lazyChunks.join(', ') || '(none)'}`);

const threeInClosure = [...closure].filter(containsThree);
// The app ships a 3D preview, so SOME chunk must carry the markers. If none
// does, the detector has gone blind (a library renamed its globals) and a clean
// result above would mean nothing.
const detectorBlind = ![...jsFiles].some(containsThree);
const overBudget = kb(totalJsGz) > BUDGET_GZ_KB;

if (REPORT) {
  console.log(
    `\n--report: budget ${BUDGET_GZ_KB} KB gz; measured JS gz ${kb(totalJsGz).toFixed(1)} KB; ` +
      `three-in-startup-closure = ${threeInClosure.length > 0}`,
  );
  process.exit(0);
}

const problems = [];
if (threeInClosure.length > 0) {
  problems.push(
    [
      `BDL-02: Three.js chunk(s) in the STARTUP closure: ${threeInClosure.join(', ')}.`,
      '     These load at launch although the 3D preview is only reachable from',
      '     Gallery -> select an asset. Usual cause: `manualChunks` in vite.config.ts',
      '     claiming `@react-three/fiber`, which pulls `scheduler`/`react-reconciler`',
      '     into that chunk; the entry needs `scheduler` via react-dom, so Rollup adds',
      '     a hard STATIC edge to the whole chunk.',
      '     Fix: remove the manualChunks claim. Do NOT restate it in function form --',
      '     that reproduces the same edge. See ADR-0024.',
    ].join('\n'),
  );
}
if (detectorBlind) {
  problems.push(
    [
      'BDL-02: no built chunk contains a Three.js marker, so this check cannot',
      '     tell whether Three.js is in the startup closure.',
      `     Markers looked for: ${THREE_MARKERS.join(', ')}.`,
      '     Fix: if the 3D preview was removed, retire this assertion via an ADR;',
      '     otherwise update THREE_MARKERS to strings the current three /',
      '     @react-three/fiber builds emit.',
    ].join('\n'),
  );
}
if (overBudget) {
  problems.push(
    [
      `BDL-01: startup closure is ${kb(totalJsGz).toFixed(1)} KB gzipped, over the`,
      `     ${BUDGET_GZ_KB} KB budget.`,
      '     Fix: code-split the offending view (BDL-02/BDL-03 in',
      '     docs/UI_UX_Documentation.md §6.3), or raise the budget deliberately via an',
      '     ADR -- never silently.',
    ].join('\n'),
  );
}

if (problems.length === 0) {
  console.log(
    `\nBundle budget OK: startup closure ${kb(totalJsGz).toFixed(1)} KB gz ` +
      `(budget ${BUDGET_GZ_KB} KB), no Three.js chunk in the startup path.`,
  );
  process.exit(0);
}

console.error('\n§6.3 Bundle Size Performance is violated:');
for (const p of problems) console.error(`\n  - ${p}`);
console.error('');
process.exit(1);
