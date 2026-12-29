// src/hooks/useAssetIntegrity.ts
// Source: ADR-0025 (verify_asset_files), FR-GAL-10

import { DEFAULT_GC_TIME_MS, DEFAULT_STALE_TIME_MS } from '@lib/constants';
import type { AssetFileCheck } from '@lib/meshy-types';
import { invoke } from '@lib/tauri';
import { useQuery } from '@tanstack/react-query';

/** One asset's per-file integrity verdicts. */
export const assetIntegrityKey = (assetId: string) => ['asset-integrity', assetId] as const;

/**
 * Checks every managed file of one asset on disk: size, SHA-256 where the
 * backend has a recorded digest, and a verdict per file.
 *
 * This is deliberately NOT run on gallery load — it hashes files, so it belongs
 * to the moment a user asks "is this asset actually complete?" (the Passport
 * panel) or to an explicit download completion. `refetchInterval` is unset for
 * the same reason: nothing here changes while the panel is open unless the user
 * acts on the asset.
 *
 * A `null` result means the command has not run yet (`enabled` was false), which
 * is distinct from an empty array meaning "this asset has no managed files".
 */
export function useAssetIntegrity(assetId: string) {
  return useQuery({
    queryKey: assetIntegrityKey(assetId),
    queryFn: async () => await invoke<AssetFileCheck[]>('verify_asset_files', { assetId }),
    enabled: assetId !== '',
    staleTime: DEFAULT_STALE_TIME_MS,
    gcTime: DEFAULT_GC_TIME_MS,
    retry: 1,
  });
}
