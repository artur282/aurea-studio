use aurea_core::{CoreError, Id};
use aurea_pipeline::export::bundle_dir;
use aurea_pipeline::waveform::{load_or_build, Waveform};
use aurea_pipeline::Workspace;
use serde_json::json;

/// Options for `aurea-studio waveform`.
pub struct WaveformSettings {
    pub book_id: String,
    pub buckets: usize,
    pub refresh: bool,
    pub json: bool,
}

/// Prints or refreshes the peak waveform of a converted bundle.
pub fn run(workspace: &Workspace, settings: WaveformSettings) -> Result<(), CoreError> {
    let store = workspace.open_store_read_only()?;
    let book_id = Id::from(settings.book_id);
    let (book, bundle) = bundle_dir(&store, &workspace.output_dir(), &book_id)?;
    let ffmpeg = aurea_tts::find_binary("ffmpeg")?;
    let waveform = load_or_build(&bundle, &ffmpeg, settings.buckets, settings.refresh)?;
    if settings.json {
        println!(
            "{}",
            json!({
                "book_id": book.id,
                "title": book.title,
                "output_dir": bundle,
                "duration_ms": waveform.duration_ms,
                "buckets": waveform.buckets.len(),
                "peaks": waveform.buckets,
            })
        );
    } else {
        println!(
            "Waveform for {}: {} bars, {:.1} min",
            book.title,
            waveform.buckets.len(),
            waveform.duration_ms as f64 / 60_000.0
        );
        println!("{}", sparkline(&waveform));
    }
    Ok(())
}

fn sparkline(waveform: &Waveform) -> String {
    const LEVELS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let width = 64.min(waveform.buckets.len());
    (0..width)
        .map(|position| {
            let start = position * waveform.buckets.len() / width;
            let end = ((position + 1) * waveform.buckets.len() / width).max(start + 1);
            let peak = waveform.buckets[start..end]
                .iter()
                .copied()
                .max()
                .unwrap_or(0);
            LEVELS[(usize::from(peak) * (LEVELS.len() - 1) / 255).min(LEVELS.len() - 1)]
        })
        .collect()
}
