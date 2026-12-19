use aurea_core::{CoreError, Id};
use serde_json::json;

use aurea_pipeline::Workspace;

/// Lists every conversion job.
pub fn list(workspace: &Workspace, as_json: bool) -> Result<(), CoreError> {
    let store = workspace.open_store_read_only()?;
    let jobs = store.list_jobs()?;
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&jobs).unwrap_or_default()
        );
        return Ok(());
    }
    if jobs.is_empty() {
        println!("No conversion jobs yet.");
        return Ok(());
    }
    println!("{:<38} {:<10} {:>4} VOICE", "ID", "STATUS", "PROG");
    for job in jobs {
        println!(
            "{:<38} {:<10} {:>3}% {}",
            job.id,
            job.status,
            (job.progress * 100.0).round() as u32,
            job.voice_id
        );
    }
    Ok(())
}

/// Removes a job from the press log without deleting converted output files.
pub fn remove(workspace: &Workspace, id: &str, as_json: bool) -> Result<(), CoreError> {
    aurea_pipeline::remove_job(workspace, id)?;
    if as_json {
        println!("{}", json!({"status": "removed", "id": id}));
    } else {
        println!("Removed job {id}");
    }
    Ok(())
}

/// Shows one job with its per-chapter state.
pub fn status(workspace: &Workspace, id: &str, as_json: bool) -> Result<(), CoreError> {
    let store = workspace.open_store_read_only()?;
    let job_id = Id::from(id);
    let job = store
        .get_job(&job_id)?
        .ok_or_else(|| CoreError::NotFound(format!("job {id}")))?;
    let chapters = store.job_chapters(&job.id)?;
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "job": job,
                "chapters": chapters,
            }))
            .unwrap_or_default()
        );
        return Ok(());
    }
    println!(
        "{} · {} · {:.2}x · {}% · {}",
        job.id,
        job.status,
        job.speed,
        (job.progress * 100.0).round() as u32,
        job.voice_id
    );
    println!("Output: {}", job.output_dir.display());
    if let Some(error) = &job.error {
        println!("Error: {error}");
    }
    println!("Chapters:");
    for chapter in chapters {
        println!(
            "  {} {:<10} {}",
            chapter.chapter_id,
            chapter.status,
            chapter
                .duration_ms
                .map(|duration| format!("{duration} ms"))
                .unwrap_or_else(|| "-".to_owned())
        );
    }
    Ok(())
}
