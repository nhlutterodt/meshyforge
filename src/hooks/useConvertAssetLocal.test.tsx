import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { renderHook, waitFor } from '@testing-library/react';
import type { ReactNode } from 'react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { AssetRow } from '@lib/meshy-types';
import { ALL_ASSETS_KEY } from './assetQueryKeys';
import { useConvertAssetLocal } from './useConvertAssetLocal';
import { useFormatCatalog } from './useFormatCatalog';

vi.mock('@lib/tauri', () => ({
  invoke: vi.fn(),
}));

import { invoke } from '@lib/tauri';

function createWrapper() {
  const qc = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: false } },
  });
  function Wrapper({ children }: { children: ReactNode }) {
    return <QueryClientProvider client={qc}>{children}</QueryClientProvider>;
  }
  return { Wrapper, qc };
}

const RESULT = {
  conversionId: 'c-1',
  outputKey: 'localConversion.stl',
  path: '/data/assets/a-1/converted_model.stl',
  sourceFormat: 'glb',
  targetFormat: 'stl',
  vertices: 3,
  triangles: 1,
  outputBytes: 134,
  outputSha256: 'abc',
  dropped: ['materials'],
  reused: false,
};

describe('useConvertAssetLocal', () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it('calls convert_asset_local with the camelCase argument names Tauri expects', async () => {
    vi.mocked(invoke).mockResolvedValue(RESULT);
    const { Wrapper } = createWrapper();
    const { result } = renderHook(() => useConvertAssetLocal(), { wrapper: Wrapper });

    result.current.mutate({ assetId: 'a-1', sourceKey: 'glb', targetFormat: 'stl' });

    await waitFor(() => expect(result.current.isSuccess).toBe(true));
    expect(invoke).toHaveBeenCalledWith('convert_asset_local', {
      assetId: 'a-1',
      sourceKey: 'glb',
      targetFormat: 'stl',
    });
    expect(result.current.data).toEqual(RESULT);
  });

  it('patches the new file into the cached asset row without invalidating the list', async () => {
    vi.mocked(invoke).mockResolvedValue(RESULT);
    const { Wrapper, qc } = createWrapper();
    const rows = [
      { id: 'a-1', filePaths: { glb: '/data/assets/a-1/model.glb' } },
      { id: 'a-2', filePaths: { glb: '/data/assets/a-2/model.glb' } },
    ] as unknown as AssetRow[];
    qc.setQueryData(ALL_ASSETS_KEY, rows);
    const invalidate = vi.spyOn(qc, 'invalidateQueries');
    const { result } = renderHook(() => useConvertAssetLocal(), { wrapper: Wrapper });

    result.current.mutate({ assetId: 'a-1', sourceKey: 'glb', targetFormat: 'stl' });
    await waitFor(() => expect(result.current.isSuccess).toBe(true));

    const cached = qc.getQueryData<AssetRow[]>(ALL_ASSETS_KEY) ?? [];
    expect(cached[0]?.filePaths).toEqual({
      glb: '/data/assets/a-1/model.glb',
      'localConversion.stl': '/data/assets/a-1/converted_model.stl',
    });
    expect(cached[1]?.filePaths).toEqual({ glb: '/data/assets/a-2/model.glb' });
    // P-05 is about the asset LIST family: invalidating ['assets'] would
    // refetch every loaded page for a change to one row's fields. The passport
    // keys are per-asset by construction, so refreshing them costs one small
    // query each and is required — a completed conversion must appear in the
    // ledger without a remount. Asserted positively so a future regression that
    // drops either half fails loudly, rather than by banning all invalidation.
    const invalidatedKeys = invalidate.mock.calls.map((c) => (c[0]?.queryKey ?? []) as unknown[]);
    // TanStack matches a query key by prefix, so any call starting with 'assets'
    // is the list family — this is exactly the semantics that made P-05 expensive.
    const touchedAssetList = invalidatedKeys.some((key) => key[0] === 'assets');
    expect(touchedAssetList).toBe(false);
    expect(invalidatedKeys).toContainEqual(['asset-conversions', 'a-1']);
    expect(invalidatedKeys).toContainEqual(['asset-integrity', 'a-1']);
  });

  it('surfaces the typed envelope and does not retry', async () => {
    const failure = { code: 'CONVERSION_FAILED', message: 'The file is damaged.' };
    vi.mocked(invoke).mockRejectedValue(failure);
    const { Wrapper } = createWrapper();
    const { result } = renderHook(() => useConvertAssetLocal(), { wrapper: Wrapper });

    result.current.mutate({ assetId: 'a-1', sourceKey: 'glb', targetFormat: 'stl' });

    await waitFor(() => expect(result.current.isError).toBe(true));
    expect(result.current.error).toEqual(failure);
    expect(invoke).toHaveBeenCalledTimes(1);
  });
});

describe('useFormatCatalog', () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it('fetches the registry once and never refetches it', async () => {
    vi.mocked(invoke).mockResolvedValue([{ key: 'glb' }]);
    const { Wrapper } = createWrapper();
    const first = renderHook(() => useFormatCatalog(), { wrapper: Wrapper });
    await waitFor(() => expect(first.result.current.isSuccess).toBe(true));

    const second = renderHook(() => useFormatCatalog(), { wrapper: Wrapper });
    await waitFor(() => expect(second.result.current.isSuccess).toBe(true));

    expect(invoke).toHaveBeenCalledTimes(1);
    expect(invoke).toHaveBeenCalledWith('get_format_catalog');
  });
});
