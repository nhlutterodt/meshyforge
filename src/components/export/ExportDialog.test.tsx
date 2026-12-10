// @vitest-environment jsdom

import '@testing-library/jest-dom/vitest';

import { cleanup, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { type AssetRow, type FormatInfo, UNRECORDED_RIGHTS } from '@lib/meshy-types';

const mocks = vi.hoisted(() => ({
  save: vi.fn(),
  useCreateConvert: vi.fn(),
  convertMutate: vi.fn(),
  useExportAsset: vi.fn(),
  exportMutateAsync: vi.fn(),
  useFormatCatalog: vi.fn(),
  useConvertAssetLocal: vi.fn(),
  convertLocalMutateAsync: vi.fn(),
  handleMutationError: vi.fn(),
}));

vi.mock('@lib/tauri', () => ({
  invoke: vi.fn(),
  onEvent: vi.fn(),
  assetUrl: vi.fn((p: string) => p),
  saveFileDialog: mocks.save,
}));

vi.mock('sonner', () => {
  const toastFn = vi.fn();
  return {
    toast: Object.assign(toastFn, {
      success: vi.fn(),
      error: vi.fn(),
      info: vi.fn(),
    }),
  };
});

vi.mock('@hooks/useMeshyApi', () => ({
  useCreateConvert: mocks.useCreateConvert,
}));

vi.mock('@hooks/useExportAsset', () => ({
  useExportAsset: mocks.useExportAsset,
}));

vi.mock('@hooks/useFormatCatalog', () => ({
  useFormatCatalog: mocks.useFormatCatalog,
}));

vi.mock('@hooks/useConvertAssetLocal', () => ({
  useConvertAssetLocal: mocks.useConvertAssetLocal,
}));

vi.mock('@lib/errors', () => ({
  handleMutationError: mocks.handleMutationError,
}));

/** The registry rows the dialog reads, in the backend's (stable) order. */
function catalogEntry(key: string, local: boolean): FormatInfo {
  return {
    key,
    label: key.toUpperCase(),
    kind: 'model',
    extensions: [key],
    mime: 'application/octet-stream',
    localConvertSource: local,
    localConvertTarget: local,
    remoteConvertTarget: true,
  };
}

const CATALOG: FormatInfo[] = [
  catalogEntry('glb', true),
  catalogEntry('fbx', false),
  catalogEntry('obj', true),
  catalogEntry('usdz', false),
  catalogEntry('stl', true),
  catalogEntry('3mf', false),
];

import { toast } from 'sonner';
import { ExportDialog } from './ExportDialog';

function makeAsset(overrides: Partial<AssetRow> = {}): AssetRow {
  return {
    id: 'task-abc',
    rights: UNRECORDED_RIGHTS,
    taskType: 'text-to-3d',
    status: 'SUCCEEDED',
    progress: 100,
    consumedCredits: 5,
    filePaths: { glb: '/data/assets/task-abc/model.glb' },
    texturePaths: [],
    notes: '',
    tags: [],
    createdAt: 1000,
    startedAt: 1000,
    finishedAt: 1000,
    downloadedAt: 1000,
    hasTextures: false,
    hasRig: false,
    hasAnimation: false,
    favorite: false,
    lastViewedAt: 0,
    ...overrides,
  };
}

beforeEach(() => {
  vi.clearAllMocks();
  mocks.useCreateConvert.mockReturnValue({ mutate: mocks.convertMutate, isPending: false });
  mocks.useExportAsset.mockReturnValue({
    mutateAsync: mocks.exportMutateAsync,
    isPending: false,
  });
  mocks.useFormatCatalog.mockReturnValue({ data: CATALOG });
  mocks.useConvertAssetLocal.mockReturnValue({
    mutateAsync: mocks.convertLocalMutateAsync,
    isPending: false,
  });
});

async function selectFormat(user: ReturnType<typeof userEvent.setup>, label: string) {
  await user.click(screen.getByLabelText('Format'));
  await user.click(await screen.findByRole('option', { name: label }));
}

afterEach(() => {
  cleanup();
});

describe('ExportDialog', () => {
  it('opens with format selection dropdown and Export button visible', () => {
    render(<ExportDialog isOpen={true} onClose={vi.fn()} asset={makeAsset()} />);

    expect(screen.getByText('Export Asset')).toBeInTheDocument();
    expect(screen.getByLabelText('Format')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /^export$/i })).toBeInTheDocument();
  });

  it('calls onClose when Cancel button is clicked', async () => {
    const user = userEvent.setup();
    const onClose = vi.fn();

    render(<ExportDialog isOpen={true} onClose={onClose} asset={makeAsset()} />);

    await user.click(screen.getByRole('button', { name: /cancel/i }));

    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it('disables a format not present in the asset file_paths and shows the tooltip', async () => {
    const user = userEvent.setup();
    render(<ExportDialog isOpen={true} onClose={vi.fn()} asset={makeAsset()} />);

    await user.click(screen.getByLabelText('Format'));

    const fbxOption = await screen.findByRole('option', { name: 'FBX' });
    expect(fbxOption).toHaveAttribute('aria-disabled', 'true');
    expect(fbxOption).toHaveAttribute('title', 'Not generated for this asset');
  });

  it('does not disable a format present in the asset file_paths', async () => {
    const user = userEvent.setup();
    render(<ExportDialog isOpen={true} onClose={vi.fn()} asset={makeAsset()} />);

    await user.click(screen.getByLabelText('Format'));

    const glbOption = await screen.findByRole('option', { name: 'GLB' });
    expect(glbOption).not.toHaveAttribute('aria-disabled', 'true');
  });

  it('shows the "Generate & Export" affordance instead of Export when the selected format is missing', () => {
    render(<ExportDialog isOpen={true} onClose={vi.fn()} asset={makeAsset({ filePaths: {} })} />);

    expect(screen.queryByRole('button', { name: /^export$/i })).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: /generate & export/i })).toBeInTheDocument();
  });

  it('exports the already-downloaded format directly: picks a destination and calls export_asset', async () => {
    const user = userEvent.setup();
    const onClose = vi.fn();
    mocks.save.mockResolvedValue('/home/user/model.glb');
    mocks.exportMutateAsync.mockResolvedValue(undefined);

    render(<ExportDialog isOpen={true} onClose={onClose} asset={makeAsset()} />);

    await user.click(screen.getByRole('button', { name: /^export$/i }));

    await waitFor(() => {
      expect(mocks.exportMutateAsync).toHaveBeenCalledWith({
        path: '/data/assets/task-abc/model.glb',
        destinationPath: '/home/user/model.glb',
        assetId: 'task-abc',
      });
    });
    await waitFor(() => {
      expect(toast.success).toHaveBeenCalledWith('Exported GLB to /home/user/model.glb');
      expect(onClose).toHaveBeenCalledTimes(1);
    });
  });

  it('exports a role-keyed artifact when only a non-primary local path exists', async () => {
    // ADR-0015 step 3 (TPC-04) regression: armature/motion/variant outputs are
    // stored under role-qualified keys (`armature.glb`), not the bare format
    // key. They must stay exportable instead of falling through to a paid
    // Convert (review finding on PR #14).
    const user = userEvent.setup();
    mocks.save.mockResolvedValue('/home/user/armature.glb');
    mocks.exportMutateAsync.mockResolvedValue(undefined);

    render(
      <ExportDialog
        isOpen={true}
        onClose={vi.fn()}
        asset={makeAsset({ filePaths: { 'armature.glb': '/data/assets/task-abc/armature.glb' } })}
      />,
    );

    await user.click(screen.getByRole('button', { name: /^export$/i }));

    await waitFor(() => {
      expect(mocks.exportMutateAsync).toHaveBeenCalledWith({
        path: '/data/assets/task-abc/armature.glb',
        destinationPath: '/home/user/armature.glb',
        assetId: 'task-abc',
      });
    });
  });

  it('shows an error toast when export_asset fails', async () => {
    const user = userEvent.setup();
    mocks.save.mockResolvedValue('/home/user/model.glb');
    mocks.exportMutateAsync.mockRejectedValue(new Error('copy failed'));

    render(<ExportDialog isOpen={true} onClose={vi.fn()} asset={makeAsset()} />);

    await user.click(screen.getByRole('button', { name: /^export$/i }));

    await waitFor(() => {
      expect(toast.error).toHaveBeenCalledWith('Export failed');
    });
  });

  it('does not call export_asset when the user cancels the save dialog', async () => {
    const user = userEvent.setup();
    mocks.save.mockResolvedValue(null);

    render(<ExportDialog isOpen={true} onClose={vi.fn()} asset={makeAsset()} />);

    await user.click(screen.getByRole('button', { name: /^export$/i }));

    await waitFor(() => expect(mocks.save).toHaveBeenCalled());
    expect(mocks.exportMutateAsync).not.toHaveBeenCalled();
  });

  it('fires useCreateConvert with the input task id and target format on "Generate & Export"', async () => {
    const user = userEvent.setup();
    mocks.save.mockResolvedValue('/home/user/model.fbx');

    render(<ExportDialog isOpen={true} onClose={vi.fn()} asset={makeAsset({ filePaths: {} })} />);

    await user.click(screen.getByRole('button', { name: /generate & export/i }));

    await waitFor(() => {
      expect(mocks.convertMutate).toHaveBeenCalledWith(
        { inputTaskId: 'task-abc', targetFormats: ['glb'] },
        expect.objectContaining({ onSuccess: expect.any(Function), onError: expect.any(Function) }),
      );
    });
  });

  it('automatically exports once the generated format appears as a local path in file_paths', async () => {
    mocks.save.mockResolvedValue('/home/user/model.glb');
    mocks.exportMutateAsync.mockResolvedValue(undefined);
    mocks.convertMutate.mockImplementation((_body, { onSuccess }) => onSuccess());

    const onClose = vi.fn();
    const { rerender } = render(
      <ExportDialog isOpen={true} onClose={onClose} asset={makeAsset({ filePaths: {} })} />,
    );

    const user = userEvent.setup();
    await user.click(screen.getByRole('button', { name: /generate & export/i }));

    // Simulate useActiveTaskPolling downloading the new format and the
    // parent's useAssets() query handing ExportDialog a fresh asset prop.
    rerender(
      <ExportDialog
        isOpen={true}
        onClose={onClose}
        asset={makeAsset({
          filePaths: { glb: '/data/assets/task-abc/model.glb' },
        })}
      />,
    );

    await waitFor(() => {
      expect(mocks.exportMutateAsync).toHaveBeenCalledWith({
        path: '/data/assets/task-abc/model.glb',
        destinationPath: '/home/user/model.glb',
        assetId: 'task-abc',
      });
    });
  });
  // ─── ADR-0025: local, geometry-only conversion ─────────────────

  it('keeps a locally convertible format selectable and a remote-only one disabled', async () => {
    const user = userEvent.setup();
    render(<ExportDialog isOpen={true} onClose={vi.fn()} asset={makeAsset()} />);

    await user.click(screen.getByLabelText('Format'));

    const stl = await screen.findByRole('option', { name: 'STL' });
    expect(stl).not.toHaveAttribute('aria-disabled', 'true');
    expect(stl).toHaveAttribute('title', 'Not generated — can be converted on this device');
    // FBX cannot be written locally: FR-EXP-03-F3 still applies to it.
    const fbx = await screen.findByRole('option', { name: 'FBX' });
    expect(fbx).toHaveAttribute('aria-disabled', 'true');
    expect(fbx).toHaveAttribute('title', 'Not generated for this asset');
  });

  it('converts locally from the primary file, then exports the converted file', async () => {
    const user = userEvent.setup();
    const onClose = vi.fn();
    mocks.save.mockResolvedValue('/home/user/model.obj');
    mocks.exportMutateAsync.mockResolvedValue(null);
    mocks.convertLocalMutateAsync.mockResolvedValue({
      conversionId: 'c-1',
      outputKey: 'localConversion.obj',
      path: '/data/assets/task-abc/converted_model.obj',
      sourceFormat: 'stl',
      targetFormat: 'obj',
      vertices: 3,
      triangles: 1,
      outputBytes: 120,
      outputSha256: 'abc',
      dropped: ['materials', 'textures'],
      reused: false,
    });

    render(
      <ExportDialog
        isOpen={true}
        onClose={onClose}
        asset={makeAsset({ filePaths: { stl: '/data/assets/task-abc/model.stl' } })}
      />,
    );
    await selectFormat(user, 'OBJ');

    // Both routes are offered: the paid full conversion and the free local one.
    expect(screen.getByRole('button', { name: /generate & export/i })).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: /convert locally & export/i }));

    await waitFor(() => {
      expect(mocks.convertLocalMutateAsync).toHaveBeenCalledWith({
        assetId: 'task-abc',
        sourceKey: 'stl',
        targetFormat: 'obj',
      });
      expect(mocks.exportMutateAsync).toHaveBeenCalledWith({
        path: '/data/assets/task-abc/converted_model.obj',
        destinationPath: '/home/user/model.obj',
        assetId: 'task-abc',
      });
    });
    expect(toast.info).toHaveBeenCalledWith(
      'Converted geometry only. Not carried over: materials, textures.',
    );
    expect(mocks.convertMutate).not.toHaveBeenCalled();
    await waitFor(() => expect(onClose).toHaveBeenCalledTimes(1));
  });

  it('prefers GLB as the local source when several primary files exist', async () => {
    const user = userEvent.setup();
    mocks.save.mockResolvedValue('/home/user/model.stl');
    mocks.exportMutateAsync.mockResolvedValue(null);
    mocks.convertLocalMutateAsync.mockResolvedValue({
      path: '/data/assets/task-abc/converted_model.stl',
      outputKey: 'localConversion.stl',
      dropped: [],
    });

    render(
      <ExportDialog
        isOpen={true}
        onClose={vi.fn()}
        asset={makeAsset({
          filePaths: {
            obj: '/data/assets/task-abc/model.obj',
            glb: '/data/assets/task-abc/model.glb',
          },
        })}
      />,
    );
    await selectFormat(user, 'STL');
    await user.click(screen.getByRole('button', { name: /convert locally & export/i }));

    await waitFor(() => {
      expect(mocks.convertLocalMutateAsync).toHaveBeenCalledWith(
        expect.objectContaining({ sourceKey: 'glb', targetFormat: 'stl' }),
      );
    });
    expect(toast.info).not.toHaveBeenCalled();
  });

  it('does not treat a remote URL or a role-keyed file as a local conversion source', async () => {
    const user = userEvent.setup();
    render(
      <ExportDialog
        isOpen={true}
        onClose={vi.fn()}
        asset={makeAsset({
          filePaths: {
            glb: 'https://assets.meshy.ai/model.glb',
            'armature.obj': '/data/assets/task-abc/armature.obj',
          },
        })}
      />,
    );

    expect(screen.queryByRole('button', { name: /convert locally/i })).not.toBeInTheDocument();
    await user.click(screen.getByLabelText('Format'));
    expect(await screen.findByRole('option', { name: 'STL' })).toHaveAttribute(
      'aria-disabled',
      'true',
    );
  });

  it('offers nothing local while the catalog is unavailable', async () => {
    const user = userEvent.setup();
    mocks.useFormatCatalog.mockReturnValue({ data: undefined });
    render(<ExportDialog isOpen={true} onClose={vi.fn()} asset={makeAsset()} />);

    await user.click(screen.getByLabelText('Format'));
    expect(await screen.findByRole('option', { name: 'STL' })).toHaveAttribute(
      'aria-disabled',
      'true',
    );
  });

  it('routes a local conversion failure through the error catalog and exports nothing', async () => {
    const user = userEvent.setup();
    const failure = { code: 'CONVERSION_FAILED', message: 'The file is damaged.' };
    mocks.save.mockResolvedValue('/home/user/model.stl');
    mocks.convertLocalMutateAsync.mockRejectedValue(failure);

    render(<ExportDialog isOpen={true} onClose={vi.fn()} asset={makeAsset()} />);
    await selectFormat(user, 'STL');
    await user.click(screen.getByRole('button', { name: /convert locally & export/i }));

    await waitFor(() => {
      expect(mocks.handleMutationError).toHaveBeenCalledWith(failure, 'Local conversion');
    });
    expect(mocks.exportMutateAsync).not.toHaveBeenCalled();
  });

  it('does not convert when the user cancels the save dialog', async () => {
    const user = userEvent.setup();
    mocks.save.mockResolvedValue(null);

    render(<ExportDialog isOpen={true} onClose={vi.fn()} asset={makeAsset()} />);
    await selectFormat(user, 'STL');
    await user.click(screen.getByRole('button', { name: /convert locally & export/i }));

    await waitFor(() => expect(mocks.save).toHaveBeenCalled());
    expect(mocks.convertLocalMutateAsync).not.toHaveBeenCalled();
  });

  it('exports an existing local conversion directly and says what it is', async () => {
    const user = userEvent.setup();
    mocks.save.mockResolvedValue('/home/user/model.stl');
    mocks.exportMutateAsync.mockResolvedValue(null);

    render(
      <ExportDialog
        isOpen={true}
        onClose={vi.fn()}
        asset={makeAsset({
          filePaths: {
            glb: '/data/assets/task-abc/model.glb',
            'localConversion.stl': '/data/assets/task-abc/converted_model.stl',
          },
        })}
      />,
    );
    await selectFormat(user, 'STL');

    expect(screen.getByText(/converted on this device \(geometry only\)/i)).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: /^export$/i }));

    await waitFor(() => {
      expect(mocks.exportMutateAsync).toHaveBeenCalledWith(
        expect.objectContaining({ path: '/data/assets/task-abc/converted_model.stl' }),
      );
    });
    expect(mocks.convertLocalMutateAsync).not.toHaveBeenCalled();
  });
});
