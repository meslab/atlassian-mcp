use crate::client::{Client, encode};
use serde_json::{Value, json};

pub fn definitions() -> Value {
    json!([
        tool(
            "jira_search",
            "Search Jira issues with JQL.",
            json!({
                "jql": {"type": "string"},
                "fields": {"type": "string", "description": "Comma-separated fields. Default: summary,status,assignee,issuetype"},
                "max_results": {"type": "integer", "default": 50}
            }),
            &["jql"]
        ),
        tool(
            "jira_get_issue",
            "Get a Jira issue by key.",
            json!({
                "key": {"type": "string"}
            }),
            &["key"]
        ),
        tool(
            "jira_create_issue",
            "Create a Jira issue. Description is plain text.",
            json!({
                "project": {"type": "string", "description": "Project key"},
                "summary": {"type": "string"},
                "issue_type": {"type": "string", "default": "Task"},
                "description": {"type": "string"}
            }),
            &["project", "summary"]
        ),
        tool(
            "jira_add_comment",
            "Add a plain-text comment to a Jira issue.",
            json!({
                "key": {"type": "string"},
                "body": {"type": "string"}
            }),
            &["key", "body"]
        ),
        tool(
            "jira_transition_issue",
            "Move an issue to a status by transition name; lists transitions if name is omitted.",
            json!({
                "key": {"type": "string"},
                "transition": {"type": "string"}
            }),
            &["key"]
        ),
        tool(
            "confluence_search",
            "Search Confluence with CQL.",
            json!({
                "cql": {"type": "string"},
                "limit": {"type": "integer", "default": 25}
            }),
            &["cql"]
        ),
        tool(
            "confluence_get_page",
            "Get a Confluence page (storage format body) by id.",
            json!({
                "id": {"type": "string"}
            }),
            &["id"]
        ),
        tool(
            "atlassian_request",
            "Raw call to any Atlassian REST path on the configured site (e.g. /rest/api/3/myself, /wiki/api/v2/spaces).",
            json!({
                "method": {"type": "string", "enum": ["GET", "POST", "PUT", "DELETE", "PATCH"]},
                "path": {"type": "string"},
                "body": {"type": "object"}
            }),
            &["method", "path"]
        ),
    ])
}

fn tool(name: &str, description: &str, properties: Value, required: &[&str]) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": {"type": "object", "properties": properties, "required": required}
    })
}

fn text<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("missing string argument '{key}'"))
}

fn adf(text: &str) -> Value {
    let paragraphs: Vec<Value> = text
        .split("\n\n")
        .map(|p| json!({"type": "paragraph", "content": [{"type": "text", "text": p}]}))
        .collect();
    json!({"type": "doc", "version": 1, "content": paragraphs})
}

pub fn call(client: &Client, name: &str, args: &Value) -> Result<Value, String> {
    match name {
        "jira_search" => {
            let fields = args
                .get("fields")
                .and_then(Value::as_str)
                .unwrap_or("summary,status,assignee,issuetype");
            let max = args
                .get("max_results")
                .and_then(Value::as_u64)
                .unwrap_or(50);
            client.get(&format!(
                "/rest/api/3/search/jql?jql={}&fields={}&maxResults={max}",
                encode(text(args, "jql")?),
                encode(fields)
            ))
        }
        "jira_get_issue" => {
            client.get(&format!("/rest/api/3/issue/{}", encode(text(args, "key")?)))
        }
        "jira_create_issue" => {
            let mut fields = json!({
                "project": {"key": text(args, "project")?},
                "summary": text(args, "summary")?,
                "issuetype": {"name": args.get("issue_type").and_then(Value::as_str).unwrap_or("Task")},
            });
            if let Some(description) = args.get("description").and_then(Value::as_str) {
                fields["description"] = adf(description);
            }
            client.request(
                "POST",
                "/rest/api/3/issue",
                Some(&json!({"fields": fields})),
            )
        }
        "jira_add_comment" => client.request(
            "POST",
            &format!("/rest/api/3/issue/{}/comment", encode(text(args, "key")?)),
            Some(&json!({"body": adf(text(args, "body")?)})),
        ),
        "jira_transition_issue" => {
            let path = format!(
                "/rest/api/3/issue/{}/transitions",
                encode(text(args, "key")?)
            );
            let available = client.get(&path)?;
            let Some(wanted) = args.get("transition").and_then(Value::as_str) else {
                return Ok(available);
            };
            let id = available["transitions"]
                .as_array()
                .and_then(|list| {
                    list.iter().find(|t| {
                        t["name"]
                            .as_str()
                            .is_some_and(|n| n.eq_ignore_ascii_case(wanted))
                    })
                })
                .and_then(|t| t["id"].as_str())
                .ok_or_else(|| format!("no transition named '{wanted}'; available: {available}"))?;
            client.request("POST", &path, Some(&json!({"transition": {"id": id}})))?;
            Ok(json!({"transitioned": wanted}))
        }
        "confluence_search" => {
            let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(25);
            client.get(&format!(
                "/wiki/rest/api/search?cql={}&limit={limit}",
                encode(text(args, "cql")?)
            ))
        }
        "confluence_get_page" => client.get(&format!(
            "/wiki/api/v2/pages/{}?body-format=storage",
            encode(text(args, "id")?)
        )),
        "atlassian_request" => {
            client.request(text(args, "method")?, text(args, "path")?, args.get("body"))
        }
        other => Err(format!("unknown tool '{other}'")),
    }
}
