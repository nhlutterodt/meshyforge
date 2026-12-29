#!/usr/bin/env node
// scripts/check-doc-integrity.mjs
//
// Turns the documentation rules that `Github_Repository_Expectations.md` §14.3
// states as prose (DOC-REP-01…10) into a control, plus five parity checks for
// the claims the design docs make about the code.
//
// Why this exists: DOC-REP-01 says the design documents must be "kept in sync
// with the codebase", and nothing checked it. The 2026-12-12 documentation audit
// measured the result: ADR-0025 and ADR-0026 both landed on main on 2026-12-10
// with no `doc-sync` pass; the five commands and one event they added
// (`list_tracked_tasks`, `get_format_catalog`, `convert_asset_local`,
// `list_asset_conversions`, `verify_asset_files`, `task-settled`) appear in no
// design document; `technical_design_document.md` §6.1 still describes the
// migration-001 schema four migrations behind; every `README.md` documentation
// link resolves to the repository root instead of `docs/`; and four `.github/`
// files §14.1 marks Required do not exist. A rule that nothing checks is
// documentation of an intention, not a control — the same failure class as
// DEP-06 (scripts/check-dependency-rules.mjs) and GREB §4.1
// (scripts/check-root-layout.mjs). This converts DOC-REP into a control.
//
// Design rules, each earned earlier in this programme:
//
//  * ENUMERATE, never fail fast (concept-15 §2.3). Every check reports its own
//    verdict and the run continues, so a red gate yields a baseline, not a
//    verdict alone.
//  * THE DOCUMENT IS THE SOURCE. The required-file inventory, the README section
//    order and the six design docs are parsed out of GREB §14.1/§14.2 rather
//    than restated here (R9). When GREB is amended, this check follows.
//  * TWO SEVERITIES. `error` fails the run; `warn` does not. Staleness is a warn
//    because a doc whose marker predates a code change is a signal for
//    `doc-sync`, not a defect in itself — a gate that is red on every commit
//    gets disabled, which is worse than no gate.
//  * AN UNPARSEABLE FILE IS A FINDING, not a skip.
//  * The self-test runs on EVERY invocation, so a broken parser cannot report a
//    clean tree.
//  * KNOWN debt is listed in scripts/doc-integrity.allowlist.json with a reason
//    and an owning task, so the allowlist shrinks as the debt is paid instead of
//    silently absorbing new drift.
//
// Usage: node scripts/check-doc-integrity.mjs [--report] [--json]
//        --report prints every finding including allowlisted ones, never fails.
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');

/** DOC-REP-06: no documentation file may exceed this many lines. */
const MAX_DOC_LINES = 2000;

const REPORT = process.argv.includes('--report');
const JSON_OUT = process.argv.includes('--json');

/**
 * Point-in-time records. An audit, an ADR, a grounding note and an applied sync
 * plan describe the moment they were written and are not edited afterwards, so
 * the living-document checks (metadata, size, rule citations, staleness) do not
 * apply to them. They are still link- and anchor-checked.
 */
const HISTORICAL_PREFIXES = [
  'docs/audits/',
  'docs/adr/',
  'docs/doc-sync/',
  'docs/governance/grounding/',
];

/** Vendored upstream API docs. Not ours to keep in sync; ci.yml's secret scan
 * excludes them for the same reason. */
const VENDOR_PREFIXES = ['Meshy_Documentation/'];

/** Root-level documents that are part of the living documentation surface. */
const ROOT_DOCS = ['README.md', 'CLAUDE.md', 'copilot-instructions.md'];

/**
 * DOC-REP-02 governs DESIGN documents. These carry no Document Metadata table
 * and are not design documents: a changelog is append-only by construction,
 * SECURITY.md and CONTRIBUTING.md are GitHub-conventional files, and
 * LESSONS_LEARNED.md is a running incident log.
 */
const NO_METADATA = new Set([
  'CHANGELOG.md',
  'CONTRIBUTING.md',
  'SECURITY.md',
  'LESSONS_LEARNED.md',
  'claude-code-guide.md',
]);

/**
 * DOC-REP-07 ("Documentation is written in Markdown. No other format") predates
 * ADR-0005, which deliberately makes the task ledger a git-diffable YAML file.
 * The rule text needs that exception recorded; until then these are exempt by
 * name rather than by a blanket directory exclusion.
 */
const NON_MARKDOWN_EXEMPT = new Set([
  'docs/governance/task-manifest.yaml',
  'docs/governance/task-manifest-addendum-2026-09-11.yaml',
]);

/** GREB §14.1's Required-column marker. */
const REQUIRED_MARK = '✅';

function rel(abs) {
  return abs
    .slice(ROOT.length + 1)
    .split('\\')
    .join('/');
}

function isHistorical(path) {
  return HISTORICAL_PREFIXES.some((prefix) => path.startsWith(prefix));
}

function isVendor(path) {
  return VENDOR_PREFIXES.some((prefix) => path.startsWith(prefix));
}

function read(path) {
  return readFileSync(join(ROOT, path), 'utf8');
}

/** Every file under a directory, as ROOT-relative posix paths. */
function walk(dir) {
  const out = [];
  if (!existsSync(join(ROOT, dir))) return out;
  for (const entry of readdirSync(join(ROOT, dir), { withFileTypes: true })) {
    const next = join(dir, entry.name).split('\\').join('/');
    if (entry.isDirectory()) {
      if (entry.name === 'node_modules' || entry.name === '.git') continue;
      out.push(...walk(next));
    } else {
      out.push(next);
    }
  }
  return out;
}

