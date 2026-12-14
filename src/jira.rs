use crate::client::{Client, encode};
use crate::markdown::{adf_to_text, to_adf};
use crate::tools::{opt_str, opt_u64, string_list, strip_noise, text, tool};
use serde_json::{Value, json};
use std::path::Path;

const MARKDOWN_NOTE: &str = "Markdown subset supported: headings, bold, italic, inline code, links, bullet and numbered lists, quotes, fenced code, rules.";

pub fn definitions() -> Vec<Value> {
    vec![
        tool(
            "jira_search",
            "Search Jira issues with JQL. The JQL must contain a search restriction (e.g. project = OPS or created >= -90d); unbounded queries are rejected. Newly created issues can take a few seconds to appear. Pass next_page_token from a previous result to continue.",
            json!({
                "jql": {"type": "string"},
                "fields": {"type": "string", "description": "Comma-separated fields. Default: summary,status,assignee,issuetype"},
                "max_results": {"type": "integer", "default": 50},
                "next_page_token": {"type": "string"}
            }),
            &["jql"],
        ),
        tool(
            "jira_get_issue",
            "Get a Jira issue by key.",
            json!({
                "key": {"type": "string"},
                "fields": {"type": "string", "description": "Comma-separated fields. Default: summary,status,assignee,issuetype,labels,priority,description"}
            }),
            &["key"],
        ),
        tool(
            "jira_create_issue",
            &format!(
                "Create a Jira issue. Description is markdown. {MARKDOWN_NOTE} `fields` is merged into the raw Jira fields for anything else (e.g. customfield_*)."
            ),
            json!({
                "project": {"type": "string", "description": "Project key"},
                "summary": {"type": "string"},
                "issue_type": {"type": "string", "default": "Task"},
                "description": {"type": "string"},
                "priority": {"type": "string"},
                "labels": {"type": "array", "items": {"type": "string"}},
                "assignee": {"type": "string", "description": "accountId or \"me\""},
                "parent_key": {"type": "string", "description": "Parent issue key (for sub-tasks or epic children)"},
                "fields": {"type": "object"}
            }),
            &["project", "summary"],
        ),
        tool(
            "jira_edit_issue",
            &format!(
                "Edit a Jira issue. Description is markdown. {MARKDOWN_NOTE} `fields` is merged into the raw Jira fields object for anything else."
            ),
            json!({
                "key": {"type": "string"},
                "summary": {"type": "string"},
                "description": {"type": "string"},
                "priority": {"type": "string", "description": "Priority name"},
                "labels_add": {"type": "array", "items": {"type": "string"}},
                "labels_remove": {"type": "array", "items": {"type": "string"}},
                "fields": {"type": "object"}
            }),
            &["key"],
        ),
        tool(
            "jira_assign_issue",
            "Assign a Jira issue. assignee is an accountId, \"me\", or \"none\" to unassign.",
            json!({"key": {"type": "string"}, "assignee": {"type": "string"}}),
            &["key", "assignee"],
        ),
        tool(
            "jira_transition_issue",
            "Move an issue to a status by transition name; lists transitions if name is omitted.",
            json!({"key": {"type": "string"}, "transition": {"type": "string"}}),
            &["key"],
        ),
        tool(
            "jira_add_comment",
            &format!("Add a markdown comment to a Jira issue. {MARKDOWN_NOTE}"),
            json!({"key": {"type": "string"}, "body": {"type": "string"}}),
            &["key", "body"],
        ),
        tool(
            "jira_get_comments",
            "List comments on a Jira issue as plain text.",
            json!({"key": {"type": "string"}, "max_results": {"type": "integer", "default": 50}}),
            &["key"],
        ),
        tool(
            "jira_edit_comment",
            "Replace the body of an existing comment (markdown).",
            json!({"key": {"type": "string"}, "comment_id": {"type": "string"}, "body": {"type": "string"}}),
            &["key", "comment_id", "body"],
        ),
        tool(
            "jira_delete_comment",
            "Delete a comment. This cannot be undone.",
            json!({"key": {"type": "string"}, "comment_id": {"type": "string"}}),
            &["key", "comment_id"],
        ),
        tool(
            "jira_list_projects",
            "List Jira projects visible to the token, optionally filtered by a name/key query.",
            json!({"query": {"type": "string"}, "max_results": {"type": "integer", "default": 50}}),
            &[],
        ),
        tool(
            "jira_get_create_meta",
            "Without issue_type: list the issue types of a project. With issue_type (name): list the fields available when creating that type, with required flags and allowed values.",
            json!({"project": {"type": "string"}, "issue_type": {"type": "string"}}),
            &["project"],
        ),
        tool(
            "jira_search_users",
            "Find users by name or email fragment; returns accountIds for assignment.",
            json!({"query": {"type": "string"}, "max_results": {"type": "integer", "default": 20}}),
            &["query"],
        ),
        tool(
            "jira_add_worklog",
            "Log time on an issue. time_spent uses Jira notation, e.g. \"1h 30m\". started is optional ISO format like 2026-12-14T09:00:00.000+0000.",
            json!({
                "key": {"type": "string"},
                "time_spent": {"type": "string"},
                "comment": {"type": "string"},
                "started": {"type": "string"}
            }),
            &["key", "time_spent"],
        ),
        tool(
            "jira_get_worklogs",
            "List worklogs on an issue.",
            json!({"key": {"type": "string"}}),
            &["key"],
        ),
        tool(
            "jira_list_link_types",
            "List issue link types (name plus inward/outward wording).",
            json!({}),
            &[],
        ),
        tool(
            "jira_link_issues",
            "Link two issues so that \"from_key <outward wording> to_key\" holds, using the link type's outward wording from jira_list_link_types (e.g. Blocks: from_key blocks to_key; Duplicate: from_key duplicates to_key).",
            json!({
                "link_type": {"type": "string", "description": "Link type name, e.g. Blocks, Relates"},
                "from_key": {"type": "string"},
                "to_key": {"type": "string"},
                "comment": {"type": "string"}
            }),
            &["link_type", "from_key", "to_key"],
        ),
        tool(
            "jira_delete_link",
            "Delete an issue link by id (ids are listed in an issue's issuelinks field).",
            json!({"link_id": {"type": "string"}}),
            &["link_id"],
        ),
        tool(
            "jira_get_changelog",
            "Show the change history of an issue (who changed which field from what to what).",
            json!({"key": {"type": "string"}, "max_results": {"type": "integer", "default": 50}}),
            &["key"],
        ),
        tool(
            "jira_add_attachment",
            "Attach a local file to an issue. Review the file for confidential content before attaching.",
            json!({"key": {"type": "string"}, "path": {"type": "string", "description": "Absolute path of the local file"}}),
            &["key", "path"],
        ),
    ]
}

