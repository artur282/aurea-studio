use std::path::{Path, PathBuf};

use aurea_core::{now_rfc3339, Book, CoreError, Id, Job, JobChapter, JobStatus};
use aurea_store::Store;
use aurea_tts::{
    assemble_marks, binary_version, convert_chapter, write_marks, ChapterAudio, ConvertOptions,
    Encoder, FfmpegEncoder, PiperSynthesizer, PiperVoice, Synthesizer,
};
use serde_json::json;

use crate::commands::write_json_atomic;
use crate::workspace::Workspace;

/// Options for `aurea-studio convert`.
pub struct ConvertSettings {
    pub voice: Option<String>,
    pub speed: f32,
    pub out: Option<PathBuf>,
    pub bitrate: Option<String>,
    pub keep_temp: bool,
    pub force: bool,
    pub json: bool,
    pub quiet: bool,
}

/// Converts a book into `book.opus` plus `book.marks.json`, resuming completed
/// chapters from a paused or interrupted job.
pub fn run(
    workspace: &Workspace,
    book_id: &str,
    settings: ConvertSettings,
) -> Result<(), CoreError> {
    if !settings.speed.is_finite() || settings.speed <= 0.0 {
        return Err(CoreError::InvalidInput(
            "speed must be a positive number".to_owned(),
        ));
    }
    if book_id.trim().is_empty() {
        return Err(CoreError::InvalidInput("the book id is empty".to_owned()));
    }
    let mut store = workspace.open_store()?;
    let id = Id::from(book_id);
    let book = store
        .get_book(&id)?
        .ok_or_else(|| CoreError::NotFound(format!("book {book_id}")))?;
    let language = book.language.clone().unwrap_or_else(|| "und".to_owned());

    let voices = aurea_tts::list_voices(&workspace.voices_dir())?;
    let requested = match settings.voice.clone() {
        Some(voice) => Some(voice),
        None => store.get_setting("default_voice")?,
    };
    let voice = match requested {
        Some(id) => voices
            .iter()
            .find(|voice| voice.id == id)
            .cloned()
            .ok_or_else(|| {
                CoreError::MissingDependency(format!(
                    "voice '{id}' is not installed in {}; run `aurea-studio voices install <dir>`",
                    workspace.voices_dir().display()
                ))
            })?,
        None => voices.first().cloned().ok_or_else(|| {
            CoreError::MissingDependency(format!(
                "no Piper voice installed in {}; run `aurea-studio voices install <dir>`",
                workspace.voices_dir().display()
            ))
        })?,
    };

    let piper_binary = aurea_tts::find_binary("piper")?;
    let ffmpeg_binary = aurea_tts::find_binary("ffmpeg")?;
    let piper_voice = PiperVoice::open(&voice.path)?;
    let sample_rate = piper_voice.sample_rate()?;
    let synthesizer = PiperSynthesizer::new(piper_voice, piper_binary.clone());
    let encoder = FfmpegEncoder {
        binary: ffmpeg_binary.clone(),
        bitrate: settings
            .bitrate
            .clone()
            .unwrap_or_else(|| aurea_tts::DEFAULT_OPUS_BITRATE.to_owned()),
    };

    let output_dir = settings.out.clone().unwrap_or_else(|| {
        workspace
            .output_dir()
            .join(aurea_core::text::slugify(&book.title))
    });
    let mut job = open_job(&mut store, &book, &voice.id, &settings, &output_dir)?;

    if !settings.quiet && !settings.json {
        println!(
            "Converting {} with {} at {:.2}x -> {}",
            book.title,
            voice.id,
            settings.speed,
            output_dir.display()
        );
    }

    let job_dir = workspace.temp_dir().join(job.id.as_str());
    let chapters_dir = job_dir.join("chapters");
    std::fs::create_dir_all(&chapters_dir)?;
    let chapters = store.book_sentences(&book.id)?;
    if chapters.is_empty() {
        return fail_job(
            &mut store,
            job,
            CoreError::InvalidInput("the book has no chapters to convert".to_owned()),
        );
    }
    let previous = store.job_chapters(&job.id)?;

    let audios = match convert_chapters(
        &mut store,
        &mut job,
        &chapters,
        &synthesizer,
        &encoder,
        &job_dir,
        &chapters_dir,
        &previous,
        &settings,
    ) {
        Ok(audios) => audios,
        Err(CoreError::Cancelled) => {
            job.status = JobStatus::Paused;
            job.updated_at = now_rfc3339();
            let _ = store.update_job(&job);
            return Err(CoreError::Cancelled);
        }
        Err(error) => return fail_job(&mut store, job, error),
    };

    let assembled = assemble_output(
        &book,
        &voice.id,
        &language,
        &audios,
        &encoder,
        &output_dir,
        &settings,
        &piper_binary,
        &ffmpeg_binary,
        sample_rate,
    );
    let marks = match assembled {
        Ok(marks) => marks,
        Err(error) => return fail_job(&mut store, job, error),
    };

    if !settings.keep_temp {
        let _ = std::fs::remove_dir_all(&job_dir);
    }
    job.status = JobStatus::Completed;
    job.progress = 1.0;
    job.error = None;
    job.updated_at = now_rfc3339();
    store.update_job(&job)?;

    if settings.json {
        println!(
            "{}",
            json!({
                "status": "completed",
                "job_id": job.id,
                "book_id": book.id,
                "title": book.title,
                "voice": voice.id,
                "speed": settings.speed,
                "output_dir": output_dir,
                "opus": output_dir.join("book.opus"),
                "marks": output_dir.join("book.marks.json"),
                "duration_ms": marks.duration_ms,
                "chapters": marks.chapters.len(),
            })
        );
    } else if !settings.quiet {
        println!(
            "Done: {} chapters, {:.1} min of audio in {}",
            marks.chapters.len(),
            marks.duration_ms as f64 / 60_000.0,
            output_dir.display()
        );
    }
    Ok(())
}

