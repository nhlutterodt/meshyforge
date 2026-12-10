// src/hooks/useActiveTaskPolling.ts
// Mirrors the Rust task tracker into the UI (ADR-0026).
//
// This hook used to BE the tracker: a webview `setInterval` polled each task,
// saved it and downloaded it. That made every task depend on the window and on
// the session that created it — a task still running when the app closed was
// never followed again, although it had been paid for. The tracker now lives
// in Rust (`src-tauri/src/tracker.rs`) and works from a SQLite ledger, so this
// hook only does what needs a window:
//
//   1. Hydrate `taskStore` from `list_tracked_tasks`, so tasks started in an
//      earlier session show up in the task monitor.
//   2. Apply `task-progress` snapshots to `taskStore`.
//   3. React to `task-settled`: refresh the asset lists and tell the user.
//   4. Mirror the two preferences the tracker honours into SQLite, where Rust
//      can read them without a window.
//   5. Optionally (`useSseStreaming`) open a `stream_task` per active task for
//      progress between polls. Streaming is display only: the tracker keeps
//      polling and remains the one place that saves and downloads.
//
// It must never invoke `poll_task`, `save_completed_task` or `download_asset`
// for tracking; `ipc-contract.guardrail.test.ts` pins that.
//
// The file keeps its historical name because the app shell, its test mock and
// several documents refer to it.

import type { ActiveTask, TaskStatus, TrackedTask } from '@lib/meshy-types';
import { invoke, onEvent } from '@lib/tauri';
import { useSettingsStore } from '@stores/settingsStore';
import { useTaskStore } from '@stores/taskStore';
import { useQueryClient } from '@tanstack/react-query';
import { useEffect, useRef } from 'react';
import { toast } from 'sonner';
import { invalidateAllTags, invalidateAssetLists } from './assetQueryKeys';

/** SQLite setting keys read by `src-tauri/src/tracker.rs`. */
const SETTING_POLL_INTERVAL_MS = 'tracker_poll_interval_ms';
const SETTING_AUTO_DOWNLOAD = 'tracker_auto_download';

const LOST_MESSAGE = 'This task can no longer be retrieved from the provider.';

const isUnfinished = (status: string): status is 'PENDING' | 'IN_PROGRESS' =>
  status === 'PENDING' || status === 'IN_PROGRESS';

/** A readable label for a task this session did not create:
 * `text-to-3d-preview` → `Text to 3d preview`. */
function labelFor(taskType: string): string {
  const words = taskType.replace(/-/g, ' ');
  return words.charAt(0).toUpperCase() + words.slice(1);
}

function toActiveTask(tracked: TrackedTask & { status: TaskStatus }): ActiveTask {
  return {
    taskId: tracked.taskId,
    taskType: tracked.taskType,
    status: tracked.status,
    progress: tracked.progress,
    label: labelFor(tracked.taskType),
    startedAt: tracked.createdAt,
    error: null,
  };
}

/** Collects the unlisten functions of listeners registered asynchronously and
 * guarantees each is called exactly once, also when cleanup runs first. */
function listenerScope() {
  let disposed = false;
  const unlisteners: Array<() => void> = [];
  return {
    isDisposed: () => disposed,
    add(registration: Promise<() => void>) {
      void registration
        .then((unlisten) => {
          if (disposed) unlisten();
          else unlisteners.push(unlisten);
        })
        .catch((error: unknown) => {
          console.error('Failed to subscribe to task events:', error);
        });
    },
    dispose() {
      disposed = true;
      for (const unlisten of unlisteners) unlisten();
    },
  };
}