/**
 * Blank out fenced code blocks while preserving line numbering, so a sample YAML
 * block or a code excerpt cannot contribute a link, a heading or a rule-ID
 * citation. Reported line numbers stay valid.
 */
export function maskFences(text) {
  const out = [];
  let fence = null;
  for (const line of text.split('\n')) {
    const marker = /^\s*(```|~~~)/.exec(line);
    if (fence === null && marker) {
      fence = marker[1];
      out.push('');
      continue;
    }
    if (fence !== null) {
      if (marker && line.includes(fence)) {
        fence = null;
        out.push('');
        continue;
      }
      out.push(' ');
      continue;
    }
    out.push(line);
  }
  return out.join('\n');
}

function git(args) {
  try {
    return execFileSync('git', args, { cwd: ROOT, encoding: 'utf8' }).trim();
  } catch {
    return null;
  }
}

// ── Parsers ────────────────────────────────────────────────────────────────

/**
 * GitHub's heading-slug algorithm, minus duplicate numbering. Each whitespace
 * character becomes its own hyphen and punctuation is dropped WITHOUT closing
 * the gap, so "4. Phase 0 — Project Scaffold" slugs to
 * "4-phase-0--project-scaffold" — the em dash leaves two spaces behind, hence
 * the double hyphen. Collapsing runs of hyphens (the obvious implementation)
 * reports a false anchor failure for every heading that contains a dash.
 */
export function slugify(heading) {
  return heading
    .replace(/\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/[*`]/g, '')
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{N}\p{M}\s_-]/gu, '')
    .replace(/\s/g, '-');
}

/** Every anchor a GitHub renderer would accept for this file. */
export function anchorsOf(masked) {
  const seen = new Map();
  const anchors = new Set();
  for (const line of masked.split('\n')) {
    const heading = /^(#{1,6})\s+(.*)$/.exec(line);
    if (!heading) continue;
    const base = slugify(heading[2]);
    const nth = seen.get(base) ?? 0;
    seen.set(base, nth + 1);
    anchors.add(nth === 0 ? base : `${base}-${nth}`);
  }
  return anchors;
}

const LINK = /\]\(\s*<?([^)\s>]+)>?\s*\)/g;

export function linksOf(masked) {
  const out = [];
  const lines = masked.split('\n');
  for (let i = 0; i < lines.length; i += 1) {
    LINK.lastIndex = 0;
    let match = LINK.exec(lines[i]);
    while (match) {
      out.push({ line: i + 1, target: match[1] });
      match = LINK.exec(lines[i]);
    }
  }
  return out;
}

export function isExternal(target) {
  return /^(https?:|mailto:|tel:|data:|ftp:|vscode:|asset:)/i.test(target);
}

const META_HEADING = '## Document Metadata';

/** The Document Metadata table, or null when the document has none. */
export function metadataOf(text) {
  const at = text.indexOf(META_HEADING);
  if (at === -1) return null;
  const line = text.slice(0, at).split('\n').length;
  // Read ONLY the table that immediately follows the heading. A fixed-size
  // window picks up the next table in the document that also has a `**Version**`
  // row — `technical_stack_documentation.md` has a Tauri-version table 40 lines
  // below its metadata, and reading that reported a version of "`^2`".
  const table = [];
  for (const row of text.slice(at).split('\n').slice(1)) {
    if (row.trim() === '') {
      if (table.length > 0) break;
      continue;
    }
    if (!row.trimStart().startsWith('|')) break;
    table.push(row);
  }
  const fields = {};
  for (const row of table) {
    const cell = /^\|\s*\*\*(\w+)\*\*\s*\|\s*([^|]*?)\s*\|/.exec(row);
    if (cell) fields[cell[1]] = cell[2].trim();
  }
  return Object.keys(fields).length === 0 ? null : { fields, line };
}

/**
 * A rule-ID citation: 2-6 letters, optional letter groups, then digits. The
 * trailing `(?!\.\d)` keeps SPDX licence identifiers out — `MPL-2.0`, `OFL-1.1`
 * and `CC-BY-4.0` otherwise read as the rule IDs `MPL-2`, `OFL-1`, `CC-BY-4`.
 */
const RULE_ID = /\b([A-Z]{2,6}(?:-[A-Z]{1,5})*-\d{1,2}(?:-\d{1,2})?)(?!\.\d)\b/g;

/**
 * An expanded range. Only EN/EM dashes count: a hyphen range such as
 * `TC-INF-01-06` is a single identifier, not `TC-INF-01` through `06`.
 */
const RULE_RANGE =
  /\b([A-Z]{2,6}(?:-[A-Z]{1,5})*-)(\d{1,2})\s*[–—]\s*(?:[A-Z]{2,6}(?:-[A-Z]{1,5})*-)?(\d{1,2})(?!\.\d)\b/g;

export function citedIds(masked) {
  const ids = new Set();
  for (const match of masked.matchAll(RULE_ID)) ids.add(match[1]);
  for (const match of masked.matchAll(RULE_RANGE)) {
    const from = Number.parseInt(match[2], 10);
    const to = Number.parseInt(match[3], 10);
    if (Number.isNaN(from) || Number.isNaN(to) || to - from > 50) continue;
    for (let n = from; n <= to; n += 1) {
      ids.add(`${match[1]}${String(n).padStart(match[2].length, '0')}`);
    }
  }
  return ids;
}

/**
 * Rule IDs a document DEFINES. Two forms count: a table row of their own
 * (`| **BDL-01** | … |`) and a dedicated heading (`### LM-01 — …`), which is how
 * `legal-metadata-baseline.md` §3 defines its control register.
 */