fn open_job(
    store: &mut Store,
    book: &Book,
    voice_id: &str,
    settings: &ConvertSettings,
    output_dir: &Path,
) -> Result<Job, CoreError> {
    let existing = store.list_jobs_for_book(&book.id)?;
    let resumable = existing
        .iter()
        .find(|job| {
            job.voice_id == voice_id
                && job.output_dir == output_dir
                && matches!(job.status, JobStatus::Queued | JobStatus::Paused)
        })
        .cloned();
    if let Some(mut job) = resumable {
        job.status = JobStatus::Running;
        job.speed = settings.speed;
        job.updated_at = now_rfc3339();
        store.update_job(&job)?;
        return Ok(job);
    }
    let has_output =
        output_dir.join("book.marks.json").exists() || output_dir.join("book.opus").exists();
    if has_output && !settings.force {
        return Err(CoreError::InvalidInput(format!(
            "an output already exists in {}; pass --force to overwrite",
            output_dir.display()
        )));
    }
    let now = now_rfc3339();
    let job = Job {
        id: Id::new(),
        book_id: book.id.clone(),
        voice_id: voice_id.to_owned(),
        speed: settings.speed,
        status: JobStatus::Queued,
        progress: 0.0,
        output_dir: output_dir.to_path_buf(),
        error: None,
        created_at: now.clone(),
        updated_at: now,
    };
    store.insert_job(&job)?;
    let mut running = job;
    running.status = JobStatus::Running;
    running.updated_at = now_rfc3339();
    store.update_job(&running)?;
    Ok(running)
}

