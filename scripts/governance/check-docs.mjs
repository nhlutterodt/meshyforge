#!/usr/bin/env node
// scripts/governance/check-docs.mjs
//
// Deterministic document-conformance auditor (ADR-0027). Reads
// docs/governance/doc-schemas.yaml as the single source of truth for the
// required shape of every tracked documentation artifact and fails (exit 1)
// on any structural deviation. Same philosophy as check-root-layout.mjs: a
// rule that nothing checks is documentation of an intention, not a control
// — DOC-10/DOC-REP-02 required versioning for years and nothing verified
// the shape being versioned.
//
// Git is the evidence oracle: audit baseline SHAs are verified with
// git cat-file, and per-file last-commit dates come from ONE batched
// git log (measured 2026-12-30: per-file calls cost ~600 ms on this dev
// machine — 80 files would take nearly a minute; the batched pass costs
// one). Files with uncommitted changes are exempt from the freshness
// warnings, so local runs stay honest before a commit lands.
//
// Severity model (ADR-0027 Decision 3): structural conformance is BLOCKING.
// Content-freshness signals (W1 date lag, W2 doc predates an ADR that
// lists it as affected) print as a numbered warning queue routed to the
// task ledger — a script can prove a document is stale; it cannot write
// the replacement analysis. Warnings never gate CI.
//
// Usage: node scripts/governance/check-docs.mjs   (exit 1 on any error)

import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join, posix, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { load as loadYaml } from 'js-yaml';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');
const REGISTRY = join(ROOT, 'docs', 'governance', 'doc-schemas.yaml');
const TODAY = new Date().toISOString().slice(0, 10);

const errors = [];
const warnings = [];
const notes = [];
const err = (code, file, msg) => errors.push(`${code} ${file}: ${msg}`);
const warn = (code, file, msg) => warnings.push(`${code} ${file}: ${msg}`);

function git(args) {
  return execFileSync('git', args, { cwd: ROOT, encoding: 'utf8' });
}

// ─── Corpus, registry, git evidence ─────────────────────────────────────

const registry = loadYaml(readFileSync(REGISTRY, 'utf8'));
if (!registry || !Array.isArray(registry.families)) {
  console.error('doc-schemas.yaml: missing top-level families list');
  process.exit(2);
}

const tracked = new Set(
  git(['ls-files'])
    .split('\n')
    .map((l) => l.trim())
    .filter(Boolean),
);

// Scope: everything tracked under docs/ plus the root README. Meshy_Documentation/
// is a vendored upstream mirror — evidence about Meshy, not a MeshyForge
// governance artifact — and stays out of scope (ADR-0027).
const scope = new Set([...tracked].filter((f) => f.startsWith('docs/') || f === 'README.md'));

// One batched log pass over the scoped paths: the first occurrence of a
// file is its most recent commit date.
const gitDates = new Map();
{
  const out = git([
    'log',
    '--format=D\t%ad',
    '--date=short',
    '--name-only',
    '--',
    'docs',
    'README.md',
  ]);
  let current = null;
  for (const line of out.split('\n')) {
    if (line.startsWith('D\t')) {
      current = line.slice(2).trim();
    } else if (line.trim() && current && !gitDates.has(line.trim())) {
      gitDates.set(line.trim(), current);
    }
  }
}