export function definedIds(masked) {
  const ids = new Set();
  const ID = '([A-Z]{2,6}(?:-[A-Z]{1,5})*-\\d{1,2}(?:-\\d{1,2})?)';
  for (const row of masked.matchAll(new RegExp(`^\\|\\s*\\*{0,2}${ID}\\*{0,2}\\s*\\|`, 'gm'))) {
    ids.add(row[1]);
  }
  for (const head of masked.matchAll(new RegExp(`^#{2,6}\\s+${ID}(?!\\d)`, 'gm'))) {
    ids.add(head[1]);
  }
  return ids;
}

/** GREB §14.1's required-documentation inventory, read from the document. */
export function requiredDocs(greb) {
  const at = greb.indexOf('### 14.1 Documentation Files');
  if (at === -1) return null;
  const end = greb.indexOf('\n### ', at + 1);
  const rows = [];
  for (const line of greb.slice(at, end === -1 ? undefined : end).split('\n')) {
    const cells = /^\|\s*`([^`]+)`\s*\|([^|]*)\|([^|]*)\|([^|]*)\|([^|]*)\|/.exec(line);
    if (!cells) continue;
    const location = cells[2].replace(/`/g, '').trim();
    let path = cells[1].trim();
    if (!path.includes('/')) {
      const prefix = location === 'Root' ? '' : location.replace(/\/$/, '');
      path = prefix ? `${prefix}/${path}` : path;
    }
    rows.push({
      path,
      purpose: cells[3].trim(),
      required: cells[4].includes(REQUIRED_MARK),
      source: cells[5]?.trim(),
    });
  }
  return rows.length === 0 ? null : rows;
}

/** GREB §14.2's required README section order, read from its fenced template. */
export function readmeSections(greb) {
  const at = greb.indexOf('### 14.2 README.md Required Sections');
  if (at === -1) return null;
  const open = greb.indexOf('```', at);
  const close = greb.indexOf('```', open + 3);
  if (open === -1 || close === -1) return null;
  const sections = [];
  for (const line of greb.slice(open + 3, close).split('\n')) {
    const heading = /^##\s+(.+?)\s*$/.exec(line);
    if (heading) sections.push(heading[1]);
  }
  return sections.length === 0 ? null : sections;
}

// ── Self-test: runs on EVERY invocation ────────────────────────────────────
// A gate whose parser is broken reports compliance it never checked.

const GREB_FIXTURE = [
  '# G',
  '',
  '### 14.1 Documentation Files',
  '',
  '| File | Location | Purpose | Required | Source |',
  '|---|---|---|---|---|',
  '| `README.md` | Root | Overview | ✅ | CSD DOC-07 |',
  '| `docs/TDD.md` | `docs/` | Technical Design Document | ✅ | REP-06 |',
  '| `dependabot.yml` | `.github/` | Dependabot configuration | ✅ | §13.2 |',
  '| `OPTIONAL.md` | Root | Extra | | — |',
  '',
  '### 14.2 README.md Required Sections',
  '',
  '```markdown',
  '# MeshyForge',
  '',
  '## Features',
  '',
  '## Setup',
  '```',
  '',
  '### 14.3 Next',
  '',
].join('\n');

const FIXTURES = [
  {
    name: 'slugify drops punctuation',
    got: slugify('6.3 Bundle Size Performance'),
    want: '63-bundle-size-performance',
  },
  {
    name: 'slugify strips inline code',
    got: slugify('The `three` chunk'),
    want: 'the-three-chunk',
  },
  { name: 'slugify keeps unicode letters', got: slugify('Größe'), want: 'größe' },
  {
    name: 'slugify keeps the gap a dropped dash leaves',
    got: slugify('4. Phase 0 — Project Scaffold'),
    want: '4-phase-0--project-scaffold',
  },
  {
    name: 'citedIds ignores SPDX licence identifiers',
    got: [...citedIds('MPL-2.0 and OFL-1.1 and CC-BY-4.0 but BDL-01 counts')].sort().join(','),
    want: 'BDL-01',
  },
  {
    name: 'anchors number duplicates',
    got: [...anchorsOf('# License\n\n# License\n')].join(','),
    want: 'license,license-1',
  },
  {
    name: 'maskFences blanks a fenced link',
    got: linksOf(maskFences('text\n\n```\n](missing.md)\n```\n\n[a](ok.md)\n'))
      .map((l) => l.target)
      .join(','),
    want: 'ok.md',
  },
  {
    name: 'linksOf keeps line numbers',
    got: linksOf('a\n[b](c.md)\n')
      .map((l) => `${l.line}:${l.target}`)
      .join(','),
    want: '2:c.md',
  },
  {
    name: 'metadata reads Version/Date/Status',
    got: JSON.stringify(
      metadataOf(
        '# T\n\n## Document Metadata\n\n| Field | Value |\n|---|---|\n| **Version** | 1.2.3 |\n| **Date** | 2026-01-02 |\n| **Status** | Final |\n',
      )?.fields,
    ),
    want: '{"Version":"1.2.3","Date":"2026-01-02","Status":"Final"}',
  },
  {
    name: 'citedIds expands en-dash ranges only',
    got: [...citedIds('CNV-01–03 and TC-INF-01-06 and IPC-11')].sort().join(','),
    want: 'CNV-01,CNV-02,CNV-03,IPC-11,TC-INF-01-06',
  },
  {
    name: 'citedIds ignores three-digit constants',
    got: [...citedIds('SHA-256 and HTTP-500')].length,
    want: 0,
  },
  {
    name: 'definedIds reads bold and plain rows',
    got: [...definedIds('| **BDL-01** | x |\n| FR-GEN-01 | y |\n')].sort().join(','),
    want: 'BDL-01,FR-GEN-01',
  },
  {
    name: 'requiredDocs resolves the location column',
    got: requiredDocs(GREB_FIXTURE)
      ?.map((r) => `${r.path}${r.required ? '' : '?'}`)
      .join(','),
    want: 'README.md,docs/TDD.md,.github/dependabot.yml,OPTIONAL.md?',
  },
  {
    name: 'readmeSections reads the fenced order',
    got: readmeSections(GREB_FIXTURE)?.join(','),
    want: 'Features,Setup',
  },
];

