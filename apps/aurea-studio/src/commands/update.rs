use aurea_core::CoreError;
use aurea_pipeline::update::{self, UpdateInfo};
use serde_json::json;

/// Checks the latest published release without downloading or installing it.
pub fn check(as_json: bool) -> Result<(), CoreError> {
    let info = update::check()?;
    print_check(&info, as_json);
    Ok(())
}

fn print_check(info: &UpdateInfo, as_json: bool) {
    if as_json {
        println!(
            "{}",
            json!({
                "status": if info.available { "update_available" } else { "up_to_date" },
                "current": info.current,
                "latest": info.latest,
                "url": info.url,
            })
        );
    } else if info.available {
        println!(
            "Aurea Studio {} is available (running {}).",
            info.latest, info.current
        );
        println!("Download: {}", info.url);
    } else {
        println!(
            "Aurea Studio {} is up to date (latest {}).",
            info.current, info.latest
        );
    }
}

/// Checks for a newer release and downloads, verifies and installs it.
pub fn install(as_json: bool) -> Result<(), CoreError> {
    let info = update::check()?;
    if !info.available {
        print_check(&info, as_json);
        return Ok(());
    }
    let mut last_message = String::new();
    let mut last_decile = u8::MAX;
    update::install(&info, &mut |progress| {
        let decile = progress
            .received
            .saturating_mul(10)
            .checked_div(progress.total)
            .unwrap_or(0)
            .min(10) as u8;
        if progress.message != last_message || decile != last_decile {
            if progress.total == 0 {
                eprintln!("{}", progress.message);
            } else {
                eprintln!("{}: {}%", progress.message, decile * 10);
            }
            last_message = progress.message.clone();
            last_decile = decile;
        }
    })?;
    if as_json {
        println!(
            "{}",
            json!({
                "status": "updated",
                "current": info.current,
                "latest": info.latest,
                "url": info.url,
            })
        );
    } else {
        println!(
            "Updated Aurea Studio to {}. Restart the app to use it.",
            info.latest
        );
    }
    Ok(())
}
