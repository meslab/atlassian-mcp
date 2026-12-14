use serde::Deserialize;
use std::{env, fs, path::PathBuf};

#[derive(Deserialize)]
pub struct Config {
    pub site: String,
    pub email: String,
    pub api_token: String,
}

pub fn config_path() -> PathBuf {
    if let Ok(path) = env::var("ATLASSIAN_MCP_CONFIG") {
        return PathBuf::from(path);
    }
    let home = env::var("HOME").expect("HOME is not set");
    PathBuf::from(home).join(".config/atlassian-mcp/config.json")
}

impl Config {
    pub fn load() -> Result<Self, String> {
        let from_env = (
            env::var("ATLASSIAN_SITE"),
            env::var("ATLASSIAN_EMAIL"),
            env::var("ATLASSIAN_API_TOKEN"),
        );
        let mut config = match from_env {
            (Ok(site), Ok(email), Ok(api_token)) => Config {
                site,
                email,
                api_token,
            },
            _ => Self::from_file()?,
        };
        config.site = config
            .site
            .trim_start_matches("https://")
            .trim_end_matches('/')
            .to_string();
        Ok(config)
    }

    fn from_file() -> Result<Self, String> {
        let path = config_path();
        check_permissions(&path)?;
        let raw = fs::read_to_string(&path)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        serde_json::from_str(&raw).map_err(|e| format!("invalid {}: {e}", path.display()))
    }
}

#[cfg(unix)]
fn check_permissions(path: &std::path::Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let mode = fs::metadata(path)
        .map_err(|e| format!("cannot stat {}: {e}", path.display()))?
        .permissions()
        .mode();
    if mode & 0o077 != 0 {
        return Err(format!(
            "{} is accessible by group/others (mode {:o}); run: chmod 600 {}",
            path.display(),
            mode & 0o777,
            path.display()
        ));
    }
    Ok(())
}

#[cfg(not(unix))]
fn check_permissions(_: &std::path::Path) -> Result<(), String> {
    Ok(())
}