// ── Checks ─────────────────────────────────────────────────────────────────

function assertParsers() {
  const failures = FIXTURES.filter((c) => String(c.got) !== String(c.want));
  if (failures.length > 0) {
    console.error('The doc-integrity parsers are broken; refusing a verdict.');
    for (const f of failures) {
      console.error(
        `  ${f.name}: got ${JSON.stringify(String(f.got))} want ${JSON.stringify(f.want)}`,
      );
    }
    process.exit(2);
  }
}

const CHECKS = [
  { id: 'DOC-REP-01', title: 'required documentation files exist' },
  { id: 'DOC-REP-02', title: 'design documents carry parseable metadata' },
  { id: 'DOC-REP-06', title: `no document exceeds ${MAX_DOC_LINES} lines` },
  { id: 'DOC-REP-07', title: 'documentation is Markdown' },
  { id: 'DOC-REP-08', title: 'images are relative and live in docs/images/' },
  { id: 'DOC-REP-10', title: 'README links to the six design documents' },
  { id: 'links', title: 'every relative link resolves' },
  { id: 'anchors', title: 'every #anchor resolves to a heading' },
  { id: 'rule-ids', title: 'every cited rule ID is defined in a rule table' },
  { id: 'migrations', title: 'every migration and table is documented in the TDD' },
  { id: 'commands', title: 'registered commands match the typed IPC boundary' },
  { id: 'hooks', title: 'every hook is documented' },
  { id: 'stores', title: 'every store is documented' },
  { id: 'version', title: 'one version, per ADR-0013' },
  { id: 'changelog', title: 'changelog structure and ADR coverage' },
  { id: 'staleness', title: 'doc marker not older than the code it governs', warn: true },
];

/** The six design documents DOC-REP-10 names, by their §14.1 Purpose cell. */
const DESIGN_PURPOSES = [
  'Technical Design Document',
  'Tech Stack Specification',
  'UI/UX Guardrails',
  'Coding Standards Document',
  'Feature Requirements Document',
  'GitHub Repository Expectations',
];

function exists(path) {
  return existsSync(join(ROOT, path));
}

/** Resolve a link target against the file that contains it. */
function resolveTarget(from, target) {
  return rel(resolve(dirname(join(ROOT, from)), target));
}

function checkRequiredFiles(findings, greb) {
  const rows = requiredDocs(greb);
  if (rows === null) {
    findings.push({
      check: 'DOC-REP-01',
      level: 'error',
      where: 'docs/Github_Repository_Expectations.md',
      detail: '§14.1 Documentation Files could not be parsed — it is the source of truth',
    });
    return { present: [], parsed: 0 };
  }
  const present = [];
  for (const row of rows) {
    if (!row.required) continue;
    if (row.path.includes('*')) {
      const dir = row.path.slice(0, row.path.lastIndexOf('/'));
      const suffix = row.path.slice(row.path.lastIndexOf('/') + 1).replace(/\*/g, '');
      if (!walk(dir).some((f) => f.endsWith(suffix))) {
        findings.push({
          check: 'DOC-REP-01',
          level: 'error',
          where: 'docs/Github_Repository_Expectations.md §14.1',
          detail: `${row.path} is Required (source: ${row.source}) but nothing matches`,
        });
      }
      continue;
    }
    if (!exists(row.path)) {
      findings.push({
        check: 'DOC-REP-01',
        level: 'error',
        where: 'docs/Github_Repository_Expectations.md §14.1',
        detail: `${row.path} is Required (source: ${row.source}) but does not exist`,
      });
      continue;
    }
    present.push(row);
  }
  return { present, parsed: rows.length };
}

function checkReadmeLinks(findings, present, docs) {
  const readme = docs.find((d) => d.path === 'README.md');
  if (!readme) return;
  const linked = new Set(
    linksOf(readme.masked)
      .filter((l) => !isExternal(l.target))
      .map((l) => resolveTarget(readme.path, decodeURIComponent(l.target.split('#')[0]))),
  );
  for (const row of present) {
    const purpose = DESIGN_PURPOSES.find((p) => row.purpose?.includes(p));
    if (purpose === undefined) continue;
    if (!linked.has(row.path)) {
      findings.push({
        check: 'DOC-REP-10',
        level: 'error',
        where: 'README.md',
        detail: `no link to ${row.path} (${purpose})`,
      });
    }
  }
}

