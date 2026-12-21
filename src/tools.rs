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

pub const INSTRUCTIONS: &str = "\
Jira and Confluence Cloud through a local API token; every tool acts as the token's owner.
- JQL must be bounded (project = X, or created >= -90d); unbounded JQL is rejected.
- Descriptions, comments and page bodies are markdown. Confluence macros need format=\"storage\".
- Search indexes lag (Jira seconds, Confluence minutes): verify a write with jira_get_issue or confluence_get_page, never with search.
- jira_link_issues reads \"from_key <outward wording> to_key\" (Blocks: from_key blocks to_key).
- Closing, deleting, trashing and attaching are visible to others: confirm with the user first unless they asked for it.
- Prefer the dedicated tools; atlassian_request is the escape hatch (Jira /rest/api/3, Confluence /wiki/api/v2).
- Credentials come from ~/.config/atlassian-mcp/config.json; a 401 re-reads it once, so a rotated token needs no restart.";

fn first_sentence(description: &str) -> &str {
    let mut search_from = 0;
    while let Some(offset) = description[search_from..].find(". ") {
        let end = search_from + offset;
        if !ends_with_abbreviation(&description[..end]) {
            return &description[..end];
        }
        search_from = end + 2;
    }
    description.trim_end_matches('.')
}

fn ends_with_abbreviation(text: &str) -> bool {
    ["e.g", "i.e"]
        .iter()
        .any(|abbreviation| text.ends_with(abbreviation))
}

pub fn markdown_table() -> String {
    let definitions = definitions();
    let mut rows = vec![
        "| Tool | What it does | Required arguments |".to_string(),
        "|---|---|---|".to_string(),
    ];
    for definition in definitions.as_array().into_iter().flatten() {
        let required: Vec<&str> = definition["inputSchema"]["required"]
            .as_array()
            .map(|list| list.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let required = if required.is_empty() {
            "-".to_string()
        } else {
            required
                .iter()
                .map(|r| format!("`{r}`"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        rows.push(format!(
            "| `{}` | {} | {} |",
            definition["name"].as_str().unwrap_or_default(),
            first_sentence(definition["description"].as_str().unwrap_or_default())
                .replace('|', "\\|"),
            required
        ));
    }
    rows.join("\n")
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
    fn first_sentence_keeps_abbreviations_inside_the_sentence() {
        let description =
            "Search it (e.g. project = OPS); unbounded queries are rejected. Newly created.";
        assert_eq!(
            first_sentence(description),
            "Search it (e.g. project = OPS); unbounded queries are rejected"
        );
        assert_eq!(first_sentence("Plain one. Second."), "Plain one");
        assert_eq!(first_sentence("No period."), "No period");
    }

    #[test]
    fn strips_noise_recursively() {
        let cleaned = strip_noise(json!({"a": 1, "self": "x", "n": [{"avatarUrls": {}, "k": 2}]}));
        assert_eq!(cleaned, json!({"a": 1, "n": [{"k": 2}]}));
    }

    #[test]
    fn instructions_stay_small_and_name_real_tools() {
        assert!(INSTRUCTIONS.len() <= 1200, "{} bytes", INSTRUCTIONS.len());
        let defs = definitions();
        let names: Vec<&str> = defs
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        for word in INSTRUCTIONS.split(|c: char| !(c.is_alphanumeric() || c == '_')) {
            if word.starts_with("jira_")
                || word.starts_with("confluence_")
                || word == "atlassian_request"
            {
                assert!(
                    names.contains(&word),
                    "instructions mention unknown tool {word}"
                );
            }
        }
    }

    #[test]
    fn every_tool_has_a_real_description() {
        let defs = definitions();
        for definition in defs.as_array().unwrap() {
            let description = definition["description"].as_str().unwrap_or_default();
            assert!(
                description.len() >= 20 && description.ends_with('.'),
                "{} needs a full-sentence description",
                definition["name"]
            );
        }
    }

    #[test]
    fn readme_tool_table_matches_the_code() {
        let readme = include_str!("../README.md");
        let start = readme.find("<!-- tools:start -->").expect("start marker")
            + "<!-- tools:start -->".len();
        let end = readme.find("<!-- tools:end -->").expect("end marker");
        assert_eq!(
            readme[start..end].trim(),
            markdown_table(),
            "README tool table is stale; run: cargo run -q -- --list-tools"
        );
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
