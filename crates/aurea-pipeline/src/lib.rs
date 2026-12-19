//! Book conversion pipeline shared by the CLI, the desktop UI and the MCP
//! server.
//!
//! The pipeline owns job selection, chapter caching, resume, final assembly
//! and job state transitions. Callers only provide paths and a progress
//! callback; they never touch the chapter cache.

pub mod android;
pub mod audiobook;
pub mod export;
pub mod services;
pub mod settings;
pub mod update;
pub mod waveform;
pub mod workspace;

pub use aurea_import::ImportOptions;
pub use services::{
    find_book_files, import_book, import_book_with, import_folder, install_bundled_voices,
    install_bundled_voices_from, install_voice, list_voices, record_voice, remove_job,
    remove_voice, FolderImportSummary, ImportStatus, ImportSummary,
};
pub use settings::{ColorPalette, Language, Settings, Theme, UiStyle};
pub use workspace::Workspace;

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::sync::{mpsc, Arc, Mutex};

use aurea_core::text::{apply_pronunciations, is_dialogue};
use aurea_core::{
    now_rfc3339, BookMarks, Chapter, CoreError, Id, Job, JobChapter, JobStatus, Sentence,
};
use aurea_store::Store;
use aurea_tts::{
    assemble_marks, binary_version, convert_chapter_with, mix_background, write_marks,
    ChapterAudio, ConvertOptions, Encoder, FfmpegEncoder, PiperSynthesizer, PiperVoice,
    SentenceInput, Synthesizer, VoiceInfo,
};
use serde_json::json;
use sha2::{Digest, Sha256};

/// On-disk locations the pipeline needs.
#[derive(Debug, Clone)]
pub struct PipelinePaths {
    pub voices_dir: PathBuf,
    pub output_dir: PathBuf,
    pub temp_dir: PathBuf,
    /// Directory where the app installs managed runtimes such as Piper.
    pub bin_dir: PathBuf,
}

/// Default background gain relative to speech.
pub const DEFAULT_BACKGROUND_VOLUME: f32 = 0.15;

/// One conversion request.
#[derive(Debug, Clone)]
pub struct ConvertRequest {
    pub book_id: Id,
    pub voice: Option<String>,
    pub speed: f32,
    pub output_dir: Option<PathBuf>,
    pub bitrate: Option<String>,
    pub keep_temp: bool,
    pub force: bool,
    pub cancel: Option<Arc<AtomicBool>>,
    /// Optional looped background audio mixed under the speech with ducking.
    pub background: Option<PathBuf>,
    /// Background gain relative to speech, 0.0..=1.0.
    pub background_volume: f32,
}

/// Result of a completed conversion.
#[derive(Debug, Clone)]
pub struct ConvertSummary {
    pub job: Job,
    pub marks: BookMarks,
    pub output_dir: PathBuf,
    pub voice_id: String,
    pub sample_rate: u32,
}

/// Progress notifications for callers that render them.
#[derive(Debug, Clone)]
pub enum Progress {
    Started {
        title: String,
        voice: String,
        output_dir: PathBuf,
    },
    Chapter {
        position: usize,
        total: usize,
        title: String,
        duration_ms: i64,
        reused: bool,
    },
}

struct ChapterPlan {
    chapter: Chapter,
    inputs: Vec<SentenceInput>,
    hash: String,
}

/// Synthesizer that dispatches each sentence to the selected Piper voice and
/// resamples mismatched WAV sample rates to the default voice rate.
struct VoiceBank {
    default_id: String,
    default: PiperSynthesizer,
    overrides: HashMap<String, PiperSynthesizer>,
    sample_rates: HashMap<String, u32>,
    target_rate: u32,
    ffmpeg: PathBuf,
}

impl VoiceBank {
    fn synthesizer_for(&self, voice: Option<&str>) -> Result<(&PiperSynthesizer, u32), CoreError> {
        match voice {
            None => Ok((&self.default, self.target_rate)),
            Some(id) if id == self.default_id => Ok((&self.default, self.target_rate)),
            Some(id) => {
                let synth = self.overrides.get(id).ok_or_else(|| {
                    CoreError::MissingDependency(format!(
                        "voice '{id}' is not installed; install it with `aurea-studio voices install <dir>`"
                    ))
                })?;
                Ok((
                    synth,
                    self.sample_rates
                        .get(id)
                        .copied()
                        .unwrap_or(self.target_rate),
                ))
            }
        }
    }
}