function checkMetadata(findings, docs) {
  for (const doc of docs) {
    if (isHistorical(doc.path) || !doc.path.startsWith('docs/')) continue;
    if (NO_METADATA.has(doc.path.slice('docs/'.length))) continue;
    const meta = metadataOf(doc.raw);
    // Presence is only required for the §14.1 design docs; a table that IS
    // present must parse, whatever document it lives in.
    if (meta === null) continue;
    const { fields, line } = meta;
    if (!fields.Version || !/^\d+\.\d+/.test(fields.Version)) {
      findings.push({
        check: 'DOC-REP-02',
        level: 'error',
        where: `${doc.path}:${line}`,
        detail: `Version "${fields.Version ?? '(missing)'}" is not a version number`,
      });
    }
    if (!fields.Date || !/^\d{4}-\d{2}-\d{2}$/.test(fields.Date)) {
      findings.push({
        check: 'DOC-REP-02',
        level: 'error',
        where: `${doc.path}:${line}`,
        detail: `Date "${fields.Date ?? '(missing)'}" is not an ISO date`,
      });
    }
    if (!fields.Status) {
      findings.push({
        check: 'DOC-REP-02',
        level: 'error',
        where: `${doc.path}:${line}`,
        detail: 'Status is missing from the Document Metadata table',
      });
    }
  }
}

function checkSizeAndFormat(findings, docs, docFiles) {
  for (const doc of docs) {
    if (isHistorical(doc.path) || doc.lines <= MAX_DOC_LINES) continue;
    findings.push({
      check: 'DOC-REP-06',
      level: 'error',
      where: doc.path,
      detail: `${doc.lines} lines exceeds the ${MAX_DOC_LINES}-line limit — split it`,
    });
  }
  for (const path of docFiles) {
    if (path.endsWith('.md')) continue;
    if (NON_MARKDOWN_EXEMPT.has(path) || path.startsWith('docs/images/')) continue;
    findings.push({
      check: 'DOC-REP-07',
      level: 'error',
      where: path,
      detail: 'not Markdown; DOC-REP-07 allows no other documentation format',
    });
  }
}

function checkImages(findings, docs) {
  const IMAGE = /!\[[^\]]*\]\(\s*<?([^)\s>]+)>?\s*\)/g;
  for (const doc of docs) {
    for (const match of doc.masked.matchAll(IMAGE)) {
      const target = match[1];
      if (isExternal(target)) continue;
      const resolved = resolveTarget(doc.path, decodeURIComponent(target.split('#')[0]));
      const line = doc.masked.slice(0, match.index).split('\n').length;
      if (!resolved.startsWith('docs/images/')) {
        findings.push({
          check: 'DOC-REP-08',
          level: 'error',
          where: `${doc.path}:${line}`,
          detail: `${target} is not stored in docs/images/`,
        });
      }
      if (!exists(resolved)) {
        findings.push({
          check: 'DOC-REP-08',
          level: 'error',
          where: `${doc.path}:${line}`,
          detail: `${target} resolves to ${resolved}, which does not exist`,
        });
      }
    }
  }
}

function checkLinks(findings, docs, anchorsByPath) {
  for (const doc of docs) {
    for (const { line, target } of linksOf(doc.masked)) {
      if (isExternal(target)) continue;
      const sameFile = target.startsWith('#');
      const [file, rawFragment] = sameFile ? ['', target.slice(1)] : target.split('#');
      const fragment = rawFragment ?? '';
      let resolved = doc.path;
      if (file) {
        resolved = resolveTarget(doc.path, decodeURIComponent(file));
        if (!exists(resolved)) {
          findings.push({
            check: 'links',
            level: 'error',
            where: `${doc.path}:${line}`,
            detail: `${target} resolves to ${resolved}, which does not exist`,
          });
          continue;
        }
      }
      if (!fragment || !resolved.endsWith('.md')) continue;
      const anchors = anchorsByPath.get(resolved);
      if (!anchors) continue;
      const slug = decodeURIComponent(fragment).toLowerCase();
      if (/^l\d+$/.test(slug)) continue; // GitHub line reference, not a heading
      if (!anchors.has(slug)) {
        findings.push({
          check: 'anchors',
          level: 'error',
          where: `${doc.path}:${line}`,
          detail: `#${fragment} is not a heading in ${resolved}`,
        });
      }
    }
  }
}

/**
 * Rule IDs are the vocabulary every other document cites. An ID that an
 * Accepted ADR names but no rule table defines is the dangling-proposal class
 * the 2026-12-12 audit found (CNV-01–07, FMT-01–02, IPC-11, RST-DB-01–05).
 * Definitions are only counted in LIVING documents: an ADR proposing an ID does
 * not thereby define it.
 */
function checkRuleIds(findings, docs) {
  const defined = new Set();
  for (const doc of docs) {
    if (isHistorical(doc.path) || isVendor(doc.path)) continue;
    for (const id of definedIds(doc.masked)) defined.add(id);
  }
  for (const doc of docs) {
    if (isHistorical(doc.path) || isVendor(doc.path)) continue;
    if (doc.path.startsWith('docs/adr/')) continue; // ADRs may propose IDs
    const lines = doc.masked.split('\n');
    for (const id of citedIds(doc.masked)) {
      if (defined.has(id)) continue;
      const at = lines.findIndex((l) => l.includes(id));
      findings.push({
        check: 'rule-ids',
        level: 'error',
        where: `${doc.path}:${at + 1}`,
        detail: `${id} is cited but no rule table defines it`,
      });
    }
  }
}

/**
 * TDD §6.1 is the schema's document of record. A migration that lands without
 * updating it is how the 2026-12-12 audit found §6.1 four migrations behind.
 */
