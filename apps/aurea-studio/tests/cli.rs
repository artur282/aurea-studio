use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

struct Fixture;

impl Fixture {
    fn write(directory: &Path) -> PathBuf {
        Self::write_named(directory, "el-libro.epub", "El libro", "Primera frase.")
    }

    fn write_named(
        directory: &Path,
        file_name: &str,
        title: &str,
        first_sentence: &str,
    ) -> PathBuf {
        let path = directory.join(file_name);
        let file = std::fs::File::create(&path).unwrap();
        let mut writer = ZipWriter::new(file);
        let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        writer.start_file("mimetype", stored).unwrap();
        writer.write_all(b"application/epub+zip").unwrap();
        writer
            .start_file("META-INF/container.xml", deflated)
            .unwrap();
        writer
            .write_all(
                br#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#,
            )
            .unwrap();
        writer.start_file("OEBPS/content.opf", deflated).unwrap();
        let opf = format!(
            r#"<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
<dc:title>{title}</dc:title><dc:creator>Ana Perez</dc:creator><dc:language>es</dc:language>
<meta name="cover" content="cover-img"/>
</metadata>
<manifest>
<item id="c1" href="text/ch1.xhtml" media-type="application/xhtml+xml"/>
<item id="c2" href="text/ch2.xhtml" media-type="application/xhtml+xml"/>
<item id="cover-img" href="images/cover.jpg" media-type="image/jpeg"/>
</manifest>
<spine><itemref idref="c1"/><itemref idref="c2"/></spine>
</package>"#
        );
        writer.write_all(opf.as_bytes()).unwrap();
        writer.start_file("OEBPS/text/ch1.xhtml", deflated).unwrap();
        let first = format!(
            r#"<html xmlns="http://www.w3.org/1999/xhtml"><head><title>Uno</title></head><body><h1>Uno</h1><p>{first_sentence}</p><p>Segunda frase.</p></body></html>"#
        );
        writer.write_all(first.as_bytes()).unwrap();
        writer.start_file("OEBPS/text/ch2.xhtml", deflated).unwrap();
        writer
            .write_all(
                br#"<html xmlns="http://www.w3.org/1999/xhtml"><head><title>Dos</title></head><body><h1>Dos</h1><p>Tercera frase.</p></body></html>"#,
            )
            .unwrap();
        writer
            .start_file("OEBPS/images/cover.jpg", deflated)
            .unwrap();
        writer.write_all(b"\xFF\xD8\xFF\xE0cover").unwrap();
        writer.finish().unwrap();
        path
    }
}

