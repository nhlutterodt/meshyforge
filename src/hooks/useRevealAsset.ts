// src/hooks/useRevealAsset.ts
// Source: FR-GAL-10-F3, ADR-0025 (path canonicalisation)

import { invoke } from '@lib/tauri';
import { useMutation } from '@tanstack/react-query';

/**
 * Opens the OS file manager with one downloaded asset file selected.
 *
 * Takes an absolute-on-disk path, NOT a provider URL: the backend canonicalises
 * it against the app data dir and refuses anything outside it (the VAL path
 * traversal guard), so a not-yet-downloaded `https://…` value always fails.
 * Callers pick a local path from `AssetRow.filePaths` and disable the control
 * when none exists.
 *
 * Purely a view action — it changes no app state, so nothing is invalidated.
 */
export function useRevealAsset() {
  return useMutation({
    mutationFn: async (path: string) => {
      return await invoke<void>('reveal_in_file_manager', { path });
    },
    onError: (error) => {
      console.error('Failed to reveal asset in file manager:', error);
    },
    retry: 0,
  });
}

/**
 * Pick a revealable file from an asset's role-keyed path map.
 *
 * Prefers the primary GLB (the canonical artifact), then any other local path,
 * skipping provider URLs which cannot be revealed. Exported for the component's
 * disabled state and for direct testing.
 */
export function pickRevealablePath(filePaths: Record<string, string>): string | null {
  const local = Object.values(filePaths).filter((p) => !/^https?:\/\//i.test(p));
  if (local.length === 0) return null;
  return local.find((p) => p.toLowerCase().endsWith('.glb')) ?? (local[0] as string);
}