const dirty = new Set(
  git(['status', '--porcelain'])
    .split('\n')
    .flatMap((l) => {
      const parts = l.slice(3).split(' -> ');
      return parts.map((p) => p.trim().replace(/"/g, '')).filter(Boolean);
    }),
);
// ─── Family classification (INV-01) ──────────────────────────────────────

const families = registry.families;
const famOf = new Map(); // explicitly claimed path -> family
for (const fam of families) {
  for (const p of fam.paths || []) {
    if (famOf.has(p)) err('INV-01', p, `claimed by two families (${famOf.get(p).id}, ${fam.id})`);
    famOf.set(p, fam);
  }
}
const globFams = families.filter((f) => f.glob);
function classify(path) {
  if (famOf.has(path)) return famOf.get(path);
  for (const fam of globFams) {
    if (path.startsWith(fam.glob) && !(fam.except || []).includes(path)) return fam;
  }
  return null;
}
for (const p of famOf.keys()) {
  if (!tracked.has(p) && !existsSync(join(ROOT, p))) {
    err('INV-01', p, 'registry claims a path that is neither tracked nor present');
  }
}
for (const p of scope) {
  if (!classify(p)) err('INV-01', p, 'not claimed by any family — register it in doc-schemas.yaml');
}
// Scan set: tracked corpus plus claimed paths that exist but are not yet
// committed, so a commit that adds a doc can be audited before it lands.
const scan = new Set([...scope, ...[...famOf.keys()].filter((p) => existsSync(join(ROOT, p)))]);

// ─── Markdown primitives ────────────────────────────────────────────────

const ISO = /^\d{4}-\d{2}-\d{2}$/;
const SEMVER = /^\d+\.\d+\.\d+$/;

function readDoc(path) {
  return readFileSync(join(ROOT, path), 'utf8').replace(/\r\n/g, '\n');
}

// Lines outside code fences. Fenced content is quoted material (templates,
// transcribed configs) and must not be parsed as this document's structure.
function unfencedLines(text) {
  const out = [];
  let inFence = false;
  for (const line of text.split('\n')) {
    if (line.trimEnd().match(/^\x60\x60\x60/)) {
      inFence = !inFence;
      continue;
    }
    if (!inFence) out.push(line);
  }
  return out;
}

// Same walk, but keeps each kept line's 1-based line number in the raw file,
// so findings cite the line a human sees in their editor, not the index in
// the fence-stripped array.
function unfencedWithNums(text) {
  const lines = [];
  const nums = [];
  let inFence = false;
  let n = 0;
  for (const line of text.split('\n')) {
    n++;
    if (line.trimEnd().match(/^\x60\x60\x60/)) {
      inFence = !inFence;
      continue;
    }
    if (!inFence) {
      lines.push(line);
      nums.push(n);
    }
  }
  return { lines, nums };
}

function firstNonEmpty(lines) {
  return lines.find((l) => l.trim() !== '') ?? '';
}

// First Field/Value table; with a heading anchor, only tables after it.
// Without an anchor, an all-empty header row (| | |) is also accepted —
// that is the shape one legacy audit record uses.
function metaTable(lines, heading) {
  let from = 0;
  if (heading) {
    from = lines.findIndex((l) => l.trim() === heading);
    if (from === -1) return null;
  }
  const map = new Map();
  let inTable = false;
  for (let i = from; i < lines.length; i++) {
    const l = lines[i].trim();
    if (!l.startsWith('|')) {
      if (inTable) break;
      continue;
    }
    const cells = l
      .replace(/^\|/, '')
      .replace(/\|$/, '')
      .split('|')
      .map((c) => c.trim());
    if (!inTable) {
      if (cells[0] === 'Field' && cells[1] === 'Value') inTable = true;
      else if (!heading && cells.every((c) => c === '' || /^-+$/.test(c))) inTable = true;
      else continue;
    }
    if (inTable && cells.length >= 2 && !/^[-\s|]+$/.test(l) && cells[0] !== 'Field') {
      const key = cells[0].replace(/\*\*/g, '').replace(/`/g, '').trim();
      if (key && !map.has(key)) map.set(key, cells.slice(1).join(' | ').trim());
    }
  }
  return inTable ? map : null;
}

// Required-field lookup honoring 'A|B' aliases (Deciders|Decider).
function getField(map, spec) {
  for (const alt of spec.split('|').map((s) => s.trim())) {
    if (map?.has(alt) && map.get(alt).replace(/\*\*/g, '').trim() !== '') return map.get(alt);
  }
  return null;
}

function firstWord(value) {
  const m = value
    .replace(/^\*+/, '')
    .trim()
    .match(/^[A-Za-z]+/);
  return m ? m[0] : '';
}

function resolvable(fromPath, target) {
  const clean = target.split('#')[0].split('?')[0];
  if (!clean || /^[a-z][a-z0-9+.-]*:/i.test(clean) || clean.startsWith('/')) return true;
  const rel = posix.normalize(posix.join(posix.dirname(fromPath), clean));
  return existsSync(join(ROOT, rel));
}
// ─── Embedded CSV (CSV-01/02/03) ─────────────────────────────────────────

function splitCsvRow(line) {
  const cells = [];
  let cur = '';
  let quoted = false;
  for (let i = 0; i < line.length; i++) {
    const ch = line[i];
    if (quoted) {
      if (ch === '"') {
        if (line[i + 1] === '"') {
          cur += '"';
          i++;
        } else {
          quoted = false;
        }
      } else {
        cur += ch;
      }
    } else if (ch === ',') {
      cells.push(cur.trim());
      cur = '';
    } else if (ch === '"') {
      quoted = true;
    } else {
      cur += ch;
    }
  }
  cells.push(cur.trim());
  return cells;
}

const CSV_FENCE = /^\x60\x60\x60csv[^\n]*\n([\s\S]*?)^\x60\x60\x60/gm;

function csvBlocks(text) {
  const blocks = [];
  CSV_FENCE.lastIndex = 0;
  let m = CSV_FENCE.exec(text);
  while (m) {
    const rows = m[1]
      .split('\n')
      .filter((l) => l.trim() !== '')
      .map(splitCsvRow);
    blocks.push({ rows, line: text.slice(0, m.index).split('\n').length + 1 });
    m = CSV_FENCE.exec(text);
  }
  return blocks;
}

const PLACEHOLDER = /^\((none|n\/a|tbd|todo|fixme)[^)]*\)?$/i;

function checkCsv(path, fam, text) {
  for (const block of csvBlocks(text)) {
    if (block.rows.length === 0) {
      err('CSV-01', path, `csv block at line ${block.line} has no header row`);
      continue;
    }
    const width = block.rows[0].length;
    block.rows.forEach((row, i) => {
      if (i === 0) return;
      if (row.length !== width) {
        err(
          'CSV-01',
          path,
          `csv block at line ${block.line}, data row ${i}: ${row.length} columns vs header ${width}`,
        );
      }
      if (row.every((c) => c === '' || PLACEHOLDER.test(c))) {
        err(
          'CSV-02',
          path,
          `csv block at line ${block.line}, row ${i}: placeholder row — an empty register is a header row only, prose goes outside the fence`,
        );
      }
    });
    const decls = (fam.csv_schemas || []).filter((d) => !d.file || d.file === path);
    if (decls.length) {
      const header = block.rows[0];
      const decl = decls.find((d) => header.join(',') === d.header.join(','));
      if (!decl) {
        err(
          'CSV-03',
          path,
          `csv block at line ${block.line}: header [${header.join(',')}] is not declared for this file in doc-schemas.yaml`,
        );
        continue;
      }
      for (const [col, allowed] of Object.entries(decl.enums || {})) {
        const idx = decl.header.indexOf(col);
        if (idx === -1) continue;
        for (let i = 1; i < block.rows.length; i++) {
          const v = block.rows[i][idx];
          if (v !== '' && !allowed.includes(v)) {
            err(
              'CSV-03',
              path,
              `csv block at line ${block.line}, row ${i}: ${col}="${v}" not in [${allowed.join(', ')}]`,
            );
          }
        }
      }
    }
  }
}

// ─── Living-doc metadata (META-01..04, LIFE-01) ──────────────────────────

function checkMetaFamily(path, fam, lines) {
  const table = metaTable(lines, fam.table_heading);
  if (!table) {
    err(
      'META-01',
      path,
      fam.table_heading
        ? `missing "${fam.table_heading}" Field/Value table`
        : 'missing leading Field/Value metadata table',
    );
    return null;
  }
  for (const req of fam.required_fields || []) {
    if (getField(table, req) === null)
      err('META-01', path, `missing/empty required field [${req}]`);
  }
  if (fam.version === 'semver') {
    const v = getField(table, 'Version');
    if (v && !SEMVER.test(v.trim()))
      err('META-02', path, `Version "${v}" is not strict semver X.Y.Z`);
  }
  const d = getField(table, 'Date');
  if (fam.date === 'iso' && d) {
    if (!ISO.test(d.slice(0, 10))) err('META-03', path, `Date "${d}" is not ISO 8601 YYYY-MM-DD`);
    else if (d.slice(0, 10) > TODAY) err('META-03', path, `Date "${d}" is in the future`);
  }
  for (const f of fam.iso_fields || []) {
    const v = getField(table, f);
    if (v && !ISO.test(v.slice(0, 10))) err('META-03', path, `${f} "${v}" is not ISO 8601`);
  }
  const st = getField(table, 'Status');
  if (st && fam.status_from) {
    const vocab = registry.status_vocab[fam.status_from] || [];
    if (!vocab.includes(firstWord(st))) {
      err('META-04', path, `Status "${st}" first word not in closed vocab [${vocab.join(', ')}]`);
    }
    const w = firstWord(st);
    if (fam.status_from === 'living' && (w === 'Superseded' || w === 'Archived')) {
      const ptr = getField(table, 'Superseded by|Superseded|Archived by|Replaced by');
      if (!ptr) {
        err('LIFE-01', path, `${w} status requires a "Superseded by"/"Archived by" pointer field`);
      } else {
        const link = ptr.match(/\(([^)]+)\)/)?.[1] ?? ptr.replace(/\*\*|`/g, '').trim();
        if (!resolvable(path, link))
          err('LIFE-01', path, `lifecycle pointer "${link}" does not resolve`);
      }
    }
  }
  return table;
}
// ─── ADR family (ADR-01, ADR-02) ─────────────────────────────────────────

function checkAdr(path, fam, lines) {
  const base = posix.basename(path);
  if (fam.filename_pattern && !new RegExp(fam.filename_pattern).test(base)) {
    err('ADR-01', path, `filename "${base}" does not match ${fam.filename_pattern}`);
  }
  const num = base.match(/^(\d{4})-/)?.[1];
  const h1 = firstNonEmpty(lines);
  if (num && !h1.startsWith(`# ADR-${num}:`)) {
    err('ADR-01', path, `H1 "${h1}" does not match filename number ADR-${num}`);
  }
  const table = checkMetaFamily(path, fam, lines);
  if (table) {
    const sup = getField(table, 'Supersedes') ?? '';
    for (const ref of sup.match(/ADR-(\d{4})/g) || []) {
      const n = ref.slice(4);
      if (![...scan].some((p) => posix.basename(p).startsWith(`${n}-`))) {
        err('ADR-01', path, `Supersedes references ${ref}, which has no file in docs/adr/`);
      }
    }
  }
}

const adrImpact = []; // { adr, date, docs[] } — collected during the index pass, used for W2

function checkAdrIndex(path, text, adrFiles) {
  const rows = [...text.matchAll(/^\| \[ADR-(\d{4})\]\(([^)]+)\)\s*(\|.*)$/gm)];
  const seen = new Map();
  for (const m of rows) {
    const [, num, href, rest] = m;
    const cells = rest.split('|').map((c) => c.trim());
    const status = cells[2] ?? '';
    const date = (cells[3] ?? '').slice(0, 10);
    const affectedCell = cells[5] ?? '';
    const target = posix.join(posix.dirname(path), href.split('#')[0]);
    seen.set(num, { target, status, date });
    if (!existsSync(join(ROOT, target))) {
      err('ADR-02', path, `row ADR-${num} links ${href}, which does not exist`);
      continue;
    }
    const docPaths = [];
    for (const tok of affectedCell.match(/`([^`]+\.md)(?:[^`]*)`/g) || []) {
      const raw = tok.slice(1).match(/^([^ ]+\.md)/)?.[1] ?? null;
      if (!raw) continue;
      let hit = null;
      for (const cand of [raw, `docs/${raw}`, posix.basename(raw)]) {
        hit = [...scan].find((p) => p === cand || posix.basename(p) === posix.basename(cand));
        if (hit) break;
      }
      if (hit && !hit.startsWith('docs/adr/') && ISO.test(date)) docPaths.push(hit);
    }
    if (docPaths.length) adrImpact.push({ adr: `ADR-${num}`, date, docs: docPaths });
  }
  for (const f of adrFiles) {
    const num = posix.basename(f).slice(0, 4);
    if (!seen.has(num)) err('ADR-02', path, `${f} exists but has no index row`);
  }
  for (const [num, row] of seen) {
    if (!existsSync(join(ROOT, row.target))) continue;
    const lines = unfencedLines(readDoc(row.target));
    const table = metaTable(lines, null);
    if (!table) continue; // reported by the file's own ADR-01 pass
    const st = getField(table, 'Status');
    const dt = (getField(table, 'Date') ?? '').slice(0, 10);
    if (st && firstWord(st) !== firstWord(row.status)) {
      err('ADR-02', path, `ADR-${num} index status "${row.status}" != file status "${st}"`);
    }
    if (dt && row.date && row.date !== dt) {
      err('ADR-02', path, `ADR-${num} index date ${row.date} != file date ${dt}`);
    }
  }
}

