// src/hooks/useAssetConversions.ts
// Source: ADR-0025 (local conversion ledger), FR-GAL-10

import { DEFAULT_GC_TIME_MS, DEFAULT_STALE_TIME_MS } from '@lib/constants';
import type { ConversionRecord } from '@lib/meshy-types';
import { invoke } from '@lib/tauri';
import { useQuery } from '@tanstack/react-query';

/** One asset's conversion ledger rows, newest first (ordered by the backend). */
export const assetConversionsKey = (assetId: string) => ['asset-conversions', assetId] as const;

/**
 * The `asset_conversions` rows for one asset: every local or remote format
 * conversion ever attempted, with its SHA-256 input/output pair.
 *
 * Read on demand when an asset is opened rather than carried on `AssetRow`,
 * because the ledger is one-to-many and the gallery list never renders it.
 *
 * `convert_asset_local` invalidates this key on success — a finished
 * conversion must appear without a remount, and a staleTime alone would
 * silently serve the pre-conversion ledger.
 */
export function useAssetConversions(assetId: string) {
  return useQuery({
    queryKey: assetConversionsKey(assetId),
    queryFn: async () => await invoke<ConversionRecord[]>('list_asset_conversions', { assetId }),
    enabled: assetId !== '',
    staleTime: DEFAULT_STALE_TIME_MS,
    gcTime: DEFAULT_GC_TIME_MS,
    retry: 1,
  });
}
