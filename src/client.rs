use crate::config::Config;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::Value;
use std::cell::RefCell;
use ureq::http::Request;

#[derive(Clone, PartialEq)]
struct Auth {
    base_url: String,
    authorization: String,
}

impl Auth {
    fn from_config(config: &Config) -> Self {
        let credentials = format!("{}:{}", config.email, config.api_token);
        Auth {
            base_url: format!("https://{}", config.site),
            authorization: format!("Basic {}", STANDARD.encode(credentials)),
        }
    }
}

struct Payload<'a> {
    body: &'a [u8],
    content_type: &'a str,
    extra_headers: &'a [(&'a str, &'a str)],
}

pub struct Client {
    agent: ureq::Agent,
    auth: RefCell<Auth>,
}

pub fn validate_path(path: &str) -> Result<(), String> {
    if !path.starts_with('/') || path.starts_with("//") || path.contains("://") {
        return Err("path must be site-relative and start with a single '/'".into());
    }
    Ok(())
}

impl Client {
    pub fn new(config: &Config) -> Self {
        Client {
            agent: ureq::Agent::config_builder()
                .http_status_as_error(false)
                .build()
                .into(),
            auth: RefCell::new(Auth::from_config(config)),
        }
    }

    pub fn request(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value, String> {
        let serialized = body.map(Value::to_string).unwrap_or_default();
        self.execute(
            method,
            path,
            &Payload {
                body: serialized.as_bytes(),
                content_type: "application/json",
                extra_headers: &[],
            },
        )
    }

    pub fn get(&self, path: &str) -> Result<Value, String> {
        self.request("GET", path, None)
    }

    pub fn upload(&self, path: &str, filename: &str, bytes: &[u8]) -> Result<Value, String> {
        let boundary = format!(
            "atlassianmcp{:016x}",
            (bytes.len() as u64) ^ 0x9E37_79B9_7F4A_7C15
        );
        let safe_name: String = filename
            .chars()
            .filter(|c| !matches!(c, '"' | '\r' | '\n' | '\\'))
            .collect();
        let mut body = Vec::with_capacity(bytes.len() + 256);
        body.extend(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{safe_name}\"\r\nContent-Type: application/octet-stream\r\n\r\n"
            )
            .as_bytes(),
        );
        body.extend(bytes);
        body.extend(format!("\r\n--{boundary}--\r\n").as_bytes());
        let content_type = format!("multipart/form-data; boundary={boundary}");
        self.execute(
            "POST",
            path,
            &Payload {
                body: &body,
                content_type: &content_type,
                extra_headers: &[("X-Atlassian-Token", "no-check")],
            },
        )
    }

    fn execute(&self, method: &str, path: &str, payload: &Payload) -> Result<Value, String> {
        validate_path(path)?;
        let auth = self.auth.borrow().clone();
        let (mut status, mut text) = self.send_once(&auth, method, path, payload)?;
        if status == 401
            && let Ok(config) = Config::load()
        {
            let refreshed = Auth::from_config(&config);
            if refreshed != auth {
                *self.auth.borrow_mut() = refreshed.clone();
                (status, text) = self.send_once(&refreshed, method, path, payload)?;
            }
        }
        if !(200..300).contains(&status) {
            return Err(format!("HTTP {status}: {text}"));
        }
        if text.is_empty() {
            return Ok(Value::Null);
        }
        Ok(serde_json::from_str(&text).unwrap_or(Value::String(text)))
    }

    fn send_once(
        &self,
        auth: &Auth,
        method: &str,
        path: &str,
        payload: &Payload,
    ) -> Result<(u16, String), String> {
        let mut builder = Request::builder()
            .method(method.to_uppercase().as_str())
            .uri(format!("{}{}", auth.base_url, path))
            .header("Authorization", &auth.authorization)
            .header("Accept", "application/json")
            .header("Content-Type", payload.content_type);
        for (name, value) in payload.extra_headers {
            builder = builder.header(*name, *value);
        }
        let request = builder
            .body(payload.body.to_vec())
            .map_err(|e| e.to_string())?;
        let mut response = self.agent.run(request).map_err(|e| e.to_string())?;
        let status = response.status().as_u16();
        let text = response
            .body_mut()
            .read_to_string()
            .map_err(|e| e.to_string())?;
        Ok((status, text))
    }
}

pub fn encode(value: &str) -> String {
    value
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_site_relative_paths() {
        assert!(validate_path("/rest/api/3/myself").is_ok());
    }

    #[test]
    fn rejects_hosts_and_absolute_urls() {
        assert!(validate_path("//evil.example/x").is_err());
        assert!(validate_path("https://evil.example/x").is_err());
        assert!(validate_path("rest/api/3/myself").is_err());
        assert!(validate_path("/redirect?u=https://evil.example").is_err());
    }

    #[test]
    fn percent_encodes_reserved_characters() {
        assert_eq!(encode("a b&c=d/é"), "a%20b%26c%3Dd%2F%C3%A9");
        assert_eq!(encode("OPS-1_x.y~z"), "OPS-1_x.y~z");
    }
}
