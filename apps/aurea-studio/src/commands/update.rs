use aurea_core::CoreError;
use serde_json::json;

const RELEASES_URL: &str = "https://api.github.com/repos/artur282/aurea-studio/releases/latest";

/// Checks the latest published release without downloading or installing it.
pub fn check(as_json: bool) -> Result<(), CoreError> {
    let (latest, url) = latest_release()?;
    let current = env!("CARGO_PKG_VERSION");
    let available = is_newer(&latest, current)?;
    if as_json {
        println!(
            "{}",
            json!({
                "status": if available { "update_available" } else { "up_to_date" },
                "current": current,
                "latest": latest,
                "url": url,
            })
        );
    } else if available {
        println!("Aurea Studio {latest} is available (running {current}).");
        println!("Download: {url}");
    } else {
        println!("Aurea Studio {current} is up to date (latest {latest}).");
    }
    Ok(())
}

fn latest_release() -> Result<(String, String), CoreError> {
    let endpoint =
        std::env::var("AUREA_STUDIO_UPDATE_URL").unwrap_or_else(|_| RELEASES_URL.to_owned());
    let body = ureq::get(&endpoint)
        .header(
            "User-Agent",
            format!("aurea-studio/{}", env!("CARGO_PKG_VERSION")),
        )
        .call()
        .map_err(network)?
        .body_mut()
        .read_to_string()
        .map_err(|error| {
            CoreError::Network(format!("cannot read the release response: {error}"))
        })?;
    let value: serde_json::Value = serde_json::from_str(&body)
        .map_err(|error| CoreError::Network(format!("invalid release response: {error}")))?;
    let tag = value
        .get("tag_name")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| CoreError::Network("the release has no tag_name".to_owned()))?;
    let url = value
        .get("html_url")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("https://github.com/artur282/aurea-studio/releases")
        .to_owned();
    Ok((tag.trim_start_matches('v').to_owned(), url))
}

fn is_newer(latest: &str, current: &str) -> Result<bool, CoreError> {
    let latest = parse_version(latest)?;
    let current = parse_version(current)?;
    Ok(latest > current)
}

fn parse_version(value: &str) -> Result<(u64, u64, u64), CoreError> {
    let base = value.trim().trim_start_matches('v');
    let base = base.split('-').next().unwrap_or(base);
    let mut parts = base.split('.');
    let major = parse_number(parts.next(), value)?;
    let minor = parse_number(parts.next(), value)?;
    let patch = parse_number(parts.next(), value)?;
    if parts.next().is_some() {
        return Err(CoreError::InvalidInput(format!(
            "unexpected version '{value}'"
        )));
    }
    Ok((major, minor, patch))
}

fn parse_number(part: Option<&str>, value: &str) -> Result<u64, CoreError> {
    part.ok_or_else(|| CoreError::InvalidInput(format!("unexpected version '{value}'")))?
        .parse()
        .map_err(|_| CoreError::InvalidInput(format!("unexpected version '{value}'")))
}

fn network(error: ureq::Error) -> CoreError {
    CoreError::Network(format!("cannot check GitHub releases: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_compares_versions() {
        assert_eq!(parse_version("v1.2.3").unwrap(), (1, 2, 3));
        assert_eq!(parse_version("1.2.3-rc.1").unwrap(), (1, 2, 3));
        assert!(is_newer("1.2.0", "1.1.0").unwrap());
        assert!(!is_newer("1.1.0", "1.1.0").unwrap());
        assert!(!is_newer("1.0.9", "1.1.0").unwrap());
        assert!(parse_version("nope").is_err());
    }
}
