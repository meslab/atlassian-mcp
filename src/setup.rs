use crate::client::Client;
use crate::config::{Config, config_path, normalize_site};
use crate::keychain;
use std::io::{self, Write};
use std::path::Path;
use std::process::{Command, Stdio};

const TOKEN_URL: &str = "https://id.atlassian.com/manage-profile/security/api-tokens";
const TOKEN_ATTEMPTS: u32 = 3;

pub fn run() -> Result<Config, String> {
    let path = config_path();
    if path.exists() {
        return Err(format!(
            "{} already exists; edit it or delete it to run setup again",
            path.display()
        ));
    }
    eprintln!(
        "atlassian-mcp: no configuration found, creating {}",
        path.display()
    );

    let site = normalize_site(&prompt_with_default(
        "Atlassian site (e.g. example.atlassian.net)",
        git_config("atlassian.site").as_deref(),
    )?);
    let email = prompt_with_default(
        "Atlassian account email",
        git_config("user.email").as_deref(),
    )?
    .trim()
    .to_string();

    eprintln!("Create an API token at:\n  {TOKEN_URL}");
    for attempt in 1..=TOKEN_ATTEMPTS {
        let config = Config {
            site: site.clone(),
            email: email.clone(),
            api_token: prompt_secret("API token (input hidden)")?
                .trim()
                .to_string(),
        };
        validate(&config)?;
        match verify(&config) {
            Ok(name) => {
                let location = persist(&config, &path)?;
                eprintln!("authenticated as {name}\nsaved {location}");
                return Ok(config);
            }
            Err(message) if attempt < TOKEN_ATTEMPTS => {
                eprintln!("token rejected ({message}); try again ({attempt}/{TOKEN_ATTEMPTS})")
            }
            Err(message) => return Err(format!("token rejected: {message}; nothing saved")),
        }
    }
    unreachable!("the loop returns on every attempt")
}

fn persist(config: &Config, path: &Path) -> Result<String, String> {
    match keychain::store(&config.site, &config.email, &config.api_token) {
        Ok(()) => {
            Config {
                api_token: String::new(),
                ..config.clone()
            }
            .save_to(path)?;
            Ok(format!("{} (token in the keychain)", path.display()))
        }
        Err(reason) => {
            config.save_to(path)?;
            eprintln!("keychain unavailable ({reason}); storing the token in the config file");
            Ok(format!("{} (token in the file)", path.display()))
        }
    }
}

fn verify(config: &Config) -> Result<String, String> {
    let me = Client::new(config).get("/rest/api/3/myself")?;
    Ok(me["displayName"]
        .as_str()
        .or(me["emailAddress"].as_str())
        .unwrap_or("unknown user")
        .to_string())
}

fn validate(config: &Config) -> Result<(), String> {
    if config.site.is_empty()
        || config.site.contains(char::is_whitespace)
        || config.site.contains('/')
    {
        return Err(format!(
            "invalid site '{}': expected a hostname like example.atlassian.net",
            config.site
        ));
    }
    if !config.email.contains('@') {
        return Err(format!("invalid email '{}'", config.email));
    }
    if config.api_token.is_empty() {
        return Err("API token is empty".into());
    }
    Ok(())
}

fn git_config(key: &str) -> Option<String> {
    let output = Command::new("git")
        .args(["config", "--get", key])
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let value = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (!value.is_empty()).then_some(value)
}

fn prompt_with_default(label: &str, default: Option<&str>) -> Result<String, String> {
    let hint = default
        .map(|value| format!(" [{value}]"))
        .unwrap_or_default();
    let answer = read_line(&format!("{label}{hint}: "))?;
    let answer = answer.trim();
    match (answer.is_empty(), default) {
        (false, _) => Ok(answer.to_string()),
        (true, Some(value)) => Ok(value.to_string()),
        (true, None) => Err(format!("{label} is required")),
    }
}

fn prompt_secret(label: &str) -> Result<String, String> {
    eprint!("{label}: ");
    flush_stderr();
    set_echo(false);
    let answer = read_stdin_line();
    set_echo(true);
    eprintln!();
    answer
}

fn read_line(prompt: &str) -> Result<String, String> {
    eprint!("{prompt}");
    flush_stderr();
    read_stdin_line()
}

fn read_stdin_line() -> Result<String, String> {
    let mut line = String::new();
    let read = io::stdin()
        .read_line(&mut line)
        .map_err(|e| format!("cannot read stdin: {e}"))?;
    if read == 0 {
        return Err("setup cancelled: stdin closed".into());
    }
    Ok(line)
}

fn flush_stderr() {
    let _ = io::stderr().flush();
}

#[cfg(unix)]
fn set_echo(on: bool) {
    let mode = if on { "echo" } else { "-echo" };
    let _ = Command::new("stty")
        .arg(mode)
        .stdin(Stdio::inherit())
        .status();
}

#[cfg(not(unix))]
fn set_echo(_: bool) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(site: &str, email: &str, token: &str) -> Config {
        Config {
            site: site.into(),
            email: email.into(),
            api_token: token.into(),
        }
    }

    #[test]
    fn accepts_complete_config() {
        assert!(validate(&config("example.atlassian.net", "you@example.com", "t")).is_ok());
    }

    #[test]
    fn rejects_bad_site_email_and_token() {
        assert!(validate(&config("", "you@example.com", "t")).is_err());
        assert!(
            validate(&config(
                "example.atlassian.net/path",
                "you@example.com",
                "t"
            ))
            .is_err()
        );
        assert!(validate(&config("ex ample.net", "you@example.com", "t")).is_err());
        assert!(validate(&config("example.atlassian.net", "not-an-email", "t")).is_err());
        assert!(validate(&config("example.atlassian.net", "you@example.com", "")).is_err());
    }
}