export function useActiveTaskPolling() {
  const activeTasks = useTaskStore((s) => s.activeTasks);
  const pollIntervalMs = useSettingsStore((s) => s.pollIntervalMs);
  const useSseStreaming = useSettingsStore((s) => s.useSseStreaming);
  const autoDownloadOnSuccess = useSettingsStore((s) => s.autoDownloadOnSuccess);
  const qc = useQueryClient();

  // ─── 1–3: hydrate, then follow the tracker's events ──────────
  useEffect(() => {
    const scope = listenerScope();
    const { addTask, updateTask } = useTaskStore.getState();

    invoke<TrackedTask[]>('list_tracked_tasks')
      .then((tracked) => {
        if (scope.isDisposed()) return;
        const known = useTaskStore.getState().activeTasks;
        for (const task of tracked) {
          // Never overwrite a task this session already shows: its label and
          // fresher progress are better than the ledger's.
          if (known.has(task.taskId) || !isUnfinished(task.status)) continue;
          addTask(toActiveTask({ ...task, status: task.status }));
        }
      })
      .catch((error: unknown) => {
        console.error('Failed to load tracked tasks:', error);
      });

    scope.add(
      onEvent('task-progress', (snapshot) => {
        if (scope.isDisposed() || typeof snapshot?.id !== 'string') return;
        // The tracker and any open stream share this event; `id` says which
        // task it is. `updateTask` ignores ids the store does not hold.
        updateTask(snapshot.id, {
          status: snapshot.status,
          progress: snapshot.progress,
          error: snapshot.error?.message ?? null,
        });
      }),
    );

    scope.add(
      onEvent('task-complete', (data) => {
        if (scope.isDisposed() || typeof data?.taskId !== 'string') return;
        // The asset row just changed status (and, on success, gained its
        // details), so the library must refetch.
        void invalidateAssetLists(qc);
      }),
    );

    scope.add(
      onEvent('task-settled', (data) => {
        if (scope.isDisposed() || typeof data?.taskId !== 'string') return;
        void invalidateAssetLists(qc);
        void invalidateAllTags(qc);
        switch (data.outcome) {
          case 'downloaded':
            toast.success('Asset downloaded to local storage');
            break;
          case 'downloadFailed':
            toast.error('Asset saved but download failed');
            break;
          case 'saved':
            toast.success('Task completed — asset saved');
            break;
          case 'lost':
            updateTask(data.taskId, { status: 'FAILED', error: LOST_MESSAGE });
            toast.error('A task could not be retrieved from the provider');
            break;
        }
      }),
    );

    return () => scope.dispose();
  }, [qc]);

  // ─── 4: mirror the tracker's preferences into SQLite ─────────
  useEffect(() => {
    invoke<void>('set_setting', {
      key: SETTING_POLL_INTERVAL_MS,
      value: String(pollIntervalMs),
    }).catch((error: unknown) => {
      console.error('Failed to store the poll interval:', error);
    });
  }, [pollIntervalMs]);

  useEffect(() => {
    invoke<void>('set_setting', {
      key: SETTING_AUTO_DOWNLOAD,
      value: autoDownloadOnSuccess ? 'true' : 'false',
    }).catch((error: unknown) => {
      console.error('Failed to store the auto-download preference:', error);
    });
  }, [autoDownloadOnSuccess]);

  // ─── 5: optional live progress over SSE ──────────────────────
  // taskIds with a `stream_task` invocation still running. Survives effect
  // re-runs so a task is never streamed twice at once.
  const liveStreams = useRef<Set<string>>(new Set());

  const unfinished = Array.from(activeTasks.values()).filter((task) => isUnfinished(task.status));
  const unfinishedRef = useRef(unfinished);
  const unfinishedKey = unfinished
    .map((task) => `${task.taskId}|${task.taskType}`)
    .sort()
    .join('\u0000');

  useEffect(() => {
    unfinishedRef.current = unfinished;
  });

  useEffect(() => {
    if (!useSseStreaming || unfinishedKey === '') return;
    const streams = liveStreams.current;
    for (const task of unfinishedRef.current) {
      if (streams.has(task.taskId)) continue;
      streams.add(task.taskId);
      // Fire-and-forget: the command resolves when the stream ends. Nothing
      // depends on it — if it fails, the tracker's polls still arrive.
      invoke<void>('stream_task', { taskType: task.taskType, taskId: task.taskId })
        .catch((error: unknown) => {
          console.error(`Stream failed for task ${task.taskId}:`, error);
        })
        .finally(() => {
          streams.delete(task.taskId);
        });
    }
  }, [unfinishedKey, useSseStreaming]);
}