impl Synthesizer for VoiceBank {
    fn synthesize(&self, text: &str, output_wav: &Path, speed: f32) -> Result<(), CoreError> {
        self.default.synthesize(text, output_wav, speed)
    }

    fn synthesize_for(
        &self,
        voice: Option<&str>,
        text: &str,
        output_wav: &Path,
        speed: f32,
    ) -> Result<(), CoreError> {
        let (synth, rate) = self.synthesizer_for(voice)?;
        if rate == self.target_rate {
            return synth.synthesize(text, output_wav, speed);
        }
        let raw = PathBuf::from(format!("{}.raw.wav", output_wav.display()));
        synth.synthesize(text, &raw, speed)?;
        let resampled = resample_wav(&self.ffmpeg, &raw, output_wav, self.target_rate);
        let _ = std::fs::remove_file(&raw);
        resampled
    }
}

fn resample_wav(
    ffmpeg: &Path,
    input: &Path,
    output: &Path,
    sample_rate: u32,
) -> Result<(), CoreError> {
    let result = Command::new(ffmpeg)
        .args([
            "-y",
            "-loglevel",
            "error",
            "-i",
            input.to_str().unwrap_or_default(),
            "-ar",
            &sample_rate.to_string(),
            "-ac",
            "1",
            "-c:a",
            "pcm_s16le",
            "-f",
            "wav",
            output.to_str().unwrap_or_default(),
        ])
        .output()
        .map_err(|error| CoreError::MissingDependency(format!("cannot run ffmpeg: {error}")))?;
    if result.status.success() {
        Ok(())
    } else {
        Err(CoreError::Audio(format!(
            "ffmpeg could not resample audio: {}",
            String::from_utf8_lossy(&result.stderr).trim()
        )))
    }
}

