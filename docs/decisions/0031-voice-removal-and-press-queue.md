# ADR 0031 — Voice removal and the sequential press queue

- Status: accepted
- Date: 2026-12-19
- Issues: #48, #49

## Context

The Voices tab listed installed voices read-only, so downloaded voices could not be deleted without removing folders by hand; the CLI had no removal command. Conversion management was also minimal: only one background conversion lived in memory, the Press log was read-only, and paused or failed runs could not be resumed or removed from the UI.

## Decision

- **Voice removal**: `aurea_tts::remove_voice` removes one direct child directory of the voices root and rejects path traversal. `aurea_pipeline::remove_voice` also deletes the cached store row and clears `Settings.default_voice` when it matches; missing ids return `NotFound`. The CLI adds `voices remove <id>`, and the Voices tab adds an inline confirmed Remove action (disabled while a conversion or catalog task is active) plus an Installed marker for catalog entries that are already on disk.
- **Job resume**: `open_job` resumes `Queued`, `Paused` and `Failed` jobs with the same voice and output folder. A failed job moves through `Queued` to `Running`, clears its error and keeps its completed chapters for reuse.
- **Job removal**: `aurea_store::delete_job` deletes the row and cascades `job_chapters`. `aurea_pipeline::remove_job` refuses `Running` jobs, deletes the job's temp folder and leaves converted output files untouched. The CLI adds `jobs remove <id>` and the Jobs tab removes non-running entries after inline confirmation.
- **Press queue**: the desktop shell keeps an in-memory FIFO of queued conversions and runs one active conversion at a time. Pressing another book enqueues it (duplicate books are rejected), finishing or pausing the active run starts the next item, queued items can be removed, and Pause marks the active job `Paused` for later Resume. The Jobs tab shows the active progress and queued entries; Press run shows active, queued, paused and failed states.

## Consequences

- The queue itself is not persisted; paused and failed jobs are persisted in SQLite and remain resumable across restarts from the Jobs tab.
- Deleting a voice removes its downloaded model, config and compatible-config sidecar; the user must download it again to use it.
- Removing a press-log row cleans the job's temporary workspace but never deletes a finished audiobook bundle.
