use std::path::PathBuf;
use std::time::Duration;

use aurea_core::{CoreError, Id};
use aurea_pipeline::android::export_android_sidecars;
use aurea_pipeline::audiobook::{export_audiobook, AudioFormat};
use aurea_pipeline::export::{export_to_folder, serve_bundle};
use aurea_pipeline::Workspace;
use serde_json::json;

/// Options of the `export` command.
pub struct ExportOptions {
    pub book_id: String,
    pub to: Option<PathBuf>,
    pub zip: bool,
    pub force: bool,
    pub android_sidecars: bool,
    pub serve: bool,
    pub timeout: u64,
    pub format: String,
    pub json: bool,
}

/// Exports a converted bundle to a folder/zip or serves it once over the LAN.
pub fn run(workspace: &Workspace, options: ExportOptions) -> Result<(), CoreError> {
    let ExportOptions {
        book_id,
        to,
        zip,
        force,
        android_sidecars,
        serve,
        timeout,
        format,
        json: as_json,
    } = options;
    if book_id.trim().is_empty() {
        return Err(CoreError::InvalidInput("book id is required".to_owned()));
    }
    let id = Id::from(book_id.as_str());
    let store = workspace.open_store_read_only()?;
    let audio_format = if format.eq_ignore_ascii_case("bundle") {
        None
    } else {
        Some(AudioFormat::parse(&format).ok_or_else(|| {
            CoreError::InvalidInput(format!(
                "unknown export format '{format}'; use bundle, m4b or mp3"
            ))
        })?)
    };
    if let Some(audio_format) = audio_format {
        if serve || zip || android_sidecars {
            return Err(CoreError::InvalidInput(
                "--format m4b or mp3 only supports --to and --force".to_owned(),
            ));
        }
        let destination = to.ok_or_else(|| {
            CoreError::InvalidInput("--to <folder> is required for m4b/mp3 export".to_owned())
        })?;
        let summary = export_audiobook(
            &store,
            &workspace.output_dir(),
            &id,
            &destination,
            audio_format,
            force,
        )?;
        if as_json {
            println!(
                "{}",
                json!({
                    "format": audio_format.label(),
                    "path": summary.path,
                    "bytes": summary.bytes,
                    "chapters": summary.chapters,
                })
            );
        } else {
            println!(
                "Exported {} ({} chapters, {:.1} MB) to {}",
                audio_format.label(),
                summary.chapters,
                summary.bytes as f64 / 1_000_000.0,
                summary.path.display()
            );
        }
        return Ok(());
    }
    let sidecars = if android_sidecars {
        export_android_sidecars(&store, &workspace.output_dir(), &id)?.len()
    } else {
        0
    };
    if serve {
        if to.is_some() {
            return Err(CoreError::InvalidInput(
                "--serve and --to cannot be combined".to_owned(),
            ));
        }
        let session = serve_bundle(
            &store,
            &workspace.output_dir(),
            &workspace.temp_dir(),
            &id,
            Duration::from_secs(timeout),
            None,
        )?;
        if as_json {
            println!(
                "{}",
                json!({"url": session.url, "token": session.token, "expires_in": timeout, "android_sidecars": sidecars})
            );
            session.wait()?;
            println!("{}", json!({"status": "served"}));
        } else {
            println!("One-time download link (expires in {timeout} s):");
            println!("  {}", session.url);
            println!();
            print_qr(&session.url)?;
            session.wait()?;
            println!("Download complete.");
        }
        return Ok(());
    }
    let destination = to.ok_or_else(|| {
        CoreError::InvalidInput("--to <folder> is required (or use --serve)".to_owned())
    })?;
    let summary = export_to_folder(
        &store,
        &workspace.output_dir(),
        &id,
        &destination,
        zip,
        force,
    )?;
    if as_json {
        println!(
            "{}",
            json!({
                "folder": summary.folder,
                "zip": summary.zip,
                "files": summary.files,
                "bytes": summary.bytes,
                "android_sidecars": sidecars,
            })
        );
    } else {
        println!(
            "Exported {} files ({:.1} MB) to {}",
            summary.files.len(),
            summary.bytes as f64 / 1_000_000.0,
            summary.folder.display()
        );
        if let Some(zip) = &summary.zip {
            println!("Zip: {}", zip.display());
        }
        if sidecars > 0 {
            println!("Android sidecars: {sidecars} chapters in android/");
        }
    }
    Ok(())
}

fn print_qr(url: &str) -> Result<(), CoreError> {
    let code = qrcode::QrCode::new(url.as_bytes())
        .map_err(|error| CoreError::InvalidInput(format!("cannot build the QR: {error}")))?;
    let image = code.render::<qrcode::render::unicode::Dense1x2>().build();
    println!("{image}");
    Ok(())
}
