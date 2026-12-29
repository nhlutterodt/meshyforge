// src/components/gallery/AssetPassport.tsx
// Source: ADR-0018 (rights derivation), ADR-0025 (conversion ledger + integrity),
// FR-GAL-10. Composite layer: reads TanStack Query, takes the asset by prop,
// writes no store state (UI/UX §4.2).

import { rightsSummary } from '@components/gallery/RightsEditor';
import { Badge } from '@components/ui/badge';
import { Skeleton } from '@components/ui/skeleton';
import { useAssetConversions } from '@hooks/useAssetConversions';
import { useAssetIntegrity } from '@hooks/useAssetIntegrity';
import type { AssetFileStatus, AssetRow, ConversionStatus, RightsRecord } from '@lib/meshy-types';
import { cn } from '@lib/utils';
import {
  CircleAlert,
  Clock,
  FileCheck2,
  GitBranch,
  Link2,
  ScrollText,
  ShieldAlert,
  ShieldCheck,
} from 'lucide-react';

interface AssetPassportProps {
  readonly asset: AssetRow;
}

/**
 * Rights line: renders the summary Rust derived, never a local re-derivation.
 *
 * D-1 / ADR-0018 and `rights-derivation.guardrail.test.ts` forbid naming a
 * licence identifier anywhere outside meshy-types.ts, so this reads the
 * `reason` FIELD (data, not vocabulary) only to choose a colour. The text is
 * always `rightsSummary()`'s own output.
 */
function Rights({ rights }: { readonly rights: RightsRecord }) {
  const undetermined = rights.reason !== null;
  const Icon = undetermined ? ShieldAlert : ShieldCheck;
  return (
    <div className="flex items-start gap-2">
      <Icon
        className={cn('mt-0.5 h-4 w-4 shrink-0', undetermined ? 'text-warning' : 'text-success')}
      />
      <div className="min-w-0">
        <p className={cn('text-sm font-medium', undetermined && 'text-warning')}>
          {rightsSummary(rights)}
        </p>
      </div>
    </div>
  );
}

const FILE_TONE: Record<AssetFileStatus, { label: string; cls: string }> = {
  match: { label: 'verified', cls: 'text-success' },
  mismatch: { label: 'changed on disk', cls: 'text-danger' },
  missing: { label: 'missing', cls: 'text-danger' },
  invalid: { label: 'unreadable', cls: 'text-danger' },
  unverifiable: { label: 'no recorded hash', cls: 'text-text-muted' },
  remote: { label: 'not downloaded', cls: 'text-text-muted' },
};

const CONVERSION_TONE: Record<ConversionStatus, string> = {
  succeeded: 'text-success',
  failed: 'text-danger',
  interrupted: 'text-warning',
  running: 'text-text-muted',
};

function kibytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(0)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export function AssetPassport({ asset }: AssetPassportProps) {
  const integrity = useAssetIntegrity(asset.id);
  const conversions = useAssetConversions(asset.id);

  const checks = integrity.data ?? [];
  const verified = checks.filter((c) => c.status === 'match').length;
  const broken = checks.filter((c) => c.status === 'mismatch' || c.status === 'missing');
  const rows = conversions.data ?? [];

  return (
    <section className="space-y-4 rounded-lg border border-border bg-bg-tertiary p-4">
      <div className="flex items-center gap-2">
        <FileCheck2 className="h-4 w-4 text-accent" />
        <h3 className="text-sm font-medium">Asset passport</h3>
      </div>

      <Rights rights={asset.rights} />

      <div className="space-y-1 text-xs text-text-secondary">
        <div className="flex gap-2">
          <GitBranch className="mt-0.5 h-3.5 w-3.5 shrink-0 text-text-muted" />
          <span>
            {asset.taskType}
            {asset.aiModel ? ` · ${asset.aiModel}` : ''} ·{' '}
            {asset.consumedCredits > 0 ? `${asset.consumedCredits} credits` : 'free'}
          </span>
        </div>
        {asset.parentTaskId ? (
          <div className="flex gap-2">
            <Link2 className="mt-0.5 h-3.5 w-3.5 shrink-0 text-text-muted" />
            <span className="truncate">
              derived from <span className="font-mono">{asset.parentTaskId}</span>
            </span>
          </div>
        ) : null}
      </div>

      <div className="space-y-1">
        <p className="text-xs font-medium text-text-muted">Files on disk</p>
        {integrity.isPending ? (
          <Skeleton className="h-4 w-32" />
        ) : checks.length === 0 ? (
          <p className="text-xs text-text-muted">Nothing downloaded yet.</p>
        ) : (
          <>
            <p className={cn('text-xs', broken.length > 0 ? 'text-danger' : 'text-success')}>
              {verified} of {checks.length} verified
              {broken.length > 0 ? ` · ${broken.length} need attention` : ''}
            </p>
            <ul className="space-y-0.5">
              {checks.map((c) => (
                <li key={c.key} className="flex items-center justify-between gap-3 text-xs">
                  <span className="truncate font-mono text-text-secondary" title={c.key}>
                    {c.key}
                  </span>
                  <span className={cn('shrink-0', FILE_TONE[c.status].cls)}>
                    {FILE_TONE[c.status].label}
                    {c.bytes > 0 ? ` · ${kibytes(c.bytes)}` : ''}
                  </span>
                </li>
              ))}
            </ul>
          </>
        )}
      </div>

      <div className="space-y-1">
        <p className="flex items-center gap-1.5 text-xs font-medium text-text-muted">
          <ScrollText className="h-3.5 w-3.5" /> Conversion history
        </p>
        {conversions.isPending ? (
          <Skeleton className="h-4 w-32" />
        ) : rows.length === 0 ? (
          <p className="text-xs text-text-muted">No conversions recorded.</p>
        ) : (
          <ul className="space-y-1">
            {rows.slice(0, 5).map((r) => (
              <li key={r.id} className="flex items-center gap-2 text-xs">
                <Badge variant="outline" className={cn('shrink-0', CONVERSION_TONE[r.status])}>
                  {r.sourceFormat} → {r.targetFormat}
                </Badge>
                <span className="truncate text-text-muted">
                  {r.status === 'succeeded'
                    ? `${kibytes(r.inputBytes)} → ${kibytes(r.outputBytes)} · ${r.triangles.toLocaleString()} tris`
                    : (r.errorCode ?? r.status)}
                  {/* Geometry-only conversion drops what it cannot carry; the
                      user needs to know a texture map did not survive. */}
                  {r.dropped.length > 0 ? ` · dropped ${r.dropped.join(', ')}` : ''}
                </span>
                <span className="ml-auto flex shrink-0 items-center gap-1 text-text-muted">
                  <Clock className="h-3 w-3" />
                  {new Date(r.startedAt).toLocaleDateString()}
                </span>
              </li>
            ))}
            {rows.length > 5 ? (
              <li className="text-xs text-text-muted">+{rows.length - 5} earlier</li>
            ) : null}
          </ul>
        )}
      </div>

      {integrity.isError || conversions.isError ? (
        <p className="flex items-center gap-1.5 text-xs text-warning">
          <CircleAlert className="h-3.5 w-3.5" />
          Some passport details could not be read.
        </p>
      ) : null}
    </section>
  );
}