// ─── Dated records (AUD-01, REC-01) and changelog (CHG-01) ───────────────

function checkAudit(path, fam, lines) {
  const table = metaTable(lines, fam.table_heading);
  if (!table) {
    err('META-01', path, 'missing Field/Value metadata table');
    return;
  }
  for (const req of fam.required_fields || []) {
    if (getField(table, req) === null)
      err('META-01', path, `missing/empty required field [${req}]`);
  }
  const d = (getField(table, 'Date') ?? '').slice(0, 10);
  if (d && !ISO.test(d)) err('META-03', path, `Date "${d}" is not ISO 8601`);
  const fm = posix.basename(path).match(/\d{4}-\d{2}-\d{2}/);
  if (!fm) err('AUD-01', path, 'audit filename carries no YYYY-MM-DD date');
  else if (d && fm[0] !== d) err('AUD-01', path, `filename date ${fm[0]} != metadata Date ${d}`);
  let sha = null;
  for (const bf of fam.baseline_fields || []) {
    const v = getField(table, bf);
    if (v) {
      sha = v.match(/\b[0-9a-f]{7,40}\b/)?.[0] ?? null;
      if (sha) break;
    }
  }
  if (!sha) {
    err(
      'AUD-01',
      path,
      `no baseline commit SHA found in fields [${(fam.baseline_fields || []).join(', ')}]`,
    );
  } else {
    try {
      git(['cat-file', '-e', `${sha}^{commit}`]);
    } catch {
      err('AUD-01', path, `baseline SHA ${sha} does not exist in this repository's history`);
    }
  }
}

