// src/components/export/ExportDialog.tsx
// Source: FRD FR-EXP-01/03, CSD §5, ADR-0007, ADR-0025

import { Button } from '@components/ui/button';
import {
  Dialog,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@components/ui/dialog';
import { Label } from '@components/ui/label';
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@components/ui/select';
import { useConvertAssetLocal } from '@hooks/useConvertAssetLocal';
import { useExportAsset } from '@hooks/useExportAsset';
import { useFormatCatalog } from '@hooks/useFormatCatalog';
import { useCreateConvert } from '@hooks/useMeshyApi';
import { handleMutationError } from '@lib/errors';
import {
  type AssetRow,
  type ExportFormat,
  type FormatInfo,
  LOCAL_CONVERSION_ROLE,
} from '@lib/meshy-types';
import { saveFileDialog } from '@lib/tauri';
import { Download, HardDrive, Sparkles } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import { toast } from 'sonner';

interface ExportDialogProps {
  readonly isOpen: boolean;
  readonly onClose: () => void;
  readonly asset: AssetRow;
}

interface PendingExport {
  readonly format: ExportFormat;
  readonly destinationPath: string;
}

const FORMATS: { value: ExportFormat; label: string }[] = [
  { value: 'glb', label: 'GLB' },
  { value: 'fbx', label: 'FBX' },
  { value: 'obj', label: 'OBJ' },
  { value: 'stl', label: 'STL' },
  { value: 'usdz', label: 'USDZ' },
  { value: '3mf', label: '3MF' },
];

// Remote Meshy URLs (not yet downloaded to disk) can't be exported directly —
// mirrors the same http(s)/data: discrimination `assetUrl()` (lib/tauri.ts)
// already uses to tell a local file path from a remote one.
function isLocalPath(path: string): boolean {
  return !path.startsWith('http://') && !path.startsWith('https://') && !path.startsWith('data:');
}

// TPC-04 (ADR-0015 step 3) stores non-primary outputs under role-qualified
// keys (`motion.fbx`, `armature.fbx`, `formatVariant.usdz`, …) while primary
// artifacts keep the bare format key. Resolve a requested format to the best
// available LOCAL path so role-keyed outputs stay exportable — the order
// mirrors the pre-TPC-04 gap-fill precedence (primary, then motion, then the
// animation-derived variants). `presetClip-*` keys are deliberately NOT
// resolved: picking one of up to ten clips is a product decision, not a
// regression fix (they were never exportable before this change either).
//
// `localConversion` (ADR-0025) is LAST on purpose: a geometry-only local
// conversion is only ever offered when no provider artifact of that format
// exists, and must never shadow one.
const ROLE_FALLBACKS = [
  'motion',
  'armature',
  'fpsVariant',
  'formatVariant',
  'preRemeshed',
  LOCAL_CONVERSION_ROLE,
];

function localPath(value: unknown): string | null {
  return typeof value === 'string' && value.length > 0 && isLocalPath(value) ? value : null;
}

function resolveFormatPath(filePaths: Record<string, string>, format: string): string | null {
  const direct = localPath(filePaths[format]);
  if (direct) return direct;
  for (const role of ROLE_FALLBACKS) {
    const path = localPath(filePaths[`${role}.${format}`]);
    if (path) return path;
  }
  return null;
}

// ADR-0025: the `file_paths` key the local engine should read to produce
// `target`, or null when local conversion is not possible. Only PRIMARY
// artifacts (bare format keys) are candidates — an armature or a single clip is
// not "the model" — and the catalog's order makes the choice deterministic
// (GLB first: it is the richest geometry source the provider emits).
function findLocalSourceKey(
  filePaths: Record<string, string>,
  catalog: readonly FormatInfo[],
  target: string,
): string | null {
  if (!catalog.some((info) => info.key === target && info.localConvertTarget)) return null;
  const source = catalog.find(
    (info) =>
      info.localConvertSource && info.key !== target && localPath(filePaths[info.key]) !== null,
  );
  return source?.key ?? null;
}

export function ExportDialog({ isOpen, onClose, asset }: ExportDialogProps) {
  const [format, setFormat] = useState<ExportFormat>('glb');
  const [pendingExport, setPendingExport] = useState<PendingExport | null>(null);
  const exportAsset = useExportAsset();
  const convertMutation = useCreateConvert();
  const convertLocal = useConvertAssetLocal();
  // Not loaded (or failed) simply means local conversion is not offered; the
  // dialog never waits on the catalog.
  const catalog = useFormatCatalog().data ?? [];

  // filePaths crosses IPC as a parsed object (finding F2) — no re-parsing.
  const filePaths = asset.filePaths;
  const isFormatAvailable = (value: ExportFormat) => resolveFormatPath(filePaths, value) !== null;
  const pendingExportPath = pendingExport
    ? resolveFormatPath(filePaths, pendingExport.format)
    : null;

  const runExport = useCallback(
    async (path: string, destinationPath: string, targetFormat: ExportFormat) => {
      try {
        // A non-null result is the degradation ladder's WARNING: the file was
        // copied, but the rights record could not be produced. Reporting that
        // as a failure would be wrong — delivery succeeded (ADR-0019, US-1).
        const warning = await exportAsset.mutateAsync({
          path,
          destinationPath,
          assetId: asset.id,
        });
        if (warning) {
          toast.warning(warning);
        } else {
          toast.success(`Exported ${targetFormat.toUpperCase()} to ${destinationPath}`);
        }
        onClose();
      } catch {
        toast.error('Export failed');
      }
    },
    [exportAsset, asset.id, onClose],
  );

  // Once the on-demand-convert task (fired by "Generate & Export") completes
  // and useActiveTaskPolling downloads the new format, the parent's
  // useAssets() query is invalidated and this component receives a fresh
  // `asset` prop whose file_paths carries the new local path — no separate
  // polling here, this effect just reacts to that prop update.
  useEffect(() => {
    if (!pendingExport || !pendingExportPath) return;
    const { destinationPath, format: targetFormat } = pendingExport;
    setPendingExport(null);
    void runExport(pendingExportPath, destinationPath, targetFormat);
  }, [pendingExport, pendingExportPath, runExport]);

  async function pickDestination(targetFormat: ExportFormat): Promise<string | null> {
    return await saveFileDialog({
      defaultPath: `${asset.id}.${targetFormat}`,
      filters: [{ name: targetFormat.toUpperCase(), extensions: [targetFormat] }],
    });
  }

  async function handleExport() {
    const path = resolveFormatPath(filePaths, format);
    if (!path) return;
    const destinationPath = await pickDestination(format);
    if (!destinationPath) return;
    await runExport(path, destinationPath, format);
  }

  async function handleGenerateAndExport() {
    const destinationPath = await pickDestination(format);
    if (!destinationPath) return;

    convertMutation.mutate(
      { inputTaskId: asset.id, targetFormats: [format] },
      {
        onSuccess: () => {
          setPendingExport({ format, destinationPath });
          toast.info(
            `Generating ${format.toUpperCase()}... it will export automatically when ready.`,
          );
        },
        onError: () => toast.error('Failed to start conversion'),
      },
    );
  }

  // ADR-0025: free, offline, geometry-only. The file is converted, verified
  // and registered by the backend; its path is exported directly rather than
  // waiting for a refreshed `asset` prop.
  async function handleConvertLocallyAndExport(sourceKey: string) {
    const destinationPath = await pickDestination(format);
    if (!destinationPath) return;
    try {
      const result = await convertLocal.mutateAsync({
        assetId: asset.id,
        sourceKey,
        targetFormat: format,
      });
      if (result.dropped.length > 0) {
        toast.info(`Converted geometry only. Not carried over: ${result.dropped.join(', ')}.`);
      }
      await runExport(result.path, destinationPath, format);
    } catch (error) {
      handleMutationError(error, 'Local conversion');
    }
  }

  const formatIsAvailable = isFormatAvailable(format);
  const isLocalConversion =
    formatIsAvailable &&
    resolveFormatPath(filePaths, format) ===
      localPath(filePaths[`${LOCAL_CONVERSION_ROLE}.${format}`]) &&
    localPath(filePaths[format]) === null;
  const localSourceKey = formatIsAvailable ? null : findLocalSourceKey(filePaths, catalog, format);
  const isBusy =
    exportAsset.isPending ||
    convertMutation.isPending ||
    convertLocal.isPending ||
    pendingExport !== null;

  return (
    <Dialog open={isOpen} onOpenChange={(open) => !open && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Export Asset</DialogTitle>
        </DialogHeader>
        <div className="space-y-4 py-4">
          <div className="space-y-2">
            <Label htmlFor="export-format">Format</Label>
            <Select value={format} onValueChange={(v) => setFormat((v ?? 'glb') as ExportFormat)}>
              <SelectTrigger id="export-format" className="w-full">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {FORMATS.map((f) => {
                  // FR-EXP-03-F2/F3: a format that was not generated stays
                  // disabled — unless it can be produced on this device for
                  // free (ADR-0025), in which case it is selectable and says so.
                  const available = isFormatAvailable(f.value);
                  const convertible =
                    !available && findLocalSourceKey(filePaths, catalog, f.value) !== null;
                  let title: string | undefined;
                  if (convertible) title = 'Not generated — can be converted on this device';
                  else if (!available) title = 'Not generated for this asset';
                  return (
                    <SelectItem
                      key={f.value}
                      value={f.value}
                      disabled={!available && !convertible}
                      title={title}
                    >
                      {f.label}
                    </SelectItem>
                  );
                })}
              </SelectContent>
            </Select>
          </div>
          {formatIsAvailable ? (
            <p className="text-sm text-text-muted">
              {isLocalConversion
                ? `The ${format.toUpperCase()} file converted on this device (geometry only) will be copied to your chosen destination.`
                : `The local ${format.toUpperCase()} file will be copied to your chosen destination.`}
            </p>
          ) : localSourceKey ? (
            <p className="text-sm text-text-muted">
              Not generated for this asset. It can be converted from the{' '}
              {localSourceKey.toUpperCase()} file on this device for free — geometry only:
              materials, textures, rigs and animations are not carried over. Generating it with
              Meshy instead uses a Convert credit.
            </p>
          ) : (
            <p className="text-sm text-text-muted">
              Not generated for this asset. Generating {format.toUpperCase()} uses a Meshy Convert
              credit and will export automatically once ready.
            </p>
          )}
        </div>
        <DialogFooter>
          <Button variant="ghost" onClick={onClose}>
            Cancel
          </Button>
          {formatIsAvailable ? (
            <Button onClick={handleExport} disabled={isBusy}>
              <Download className="mr-1 h-4 w-4" />
              {exportAsset.isPending ? 'Exporting...' : 'Export'}
            </Button>
          ) : (
            <>
              <Button
                variant="secondary"
                className="border border-dashed border-primary text-primary"
                onClick={handleGenerateAndExport}
                disabled={isBusy}
              >
                <Sparkles className="mr-1 h-4 w-4" />
                {convertMutation.isPending ? 'Starting...' : 'Generate & Export'}
              </Button>
              {localSourceKey ? (
                <Button
                  onClick={() => void handleConvertLocallyAndExport(localSourceKey)}
                  disabled={isBusy}
                >
                  <HardDrive className="mr-1 h-4 w-4" />
                  {convertLocal.isPending ? 'Converting...' : 'Convert Locally & Export'}
                </Button>
              ) : null}
            </>
          )}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