pub fn call(client: &Client, name: &str, args: &Value) -> Option<Result<Value, String>> {
    let result = match name {
        "jira_search" => search(client, args),
        "jira_get_issue" => get_issue(client, args),
        "jira_create_issue" => create_issue(client, args),
        "jira_edit_issue" => edit_issue(client, args),
        "jira_assign_issue" => assign_issue(client, args),
        "jira_transition_issue" => transition_issue(client, args),
        "jira_add_comment" => add_comment(client, args),
        "jira_get_comments" => get_comments(client, args),
        "jira_edit_comment" => edit_comment(client, args),
        "jira_delete_comment" => delete_comment(client, args),
        "jira_list_projects" => list_projects(client, args),
        "jira_get_create_meta" => get_create_meta(client, args),
        "jira_search_users" => search_users(client, args),
        "jira_add_worklog" => add_worklog(client, args),
        "jira_get_worklogs" => get_worklogs(client, args),
        "jira_list_link_types" => list_link_types(client),
        "jira_link_issues" => link_issues(client, args),
        "jira_delete_link" => delete_link(client, args),
        "jira_get_changelog" => get_changelog(client, args),
        "jira_add_attachment" => add_attachment(client, args),
        _ => return None,
    };
    Some(result)
}

fn issue_path(args: &Value) -> Result<String, String> {
    Ok(format!("/rest/api/3/issue/{}", encode(text(args, "key")?)))
}