#[allow(clippy::too_many_arguments)]
fn convert_chapters(
    store: &mut Store,
    job: &mut Job,
    chapters: &[(aurea_core::Chapter, Vec<aurea_core::Sentence>)],
    synthesizer: &PiperSynthesizer,
    encoder: &FfmpegEncoder,
    job_dir: &Path,
    chapters_dir: &Path,
    previous: &[JobChapter],
    settings: &ConvertSettings,
) -> Result<Vec<ChapterAudio>, CoreError> {
    let total = chapters.len();
    let mut audios = Vec::with_capacity(total);
    for (position, (chapter, sentences)) in chapters.iter().enumerate() {
        let audio_path = chapters_dir.join(format!("chapter_{:05}.opus", chapter.index));
        let marks_path = chapters_dir.join(format!("chapter_{:05}.marks.json", chapter.index));
        let reusable = previous.iter().any(|chapter_state| {
            chapter_state.chapter_id == chapter.id
                && chapter_state.status == JobStatus::Completed
                && audio_path.is_file()
                && marks_path.is_file()
        });
        if reusable {
            let raw = std::fs::read_to_string(&marks_path)?;
            let audio: ChapterAudio = serde_json::from_str(&raw).map_err(|error| {
                CoreError::Storage(format!(
                    "invalid chapter marks {}: {error}",
                    marks_path.display()
                ))
            })?;
            if !settings.quiet && !settings.json {
                println!(
                    "chapter {}/{}: {} (reused)",
                    position + 1,
                    total,
                    chapter.title
                );
            }
            audios.push(audio);
        } else {
            let texts: Vec<String> = sentences
                .iter()
                .map(|sentence| sentence.text.clone())
                .collect();
            if texts.is_empty() {
                continue;
            }
            let work_dir = job_dir.join(format!("work_{:05}", chapter.index));
            let options = ConvertOptions {
                speed: settings.speed,
                keep_temp: settings.keep_temp,
                bitrate: settings
                    .bitrate
                    .clone()
                    .unwrap_or_else(|| aurea_tts::DEFAULT_OPUS_BITRATE.to_owned()),
                cancel: None,
            };
            let audio = convert_chapter(
                synthesizer as &dyn Synthesizer,
                encoder as &dyn Encoder,
                chapter.index,
                &chapter.title,
                &texts,
                &work_dir,
                &audio_path,
                &options,
            )?;
            let value = serde_json::to_value(&audio).map_err(|error| {
                CoreError::Storage(format!("cannot serialize chapter marks: {error}"))
            })?;
            write_json_atomic(&marks_path, &value)?;
            store.upsert_job_chapter(&JobChapter {
                job_id: job.id.clone(),
                chapter_id: chapter.id.clone(),
                status: JobStatus::Completed,
                audio_path: Some(audio_path),
                duration_ms: Some(audio.duration_ms),
            })?;
            if !settings.quiet && !settings.json {
                println!(
                    "chapter {}/{}: {} ({:.1}s)",
                    position + 1,
                    total,
                    chapter.title,
                    audio.duration_ms as f64 / 1000.0
                );
            }
            audios.push(audio);
        }
        job.progress = (position + 1) as f32 / total as f32;
        job.updated_at = now_rfc3339();
        store.update_job(job)?;
    }
    Ok(audios)
}

#[allow(clippy::too_many_arguments)]
fn assemble_output(
    book: &Book,
    voice_id: &str,
    language: &str,
    audios: &[ChapterAudio],
    encoder: &FfmpegEncoder,
    output_dir: &Path,
    settings: &ConvertSettings,
    piper_binary: &Path,
    ffmpeg_binary: &Path,
    sample_rate: u32,
) -> Result<aurea_core::BookMarks, CoreError> {
    if audios.is_empty() {
        return Err(CoreError::InvalidInput(
            "the book produced no audio; every chapter was empty".to_owned(),
        ));
    }
    std::fs::create_dir_all(output_dir)?;
    let chapter_paths: Vec<PathBuf> = audios.iter().map(|audio| audio.opus_path.clone()).collect();
    let final_opus = output_dir.join("book.opus");
    let temporary_opus = PathBuf::from(format!("{}.tmp", final_opus.display()));
    encoder.encode_concat(&chapter_paths, &temporary_opus)?;
    std::fs::rename(&temporary_opus, &final_opus).map_err(|error| {
        CoreError::Io(format!("cannot publish {}: {error}", final_opus.display()))
    })?;

    let marks = assemble_marks(book, voice_id, language, audios)?;
    write_marks(&marks, &output_dir.join("book.marks.json"))?;

    let metadata = json!({
        "version": 1,
        "generator": format!("aurea-studio {}", env!("CARGO_PKG_VERSION")),
        "book_id": book.id,
        "title": book.title,
        "author": book.author,
        "language": language,
        "voice": voice_id,
        "voice_sample_rate": sample_rate,
        "speed": settings.speed,
        "duration_ms": marks.duration_ms,
        "chapters": marks.chapters.len(),
        "piper": binary_version(piper_binary),
        "ffmpeg": binary_version(ffmpeg_binary),
        "created_at": now_rfc3339(),
    });
    write_json_atomic(&output_dir.join("metadata.json"), &metadata)?;

    if let Some(cover) = &book.cover_path {
        if cover.is_file() {
            let extension = cover
                .extension()
                .and_then(|extension| extension.to_str())
                .unwrap_or("jpg");
            std::fs::copy(cover, output_dir.join(format!("cover.{extension}")))?;
        }
    }
    Ok(marks)
}

fn fail_job<T>(store: &mut Store, mut job: Job, error: CoreError) -> Result<T, CoreError> {
    job.status = JobStatus::Failed;
    job.error = Some(error.to_string());
    job.updated_at = now_rfc3339();
    let _ = store.update_job(&job);
    Err(error)
}
