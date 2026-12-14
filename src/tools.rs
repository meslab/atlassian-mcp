use crate::client::Client;
use crate::{confluence, jira};
use serde_json::{Value, json};

pub fn definitions() -> Value {
    let mut all = jira::definitions();
    all.extend(confluence::definitions());
    all.push(tool(
        "atlassian_request",
        "Raw call to any Atlassian REST path on the configured site (e.g. /rest/api/3/myself, /wiki/api/v2/spaces). Use it for anything the dedicated tools do not cover.",
        json!({
            "method": {"type": "string", "enum": ["GET", "POST", "PUT", "DELETE", "PATCH"]},
            "path": {"type": "string"},
            "body": {"type": "object"}
        }),
        &["method", "path"],
    ));
    Value::Array(all)
}

pub fn tool(name: &str, description: &str, properties: Value, required: &[&str]) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": {"type": "object", "properties": properties, "required": required}
    })
}

pub fn text<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    opt_str(args, key).ok_or_else(|| format!("missing string argument '{key}'"))
}

pub fn opt_str<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(Value::as_str)
}

pub fn opt_u64(args: &Value, key: &str, default: u64) -> u64 {
    args.get(key).and_then(Value::as_u64).unwrap_or(default)
}

pub fn string_list(args: &Value, key: &str) -> Vec<String> {
    args.get(key)
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

const NOISE_KEYS: &[&str] = &["self", "expand", "iconUrl", "avatarUrls", "statusCategory"];

pub fn strip_noise(value: Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.into_iter()
                .filter(|(key, _)| !NOISE_KEYS.contains(&key.as_str()))
                .map(|(key, inner)| (key, strip_noise(inner)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.into_iter().map(strip_noise).collect()),
        other => other,
    }
}

pub fn call(client: &Client, name: &str, args: &Value) -> Result<Value, String> {
    if let Some(result) = jira::call(client, name, args) {
        return result;
    }
    if let Some(result) = confluence::call(client, name, args) {
        return result;
    }
    match name {
        "atlassian_request" => {
            client.request(text(args, "method")?, text(args, "path")?, args.get("body"))
        }
        other => Err(format!("unknown tool '{other}'")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_noise_recursively() {
        let cleaned = strip_noise(json!({"a": 1, "self": "x", "n": [{"avatarUrls": {}, "k": 2}]}));
        assert_eq!(cleaned, json!({"a": 1, "n": [{"k": 2}]}));
    }

    #[test]
    fn tool_names_are_unique_and_schemas_valid() {
        let defs = definitions();
        let list = defs.as_array().unwrap();
        let mut names: Vec<&str> = list.iter().map(|t| t["name"].as_str().unwrap()).collect();
        let total = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), total, "duplicate tool names");
        for definition in list {
            let required = definition["inputSchema"]["required"].as_array().unwrap();
            for key in required {
                assert!(
                    definition["inputSchema"]["properties"][key.as_str().unwrap()].is_object(),
                    "{} requires undeclared property {key}",
                    definition["name"]
                );
            }
        }
    }
}
