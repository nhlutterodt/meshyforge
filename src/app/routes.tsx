// src/app/routes.tsx
// Source: UI/UX §12.4, FRD FR-SET-02

import { ErrorBoundary } from '@components/common/ErrorBoundary';
import { AssetDetail } from '@components/gallery/AssetDetail';
import { AssetGrid } from '@components/gallery/AssetGrid';
import { SearchBar } from '@components/gallery/SearchBar';
import { TagFilter } from '@components/gallery/TagFilter';
import { AboutPanel } from '@components/settings/AboutPanel';
import { ApiKeyManager } from '@components/settings/ApiKeyManager';
import { PreferencesPanel } from '@components/settings/PreferencesPanel';
import { TaskMonitor } from '@components/tasks/TaskMonitor';
import { Separator } from '@components/ui/separator';
import { Skeleton } from '@components/ui/skeleton';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@components/ui/tabs';
import { useActiveTaskPolling } from '@hooks/useActiveTaskPolling';
import { useAllTags } from '@hooks/useAllTags';
import { useKeyboardShortcuts } from '@hooks/useKeyboardShortcuts';
import { useNotifications } from '@hooks/useNotifications';
import { useAppStore } from '@stores/appStore';
import type { ReactNode } from 'react';
import { Suspense, lazy, useState } from 'react';

// A crash in one generate panel should not take down the whole app — the
// sidebar, tabs, and other panels stay usable. See docs/LESSONS_LEARNED.md.
function GeneratePanelFallback() {
  return (
    <div className="mx-auto max-w-2xl space-y-2 py-8 text-center">
      <p className="text-sm font-medium text-text-primary">Something went wrong in this panel.</p>
      <p className="text-sm text-text-muted">
        Switch to another tab and back, or restart the app if the problem persists.
      </p>
    </div>
  );
}

// The nine generate panels are lazy-loaded so only the active tab's code is
// fetched — BDL-03: "The Creative Lab panel is loaded only when the user
// navigates to the Creative Lab tab." `TabsContent` unmounts inactive panels, so
// at most one panel chunk is live per visit, and React caches the resolved
// module across tab switches (no refetch on return).
//
// Every panel is a NAMED export, hence the `.then((m) => ({ default: m.X }))`
// form — the same idiom AssetDetail.tsx uses for the 3D preview. The snippet in
// §6.3 (`React.lazy(() => import('./X'))`) assumed a default export and would
// resolve to `undefined`.
//
// A rejected import is NOT caught here (unlike the 3D preview): it propagates to
// the wrapping ErrorBoundary, which renders GeneratePanelFallback. That is the
// intended containment — one broken panel must not take down the sidebar/tabs.
const TextTo3DPanel = lazy(() =>
  import('@components/generate/TextTo3DPanel').then((m) => ({ default: m.TextTo3DPanel })),
);
const ImageTo3DPanel = lazy(() =>
  import('@components/generate/ImageTo3DPanel').then((m) => ({ default: m.ImageTo3DPanel })),
);
const MultiImagePanel = lazy(() =>
  import('@components/generate/MultiImagePanel').then((m) => ({ default: m.MultiImagePanel })),
);
const PostProcessPanel = lazy(() =>
  import('@components/generate/PostProcessPanel').then((m) => ({ default: m.PostProcessPanel })),
);
const RiggingPanel = lazy(() =>
  import('@components/generate/RiggingPanel').then((m) => ({ default: m.RiggingPanel })),
);
const AnimationPanel = lazy(() =>
  import('@components/generate/AnimationPanel').then((m) => ({ default: m.AnimationPanel })),
);
const ImageGenPanel = lazy(() =>
  import('@components/generate/ImageGenPanel').then((m) => ({ default: m.ImageGenPanel })),
);
const PrintPanel = lazy(() =>
  import('@components/generate/PrintPanel').then((m) => ({ default: m.PrintPanel })),
);
const CreativeLabPanel = lazy(() =>
  import('@components/generate/CreativeLabPanel').then((m) => ({ default: m.CreativeLabPanel })),
);

/** Shown while a panel chunk resolves. Panels load from the embedded local
 *  bundle, so this is a first-visit flash, not a network wait. */
function PanelSkeleton() {
  return (
    <div aria-busy="true" className="mx-auto max-w-2xl space-y-3 py-8">
      <Skeleton className="h-8 w-full" />
      <Skeleton className="h-40 w-full" />
    </div>
  );
}

/** One containment boundary per panel: a crash OR a failed chunk load stays
 *  inside the active tab. ErrorBoundary must wrap Suspense — a rejected
 *  `import()` surfaces as a render error, which only an ancestor boundary sees. */
