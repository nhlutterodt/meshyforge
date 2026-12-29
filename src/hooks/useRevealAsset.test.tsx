// useRevealAsset.test.tsx — the picker is the whole safety story: passing a
// provider URL to reveal_in_file_manager always fails the backend's
// canonicalisation guard, so an undownloaded asset must show a disabled button
// rather than an error toast.
import { renderHook } from '@testing-library/react';
import type { ReactNode } from 'react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { Providers, createTestQueryClient } from '@/test-utils';
import { pickRevealablePath, useRevealAsset } from './useRevealAsset';

vi.mock('@lib/tauri', () => ({ invoke: vi.fn() }));

import { invoke } from '@lib/tauri';

function createQueryWrapper() {
  const client = createTestQueryClient();
  return {
    Wrapper: ({ children }: { children: ReactNode }) => (
      <Providers client={client}>{children}</Providers>
    ),
  };
}

describe('pickRevealablePath', () => {
  it('prefers the primary GLB over other local roles', () => {
    expect(
      pickRevealablePath({
        fbx: '/data/assets/a/model.fbx',
        glb: '/data/assets/a/model.glb',
      }),
    ).toBe('/data/assets/a/model.glb');
  });

  it('never returns a provider URL, because the backend would reject it', () => {
    expect(pickRevealablePath({ glb: 'https://meshy.example/signed/thing.glb' })).toBeNull();
  });

  it('returns an available non-GLB local file when there is no GLB', () => {
    expect(pickRevealablePath({ stl: '/data/assets/a/m.stl' })).toBe('/data/assets/a/m.stl');
  });

  it('returns null for an empty map', () => {
    expect(pickRevealablePath({})).toBeNull();
  });
});

describe('useRevealAsset', () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it('calls reveal_in_file_manager with a path argument and never retries', async () => {
    vi.mocked(invoke).mockResolvedValue(undefined);
    const { Wrapper } = createQueryWrapper();
    const { result } = renderHook(() => useRevealAsset(), { wrapper: Wrapper });

    result.current.mutate('/data/assets/a/model.glb');
    await vi.waitFor(() => expect(result.current.isSuccess).toBe(true));

    expect(invoke).toHaveBeenCalledWith('reveal_in_file_manager', {
      path: '/data/assets/a/model.glb',
    });
  });

  it('reports the failure instead of swallowing it', async () => {
    vi.mocked(invoke).mockRejectedValue(new Error('path outside data dir'));
    const { Wrapper } = createQueryWrapper();
    const { result } = renderHook(() => useRevealAsset(), { wrapper: Wrapper });

    result.current.mutate('/etc/passwd');
    await vi.waitFor(() => expect(result.current.isError).toBe(true));
    expect(result.current.failureCount).toBe(1);
  });
});