/// Converts a book into `book.opus` plus `book.marks.json`, resuming completed
/// chapters from a paused or interrupted job.
pub fn convert(
    store: &mut Store,
    paths: &PipelinePaths,
    request: &ConvertRequest,
    progress: &mut dyn FnMut(Progress),
) -> Result<ConvertSummary, CoreError> {
    if request.book_id.as_str().trim().is_empty() {
        return Err(CoreError::InvalidInput("the book id is empty".to_owned()));
    }
    if !request.speed.is_finite() || request.speed <= 0.0 {
        return Err(CoreError::InvalidInput(
            "speed must be a positive number".to_owned(),
        ));
    }
    if let Some(background) = &request.background {
        if !request.background_volume.is_finite()
            || !(0.0..=1.0).contains(&request.background_volume)
        {
            return Err(CoreError::InvalidInput(format!(
                "background volume must be between 0.0 and 1.0, got {}",
                request.background_volume
            )));
        }
        if !background.is_file() {
            return Err(CoreError::InvalidInput(format!(
                "background audio is not a file: {}",
                background.display()
            )));
        }
    }
    let book = store
        .get_book(&request.book_id)?
        .ok_or_else(|| CoreError::NotFound(format!("book {}", request.book_id)))?;
    let language = book.language.clone().unwrap_or_else(|| "und".to_owned());

    let voices = aurea_tts::list_voices(&paths.voices_dir)?;
    let requested = match request.voice.clone() {
        Some(voice) => Some(voice),
        None => store.get_setting("default_voice")?,
    };
    let voice = resolve_voice(&voices, requested, &paths.voices_dir)?;

    let piper_binary = aurea_voices::resolve_piper(&paths.bin_dir)?;
    let ffmpeg_binary = aurea_tts::find_binary("ffmpeg")?;
    let piper_voice = PiperVoice::open(&voice.path)?;
    let sample_rate = piper_voice.sample_rate()?;
    let default_synthesizer = PiperSynthesizer::new(piper_voice, piper_binary.clone());
    let encoder = FfmpegEncoder {
        binary: ffmpeg_binary.clone(),
        bitrate: request
            .bitrate
            .clone()
            .unwrap_or_else(|| aurea_tts::DEFAULT_OPUS_BITRATE.to_owned()),
    };

    let output_dir = request.output_dir.clone().unwrap_or_else(|| {
        paths
            .output_dir
            .join(aurea_core::text::slugify(&book.title))
    });
    let mut job = open_job(store, &book, &voice.id, request, &output_dir)?;
    progress(Progress::Started {
        title: book.title.clone(),
        voice: voice.id.clone(),
        output_dir: output_dir.clone(),
    });

    let job_dir = paths.temp_dir.join(job.id.as_str());
    let chapters_dir = paths
        .temp_dir
        .join("chapter-cache")
        .join(book.id.as_str())
        .join(chapter_cache_key(&voice.id, request));
    std::fs::create_dir_all(&chapters_dir)?;
    let chapters = store.book_sentences(&book.id)?;
    if chapters.is_empty() {
        return fail_job(
            store,
            job,
            CoreError::InvalidInput("the book has no chapters to convert".to_owned()),
        );
    }
    let pronunciations: Vec<(String, String)> = store
        .pronunciations(&book.id)?
        .into_iter()
        .map(|entry| (entry.pattern, entry.replacement))
        .collect();
    let dialogue_voice = store.dialogue_voice(&book.id)?;
    let (plans, referenced) = build_chapter_plans(
        store,
        &chapters,
        request,
        &pronunciations,
        dialogue_voice.as_deref(),
    )?;
    let mut overrides = HashMap::new();
    let mut sample_rates = HashMap::new();
    for id in &referenced {
        if *id == voice.id {
            continue;
        }
        let info = find_voice(&voices, id, &paths.voices_dir)?;
        let piper_voice = PiperVoice::open(&info.path)?;
        sample_rates.insert(id.clone(), piper_voice.sample_rate()?);
        overrides.insert(
            id.clone(),
            PiperSynthesizer::new(piper_voice, piper_binary.clone()),
        );
    }
    let synthesizer = VoiceBank {
        default_id: voice.id.clone(),
        default: default_synthesizer,
        overrides,
        sample_rates,
        target_rate: sample_rate,
        ffmpeg: ffmpeg_binary.clone(),
    };
    let previous = previous_chapters(store, &book.id, &voice.id, &output_dir, request, &job)?;

    let audios = match convert_chapters(
        store,
        &mut job,
        &plans,
        &synthesizer,
        &encoder,
        &job_dir,
        &chapters_dir,
        &previous,
        request,
        progress,
    ) {
        Ok(audios) => audios,
        Err(CoreError::Cancelled) => {
            job.status = JobStatus::Paused;
            job.updated_at = now_rfc3339();
            let _ = store.update_job(&job);
            return Err(CoreError::Cancelled);
        }
        Err(error) => return fail_job(store, job, error),
    };

    let assembled = assemble_output(
        &book,
        &voice.id,
        &language,
        &audios,
        &encoder,
        &output_dir,
        request,
        &piper_binary,
        &ffmpeg_binary,
        sample_rate,
    );
    let marks = match assembled {
        Ok(marks) => marks,
        Err(error) => return fail_job(store, job, error),
    };

    if !request.keep_temp {
        let _ = std::fs::remove_dir_all(&job_dir);
    }
    job.status = JobStatus::Completed;
    job.progress = 1.0;
    job.error = None;
    job.updated_at = now_rfc3339();
    store.update_job(&job)?;

    Ok(ConvertSummary {
        job,
        marks,
        output_dir,
        voice_id: voice.id,
        sample_rate,
    })
}

fn resolve_voice(
    voices: &[VoiceInfo],
    requested: Option<String>,
    voices_dir: &Path,
) -> Result<VoiceInfo, CoreError> {
    match requested {
        Some(id) => find_voice(voices, &id, voices_dir),
        None => voices.first().cloned().ok_or_else(|| {
            CoreError::MissingDependency(format!(
                "no Piper voice installed in {}; run `aurea-studio voices install <dir>`",
                voices_dir.display()
            ))
        }),
    }
}

