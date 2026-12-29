// AssetPassport.test.tsx — ADR-0018/-0025: the passport surfaces three Rust
// commands that previously had no UI, renders the rights summary without naming
// the licence vocabulary, and shows what a geometry-only conversion dropped.
import { screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { renderWithProviders } from '@/test-utils';
import { AssetPassport } from '@components/gallery/AssetPassport';
import type { AssetRow } from '@lib/meshy-types';

vi.mock('@lib/tauri', () => ({ invoke: vi.fn() }));

import { invoke } from '@lib/tauri';

function makeAsset(overrides: Partial<AssetRow> = {}): AssetRow {
  return {
    id: 'task-1',
    rights: {
      planTierAtGeneration: null,
      publishedToCommunity: null,
      thirdPartyMaterialAttested: null,
      disclosurePosture: null,
      recordedAt: null,
      identifier: 'IDENTIFIER-FROM-RUST',
      reason: 'tier-unrecorded',
    },
    taskType: 'text-to-3d',
    status: 'SUCCEEDED',
    progress: 100,
    consumedCredits: 10,
    filePaths: { glb: '/data/assets/task-1/model.glb' },
    texturePaths: [],
    notes: '',
    tags: [],
    createdAt: 1,
    startedAt: 1,
    finishedAt: 1,
    downloadedAt: 1,
    hasTextures: false,
    hasRig: false,
    hasAnimation: false,
    favorite: false,
    lastViewedAt: 0,
    ...overrides,
  };
}

const FILES = [
  { key: 'glb', format: 'glb', status: 'match', reason: null, bytes: 2048 },
  { key: 'fbx', format: 'fbx', status: 'missing', reason: null, bytes: 0 },
];

const LEDGER = [
  {
    id: 'c-1',
    assetId: 'task-1',
    sourceKey: 'glb',
    sourceFormat: 'glb',
    targetFormat: 'stl',
    outputKey: 'localConversion.stl',
    status: 'succeeded',
    errorCode: null,
    inputSha256: 'a',
    outputSha256: 'b',
    inputBytes: 2048,
    outputBytes: 1024,
    vertices: 8,
    triangles: 4,
    dropped: ['materials'],
    startedAt: 1765000000000,
  },
];

describe('AssetPassport', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(invoke).mockImplementation(async (cmd: string) => {
      if (cmd === 'verify_asset_files') return FILES;
      if (cmd === 'list_asset_conversions') return LEDGER;
      return undefined;
    });
  });

  it('queries both ledger and integrity with the camelCase argument Tauri expects', async () => {
    renderWithProviders(<AssetPassport asset={makeAsset()} />);

    await waitFor(() =>
      expect(screen.getByText('1 of 2 verified · 1 need attention')).toBeInTheDocument(),
    );
    expect(invoke).toHaveBeenCalledWith('verify_asset_files', { assetId: 'task-1' });
    expect(invoke).toHaveBeenCalledWith('list_asset_conversions', { assetId: 'task-1' });
  });

  it('reports a missing file rather than hiding it', async () => {
    renderWithProviders(<AssetPassport asset={makeAsset()} />);

    // The file row itself, not just the aggregate — a hidden missing file is the
    // failure mode this panel exists to prevent.
    await waitFor(() => expect(screen.getByText('missing')).toBeInTheDocument());
    expect(screen.getByText(/need attention/)).toBeInTheDocument();
  });

  it('shows which file a conversion produced and what it dropped', async () => {
    renderWithProviders(<AssetPassport asset={makeAsset()} />);

    await waitFor(() => expect(screen.getByText(/glb → stl/)).toBeInTheDocument());
    // The drop list is the point: an STL carries no material, and a user who
    // uploaded a textured GLB needs to learn that here rather than in Blender.
    expect(screen.getByText(/dropped materials/)).toBeInTheDocument();
  });

  it('renders the rights summary without printing the identifier it was given', async () => {
    renderWithProviders(<AssetPassport asset={makeAsset()} />);

    const line = await screen.findByText(/Not established/);
    expect(line.textContent).toContain('plan tier not recorded');
    // D-1: the frontend never echoes a licence identifier back to the user.
    expect(line.textContent).not.toContain('IDENTIFIER-FROM-RUST');
  });

  it('says so when an asset has nothing on disk yet', async () => {
    vi.mocked(invoke).mockImplementation(async (cmd: string) =>
      cmd === 'verify_asset_files' ? [] : [],
    );
    renderWithProviders(<AssetPassport asset={makeAsset({ filePaths: {} })} />);

    await waitFor(() => expect(screen.getByText('Nothing downloaded yet.')).toBeInTheDocument());
    expect(screen.getByText('No conversions recorded.')).toBeInTheDocument();
  });
});
