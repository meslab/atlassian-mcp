use crate::keychain;
use serde::{Deserialize, Serialize};
use std::{env, fs, io::Write, path::Path, path::PathBuf};

#[derive(Clone, Deserialize, Serialize)]
pub struct Config {
    pub site: String,
    pub email: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub api_token: String,
}

pub fn config_path() -> PathBuf {
    if let Ok(path) = env::var("ATLASSIAN_MCP_CONFIG") {
        return PathBuf::from(path);
    }
    let home = env::var("HOME").expect("HOME is not set");
    PathBuf::from(home).join(".config/atlassian-mcp/config.json")
}

pub fn normalize_site(raw: &str) -> String {
    raw.trim()
        .trim_start_matches("https://")
        .trim_end_matches('/')
        .to_string()
}

pub fn needs_setup() -> bool {
    Config::from_env().is_none() && !config_path().exists()
}

impl Config {
    pub fn load() -> Result<Self, String> {
        let mut config = match Self::from_env() {
            Some(config) => config,
            None => Self::from_file()?,
        };
        config.site = normalize_site(&config.site);
        if config.api_token.is_empty() {
            config.api_token = keychain::fetch(&config.site, &config.email).ok_or_else(|| {
                format!(
                    "no API token in the keychain or {}; run `atlassian-mcp --setup`",
                    config_path().display()
                )
            })?;
        }
        Ok(config)
    }

    fn from_env() -> Option<Self> {
        match (
            env::var("ATLASSIAN_SITE"),
            env::var("ATLASSIAN_EMAIL"),
            env::var("ATLASSIAN_API_TOKEN"),
        ) {
            (Ok(site), Ok(email), Ok(api_token)) => Some(Config {
                site,
                email,
                api_token,
            }),
            _ => None,
        }
    }

    fn from_file() -> Result<Self, String> {
        let path = config_path();
        check_permissions(&path)?;
        let raw = fs::read_to_string(&path)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        serde_json::from_str(&raw).map_err(|e| format!("invalid {}: {e}", path.display()))
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
        }
        let body = serde_json::to_string_pretty(self).map_err(|e| e.to_string())? + "\n";
        write_private(path, &body)
    }
}

#[cfg(unix)]
fn write_private(path: &Path, body: &str) -> Result<(), String> {
    use std::os::unix::fs::OpenOptionsExt;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(|e| format!("cannot create {}: {e}", path.display()))?;
    file.write_all(body.as_bytes())
        .map_err(|e| format!("cannot write {}: {e}", path.display()))
}

#[cfg(not(unix))]
fn write_private(path: &Path, body: &str) -> Result<(), String> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("cannot create {}: {e}", path.display()))?;
    file.write_all(body.as_bytes())
        .map_err(|e| format!("cannot write {}: {e}", path.display()))
}

#[cfg(unix)]
fn check_permissions(path: &Path) -> Result<(), String> {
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
fn check_permissions(_: &Path) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_site_strips_scheme_slash_and_whitespace() {
        assert_eq!(
            normalize_site(" https://maprium.atlassian.net/ "),
            "maprium.atlassian.net"
        );
        assert_eq!(
            normalize_site("example.atlassian.net"),
            "example.atlassian.net"
        );
    }

    #[test]
    fn saved_config_round_trips_and_is_private() {
        let dir = env::temp_dir().join(format!("atlassian-mcp-test-{}", std::process::id()));
        let path = dir.join("config.json");
        let _ = fs::remove_dir_all(&dir);
        let config = Config {
            site: "example.atlassian.net".into(),
            email: "you@example.com".into(),
            api_token: String::new(),
        };
        config.save_to(&path).unwrap();
        let raw = fs::read_to_string(&path).unwrap();
        assert!(
            !raw.contains("api_token"),
            "keychain-backed config holds no token"
        );
        let loaded: Config = serde_json::from_str(&raw).unwrap();
        assert_eq!(loaded.site, "example.atlassian.net");
        assert_eq!(loaded.email, "you@example.com");
        assert!(loaded.api_token.is_empty());
        #[cfg(unix)]
        assert!(check_permissions(&path).is_ok());
        assert!(
            config.save_to(&path).is_err(),
            "must not overwrite an existing file"
        );
        fs::remove_dir_all(&dir).unwrap();
    }
}