fn resolve_assignee(client: &Client, assignee: &str) -> Result<Value, String> {
    match assignee {
        "me" => Ok(client.get("/rest/api/3/myself")?["accountId"].clone()),
        "none" => Ok(Value::Null),
        account_id => Ok(json!(account_id)),
    }
}

fn pick(value: &Value, keys: &[&str]) -> Value {
    let mut picked = serde_json::Map::new();
    for key in keys {
        if !value[*key].is_null() {
            picked.insert((*key).to_string(), value[*key].clone());
        }
    }
    Value::Object(picked)
}

fn search(client: &Client, args: &Value) -> Result<Value, String> {
    let fields = opt_str(args, "fields").unwrap_or("summary,status,assignee,issuetype");
    let max = opt_u64(args, "max_results", 50);
    let mut path = format!(
        "/rest/api/3/search/jql?jql={}&fields={}&maxResults={max}",
        encode(text(args, "jql")?),
        encode(fields)
    );
    if let Some(token) = opt_str(args, "next_page_token") {
        path.push_str(&format!("&nextPageToken={}", encode(token)));
    }
    client.get(&path).map(strip_noise)
}

fn get_issue(client: &Client, args: &Value) -> Result<Value, String> {
    let fields = opt_str(args, "fields")
        .unwrap_or("summary,status,assignee,issuetype,labels,priority,description");
    client
        .get(&format!("{}?fields={}", issue_path(args)?, encode(fields)))
        .map(strip_noise)
}

fn create_issue(client: &Client, args: &Value) -> Result<Value, String> {
    let mut fields = args
        .get("fields")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    fields.insert("project".into(), json!({"key": text(args, "project")?}));
    fields.insert("summary".into(), json!(text(args, "summary")?));
    fields.insert(
        "issuetype".into(),
        json!({"name": opt_str(args, "issue_type").unwrap_or("Task")}),
    );
    if let Some(description) = opt_str(args, "description") {
        fields.insert("description".into(), to_adf(description));
    }
    if let Some(priority) = opt_str(args, "priority") {
        fields.insert("priority".into(), json!({"name": priority}));
    }
    let labels = string_list(args, "labels");
    if !labels.is_empty() {
        fields.insert("labels".into(), json!(labels));
    }
    if let Some(assignee) = opt_str(args, "assignee") {
        let account_id = resolve_assignee(client, assignee)?;
        fields.insert("assignee".into(), json!({"accountId": account_id}));
    }
    if let Some(parent) = opt_str(args, "parent_key") {
        fields.insert("parent".into(), json!({"key": parent}));
    }
    client
        .request(
            "POST",
            "/rest/api/3/issue",
            Some(&json!({"fields": fields})),
        )
        .map(strip_noise)
}

fn edit_body(args: &Value) -> Result<Value, String> {
    let mut fields = args
        .get("fields")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    if let Some(summary) = opt_str(args, "summary") {
        fields.insert("summary".into(), json!(summary));
    }
    if let Some(description) = opt_str(args, "description") {
        fields.insert("description".into(), to_adf(description));
    }
    if let Some(priority) = opt_str(args, "priority") {
        fields.insert("priority".into(), json!({"name": priority}));
    }

    let label_ops: Vec<Value> = string_list(args, "labels_add")
        .into_iter()
        .map(|label| json!({"add": label}))
        .chain(
            string_list(args, "labels_remove")
                .into_iter()
                .map(|label| json!({"remove": label})),
        )
        .collect();

    let mut body = serde_json::Map::new();
    if !fields.is_empty() {
        body.insert("fields".into(), Value::Object(fields));
    }
    if !label_ops.is_empty() {
        body.insert("update".into(), json!({"labels": label_ops}));
    }
    if body.is_empty() {
        return Err(
            "nothing to edit: pass summary, description, priority, labels_add, labels_remove or fields"
                .into(),
        );
    }
    Ok(Value::Object(body))
}