fn find_voice(voices: &[VoiceInfo], id: &str, voices_dir: &Path) -> Result<VoiceInfo, CoreError> {
    voices
        .iter()
        .find(|voice| voice.id == id)
        .cloned()
        .ok_or_else(|| {
            CoreError::MissingDependency(format!(
                "voice '{id}' is not installed in {}; run `aurea-studio voices install <dir>`",
                voices_dir.display()
            ))
        })
}

fn build_chapter_plans(
    store: &Store,
    chapters: &[(Chapter, Vec<Sentence>)],
    request: &ConvertRequest,
    pronunciations: &[(String, String)],
    dialogue_voice: Option<&str>,
) -> Result<(Vec<ChapterPlan>, Vec<String>), CoreError> {
    let mut plans = Vec::with_capacity(chapters.len());
    let mut referenced: Vec<String> = Vec::new();
    for (chapter, sentences) in chapters {
        let chapter_voice = store.chapter_voice(&chapter.id)?;
        let overrides: HashMap<Id, String> = store
            .sentence_voice_overrides(&chapter.id)?
            .into_iter()
            .collect();
        let mut inputs = Vec::with_capacity(sentences.len());
        for sentence in sentences {
            let voice = if let Some(override_voice) = overrides.get(&sentence.id) {
                Some(override_voice.clone())
            } else if is_dialogue(&sentence.text) {
                dialogue_voice
                    .map(str::to_owned)
                    .or_else(|| chapter_voice.clone())
            } else {
                chapter_voice.clone()
            };
            if let Some(id) = &voice {
                if !referenced.contains(id) {
                    referenced.push(id.clone());
                }
            }
            let spoken = apply_pronunciations(&sentence.text, pronunciations);
            inputs.push(SentenceInput {
                text: sentence.text.clone(),
                spoken,
                voice,
            });
        }
        let hash = chapter_cache_hash(chapter, &inputs, request);
        plans.push(ChapterPlan {
            chapter: chapter.clone(),
            inputs,
            hash,
        });
    }
    Ok((plans, referenced))
}

fn previous_chapters(
    store: &Store,
    book_id: &Id,
    voice_id: &str,
    output_dir: &Path,
    request: &ConvertRequest,
    job: &Job,
) -> Result<Vec<JobChapter>, CoreError> {
    let current = store.job_chapters(&job.id)?;
    if !current.is_empty() {
        return Ok(current);
    }
    if !request.force {
        return Ok(Vec::new());
    }
    let mut previous: Vec<Job> = store
        .list_jobs_for_book(book_id)?
        .into_iter()
        .filter(|candidate| {
            candidate.id != job.id
                && candidate.voice_id == voice_id
                && candidate.output_dir == output_dir
                && candidate.status == JobStatus::Completed
        })
        .collect();
    previous.sort_by(|left, right| right.updated_at.cmp(&left.updated_at));
    match previous.first() {
        Some(job) => store.job_chapters(&job.id),
        None => Ok(Vec::new()),
    }
}