function checkDatedRecord(path, fam) {
  if (fam.filename_date && !/\d{4}-\d{2}-\d{2}/.test(posix.basename(path))) {
    err('REC-01', path, 'dated-record filename carries no YYYY-MM-DD');
  }
  if (fam.status_marker) {
    const text = readDoc(path);
    if (!fam.status_marker.some((m) => text.includes(m))) {
      err('REC-01', path, `no status marker (${fam.status_marker.join(' / ')})`);
    }
  }
}

function checkChangelog(path, lines) {
  const headers = lines.filter((l) => /^## \[/.test(l));
  if (headers.length === 0) {
    err('CHG-01', path, 'no ## [version] section headers');
    return;
  }
  if (headers[0].trim() !== '## [Unreleased]') {
    err(
      'CHG-01',
      path,
      `first section header is "${headers[0].trim()}", expected "## [Unreleased]"`,
    );
  }
  for (const h of headers.slice(1)) {
    if (!/^## \[\d+\.\d+\.\d+\] (—|-) \d{4}-\d{2}-\d{2}$/.test(h.trim())) {
      err(
        'CHG-01',
        path,
        `header "${h.trim()}" does not match Keep a Changelog (em-dash variant accepted)`,
      );
    }
  }
}

// ─── Universal checks (MD-02, CAP-01, ART-01) ────────────────────────────

function checkLinks(path, lines, nums) {
  for (let i = 0; i < lines.length; i++) {
    for (const m of lines[i].matchAll(/\[[^\]]*\]\(([^)\s]+)(?:\s+"[^"]*")?\)/g)) {
      if (!resolvable(path, m[1])) {
        err(
          'MD-02',
          path,
          `line ${nums ? nums[i] : i + 1}: relative link "${m[1]}" does not resolve`,
        );
      }
    }
  }
}

function checkCap(path, text) {
  const max = registry.limits.max_lines;
  const waiver = (registry.limits.waivers || []).find((w) => w.path === path);
  const n = text.split('\n').length;
  if (n <= max) return;
  if (waiver) {
    notes.push(
      `CAP-01: ${path} is ${n} lines (> ${max}) — waived per ${waiver.debt} (${waiver.reason})`,
    );
  } else {
    err(
      'CAP-01',
      path,
      `${n} lines exceeds the DOC-REP-06 cap (${max}) — split it or waive in doc-schemas.yaml citing a TD id`,
    );
  }
}

function checkArtifacts() {
  const registered = new Set(
    (registry.artifacts?.registered || []).map((a) => (typeof a === 'string' ? a : a.path)),
  );
  for (const f of tracked) {
    if (/\.(csv|txt)$/i.test(f) && !registered.has(f)) {
      err(
        'ART-01',
        f,
        'tracked .csv/.txt artifact — register it under artifacts.registered with its generator',
      );
    }
  }
}
// ─── Main pass ────────────────────────────────────────────────────────────

const adrFiles = [...scan].filter((p) => classify(p)?.id === 'adr');
const QUEUE_IDS = new Set(['spec', 'charter', 'record', 'refactor-plan']);
const livingByPath = new Map(); // path -> { date, status }

for (const path of [...scan].sort()) {
  if (!path.endsWith('.md')) continue;
  const fam = classify(path);
  if (!fam) continue; // INV-01 already flagged it
  const text = readDoc(path);
  const { lines, nums } = unfencedWithNums(text);
  if (!firstNonEmpty(lines).startsWith('# ')) {
    err('MD-01', path, 'first non-empty line is not an H1');
  }
  checkLinks(path, lines, nums);
  checkCap(path, text);
  checkCsv(path, fam, text);
  switch (fam.id) {
    case 'spec':
    case 'charter': {
      const table = checkMetaFamily(path, fam, lines);
      livingByPath.set(path, {
        date: (getField(table ?? new Map(), 'Date') ?? '').slice(0, 10),
        status: table ? firstWord(getField(table, 'Status') ?? '') : '',
      });
      break;
    }
    case 'adr':
      checkAdr(path, fam, lines);
      break;
    case 'adr-index':
      checkAdrIndex(path, text, adrFiles);
      break;
    case 'audit':
      checkAudit(path, fam, lines);
      break;
    case 'sync-plan':
    case 'grounding':
      checkDatedRecord(path, fam);
      break;
    case 'refactor-plan': {
      const table = checkMetaFamily(path, fam, lines);
      livingByPath.set(path, {
        date: (getField(table ?? new Map(), 'Last Updated') ?? '').slice(0, 10),
        status: 'Active',
      });
      break;
    }
    case 'record':
      livingByPath.set(path, { date: '', status: 'Active' });
      break;
    case 'changelog':
      checkChangelog(path, lines);
      break;
    default:
      break;
  }
}

checkArtifacts();

// ─── Warnings: freshness review queue (never blocks — ADR-0027) ───────────

const lagFamilies = new Set(registry.warnings?.date_lag_families || []);
for (const [p, f] of famOf) {
  if (!lagFamilies.has(f.id) || !livingByPath.has(p)) continue;
  const info = livingByPath.get(p);
  if (!ISO.test(info.date) || dirty.has(p) || !gitDates.has(p)) continue;
  if (info.date < gitDates.get(p)) {
    warn(
      'W1',
      p,
      `metadata Date ${info.date} lags last commit ${gitDates.get(p)} — DOC-REP-02: bump and record`,
    );
  }
}

for (const impact of adrImpact) {
  for (const doc of impact.docs) {
    const info = livingByPath.get(doc);
    if (!info || !QUEUE_IDS.has(classify(doc)?.id)) continue;
    if (info.status === 'Superseded' || info.status === 'Archived') continue;
    if (dirty.has(doc) || !gitDates.has(doc)) continue;
    if (gitDates.get(doc) < impact.date) {
      warn(
        'W2',
        doc,
        `last commit ${gitDates.get(doc)} predates ${impact.adr} (${impact.date}) which lists it under Docs Affected — content review needed`,
      );
    }
  }
}

// ─── Report ───────────────────────────────────────────────────────────────

const errorFiles = new Set(errors.map((e) => e.split(' ')[1])).size;
if (errors.length) {
  console.error(`check-docs: FAIL — ${errors.length} error(s) across ${errorFiles} file(s)`);
  for (const e of errors) console.error(`  ERROR ${e}`);
} else {
  console.log(
    `check-docs: PASS — ${scan.size} documentation files conform to docs/governance/doc-schemas.yaml (ADR-0027)`,
  );
}
if (warnings.length) {
  console.log('');
  console.log(
    `Review queue — ${warnings.length} staleness warning(s), route to docs/governance/task-manifest.yaml:`,
  );
  warnings.forEach((w, i) => console.log(`  ${i + 1}. WARN ${w}`));
}
for (const n of notes) console.log(`  note: ${n}`);
process.exit(errors.length ? 1 : 0);