fn edit_issue(client: &Client, args: &Value) -> Result<Value, String> {
    client.request("PUT", &issue_path(args)?, Some(&edit_body(args)?))?;
    Ok(json!({"edited": text(args, "key")?}))
}

fn assign_issue(client: &Client, args: &Value) -> Result<Value, String> {
    let account_id = resolve_assignee(client, text(args, "assignee")?)?;
    client.request(
        "PUT",
        &format!("{}/assignee", issue_path(args)?),
        Some(&json!({"accountId": account_id})),
    )?;
    Ok(json!({"assigned": text(args, "key")?, "accountId": account_id}))
}

fn transition_issue(client: &Client, args: &Value) -> Result<Value, String> {
    let path = format!("{}/transitions", issue_path(args)?);
    let available = client.get(&path).map(strip_noise)?;
    let Some(wanted) = opt_str(args, "transition") else {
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
        .ok_or_else(|| {
            let names: Vec<&str> = available["transitions"]
                .as_array()
                .map(|l| l.iter().filter_map(|t| t["name"].as_str()).collect())
                .unwrap_or_default();
            format!("no transition named '{wanted}'; available: {names:?}")
        })?;
    client.request("POST", &path, Some(&json!({"transition": {"id": id}})))?;
    Ok(json!({"transitioned": wanted}))
}

fn add_comment(client: &Client, args: &Value) -> Result<Value, String> {
    client
        .request(
            "POST",
            &format!("{}/comment", issue_path(args)?),
            Some(&json!({"body": to_adf(text(args, "body")?)})),
        )
        .map(|created| pick(&created, &["id", "created"]))
}

fn get_comments(client: &Client, args: &Value) -> Result<Value, String> {
    let max = opt_u64(args, "max_results", 50);
    let data = client.get(&format!(
        "{}/comment?maxResults={max}&orderBy=created",
        issue_path(args)?
    ))?;
    let comments: Vec<Value> = data["comments"]
        .as_array()
        .map(|list| {
            list.iter()
                .map(|c| {
                    json!({
                        "id": c["id"],
                        "author": c["author"]["displayName"],
                        "created": c["created"],
                        "updated": c["updated"],
                        "body": adf_to_text(&c["body"]),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(json!({"total": data["total"], "comments": comments}))
}

fn edit_comment(client: &Client, args: &Value) -> Result<Value, String> {
    client
        .request(
            "PUT",
            &format!(
                "{}/comment/{}",
                issue_path(args)?,
                encode(text(args, "comment_id")?)
            ),
            Some(&json!({"body": to_adf(text(args, "body")?)})),
        )
        .map(|updated| pick(&updated, &["id", "updated"]))
}

fn delete_comment(client: &Client, args: &Value) -> Result<Value, String> {
    let comment_id = text(args, "comment_id")?;
    client.request(
        "DELETE",
        &format!("{}/comment/{}", issue_path(args)?, encode(comment_id)),
        None,
    )?;
    Ok(json!({"deleted": comment_id}))
}

fn list_projects(client: &Client, args: &Value) -> Result<Value, String> {
    let max = opt_u64(args, "max_results", 50);
    let mut path = format!("/rest/api/3/project/search?maxResults={max}");
    if let Some(query) = opt_str(args, "query") {
        path.push_str(&format!("&query={}", encode(query)));
    }
    let data = client.get(&path)?;
    let projects: Vec<Value> = data["values"]
        .as_array()
        .map(|list| {
            list.iter()
                .map(|p| pick(p, &["id", "key", "name", "projectTypeKey", "style"]))
                .collect()
        })
        .unwrap_or_default();
    Ok(json!({"total": data["total"], "isLast": data["isLast"], "projects": projects}))
}

fn list_of(data: &Value, keys: &[&str]) -> Vec<Value> {
    keys.iter()
        .find_map(|k| data[*k].as_array())
        .cloned()
        .unwrap_or_default()
}

fn get_create_meta(client: &Client, args: &Value) -> Result<Value, String> {
    let project = encode(text(args, "project")?);
    let types_path = format!("/rest/api/3/issue/createmeta/{project}/issuetypes");
    let types = list_of(&client.get(&types_path)?, &["issueTypes", "values"]);
    let Some(wanted) = opt_str(args, "issue_type") else {
        let slim: Vec<Value> = types
            .iter()
            .map(|t| pick(t, &["id", "name", "subtask", "description"]))
            .collect();
        return Ok(json!({"issue_types": slim}));
    };
    let type_id = types
        .iter()
        .find(|t| {
            t["name"]
                .as_str()
                .is_some_and(|n| n.eq_ignore_ascii_case(wanted))
        })
        .and_then(|t| t["id"].as_str())
        .ok_or_else(|| format!("issue type '{wanted}' not found in project"))?;
    let fields = list_of(
        &client.get(&format!("{types_path}/{}", encode(type_id)))?,
        &["fields", "values"],
    );
    let slim: Vec<Value> = fields
        .iter()
        .map(|f| {
            let allowed: Vec<&Value> = f["allowedValues"]
                .as_array()
                .map(|vals| {
                    vals.iter()
                        .map(|v| {
                            if v["name"].is_null() {
                                &v["value"]
                            } else {
                                &v["name"]
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();
            json!({
                "fieldId": f["fieldId"],
                "name": f["name"],
                "required": f["required"],
                "type": f["schema"]["type"],
                "allowedValues": allowed,
            })
        })
        .collect();
    Ok(json!({"issue_type": wanted, "fields": slim}))
}

fn search_users(client: &Client, args: &Value) -> Result<Value, String> {
    let max = opt_u64(args, "max_results", 20);
    let data = client.get(&format!(
        "/rest/api/3/user/search?query={}&maxResults={max}",
        encode(text(args, "query")?)
    ))?;
    let users: Vec<Value> = data
        .as_array()
        .map(|list| {
            list.iter()
                .map(|u| {
                    pick(
                        u,
                        &[
                            "accountId",
                            "displayName",
                            "emailAddress",
                            "active",
                            "accountType",
                        ],
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(json!({"users": users}))
}

fn add_worklog(client: &Client, args: &Value) -> Result<Value, String> {
    let mut body = json!({"timeSpent": text(args, "time_spent")?});
    if let Some(comment) = opt_str(args, "comment") {
        body["comment"] = to_adf(comment);
    }
    if let Some(started) = opt_str(args, "started") {
        body["started"] = json!(started);
    }
    client
        .request(
            "POST",
            &format!("{}/worklog", issue_path(args)?),
            Some(&body),
        )
        .map(|w| pick(&w, &["id", "timeSpent", "started"]))
}

fn get_worklogs(client: &Client, args: &Value) -> Result<Value, String> {
    let data = client.get(&format!("{}/worklog", issue_path(args)?))?;
    let worklogs: Vec<Value> = data["worklogs"]
        .as_array()
        .map(|list| {
            list.iter()
                .map(|w| {
                    json!({
                        "id": w["id"],
                        "author": w["author"]["displayName"],
                        "timeSpent": w["timeSpent"],
                        "started": w["started"],
                        "comment": adf_to_text(&w["comment"]),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(json!({"total": data["total"], "worklogs": worklogs}))
}

fn list_link_types(client: &Client) -> Result<Value, String> {
    let data = client.get("/rest/api/3/issueLinkType")?;
    let types: Vec<Value> = data["issueLinkTypes"]
        .as_array()
        .map(|list| {
            list.iter()
                .map(|t| pick(t, &["id", "name", "inward", "outward"]))
                .collect()
        })
        .unwrap_or_default();
    Ok(json!({"link_types": types}))
}

// Jira's `inwardIssue` is the issue that reads with the type's *outward* wording
// ("OPS-1 blocks OPS-2" is inwardIssue=OPS-1, outwardIssue=OPS-2); verified live.
fn link_body(args: &Value) -> Result<Value, String> {
    let mut body = json!({
        "type": {"name": text(args, "link_type")?},
        "inwardIssue": {"key": text(args, "from_key")?},
        "outwardIssue": {"key": text(args, "to_key")?},
    });
    if let Some(comment) = opt_str(args, "comment") {
        body["comment"] = json!({"body": to_adf(comment)});
    }
    Ok(body)
}

fn link_issues(client: &Client, args: &Value) -> Result<Value, String> {
    let body = link_body(args)?;
    client.request("POST", "/rest/api/3/issueLink", Some(&body))?;
    Ok(json!({
        "linked": text(args, "link_type")?,
        "from": text(args, "from_key")?,
        "to": text(args, "to_key")?
    }))
}

fn delete_link(client: &Client, args: &Value) -> Result<Value, String> {
    let link_id = text(args, "link_id")?;
    client.request(
        "DELETE",
        &format!("/rest/api/3/issueLink/{}", encode(link_id)),
        None,
    )?;
    Ok(json!({"deleted": link_id}))
}

fn get_changelog(client: &Client, args: &Value) -> Result<Value, String> {
    let max = opt_u64(args, "max_results", 50);
    let data = client.get(&format!("{}/changelog?maxResults={max}", issue_path(args)?))?;
    let entries: Vec<Value> = data["values"]
        .as_array()
        .map(|list| {
            list.iter()
                .map(|entry| {
                    let items: Vec<Value> = entry["items"]
                        .as_array()
                        .map(|items| {
                            items
                                .iter()
                                .map(|i| json!({"field": i["field"], "from": i["fromString"], "to": i["toString"]}))
                                .collect()
                        })
                        .unwrap_or_default();
                    json!({
                        "id": entry["id"],
                        "created": entry["created"],
                        "author": entry["author"]["displayName"],
                        "items": items,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(json!({"total": data["total"], "isLast": data["isLast"], "changes": entries}))
}

fn add_attachment(client: &Client, args: &Value) -> Result<Value, String> {
    let path = Path::new(text(args, "path")?);
    let bytes = std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let filename = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("path has no file name")?;
    let uploaded = client.upload(
        &format!("{}/attachments", issue_path(args)?),
        filename,
        &bytes,
    )?;
    let attachments: Vec<Value> = uploaded
        .as_array()
        .map(|list| {
            list.iter()
                .map(|a| pick(a, &["id", "filename", "size", "mimeType"]))
                .collect()
        })
        .unwrap_or_default();
    Ok(json!({"attachments": attachments}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_body_combines_fields_and_label_ops() {
        let body = edit_body(&json!({
            "key": "OPS-1",
            "summary": "s",
            "priority": "High",
            "labels_add": ["a"],
            "labels_remove": ["b"],
            "fields": {"customfield_1": 5}
        }))
        .unwrap();
        assert_eq!(body["fields"]["summary"], "s");
        assert_eq!(body["fields"]["priority"]["name"], "High");
        assert_eq!(body["fields"]["customfield_1"], 5);
        assert_eq!(
            body["update"]["labels"],
            json!([{"add": "a"}, {"remove": "b"}])
        );
    }

    #[test]
    fn edit_body_converts_description_to_adf() {
        let body = edit_body(&json!({"key": "OPS-1", "description": "**x**"})).unwrap();
        assert_eq!(body["fields"]["description"]["type"], "doc");
    }

    #[test]
    fn edit_body_rejects_empty_edit() {
        assert!(edit_body(&json!({"key": "OPS-1"})).is_err());
    }

    #[test]
    fn link_body_maps_from_key_to_inward_issue() {
        let body =
            link_body(&json!({"link_type": "Blocks", "from_key": "OPS-1", "to_key": "OPS-2"}))
                .unwrap();
        assert_eq!(body["inwardIssue"]["key"], "OPS-1");
        assert_eq!(body["outwardIssue"]["key"], "OPS-2");
    }

    #[test]
    fn pick_skips_missing_keys() {
        assert_eq!(
            pick(&json!({"a": 1, "b": null}), &["a", "b", "c"]),
            json!({"a": 1})
        );
    }
}