fn open_job(
    store: &mut Store,
    book: &aurea_core::Book,
    voice_id: &str,
    request: &ConvertRequest,
    output_dir: &Path,
) -> Result<Job, CoreError> {
    let existing = store.list_jobs_for_book(&book.id)?;
    let resumable = existing
        .iter()
        .find(|job| {
            job.voice_id == voice_id
                && job.output_dir == output_dir
                && matches!(
                    job.status,
                    JobStatus::Queued | JobStatus::Paused | JobStatus::Failed
                )
        })
        .cloned();
    if let Some(mut job) = resumable {
        if job.status == JobStatus::Failed {
            job.status = JobStatus::Queued;
            job.updated_at = now_rfc3339();
            store.update_job(&job)?;
        }
        job.status = JobStatus::Running;
        job.speed = request.speed;
        job.error = None;
        job.updated_at = now_rfc3339();
        store.update_job(&job)?;
        return Ok(job);
    }
    let has_output =
        output_dir.join("book.marks.json").exists() || output_dir.join("book.opus").exists();
    if has_output && !request.force {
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
        speed: request.speed,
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
    plans: &[ChapterPlan],
    synthesizer: &VoiceBank,
    encoder: &FfmpegEncoder,
    job_dir: &Path,
    chapters_dir: &Path,
    previous: &[JobChapter],
    request: &ConvertRequest,
    progress: &mut dyn FnMut(Progress),
) -> Result<Vec<ChapterAudio>, CoreError> {
    let total = plans.len();
    let mut audios: Vec<Option<ChapterAudio>> = (0..total).map(|_| None).collect();
    let mut completed = 0_usize;
    let mut tasks = Vec::new();

    for (position, plan) in plans.iter().enumerate() {
        let chapter = &plan.chapter;
        let audio_path = chapters_dir.join(format!("chapter_{}.opus", chapter.id.as_str()));
        let marks_path = chapters_dir.join(format!("chapter_{}.marks.json", chapter.id.as_str()));
        let reusable = previous.iter().any(|chapter_state| {
            chapter_state.chapter_id == chapter.id
                && chapter_state.status == JobStatus::Completed
                && chapter_state.text_hash.as_deref() == Some(plan.hash.as_str())
                && audio_path.is_file()
                && marks_path.is_file()
        });
        if reusable {
            let raw = std::fs::read_to_string(&marks_path)?;
            let mut audio = serde_json::from_str::<ChapterAudio>(&raw).map_err(|error| {
                CoreError::Storage(format!(
                    "invalid chapter marks {}: {error}",
                    marks_path.display()
                ))
            })?;
            audio.index = chapter.index;
            audio.title = chapter.title.clone();
            audio.opus_path = audio_path.clone();
            store.upsert_job_chapter(&JobChapter {
                job_id: job.id.clone(),
                chapter_id: chapter.id.clone(),
                status: JobStatus::Completed,
                audio_path: Some(audio_path),
                duration_ms: Some(audio.duration_ms),
                text_hash: Some(plan.hash.clone()),
            })?;
            audios[position] = Some(audio.clone());
            completed += 1;
            progress(Progress::Chapter {
                position: completed,
                total,
                title: chapter.title.clone(),
                duration_ms: audio.duration_ms,
                reused: true,
            });
            job.progress = completed as f32 / total as f32;
            job.updated_at = now_rfc3339();
            store.update_job(job)?;
            continue;
        }
        if plan.inputs.is_empty() {
            continue;
        }
        tasks.push((
            position,
            chapter.index,
            chapter.title.clone(),
            plan.inputs.clone(),
            audio_path,
            marks_path,
            job_dir.join(format!("work_{:05}", chapter.index)),
        ));
    }

    if tasks.is_empty() {
        return Ok(audios.into_iter().flatten().collect());
    }

    let workers = piper_workers().min(tasks.len());
    let queue = Arc::new(Mutex::new(VecDeque::from(tasks)));
    let (sender, receiver) = mpsc::channel();
    let scope_result = std::thread::scope(|scope| -> Result<(), CoreError> {
        for _ in 0..workers {
            let queue = Arc::clone(&queue);
            let sender = sender.clone();
            scope.spawn(move || loop {
                let task = queue.lock().expect("chapter queue poisoned").pop_front();
                let Some((
                    position,
                    chapter_index,
                    title,
                    inputs,
                    audio_path,
                    marks_path,
                    work_dir,
                )) = task
                else {
                    break;
                };
                let options = ConvertOptions {
                    speed: request.speed,
                    keep_temp: request.keep_temp,
                    bitrate: request
                        .bitrate
                        .clone()
                        .unwrap_or_else(|| aurea_tts::DEFAULT_OPUS_BITRATE.to_owned()),
                    cancel: request.cancel.clone(),
                };
                let result = convert_chapter_with(
                    synthesizer,
                    encoder,
                    chapter_index,
                    &title,
                    &inputs,
                    &work_dir,
                    &audio_path,
                    &options,
                );
                if sender
                    .send((position, audio_path, marks_path, result))
                    .is_err()
                {
                    break;
                }
            });
        }
        drop(sender);

        for (position, audio_path, marks_path, result) in receiver {
            let audio = result?;
            let chapter = &plans[position].chapter;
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
                text_hash: Some(plans[position].hash.clone()),
            })?;
            completed += 1;
            progress(Progress::Chapter {
                position: completed,
                total,
                title: chapter.title.clone(),
                duration_ms: audio.duration_ms,
                reused: false,
            });
            audios[position] = Some(audio);
            job.progress = completed as f32 / total as f32;
            job.updated_at = now_rfc3339();
            store.update_job(job)?;
        }
        Ok(())
    });
    scope_result?;
    Ok(audios.into_iter().flatten().collect())
}

