// src/hooks/useFormatCatalog.ts
// Source: ADR-0025 (format registry)

import type { FormatInfo } from '@lib/meshy-types';
import { invoke } from '@lib/tauri';
import { useQuery } from '@tanstack/react-query';

export const FORMAT_CATALOG_KEY = ['format-catalog'] as const;

/**
 * The backend format registry: which formats exist and what can be converted
 * where. It is compiled into the app, so it cannot change while the app runs —
 * fetched once and never refetched.
 *
 * A caller must treat "not loaded" as "no local conversion available" rather
 * than block on it: the catalog only ever ADDS options.
 */
export function useFormatCatalog() {
  return useQuery({
    queryKey: FORMAT_CATALOG_KEY,
    queryFn: async () => await invoke<FormatInfo[]>('get_format_catalog'),
    staleTime: Number.POSITIVE_INFINITY,
    gcTime: Number.POSITIVE_INFINITY,
    retry: 1,
  });
}