fn fake_tools(directory: &Path) -> PathBuf {
    let bin = directory.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let piper = bin.join("piper");
    std::fs::write(
        &piper,
        r#"#!/usr/bin/env bash
if [ "$1" = "--version" ]; then echo "piper 1.2.3"; exit 0; fi
printf '%s\n' "$*" >> "$(dirname "$0")/piper.log"
out=""
while [ $# -gt 0 ]; do
  case "$1" in
    --output_file) out="$2"; shift 2 ;;
    *) shift ;;
  esac
done
printf 'RIFF\x98\x22\x00\x00WAVEfmt \x10\x00\x00\x00\x01\x00\x01\x00\x22\x56\x00\x00\x44\xac\x00\x00\x02\x00\x10\x00data\x74\x22\x00\x00' > "$out"
head -c 8820 /dev/zero >> "$out"
"#,
    )
    .unwrap();
    let ffmpeg = bin.join("ffmpeg");
    std::fs::write(
        &ffmpeg,
        r#"#!/usr/bin/env bash
if [ "$1" = "--version" ]; then echo "ffmpeg version 7.0"; exit 0; fi
out=""
for arg in "$@"; do
  if [ "$arg" = "pipe:1" ]; then
    head -c 3200 /dev/zero
    printf '\x00\x00\x80\x3f'
    head -c 3200 /dev/zero
    printf '\x00\x00\x80\x3f'
    exit 0
  fi
  out="$arg"
done
printf 'fake-opus' > "$out"
"#,
    )
    .unwrap();
    for tool in [&piper, &ffmpeg] {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(tool, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    bin
}

fn make_voice(root: &Path) -> PathBuf {
    let voice = root.join("voices-src/es_ES-sharvard-medium");
    std::fs::create_dir_all(&voice).unwrap();
    std::fs::write(voice.join("voice.onnx"), b"onnx").unwrap();
    std::fs::write(
        voice.join("voice.onnx.json"),
        r#"{"audio":{"sample_rate":22050}}"#,
    )
    .unwrap();
    voice
}

struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

fn cli(data_dir: &Path, bin: &Path, args: &[&str]) -> Run {
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let output = Command::new(env!("CARGO_BIN_EXE_aurea-studio"))
        .arg("--data-dir")
        .arg(data_dir)
        .args(args)
        .env("PATH", path)
        .env_remove("AUREA_STUDIO_HOME")
        .output()
        .unwrap();
    Run {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

fn json_of(text: &str) -> serde_json::Value {
    serde_json::from_str(text.trim())
        .unwrap_or_else(|error| panic!("invalid JSON: {error}: {text}"))
}

#[test]
fn edits_reuse_unchanged_chapters_when_reconverting() {
    let directory = tempfile::tempdir().unwrap();
    let data_dir = directory.path().join("data");
    let bin = fake_tools(directory.path());
    let voice = make_voice(directory.path());
    let epub = Fixture::write(directory.path());

    let imported = cli(
        &data_dir,
        &bin,
        &["import", epub.to_str().unwrap(), "--json"],
    );
    assert_eq!(imported.code, 0, "stderr: {}", imported.stderr);
    let book_id = json_of(&imported.stdout)["book_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let installed = cli(
        &data_dir,
        &bin,
        &["voices", "install", voice.to_str().unwrap(), "--json"],
    );
    assert_eq!(installed.code, 0, "stderr: {}", installed.stderr);

    let first = cli(
        &data_dir,
        &bin,
        &[
            "convert",
            &book_id,
            "--voice",
            "es_ES-sharvard-medium",
            "--json",
        ],
    );
    assert_eq!(first.code, 0, "stderr: {}", first.stderr);
    let log = bin.join("piper.log");
    let initial = std::fs::read_to_string(&log).unwrap().lines().count();
    assert_eq!(initial, 5, "the fixture has five sentences");

    {
        let connection = rusqlite::Connection::open(data_dir.join("library.db")).unwrap();
        connection
            .execute(
                "UPDATE sentences SET original_text = text, text = 'Frase editada.', char_count = 13
                 WHERE id = (SELECT s.id FROM sentences s JOIN chapters c ON c.id = s.chapter_id
                             WHERE c.book_id = ?1 AND s.text = 'Primera frase.')",
                rusqlite::params![book_id],
            )
            .unwrap();
    }

    let second = cli(
        &data_dir,
        &bin,
        &[
            "convert",
            &book_id,
            "--voice",
            "es_ES-sharvard-medium",
            "--force",
            "--json",
        ],
    );
    assert_eq!(second.code, 0, "stderr: {}", second.stderr);
    assert!(second.stdout.contains("\"status\":\"completed\""));
    let after = std::fs::read_to_string(&log).unwrap().lines().count();
    assert_eq!(
        after - initial,
        3,
        "only the edited chapter (three sentences) should be re-synthesized"
    );

    let output = json_of(&second.stdout)["output_dir"]
        .as_str()
        .unwrap()
        .to_owned();
    let marks =
        json_of(&std::fs::read_to_string(Path::new(&output).join("book.marks.json")).unwrap());
    assert!(marks["chapters"][0]["sentences"]
        .as_array()
        .unwrap()
        .iter()
        .any(|sentence| sentence["text"] == "Frase editada."));
    assert!(marks["chapters"][1]["sentences"]
        .as_array()
        .unwrap()
        .iter()
        .any(|sentence| sentence["text"] == "Tercera frase."));
}

#[test]
fn batch_converts_every_book_and_skips_existing_bundles() {
    let directory = tempfile::tempdir().unwrap();
    let data_dir = directory.path().join("data");
    let bin = fake_tools(directory.path());
    let voice = make_voice(directory.path());
    let first = Fixture::write_named(directory.path(), "uno.epub", "Libro uno", "Frase uno.");
    let second = Fixture::write_named(directory.path(), "dos.epub", "Libro dos", "Frase dos.");

    for path in [&first, &second] {
        let imported = cli(
            &data_dir,
            &bin,
            &["import", path.to_str().unwrap(), "--json"],
        );
        assert_eq!(imported.code, 0, "stderr: {}", imported.stderr);
    }
    let installed = cli(
        &data_dir,
        &bin,
        &["voices", "install", voice.to_str().unwrap(), "--json"],
    );
    assert_eq!(installed.code, 0, "stderr: {}", installed.stderr);

    let out = directory.path().join("batch-out");
    let batch = cli(
        &data_dir,
        &bin,
        &[
            "batch",
            "--voice",
            "es_ES-sharvard-medium",
            "--out",
            out.to_str().unwrap(),
            "--json",
        ],
    );
    assert_eq!(batch.code, 0, "stderr: {}", batch.stderr);
    let lines: Vec<serde_json::Value> = batch
        .stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(json_of)
        .collect();
    assert_eq!(lines.len(), 3, "stdout: {}", batch.stdout);
    assert_eq!(lines[0]["status"], "completed");
    assert_eq!(lines[1]["status"], "completed");
    assert_eq!(lines[2]["status"], "batch_completed");
    assert_eq!(lines[2]["total"], 2);
    assert_eq!(lines[2]["completed"], 2);
    assert_eq!(lines[2]["failed"], 0);
    for slug in ["libro-uno", "libro-dos"] {
        assert!(out.join(slug).join("book.opus").is_file());
        assert!(out.join(slug).join("book.marks.json").is_file());
    }

    let again = cli(
        &data_dir,
        &bin,
        &[
            "batch",
            "--voice",
            "es_ES-sharvard-medium",
            "--out",
            out.to_str().unwrap(),
            "--json",
        ],
    );
    assert_eq!(again.code, 0, "stderr: {}", again.stderr);
    let lines: Vec<serde_json::Value> = again
        .stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(json_of)
        .collect();
    assert_eq!(lines[0]["status"], "skipped");
    assert_eq!(lines[1]["status"], "skipped");
    assert_eq!(lines[2]["skipped"], 2);
}

#[test]
fn import_convert_resume_and_delete() {
    let directory = tempfile::tempdir().unwrap();
    let data_dir = directory.path().join("data");
    let bin = fake_tools(directory.path());
    let voice = make_voice(directory.path());
    let epub = Fixture::write(directory.path());

    // The command surface stays discoverable.
    let help = cli(&data_dir, &bin, &["--help"]);
    assert_eq!(help.code, 0, "stderr: {}", help.stderr);
    assert!(help.stdout.contains("convert"));
    assert!(help.stdout.contains("mcp"));

    // Import.
    let imported = cli(
        &data_dir,
        &bin,
        &["import", epub.to_str().unwrap(), "--json"],
    );
    assert_eq!(imported.code, 0, "stderr: {}", imported.stderr);
    let imported = json_of(&imported.stdout);
    assert_eq!(imported["status"], "imported");
    assert_eq!(imported["chapters"], 2);
    assert_eq!(imported["sentences"], 5);
    let book_id = imported["book_id"].as_str().unwrap().to_owned();

    // Re-importing the same file is a no-op.
    let duplicate = cli(
        &data_dir,
        &bin,
        &["import", epub.to_str().unwrap(), "--json"],
    );
    assert_eq!(duplicate.code, 0);
    assert_eq!(json_of(&duplicate.stdout)["status"], "duplicate");

    let listed = cli(&data_dir, &bin, &["library", "list", "--json"]);
    assert_eq!(listed.code, 0);
    assert_eq!(json_of(&listed.stdout).as_array().unwrap().len(), 1);

    // Converting without a voice fails with the dependency exit code.
    let no_voice = cli(&data_dir, &bin, &["convert", &book_id, "--json"]);
    assert_eq!(no_voice.code, 5, "stderr: {}", no_voice.stderr);

    // Install the local voice.
    let installed = cli(
        &data_dir,
        &bin,
        &["voices", "install", voice.to_str().unwrap(), "--json"],
    );
    assert_eq!(installed.code, 0, "stderr: {}", installed.stderr);
    assert_eq!(json_of(&installed.stdout)["id"], "es_ES-sharvard-medium");
    let voices = cli(&data_dir, &bin, &["voices", "list", "--json"]);
    assert_eq!(json_of(&voices.stdout).as_array().unwrap().len(), 1);

    // Convert with --keep-temp so the chapter cache survives for the resume test.
    let converted = cli(
        &data_dir,
        &bin,
        &[
            "convert",
            &book_id,
            "--voice",
            "es_ES-sharvard-medium",
            "--keep-temp",
            "--json",
        ],
    );
    assert_eq!(converted.code, 0, "stderr: {}", converted.stderr);
    let summary = json_of(&converted.stdout);
    assert_eq!(summary["status"], "completed");
    assert_eq!(summary["chapters"], 2);
    assert_eq!(summary["duration_ms"], 1000);
    let output_dir = PathBuf::from(summary["output_dir"].as_str().unwrap());
    assert!(output_dir.join("book.opus").is_file());
    assert!(output_dir.join("book.marks.json").is_file());
    assert!(output_dir.join("metadata.json").is_file());
    assert!(output_dir.join("cover.jpg").is_file());
    let marks = json_of(&std::fs::read_to_string(output_dir.join("book.marks.json")).unwrap());
    assert_eq!(marks["version"], 1);
    assert_eq!(marks["duration_ms"], 1000);
    assert_eq!(marks["chapters"][1]["start_ms"], 600);
    assert_eq!(marks["chapters"][0]["sentences"][0]["end_ms"], 200);
    assert_eq!(marks["chapters"][0]["sentences"][0]["text"], "Uno");
    let metadata = json_of(&std::fs::read_to_string(output_dir.join("metadata.json")).unwrap());
    assert_eq!(metadata["voice"], "es_ES-sharvard-medium");
    assert_eq!(metadata["chapters"], 2);

    // Another process can have a live conversion while these commands inspect a bundle.
    let job_id = summary["job_id"].as_str().unwrap().to_owned();
    let inspection_export = data_dir.join("inspection-export");
    let commands = [
        vec!["jobs", "list", "--json"],
        vec!["jobs", "status", &job_id, "--json"],
        vec!["library", "list", "--json"],
        vec!["library", "show", &book_id, "--json"],
        vec!["waveform", &book_id, "--json"],
        vec![
            "export",
            &book_id,
            "--to",
            inspection_export.to_str().unwrap(),
            "--json",
        ],
    ];
    let connection = rusqlite::Connection::open(data_dir.join("library.db")).unwrap();
    let mut changed = Vec::new();
    for args in commands {
        connection
            .execute(
                "UPDATE jobs SET status = 'running' WHERE id = ?1",
                [&job_id],
            )
            .unwrap();
        connection
            .execute(
                "UPDATE job_chapters SET status = 'running' WHERE job_id = ?1",
                [&job_id],
            )
            .unwrap();
        let result = cli(&data_dir, &bin, &args);
        assert_eq!(result.code, 0, "command {args:?}: {}", result.stderr);
        let job: String = connection
            .query_row("SELECT status FROM jobs WHERE id = ?1", [&job_id], |row| {
                row.get(0)
            })
            .unwrap();
        let running_chapters: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM job_chapters WHERE job_id = ?1 AND status = 'running'",
                [&job_id],
                |row| row.get(0),
            )
            .unwrap();
        if job != "running" || running_chapters != 2 {
            changed.push((args, job, running_chapters));
        }
    }
    assert!(
        changed.is_empty(),
        "inspection changed running work: {changed:?}"
    );
    connection
        .execute(
            "UPDATE jobs SET status = 'completed' WHERE id = ?1",
            [&job_id],
        )
        .unwrap();
    connection
        .execute(
            "UPDATE job_chapters SET status = 'completed' WHERE job_id = ?1",
            [&job_id],
        )
        .unwrap();
    drop(connection);
    std::fs::remove_file(output_dir.join("book.waveform.json")).unwrap();

    // The waveform is generated from the final Opus and cached beside it.
    let waveform = cli(&data_dir, &bin, &["waveform", &book_id, "--json"]);
    assert_eq!(waveform.code, 0, "stderr: {}", waveform.stderr);
    let waveform = json_of(&waveform.stdout);
    assert_eq!(waveform["duration_ms"], 200);
    assert_eq!(waveform["buckets"], 600);
    assert!(waveform["peaks"]
        .as_array()
        .unwrap()
        .iter()
        .any(|peak| peak == 255));
    assert!(output_dir.join("book.waveform.json").is_file());

    // A second conversion without --force refuses to overwrite.
    let refused = cli(&data_dir, &bin, &["convert", &book_id, "--json"]);
    assert_eq!(refused.code, 2, "stderr: {}", refused.stderr);
    assert!(refused.stderr.contains("--force"));

    // Simulate a crash: leave the job running and forget the second chapter.
    {
        let connection = rusqlite::Connection::open(data_dir.join("library.db")).unwrap();
        connection
            .execute(
                "DELETE FROM job_chapters WHERE job_id = ?1 AND chapter_id NOT IN \
                 (SELECT id FROM chapters WHERE book_id = ?2 AND \"index\" = 0)",
                rusqlite::params![job_id, book_id],
            )
            .unwrap();
        connection
            .execute(
                "UPDATE jobs SET status = 'running' WHERE id = ?1",
                rusqlite::params![job_id],
            )
            .unwrap();
    }
    let resumed = cli(
        &data_dir,
        &bin,
        &[
            "convert",
            &book_id,
            "--voice",
            "es_ES-sharvard-medium",
            "--keep-temp",
        ],
    );
    assert_eq!(resumed.code, 0, "stderr: {}", resumed.stderr);
    assert!(
        resumed.stdout.contains("(reused)"),
        "stdout: {}",
        resumed.stdout
    );
    let marks = json_of(&std::fs::read_to_string(output_dir.join("book.marks.json")).unwrap());
    assert_eq!(
        marks["duration_ms"], 1000,
        "resume must not duplicate audio"
    );

    let jobs = cli(&data_dir, &bin, &["jobs", "list", "--json"]);
    assert_eq!(jobs.code, 0);
    let jobs = json_of(&jobs.stdout);
    assert_eq!(jobs.as_array().unwrap().len(), 1);
    assert_eq!(jobs[0]["status"], "completed");

    // Deletion requires --yes.
    let export_dir = data_dir.join("usb-export");
    let exported = cli(
        &data_dir,
        &bin,
        &[
            "export",
            &book_id,
            "--to",
            export_dir.to_str().unwrap(),
            "--zip",
            "--json",
        ],
    );
    assert_eq!(exported.code, 0, "stderr: {}", exported.stderr);
    let summary = json_of(&exported.stdout);
    let folder = summary["folder"].as_str().unwrap();
    assert!(Path::new(folder).join("book.opus").is_file());
    assert!(Path::new(folder).join("book.marks.json").is_file());
    let zip = summary["zip"].as_str().unwrap();
    assert!(Path::new(zip).is_file());

    // Android sidecars use camelCase, chapter-relative times and UTF-16 offsets.
    let android_dir = data_dir.join("android-export");
    let android = cli(
        &data_dir,
        &bin,
        &[
            "export",
            &book_id,
            "--to",
            android_dir.to_str().unwrap(),
            "--android-sidecars",
            "--zip",
            "--json",
        ],
    );
    assert_eq!(android.code, 0, "stderr: {}", android.stderr);
    let android_summary = json_of(&android.stdout);
    assert_eq!(android_summary["android_sidecars"], 2);
    let android_zip = android_summary["zip"].as_str().unwrap();
    let mut zip = zip::ZipArchive::new(std::fs::File::open(android_zip).unwrap()).unwrap();
    assert!(zip.by_name("android/chapter_00000.json").is_ok());
    assert!(zip.by_name("android/audio/chapter_00000.opus").is_ok());
    assert!(android_dir
        .join("el-libro/android/audio/chapter_00001.opus")
        .is_file());
    let sidecar_path = android_dir
        .join("el-libro")
        .join("android")
        .join("chapter_00000.json");
    let sidecar = json_of(&std::fs::read_to_string(&sidecar_path).unwrap());
    assert_eq!(sidecar["chapter"], 0);
    assert_eq!(sidecar["voice"], "es_ES-sharvard-medium");
    assert_eq!(sidecar["utterances"][0]["i"], 0);
    assert_eq!(sidecar["utterances"][0]["para"], 0);
    assert_eq!(sidecar["utterances"][0]["startMs"], 0);
    assert_eq!(sidecar["utterances"][0]["text"], "Uno");
    let first = &sidecar["utterances"][0];
    assert_eq!(
        first["charEnd"].as_u64().unwrap() - first["charStart"].as_u64().unwrap(),
        first["text"].as_str().unwrap().encode_utf16().count() as u64
    );
    let second_chapter = json_of(
        &std::fs::read_to_string(android_dir.join("el-libro/android/chapter_00001.json")).unwrap(),
    );
    assert_eq!(second_chapter["utterances"][0]["startMs"], 0);

    let refused = cli(&data_dir, &bin, &["library", "delete", &book_id]);
    assert_eq!(refused.code, 2);
    let deleted = cli(&data_dir, &bin, &["library", "delete", &book_id, "--yes"]);
    assert_eq!(deleted.code, 0, "stderr: {}", deleted.stderr);
    let listed = cli(&data_dir, &bin, &["library", "list", "--json"]);
    assert!(json_of(&listed.stdout).as_array().unwrap().is_empty());
    assert!(!data_dir.join("library").join(&book_id).exists());
}