fn chapter_cache_key(voice_id: &str, request: &ConvertRequest) -> String {
    let bitrate = request
        .bitrate
        .as_deref()
        .unwrap_or(aurea_tts::DEFAULT_OPUS_BITRATE);
    let mut key = format!("{voice_id}-{:.3}-{bitrate}", request.speed);
    key.retain(|character| {
        character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.')
    });
    key
}

fn chapter_cache_hash(
    chapter: &Chapter,
    inputs: &[SentenceInput],
    request: &ConvertRequest,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(chapter.title.as_bytes());
    hasher.update([0]);
    hasher.update(request.speed.to_le_bytes());
    hasher.update([0]);
    hasher.update(
        request
            .bitrate
            .as_deref()
            .unwrap_or(aurea_tts::DEFAULT_OPUS_BITRATE)
            .as_bytes(),
    );
    for input in inputs {
        hasher.update([0]);
        hasher.update(input.text.as_bytes());
        hasher.update([0]);
        hasher.update(input.spoken.as_bytes());
        hasher.update([0]);
        hasher.update(input.voice.as_deref().unwrap_or_default().as_bytes());
    }
    let digest = hasher.finalize();
    let mut output = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(output, "{byte:02x}");
    }
    output
}

fn piper_workers() -> usize {
    let configured = std::env::var("AUREA_PIPER_JOBS")
        .ok()
        .and_then(|value| value.parse::<usize>().ok());
    let cores = std::thread::available_parallelism()
        .map(|count| count.get())
        .unwrap_or(1);
    worker_count(configured, cores)
}

fn worker_count(configured: Option<usize>, cores: usize) -> usize {
    configured.unwrap_or_else(|| cores.clamp(1, 4)).clamp(1, 8)
}

#[allow(clippy::too_many_arguments)]
fn assemble_output(
    book: &aurea_core::Book,
    voice_id: &str,
    language: &str,
    audios: &[ChapterAudio],
    encoder: &FfmpegEncoder,
    output_dir: &Path,
    request: &ConvertRequest,
    piper_binary: &Path,
    ffmpeg_binary: &Path,
    sample_rate: u32,
) -> Result<BookMarks, CoreError> {
    if audios.is_empty() {
        return Err(CoreError::InvalidInput(
            "the book produced no audio; every chapter was empty".to_owned(),
        ));
    }
    std::fs::create_dir_all(output_dir)?;
    let chapter_paths: Vec<PathBuf> = audios.iter().map(|audio| audio.opus_path.clone()).collect();
    let final_opus = output_dir.join("book.opus");
    let temporary_opus = PathBuf::from(format!("{}.tmp", final_opus.display()));
    if let Some(background) = &request.background {
        let speech = PathBuf::from(format!("{}.speech.tmp", final_opus.display()));
        let bitrate = request
            .bitrate
            .clone()
            .unwrap_or_else(|| aurea_tts::DEFAULT_OPUS_BITRATE.to_owned());
        let result = (|| -> Result<(), CoreError> {
            encoder.encode_concat(&chapter_paths, &speech)?;
            mix_background(
                ffmpeg_binary,
                &speech,
                background,
                &temporary_opus,
                &bitrate,
                request.background_volume,
            )?;
            std::fs::rename(&temporary_opus, &final_opus).map_err(|error| {
                CoreError::Io(format!("cannot publish {}: {error}", final_opus.display()))
            })
        })();
        let _ = std::fs::remove_file(&speech);
        if result.is_err() {
            let _ = std::fs::remove_file(&temporary_opus);
        }
        result?;
    } else {
        encoder.encode_concat(&chapter_paths, &temporary_opus)?;
        std::fs::rename(&temporary_opus, &final_opus).map_err(|error| {
            CoreError::Io(format!("cannot publish {}: {error}", final_opus.display()))
        })?;
    }

    let marks = assemble_marks(book, voice_id, language, audios)?;
    write_marks(&marks, &output_dir.join("book.marks.json"))?;

    let mut metadata = json!({
        "version": 1,
        "generator": format!("aurea-studio {}", env!("CARGO_PKG_VERSION")),
        "book_id": book.id,
        "title": book.title,
        "author": book.author,
        "language": language,
        "voice": voice_id,
        "voice_sample_rate": sample_rate,
        "speed": request.speed,
        "duration_ms": marks.duration_ms,
        "chapters": marks.chapters.len(),
        "piper": binary_version(piper_binary),
        "ffmpeg": binary_version(ffmpeg_binary),
        "created_at": now_rfc3339(),
    });
    if let Some(background) = &request.background {
        metadata["background_audio"] = json!(background
            .file_name()
            .map(|name| name.to_string_lossy().into_owned()));
        metadata["background_volume"] = json!(request.background_volume);
    }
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

fn write_json_atomic(path: &Path, value: &serde_json::Value) -> Result<(), CoreError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = format!(
        "{}\n",
        serde_json::to_string_pretty(value)
            .map_err(|error| CoreError::InvalidInput(format!("cannot serialize JSON: {error}")))?
    );
    let temporary = PathBuf::from(format!("{}.tmp", path.display()));
    std::fs::write(&temporary, json)?;
    std::fs::rename(&temporary, path)
        .map_err(|error| CoreError::Io(format!("cannot publish {}: {error}", path.display())))
}

