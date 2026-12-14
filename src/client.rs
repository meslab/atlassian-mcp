use crate::config::Config;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::Value;
use ureq::http::Request;

pub struct Client {
    agent: ureq::Agent,
    base_url: String,
    authorization: String,
}

impl Client {
    pub fn new(config: &Config) -> Self {
        let credentials = format!("{}:{}", config.email, config.api_token);
        Client {
            agent: ureq::Agent::config_builder()
                .http_status_as_error(false)
                .build()
                .into(),
            base_url: format!("https://{}", config.site),
            authorization: format!("Basic {}", STANDARD.encode(credentials)),
        }
    }

    pub fn request(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value, String> {
        if !path.starts_with('/') || path.starts_with("//") || path.contains("://") {
            return Err("path must be site-relative and start with a single '/'".into());
        }
        let payload = body.map(Value::to_string).unwrap_or_default();
        let request = Request::builder()
            .method(method.to_uppercase().as_str())
            .uri(format!("{}{}", self.base_url, path))
            .header("Authorization", &self.authorization)
            .header("Accept", "application/json")
            .header("Content-Type", "application/json")
            .body(payload)
            .map_err(|e| e.to_string())?;

        let mut response = self.agent.run(request).map_err(|e| e.to_string())?;
        let status = response.status().as_u16();
        let text = response
            .body_mut()
            .read_to_string()
            .map_err(|e| e.to_string())?;
        if !(200..300).contains(&status) {
            return Err(format!("HTTP {status}: {text}"));
        }
        if text.is_empty() {
            return Ok(Value::Null);
        }
        Ok(serde_json::from_str(&text).unwrap_or(Value::String(text)))
    }

    pub fn get(&self, path: &str) -> Result<Value, String> {
        self.request("GET", path, None)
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
