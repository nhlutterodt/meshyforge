// src/hooks/useConvertAssetLocal.ts
// Source: ADR-0025 (local geometry-only conversion)

import type { LocalConversionResult } from '@lib/meshy-types';
import { invoke } from '@lib/tauri';
import { useMutation, useQueryClient } from '@tanstack/react-query';
import { patchCachedAssets } from './assetQueryKeys';
import { assetConversionsKey } from './useAssetConversions';
import { assetIntegrityKey } from './useAssetIntegrity';

export interface ConvertAssetLocalArgs {
  readonly assetId: string;
  /** The `file_paths` key to read, e.g. `glb`. */
  readonly sourceKey: string;
  /** The registry key of the format to produce, e.g. `stl`. */
  readonly targetFormat: string;
}

/**
 * Converts one of an asset's downloaded 3D files to another format on this
 * device — no network call, no credits. Wraps `convert_asset_local`.
 *
 * The conversion is geometry-only; `dropped` in the result lists what it could
 * not carry. The backend never modifies the source file and registers the
 * output under its own `localConversion.<format>` key, which is patched into
 * the cached asset row here so the new file is usable without a refetch (P-05:
 * a field change is a patch, not a list invalidation).
 */
export function useConvertAssetLocal() {
  const qc = useQueryClient();

  return useMutation({
    mutationFn: async ({ assetId, sourceKey, targetFormat }: ConvertAssetLocalArgs) => {
      return await invoke<LocalConversionResult>('convert_asset_local', {
        assetId,
        sourceKey,
        targetFormat,
      });
    },

    onSuccess: (result, { assetId }) => {
      patchCachedAssets(qc, assetId, (asset) => ({
        ...asset,
        filePaths: { ...asset.filePaths, [result.outputKey]: result.path },
      }));

      // The asset row's fields changed, so it is patched — but the conversion
      // LEDGER and the on-disk file set gained a new entry, which a patch cannot
      // express. These two keys are per-asset (not prefix families), so
      // invalidating them refetches exactly one asset's rows.
      qc.invalidateQueries({ queryKey: assetConversionsKey(assetId) });
      qc.invalidateQueries({ queryKey: assetIntegrityKey(assetId) });
    },

    retry: 0,
  });
}
