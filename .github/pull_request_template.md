<!-- .github/pull_request_template.md -->

## Summary

<!-- One-to-three sentence description of what this PR changes and why. -->

## Build Phase

<!-- Which UI/UX build phase does this PR belong to? -->
<!-- Phase 0: Scaffold | Phase 1: Backend | Phase 2: UI Shell | Phase 3: Generation | Phase 4: Asset Library | Phase 5: Polish -->

Phase: [ ]

## Feature ID(s)

<!-- Which FRD feature IDs does this PR implement? -->
<!-- Example: FR-GEN-01, FR-GEN-02 -->

FR: [ ]

## Checklist

### TypeScript / React
- [ ] No `any` types (CSD TYP-01)
- [ ] No non-null assertions without justification (CSD TYP-03)
- [ ] All exported functions have explicit return types (CSD TYP-05)
- [ ] Components are function declarations with named exports (CSD RCT-01, RCT-02)
- [ ] Props interface is named and exported (CSD RCT-03, CMP-01)
- [ ] No component exceeds 200 lines (CSD RCT-08, CMP-07)
- [ ] No direct `@tauri-apps/api/core` imports outside `lib/tauri.ts` (CSD RCT-10, CTR-07)
- [ ] Zustand selectors use function form (CSD HOK-08, RND-05)
- [ ] TanStack Query keys are stable (CSD HOK-09, RND-06)
- [ ] `useEffect` has dependency array and cleanup (CSD HOK-04, HOK-05)
- [ ] No `console.log` in production code (CSD VAR-08)
- [ ] `cn()` used for class merging (CSD STY-08)
- [ ] No raw hex colors in className (CSD STY-01, TKN-01)
- [ ] No `dark:` prefix (CSD DRK-01)
- [ ] List items have stable keys (CSD RND-02)
- [ ] Accessibility: labels, aria-labels, focus-visible (UI/UX KBD-03, SEM-02, SEM-03)

### Rust
- [ ] No `unwrap()` or `expect()` in non-test code (CSD RST-01)
- [ ] All errors use `?` operator or explicit match (CSD RST-01)
- [ ] Error enum derives `thiserror::Error` (CSD RST-12)
- [ ] All public items have doc comments (CSD RST-06)
- [ ] All IPC structs derive `Serialize`/`Deserialize` with `rename_all = "camelCase"` (CSD RST-08)
- [ ] All SQL queries use `params![]` (CSD VAL-06)
- [ ] No `unsafe` code (CSD RST-09)
- [ ] Database access via `Database` struct only (CSD RST-15)
- [ ] Command inputs validated before API call (CSD IPC-04, VAL-01)
- [ ] No API key in log statements (CSD SEC-04)

### Testing
- [ ] New components have test files (CSD TST co-location)
- [ ] New Tauri commands have Rust tests
- [ ] Tests follow naming convention (CSD TST-01, TST-02)
- [ ] No snapshot tests (CSD TST-08)
- [ ] Coverage thresholds met

### Security
- [ ] API key not exposed to frontend (CSD SEC-02, CTR-03)
- [ ] No secrets in log statements (CSD SEC-04, SEC-06)
- [ ] Error messages sanitized (CSD SAN-01, SAN-03, SAN-04)

### Performance
- [ ] 3D Canvas uses `frameloop="demand"` (CSD PRF-01) — if applicable
- [ ] `useGLTF.clear()` on unmount (CSD PRF-03) — if applicable
- [ ] No synchronous heavy computation in `useEffect` (CSD PRF-07)
- [ ] File downloads stream to disk (CSD BPR-04) — if applicable

### Dependencies
- [ ] No new dependency added without justification (CSD PR-06)
- [ ] Lock files updated if dependencies changed (CSD GIT-07)

### IPC Contract
- [ ] If IPC contract changed: `meshy-types.ts` updated on both sides (CSD PR-05)

### Technical Debt
- [ ] If technical debt introduced: `tech-debt` issue created (CSD DEBT-01)
- [ ] No more than 2 new tech-debt items (CSD DEBT-04)

## Testing

<!-- How did you test this change? What commands did you run? -->

## Screenshots / Recordings

<!-- If UI changes were made, include before/after screenshots or screen recordings. -->

## Related Issues

<!-- Link to issues this PR closes or references. -->
<!-- Example: Closes #42, Refs #17 -->