function checkMigrations(findings, tdd) {
  if (!tdd) return { migrations: 0, tables: 0 };
  const files = walk('src-tauri/migrations')
    .filter((f) => f.endsWith('.sql'))
    .sort();
  const tables = new Set();
  for (const file of files) {
    const sql = read(file);
    // A table the same migration renames away or drops is the temporary half of
    // a rebuild — `002` recreates `task_log` through `task_log_new`. That is an
    // implementation detail of the migration, not part of the schema.
    const transient = new Set();
    for (const m of sql.matchAll(
      /(?:DROP\s+TABLE\s+(?:IF\s+EXISTS\s+)?|ALTER\s+TABLE\s+)(\w+)\s*(?:RENAME\s+TO)?/gi,
    )) {
      if (/RENAME\s+TO/i.test(sql.slice(m.index, m.index + m[0].length + 40))) transient.add(m[1]);
      else transient.add(m[1]);
    }
    for (const m of sql.matchAll(/(?:CREATE|ALTER)\s+TABLE\s+(?:IF\s+NOT\s+EXISTS\s+)?(\w+)/gi)) {
      if (transient.has(m[1])) continue;
      tables.add(m[1]);
    }
  }
  for (const file of files) {
    const name = file.slice(file.lastIndexOf('/') + 1);
    if (!tdd.raw.includes(name)) {
      findings.push({
        check: 'migrations',
        level: 'error',
        where: 'docs/technical_design_document.md',
        detail: `${name} exists but the TDD never names it`,
      });
    }
  }
  for (const table of [...tables].sort()) {
    if (!tdd.raw.includes(table)) {
      findings.push({
        check: 'migrations',
        level: 'error',
        where: 'docs/technical_design_document.md §6.1',
        detail: `table \`${table}\` is not documented`,
      });
    }
  }
  return { migrations: files.length, tables: tables.size };
}

/**
 * The DOCUMENTATION side of the IPC contract only. That `CommandName` in
 * tauri.ts matches `generate_handler!` in lib.rs is already enforced by
 * src/lib/ipc-contract.guardrail.test.ts; restating it here would put one rule
 * in two places (R9). What nothing checked is that a registered command is
 * described in the TDD — the gap that let ADR-0025/0026 add six IPC names that
 * appear in no design document.
 */
function registeredCommands() {
  const lib = read('src-tauri/src/lib.rs');
  const names = new Set();
  for (const block of lib.matchAll(/generate_handler!\s*\[([\s\S]*?)\]/g)) {
    for (const command of block[1].matchAll(/commands::\w+::(\w+)/g)) names.add(command[1]);
  }
  return names;
}

function declaredEvents() {
  const decl = /export type AppEventName\s*=([\s\S]*?);/.exec(read('src/lib/tauri.ts'));
  const names = new Set();
  if (decl) for (const m of decl[1].matchAll(/'([a-z][a-z0-9-]+)'/g)) names.add(m[1]);
  return names;
}

function checkCommands(findings, tdd) {
  const commands = registeredCommands();
  const events = declaredEvents();
  if (!tdd) return { commands: commands.size, events: events.size };
  for (const name of [...commands, ...events].sort()) {
    if (tdd.raw.includes(name)) continue;
    findings.push({
      check: 'commands',
      level: 'error',
      where: 'docs/technical_design_document.md §7',
      detail: `\`${name}\` is registered at the IPC boundary but not documented`,
    });
  }
  return { commands: commands.size, events: events.size };
}

/** A hook or store that exists but is absent from its reference document. */
function checkModuleDocs(findings, check, dir, docPath) {
  if (!exists(docPath)) return 0;
  const doc = read(docPath);
  const modules = walk(dir)
    .filter((f) => f.endsWith('.ts') && !f.endsWith('.test.ts'))
    .map((f) => f.slice(f.lastIndexOf('/') + 1, -3))
    .sort();
  for (const name of modules) {
    if (doc.includes(name)) continue;
    findings.push({
      check,
      level: 'error',
      where: docPath,
      detail: `\`${name}\` exists in ${dir}/ but is not documented`,
    });
  }
  return modules.length;
}

/** ADR-0013: one version, three manifests that must agree. */
function checkVersion(findings) {
  const npm = JSON.parse(read('package.json')).version;
  const tauri = JSON.parse(read('src-tauri/tauri.conf.json')).version;
  const cargo = /^version\s*=\s*"([^"]+)"/m.exec(read('src-tauri/Cargo.toml'))?.[1];
  for (const [where, value] of Object.entries({
    'src-tauri/tauri.conf.json': tauri,
    'src-tauri/Cargo.toml': cargo,
  })) {
    if (value === npm) continue;
    findings.push({
      check: 'version',
      level: 'error',
      where,
      detail: `version "${value}" disagrees with package.json "${npm}" (ADR-0013)`,
    });
  }
  if (!read('src/lib/constants.ts').includes("from '../../package.json'")) {
    findings.push({
      check: 'version',
      level: 'error',
      where: 'src/lib/constants.ts',
      detail: 'APP_VERSION must derive from package.json, the single version source',
    });
  }
  return npm;
}

function compareVersions(a, b) {
  const pa = a.split('.').map(Number);
  const pb = b.split('.').map(Number);
  for (let i = 0; i < 3; i += 1) {
    if (pa[i] !== pb[i]) return pa[i] - pb[i];
  }
  return 0;
}

