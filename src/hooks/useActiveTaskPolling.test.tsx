// Tests for the task hook after ADR-0026: the Rust tracker polls, saves and
// downloads; this hook only mirrors it into the UI.
//
// Pinned behaviors:
//   - mount: tasks left unfinished by an earlier session are loaded from
//     `list_tracked_tasks` into taskStore, without overwriting tasks this
//     session already shows.
//   - `task-progress` updates only the task the snapshot names.
//   - `task-settled` refreshes the asset lists and reports the outcome.
//   - the hook never polls, saves or downloads (the old webview tracker).
//   - the two tracker preferences are mirrored into SQLite via `set_setting`.
//   - `useSseStreaming` opens one `stream_task` per unfinished task.
//   - unmount unsubscribes every listener.

import '@testing-library/jest-dom/vitest';

import { act, renderHook, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const mocks = vi.hoisted(() => ({
  invoke: vi.fn(),
  onEvent: vi.fn(),
  invalidateQueries: vi.fn(),
}));

vi.mock('@lib/tauri', () => ({
  invoke: mocks.invoke,
  onEvent: mocks.onEvent,
  assetUrl: vi.fn((p: string) => p),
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

vi.mock('@tanstack/react-query', async (importOriginal) => {
  const original = await importOriginal<typeof import('@tanstack/react-query')>();
  return {
    ...original,
    useQueryClient: () => queryClientStub,
  };
});

// One stable object: the hook's listener effect depends on the query client,
// so a new object per render would resubscribe on every render.
const queryClientStub = {
  invalidateQueries: mocks.invalidateQueries,
  getQueryData: () => undefined,
  setQueryData: vi.fn(),
  getQueryCache: () => ({ findAll: () => [] }),
};

import type { ActiveTask, TaskSnapshot, TrackedTask } from '@lib/meshy-types';
import { useSettingsStore } from '@stores/settingsStore';
import { useTaskStore } from '@stores/taskStore';
import { toast } from 'sonner';
import { useActiveTaskPolling } from './useActiveTaskPolling';

type Handler = (payload: unknown) => void;

/** Event name → the handlers currently subscribed, and their unlisten spies. */
const listeners = new Map<string, Handler[]>();
const unlistenSpies: Array<ReturnType<typeof vi.fn>> = [];

function emit(event: string, payload: unknown) {
  for (const handler of listeners.get(event) ?? []) handler(payload);
}

/** `invoke` answers by command name; `list_tracked_tasks` returns `tracked`. */
function answerInvokes(tracked: TrackedTask[] = []) {
  mocks.invoke.mockImplementation((command: string) => {
    if (command === 'list_tracked_tasks') return Promise.resolve(tracked);
    if (command === 'stream_task') return new Promise(() => {});
    return Promise.resolve(undefined);
  });
}

function invokedCommands(): string[] {
  return mocks.invoke.mock.calls.map((call) => call[0] as string);
}

function makeTask(overrides: Partial<ActiveTask> = {}): ActiveTask {
  return {
    taskId: 'task-1',
    taskType: 'text-to-3d-preview',
    status: 'IN_PROGRESS',
    progress: 10,
    label: 'Text to 3D: a chair',
    startedAt: 1,
    error: null,
    ...overrides,
  };
}

function makeTracked(overrides: Partial<TrackedTask> = {}): TrackedTask {
  return {
    taskId: 'task-old',
    taskType: 'image-to-3d',
    state: 'tracking',
    status: 'IN_PROGRESS',
    progress: 35,
    createdAt: 1_700_000_000_000,
    ...overrides,
  };
}

function makeSnapshot(overrides: Partial<TaskSnapshot> = {}): TaskSnapshot {
  return {
    id: 'task-1',
    taskType: 'text-to-3d-preview',
    status: 'IN_PROGRESS',
    progress: 60,
    consumedCredits: 0,
    createdAt: 0,
    startedAt: 0,
    finishedAt: 0,
    artifacts: [],
    providerPayload: {},
    ...overrides,
  } as TaskSnapshot;
}

function storedTask(taskId: string): ActiveTask | undefined {
  return useTaskStore.getState().activeTasks.get(taskId);
}

async function mountHook() {
  const rendered = renderHook(() => useActiveTaskPolling());
  // All three listeners are registered asynchronously.
  await waitFor(() => expect(listeners.size).toBe(3));
  return rendered;
}

beforeEach(() => {
  vi.clearAllMocks();
  listeners.clear();
  unlistenSpies.length = 0;
  useTaskStore.setState({ activeTasks: new Map() });
  useSettingsStore.setState({
    pollIntervalMs: 5000,
    useSseStreaming: false,
    autoDownloadOnSuccess: true,
  });
  mocks.onEvent.mockImplementation((event: string, handler: Handler) => {
    listeners.set(event, [...(listeners.get(event) ?? []), handler]);
    const unlisten = vi.fn(() => {
      listeners.set(
        event,
        (listeners.get(event) ?? []).filter((candidate) => candidate !== handler),
      );
    });
    unlistenSpies.push(unlisten);
    return Promise.resolve(unlisten);
  });
  answerInvokes();
});

afterEach(() => {
  vi.restoreAllMocks();
});

describe('useActiveTaskPolling', () => {
  it('shows tasks left unfinished by an earlier session', async () => {
    answerInvokes([
      makeTracked(),
      // Saved and waiting for its download: finished as far as the monitor goes.
      makeTracked({ taskId: 'task-saved', state: 'downloading', status: 'SUCCEEDED' }),
    ]);

    await mountHook();

    await waitFor(() => expect(storedTask('task-old')).toBeDefined());
    expect(storedTask('task-old')).toEqual({
      taskId: 'task-old',
      taskType: 'image-to-3d',
      status: 'IN_PROGRESS',
      progress: 35,
      label: 'Image to 3d',
      startedAt: 1_700_000_000_000,
      error: null,
    });
    expect(storedTask('task-saved')).toBeUndefined();
  });

  it('does not overwrite a task this session already shows', async () => {
    useTaskStore.getState().addTask(makeTask({ taskId: 'task-old', progress: 80 }));
    answerInvokes([makeTracked({ progress: 35 })]);

    await mountHook();
    await waitFor(() => expect(invokedCommands()).toContain('list_tracked_tasks'));
    await act(async () => {});

    expect(storedTask('task-old')?.label).toBe('Text to 3D: a chair');
    expect(storedTask('task-old')?.progress).toBe(80);
  });

  it('applies a progress snapshot to the task it names and no other', async () => {
    useTaskStore.getState().addTask(makeTask({ taskId: 'task-1' }));
    useTaskStore.getState().addTask(makeTask({ taskId: 'task-2', progress: 5 }));
    await mountHook();

    act(() => emit('task-progress', makeSnapshot({ id: 'task-1', progress: 60 })));

    expect(storedTask('task-1')?.progress).toBe(60);
    expect(storedTask('task-2')?.progress).toBe(5);
  });

  it('records a failed task with the provider error message', async () => {
    useTaskStore.getState().addTask(makeTask());
    await mountHook();

    act(() =>
      emit(
        'task-progress',
        makeSnapshot({ status: 'FAILED', error: { message: 'Out of credits' } as never }),
      ),
    );

    expect(storedTask('task-1')?.status).toBe('FAILED');
    expect(storedTask('task-1')?.error).toBe('Out of credits');
  });

  it('ignores a malformed progress payload', async () => {
    useTaskStore.getState().addTask(makeTask());
    await mountHook();

    act(() => emit('task-progress', null));
    act(() => emit('task-progress', { progress: 99 }));

    expect(storedTask('task-1')?.progress).toBe(10);
  });

  it.each([
    ['downloaded', 'success', 'Asset downloaded to local storage'],
    ['saved', 'success', 'Task completed — asset saved'],
    ['downloadFailed', 'error', 'Asset saved but download failed'],
  ] as const)('reports a %s task and refreshes the library', async (outcome, kind, message) => {
    await mountHook();

    act(() => emit('task-settled', { taskId: 'task-1', outcome }));

    expect(toast[kind]).toHaveBeenCalledWith(message);
    expect(mocks.invalidateQueries).toHaveBeenCalled();
  });

  it('marks a task the provider no longer has as failed', async () => {
    useTaskStore.getState().addTask(makeTask());
    await mountHook();

    act(() => emit('task-settled', { taskId: 'task-1', outcome: 'lost' }));

    expect(storedTask('task-1')?.status).toBe('FAILED');
    expect(storedTask('task-1')?.error).toMatch(/no longer be retrieved/);
    expect(toast.error).toHaveBeenCalledTimes(1);
  });

  it('refreshes the library when the provider reports a final status', async () => {
    await mountHook();

    act(() => emit('task-complete', { taskId: 'task-1', status: 'SUCCEEDED' }));

    expect(mocks.invalidateQueries).toHaveBeenCalled();
  });

  // The old webview tracker. A second tracker here would save every finished
  // task twice and download its files twice.
  it('never polls, saves or downloads, even when a task succeeds', async () => {
    useTaskStore.getState().addTask(makeTask());
    await mountHook();

    act(() => emit('task-progress', makeSnapshot({ status: 'SUCCEEDED', progress: 100 })));
    act(() => emit('task-complete', { taskId: 'task-1', status: 'SUCCEEDED' }));
    act(() => emit('task-settled', { taskId: 'task-1', outcome: 'downloaded' }));
    await act(async () => {});

    const commands = invokedCommands();
    expect(commands).not.toContain('poll_task');
    expect(commands).not.toContain('save_completed_task');
    expect(commands).not.toContain('download_asset');
  });

  it('mirrors the tracker preferences into SQLite and keeps them in step', async () => {
    await mountHook();

    expect(mocks.invoke).toHaveBeenCalledWith('set_setting', {
      key: 'tracker_poll_interval_ms',
      value: '5000',
    });
    expect(mocks.invoke).toHaveBeenCalledWith('set_setting', {
      key: 'tracker_auto_download',
      value: 'true',
    });

    act(() => useSettingsStore.setState({ pollIntervalMs: 10000, autoDownloadOnSuccess: false }));

    expect(mocks.invoke).toHaveBeenCalledWith('set_setting', {
      key: 'tracker_poll_interval_ms',
      value: '10000',
    });
    expect(mocks.invoke).toHaveBeenCalledWith('set_setting', {
      key: 'tracker_auto_download',
      value: 'false',
    });
  });

  it('opens no stream while streaming is off', async () => {
    useTaskStore.getState().addTask(makeTask());

    await mountHook();

    expect(invokedCommands()).not.toContain('stream_task');
  });

  it('opens one stream per unfinished task while streaming is on', async () => {
    useSettingsStore.setState({ useSseStreaming: true });
    useTaskStore.getState().addTask(makeTask({ taskId: 'task-1' }));
    useTaskStore.getState().addTask(makeTask({ taskId: 'task-done', status: 'SUCCEEDED' }));
    await mountHook();

    // A second unfinished task arrives: only it gets a new stream.
    act(() => useTaskStore.getState().addTask(makeTask({ taskId: 'task-2', taskType: 'rig' })));
    // Progress on a streamed task must not reopen its stream.
    act(() => emit('task-progress', makeSnapshot({ id: 'task-1', progress: 70 })));

    const streams = mocks.invoke.mock.calls.filter((call) => call[0] === 'stream_task');
    expect(streams).toEqual([
      ['stream_task', { taskType: 'text-to-3d-preview', taskId: 'task-1' }],
      ['stream_task', { taskType: 'rig', taskId: 'task-2' }],
    ]);
  });

  it('keeps working when the tracked-task list cannot be read', async () => {
    const consoleError = vi.spyOn(console, 'error').mockImplementation(() => {});
    mocks.invoke.mockImplementation((command: string) =>
      command === 'list_tracked_tasks'
        ? Promise.reject({ code: 'DATABASE_ERROR', message: 'nope' })
        : Promise.resolve(undefined),
    );
    useTaskStore.getState().addTask(makeTask());

    await mountHook();
    await waitFor(() => expect(consoleError).toHaveBeenCalled());
    act(() => emit('task-progress', makeSnapshot({ progress: 60 })));

    expect(storedTask('task-1')?.progress).toBe(60);
  });

  it('unsubscribes every listener on unmount', async () => {
    const { unmount } = await mountHook();
    expect(unlistenSpies).toHaveLength(3);

    unmount();

    for (const unlisten of unlistenSpies) expect(unlisten).toHaveBeenCalledTimes(1);
  });
});