#[cfg(test)]
mod job_tests {
    use super::*;
    use aurea_core::Book;

    #[test]
    fn resumes_a_failed_job_in_place() {
        let directory = tempfile::tempdir().unwrap();
        let workspace = crate::Workspace::from_root(directory.path().join("data"));
        let mut store = workspace.open_store().unwrap();
        let now = now_rfc3339();
        let book = Book {
            id: Id::from("book-1"),
            title: "Book".to_owned(),
            author: None,
            language: Some("es".to_owned()),
            cover_path: None,
            source_path: PathBuf::from("book.epub"),
            source_hash: "hash".to_owned(),
            created_at: now.clone(),
            updated_at: now.clone(),
        };
        store.insert_book(&book, &[], "es").unwrap();
        let output_dir = directory.path().join("out");
        let failed = Job {
            id: Id::from("job-1"),
            book_id: book.id.clone(),
            voice_id: "voice".to_owned(),
            speed: 1.0,
            status: JobStatus::Failed,
            progress: 0.5,
            output_dir: output_dir.clone(),
            error: Some("boom".to_owned()),
            created_at: now.clone(),
            updated_at: now,
        };
        store.insert_job(&failed).unwrap();
        let request = ConvertRequest {
            book_id: book.id.clone(),
            voice: None,
            speed: 1.25,
            output_dir: Some(output_dir.clone()),
            bitrate: None,
            keep_temp: false,
            force: false,
            cancel: None,
            background: None,
            background_volume: DEFAULT_BACKGROUND_VOLUME,
        };
        let resumed = open_job(&mut store, &book, "voice", &request, &output_dir).unwrap();
        assert_eq!(resumed.id, failed.id);
        assert_eq!(resumed.status, JobStatus::Running);
        assert_eq!(resumed.speed, 1.25);
        assert!(resumed.error.is_none());
        let stored = store.get_job(&failed.id).unwrap().unwrap();
        assert_eq!(stored.status, JobStatus::Running);
        assert!(stored.error.is_none());
    }
}

#[cfg(test)]
mod worker_tests {
    use super::worker_count;

    #[test]
    fn worker_count_is_bounded_and_defaults_to_four() {
        assert_eq!(worker_count(None, 1), 1);
        assert_eq!(worker_count(None, 12), 4);
        assert_eq!(worker_count(Some(1), 12), 1);
        assert_eq!(worker_count(Some(8), 12), 8);
        assert_eq!(worker_count(Some(0), 12), 1);
    }
}