function PanelBoundary({ children }: { readonly children: ReactNode }) {
  return (
    <ErrorBoundary fallback={<GeneratePanelFallback />}>
      <Suspense fallback={<PanelSkeleton />}>{children}</Suspense>
    </ErrorBoundary>
  );
}

export function Routes() {
  const activeView = useAppStore((s) => s.activeView);
  const activeGenerateTab = useAppStore((s) => s.activeGenerateTab);
  const setActiveGenerateTab = useAppStore((s) => s.setActiveGenerateTab);
  const selectedAssetId = useAppStore((s) => s.selectedAssetId);
  const setSelectedAsset = useAppStore((s) => s.setSelectedAsset);

  const [searchQuery, setSearchQuery] = useState('');
  const [activeTag, setActiveTag] = useState<string | null>(null);
  const allTags = useAllTags();

  // Mount notification listener
  useNotifications();
  // Mount keyboard shortcuts
  useKeyboardShortcuts();
  // Track all active tasks globally (works on any view): SSE streaming when
  // `useSseStreaming` is on, interval polling otherwise (WU-G / F4).
  useActiveTaskPolling();

  switch (activeView) {
    case 'generate':
      return (
        <Tabs
          value={activeGenerateTab}
          onValueChange={(v) => setActiveGenerateTab(v as typeof activeGenerateTab)}
          className="w-full"
        >
          <TabsList className="grid grid-cols-9">
            <TabsTrigger value="text-to-3d">Text→3D</TabsTrigger>
            <TabsTrigger value="image-to-3d">Image→3D</TabsTrigger>
            <TabsTrigger value="multi-image">Multi</TabsTrigger>
            <TabsTrigger value="post-process">Post</TabsTrigger>
            <TabsTrigger value="rigging">Rig</TabsTrigger>
            <TabsTrigger value="animation">Animate</TabsTrigger>
            <TabsTrigger value="image-gen">Image</TabsTrigger>
            <TabsTrigger value="print">Print</TabsTrigger>
            <TabsTrigger value="creative-lab">Lab</TabsTrigger>
          </TabsList>
          <TabsContent value="text-to-3d">
            <PanelBoundary>
              <TextTo3DPanel />
            </PanelBoundary>
          </TabsContent>
          <TabsContent value="image-to-3d">
            <PanelBoundary>
              <ImageTo3DPanel />
            </PanelBoundary>
          </TabsContent>
          <TabsContent value="multi-image">
            <PanelBoundary>
              <MultiImagePanel />
            </PanelBoundary>
          </TabsContent>
          <TabsContent value="post-process">
            <PanelBoundary>
              <PostProcessPanel />
            </PanelBoundary>
          </TabsContent>
          <TabsContent value="rigging">
            <PanelBoundary>
              <RiggingPanel />
            </PanelBoundary>
          </TabsContent>
          <TabsContent value="animation">
            <PanelBoundary>
              <AnimationPanel />
            </PanelBoundary>
          </TabsContent>
          <TabsContent value="image-gen">
            <PanelBoundary>
              <ImageGenPanel />
            </PanelBoundary>
          </TabsContent>
          <TabsContent value="print">
            <PanelBoundary>
              <PrintPanel />
            </PanelBoundary>
          </TabsContent>
          <TabsContent value="creative-lab">
            <PanelBoundary>
              <CreativeLabPanel />
            </PanelBoundary>
          </TabsContent>
        </Tabs>
      );

    case 'gallery':
      return selectedAssetId ? (
        <AssetDetail assetId={selectedAssetId} onBack={() => setSelectedAsset(null)} />
      ) : (
        <div className="space-y-4">
          <h2 className="text-lg font-semibold">Gallery</h2>
          <div className="flex items-center justify-between gap-4">
            <SearchBar onSearch={setSearchQuery} />
            <TagFilter
              tags={allTags.data ?? []}
              selectedTag={activeTag}
              onTagChange={setActiveTag}
            />
          </div>
          <AssetGrid
            searchQuery={searchQuery}
            activeTag={activeTag}
            onSelectAsset={(id) => setSelectedAsset(id)}
          />
        </div>
      );

    case 'tasks':
      return <TaskMonitor />;

    case 'settings':
      return (
        <div className="mx-auto max-w-2xl space-y-8">
          <h2 className="text-lg font-semibold">Settings</h2>
          <ApiKeyManager />
          <Separator />
          <PreferencesPanel />
          <Separator />
          <AboutPanel />
        </div>
      );

    default:
      return null;
  }
}
