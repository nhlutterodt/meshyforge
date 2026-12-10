// MeshyForge — task tracking Tauri commands (ADR-0026)
//
// The tracker itself runs in Rust with no IPC (`src-tauri/src/tracker.rs`).
// This command only lets the window ask what is still being followed, so the
// task monitor can show tasks that were started in an earlier session.

use crate::app_state::AppState;
use crate::commands::error::error_json;
use crate::storage::tracking::TrackedTaskView;

/// Every task the tracker is still following, oldest first.
#[tauri::command]
pub async fn list_tracked_tasks(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<TrackedTaskView>, String> {
    list_tracked_tasks_inner(&state)
}

pub(crate) fn list_tracked_tasks_inner(state: &AppState) -> Result<Vec<TrackedTaskView>, String> {
    state.database.list_open_tracked_tasks().map_err(|error| {
        log::error!("Database operation failed: {error}");
        error_json("DATABASE_ERROR", "Could not read the tracked tasks.")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    const TASK_ID: &str = "01a039b2-b12c-7b56-b955-7fe20515aed0";

    #[test]
    fn lists_only_tasks_that_are_still_followed() {
        let dir = tempfile::tempdir().unwrap().keep();
        let state =
            AppState::new_with_keychain(dir, Arc::new(crate::security::InMemoryKeychain::new()))
                .unwrap();
        assert!(list_tracked_tasks_inner(&state).unwrap().is_empty());

        state.database.ensure_task_stub(TASK_ID, "rig").unwrap();
        state.database.track_task(TASK_ID, "rig").unwrap();

        let open = list_tracked_tasks_inner(&state).unwrap();
        assert_eq!(open.len(), 1);
        let wire = serde_json::to_value(&open[0]).unwrap();
        assert_eq!(wire["taskId"], TASK_ID);
        assert_eq!(wire["taskType"], "rig");
        assert_eq!(wire["state"], "tracking");
        assert_eq!(wire["status"], "PENDING");
        assert!(
            wire.get("task_id").is_none(),
            "snake_case must not cross IPC"
        );

        state.database.cancel_tracked_task(TASK_ID).unwrap();
        assert!(list_tracked_tasks_inner(&state).unwrap().is_empty());
    }
}