function checkChangelog(findings, docs) {
  const log = docs.find((d) => d.path === 'docs/CHANGELOG.md');
  if (!log) return 0;
  if (!log.raw.includes('## [Unreleased]')) {
    findings.push({
      check: 'changelog',
      level: 'error',
      where: 'docs/CHANGELOG.md',
      detail: 'no [Unreleased] section (GREB §10.4 Keep a Changelog format)',
    });
  }
  const releases = [...log.raw.matchAll(/^## \[(\d+\.\d+\.\d+)\]/gm)].map((m) => m[1]);
  for (let i = 1; i < releases.length; i += 1) {
    if (compareVersions(releases[i - 1], releases[i]) < 0) {
      findings.push({
        check: 'changelog',
        level: 'error',
        where: 'docs/CHANGELOG.md',
        detail: `${releases[i]} is listed above ${releases[i - 1]} — releases must descend`,
      });
    }
  }
  const index = docs.find((d) => d.path === 'docs/adr/README.md');
  if (index) {
    for (const m of index.raw.matchAll(/\[(ADR-\d{4})\]/g)) {
      if (log.raw.includes(m[1])) continue;
      findings.push({
        check: 'changelog',
        level: 'error',
        where: 'docs/CHANGELOG.md',
        detail: `${m[1]} is accepted in the index but never mentioned in the changelog`,
      });
    }
  }
  return releases.length;
}

/**
 * doc-sync's marker pass (c): a Document Metadata Date older than the last
 * change to the code the doc governs is stale by definition. WARN, not error —
 * staleness is an input to `doc-sync`, not a defect a PR should be blocked on,
 * and a gate that is red on every commit is a gate that gets disabled.
 */
const ROUTING = {
  'docs/technical_design_document.md': ['src-tauri/src', 'src/lib'],
  'docs/coding_standards.md': ['src', 'src-tauri/src'],
  'docs/technical_stack_documentation.md': ['package.json', 'src-tauri/Cargo.toml'],
  'docs/UI_UX_Documentation.md': ['src/components', 'src/stores', 'src/hooks'],
  'docs/feature_requirements_documentation.md': ['src/components', 'src-tauri/src/commands'],
  'docs/implementation_execution_plan.md': ['src', 'src-tauri/src'],
  'docs/gap_assessment_documentation.md': ['src', 'docs'],
  'docs/Github_Repository_Expectations.md': ['.github', 'scripts', 'package.json'],
  'docs/test_plan.md': ['src', 'src-tauri/tests', 'vitest.config.ts'],
  'docs/hook_implementations.md': ['src/hooks'],
  'docs/zustand_store_implementations.md': ['src/stores'],
  'docs/rust_type_definitions.md': ['src-tauri/src', 'src/lib'],
  'docs/security_threat_model.md': ['src-tauri/src/security', 'src-tauri/capabilities'],
  'docs/legal-metadata-baseline.md': ['src-tauri/src/commands/assets.rs', 'src-tauri/migrations'],
  'docs/user_guide.md': ['src/components'],
};

function checkStaleness(findings, docs) {
  if (git(['rev-parse', '--is-shallow-repository']) === 'true') return 0;
  let examined = 0;
  for (const doc of docs) {
    const paths = ROUTING[doc.path];
    if (!paths) continue;
    const meta = metadataOf(doc.raw);
    if (!meta?.fields.Date || !/^\d{4}-\d{2}-\d{2}$/.test(meta.fields.Date)) continue;
    examined += 1;
    const last = git(['log', '-1', '--format=%cs', '--', ...paths]);
    if (!last || last <= meta.fields.Date) continue;
    findings.push({
      check: 'staleness',
      level: 'warn',
      where: `${doc.path}:${meta.line}`,
      detail:
        `Document Metadata Date is ${meta.fields.Date} but ${paths.join(', ')} ` +
        `last changed ${last}`,
    });
  }
  return examined;
}

/** README must contain §14.2's required sections, in §14.2's order. */
function checkReadmeSections(findings, sections, docs) {
  const readme = docs.find((d) => d.path === 'README.md');
  if (sections === null) {
    findings.push({
      check: 'DOC-REP-01',
      level: 'error',
      where: 'docs/Github_Repository_Expectations.md',
      detail: '§14.2 README.md Required Sections could not be parsed',
    });
    return;
  }
  if (!readme) return;
  const have = [...readme.raw.matchAll(/^## (.+?)\s*$/gm)].map((m) => m[1].trim());
  let cursor = 0;
  for (const required of sections) {
    const at = have.findIndex((h, i) => i >= cursor && h.toLowerCase() === required.toLowerCase());
    if (at === -1) {
      findings.push({
        check: 'DOC-REP-01',
        level: 'error',
        where: 'README.md',
        detail: `missing the "## ${required}" section required by GREB §14.2, in order`,
      });
      continue;
    }
    cursor = at + 1;
  }
}

// ── Allowlist ──────────────────────────────────────────────────────────────
// Known, owned debt. Every entry names the check, a regex over the finding, a
// reason and the task that will retire it — so the list shrinks visibly instead
// of quietly absorbing new drift.

const ALLOWLIST_PATH = 'scripts/doc-integrity.allowlist.json';

function loadAllowlist() {
  if (!exists(ALLOWLIST_PATH)) return [];
  try {
    return JSON.parse(read(ALLOWLIST_PATH)).entries ?? [];
  } catch (error) {
    console.error(`${ALLOWLIST_PATH} is not valid JSON: ${error.message}`);
    process.exit(2);
  }
}

function applyAllowlist(findings, allowlist) {
  const used = new Set();
  for (const finding of findings) {
    const text = `${finding.where} ${finding.detail}`;
    const entry = allowlist.find(
      (e, i) => e.check === finding.check && new RegExp(e.match).test(text) && !used.has(i),
    );
    if (entry) {
      finding.allowed = true;
      finding.reason = entry.reason;
      finding.task = entry.task ?? null;
      used.add(allowlist.indexOf(entry));
    }
  }
  const stale = allowlist
    .map((entry, i) => ({ entry, i }))
    .filter(({ i }) => !used.has(i))
    .map(({ entry }) => entry);
  return stale;
}

function collectDocs() {
  const docFiles = walk('docs');
  const paths = [
    ...ROOT_DOCS.filter((p) => exists(p)),
    ...docFiles.filter((p) => p.endsWith('.md')),
  ];
  const docs = paths.map((path) => {
    const raw = read(path);
    return { path, raw, masked: maskFences(raw), lines: raw.split('\n').length };
  });
  return { docs, docFiles };
}

// ── Main ───────────────────────────────────────────────────────────────────

function main() {
  assertParsers();

  const { docs, docFiles } = collectDocs();
  const greb = docs.find((d) => d.path === 'docs/Github_Repository_Expectations.md');
  const tdd = docs.find((d) => d.path === 'docs/technical_design_document.md');
  if (!greb) {
    console.error('docs/Github_Repository_Expectations.md is missing; it is the source of truth.');
    process.exit(2);
  }

  const findings = [];
  const { present, parsed } = checkRequiredFiles(findings, greb.raw);
  checkReadmeSections(findings, readmeSections(greb.raw), docs);
  checkReadmeLinks(findings, present, docs);
  checkMetadata(findings, docs);
  checkSizeAndFormat(findings, docs, docFiles);
  checkImages(findings, docs);
  checkLinks(findings, docs, new Map(docs.map((d) => [d.path, anchorsOf(d.masked)])));
  checkRuleIds(findings, docs);
  const schema = checkMigrations(findings, tdd);
  const ipc = checkCommands(findings, tdd);
  const hooks = checkModuleDocs(findings, 'hooks', 'src/hooks', 'docs/hook_implementations.md');
  const stores = checkModuleDocs(
    findings,
    'stores',
    'src/stores',
    'docs/zustand_store_implementations.md',
  );
  const version = checkVersion(findings);
  const releases = checkChangelog(findings, docs);
  checkStaleness(findings, docs);

  const allowlist = loadAllowlist();
  for (const entry of applyAllowlist(findings, allowlist)) {
    findings.push({
      check: 'allowlist',
      level: 'warn',
      where: ALLOWLIST_PATH,
      detail: `/${entry.match}/ (${entry.check}) matches nothing — remove the entry`,
    });
  }

  // Anti-vacuous: a parser that matched nothing would otherwise report PASS.
  const thin = [];
  if (docs.length < 20) thin.push(`only ${docs.length} documents scanned`);
  if (parsed < 12) thin.push(`only ${parsed} rows parsed from GREB §14.1`);
  if (schema.migrations < 5) thin.push(`only ${schema.migrations} migrations found`);
  if (ipc.commands < 20) thin.push(`only ${ipc.commands} registered commands found`);
  if (hooks < 10) thin.push(`only ${hooks} hooks found`);
  if (stores < 3) thin.push(`only ${stores} stores found`);
  if (thin.length > 0) {
    console.error('Refusing to report a verdict on an implausibly small sample:');
    for (const line of thin) console.error(`  - ${line}`);
    process.exit(1);
  }

  const blocking = findings.filter((f) => !f.allowed && f.level === 'error');
  const warned = findings.filter((f) => !f.allowed && f.level === 'warn');
  const allowed = findings.filter((f) => f.allowed);

  if (JSON_OUT) {
    console.log(JSON.stringify({ version, findings, releases }, null, 2));
    process.exit(blocking.length > 0 && !REPORT ? 1 : 0);
  }

  console.log(
    `Documentation integrity — app version ${version}, ${docs.length} documents, ` +
      `${releases} changelog releases`,
  );
  console.log('\nCheck verdicts:');
  for (const check of CHECKS) {
    const rows = findings.filter((f) => f.check === check.id);
    const failed = rows.filter((f) => !f.allowed && f.level === 'error').length;
    const warn = rows.filter((f) => !f.allowed && f.level === 'warn').length;
    const owned = rows.filter((f) => f.allowed).length;
    const verdict = failed > 0 ? 'FAIL' : warn > 0 ? 'WARN' : 'PASS';
    const note = [
      failed ? `${failed} failing` : null,
      warn ? `${warn} warning` : null,
      owned ? `${owned} allowlisted` : null,
    ]
      .filter(Boolean)
      .join(', ');
    console.log(`  ${verdict}  ${check.id.padEnd(11)} ${check.title}${note ? `  (${note})` : ''}`);
  }

  const printGroup = (title, rows) => {
    if (rows.length === 0) return;
    console.error(`\n${title} (${rows.length}):`);
    for (const f of rows) console.error(`  [${f.check}] ${f.where} — ${f.detail}`);
  };
  printGroup('Findings', blocking);
  printGroup('Warnings', warned);
  if (REPORT) printGroup('Allowlisted (owned debt)', allowed);

  if (blocking.length === 0) {
    const warnNote = warned.length > 0 ? ` (${warned.length} warning(s))` : '';
    const allowNote = allowed.length > 0 ? `, ${allowed.length} allowlisted` : '';
    console.log(`\nAll documentation checks pass${warnNote}${allowNote}.`);
    process.exit(0);
  }
  console.error(
    `\n${blocking.length} documentation violation(s). Fix them, or add an entry to\n` +
      `${ALLOWLIST_PATH} with a reason and the task that will retire it.`,
  );
  process.exit(REPORT ? 0 : 1);
}

main();
