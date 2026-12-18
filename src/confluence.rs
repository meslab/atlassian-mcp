use crate::client::{Client, encode};
use crate::markdown::to_storage;
use crate::tools::{opt_str, opt_u64, string_list, text, tool};
use serde_json::{Value, json};

const BODY_NOTE: &str = "body is markdown by default (headings, bold, italic, inline code, links, lists, quotes, fenced code, rules); pass format \"storage\" to send raw Confluence storage-format XHTML instead (needed for macros).";

pub fn definitions() -> Vec<Value> {
    vec![
        tool(
            "confluence_list_spaces",
            "List Confluence spaces (id, key, name, type).",
            json!({"keys": {"type": "string", "description": "Comma-separated space keys to filter"}, "limit": {"type": "integer", "default": 50}}),
            &[],
        ),
        tool(
            "confluence_search",
            "Search Confluence with CQL (e.g. type = page AND space = \"KEY\" AND title ~ \"x\"). New or edited pages can take a few minutes to appear.",
            json!({"cql": {"type": "string"}, "limit": {"type": "integer", "default": 25}}),
            &["cql"],
        ),
        tool(
            "confluence_get_page",
            "Get a Confluence page (storage format body) by id.",
            json!({"id": {"type": "string"}}),
            &["id"],
        ),
        tool(
            "confluence_get_children",
            "List the direct child pages of a page.",
            json!({"id": {"type": "string"}, "limit": {"type": "integer", "default": 50}}),
            &["id"],
        ),
        tool(
            "confluence_create_page",
            &format!("Create a page in a space, optionally under a parent page. {BODY_NOTE}"),
            json!({
                "space_id": {"type": "string", "description": "Numeric space id (see confluence_list_spaces)"},
                "title": {"type": "string"},
                "body": {"type": "string"},
                "parent_id": {"type": "string"},
                "format": {"type": "string", "enum": ["markdown", "storage"], "default": "markdown"}
            }),
            &["space_id", "title", "body"],
        ),
        tool(
            "confluence_update_page",
            &format!(
                "Update a page's title and/or body; the version number is bumped automatically and omitted fields keep their current value. {BODY_NOTE}"
            ),
            json!({
                "id": {"type": "string"},
                "title": {"type": "string"},
                "body": {"type": "string"},
                "format": {"type": "string", "enum": ["markdown", "storage"], "default": "markdown"},
                "version_message": {"type": "string"}
            }),
            &["id"],
        ),
        tool(
            "confluence_move_page",
            "Move a page under a new parent page, in the same space or another one: the page's space is set to the parent's space. The page keeps its title, body and labels; the version number is bumped automatically. Cross-space moves go through the v1 content API, which keeps the page's status (a draft stays a draft).",
            json!({
                "id": {"type": "string", "description": "Id of the page to move"},
                "parent_id": {"type": "string", "description": "Id of the new parent page"},
                "version_message": {"type": "string"}
            }),
            &["id", "parent_id"],
        ),
        tool(
            "confluence_delete_page",
            "Move a page to the space trash (recoverable by a space admin until the trash is purged).",
            json!({"id": {"type": "string"}}),
            &["id"],
        ),
        tool(
            "confluence_add_comment",
            &format!("Add a footer comment to a page. {BODY_NOTE}"),
            json!({
                "page_id": {"type": "string"},
                "body": {"type": "string"},
                "format": {"type": "string", "enum": ["markdown", "storage"], "default": "markdown"}
            }),
            &["page_id", "body"],
        ),
        tool(
            "confluence_get_comments",
            "List footer comments on a page (bodies in storage format).",
            json!({"page_id": {"type": "string"}, "limit": {"type": "integer", "default": 50}}),
            &["page_id"],
        ),
        tool(
            "confluence_add_labels",
            "Add labels to a page.",
            json!({"id": {"type": "string"}, "labels": {"type": "array", "items": {"type": "string"}}}),
            &["id", "labels"],
        ),
        tool(
            "confluence_get_labels",
            "List the labels on a page.",
            json!({"id": {"type": "string"}}),
            &["id"],
        ),
    ]
}

pub fn call(client: &Client, name: &str, args: &Value) -> Option<Result<Value, String>> {
    let result = match name {
        "confluence_list_spaces" => list_spaces(client, args),
        "confluence_search" => search(client, args),
        "confluence_get_page" => get_page(client, args),
        "confluence_get_children" => get_children(client, args),
        "confluence_create_page" => create_page(client, args),
        "confluence_update_page" => update_page(client, args),
        "confluence_move_page" => move_page(client, args),
        "confluence_delete_page" => delete_page(client, args),
        "confluence_add_comment" => add_comment(client, args),
        "confluence_get_comments" => get_comments(client, args),
        "confluence_add_labels" => add_labels(client, args),
        "confluence_get_labels" => get_labels(client, args),
        _ => return None,
    };
    Some(result)
}

fn page_path(args: &Value, key: &str) -> Result<String, String> {
    Ok(format!("/wiki/api/v2/pages/{}", encode(text(args, key)?)))
}

fn storage_body(args: &Value, key: &str) -> Result<String, String> {
    let body = text(args, key)?;
    match opt_str(args, "format").unwrap_or("markdown") {
        "markdown" => Ok(to_storage(body)),
        "storage" => Ok(body.to_string()),
        other => Err(format!("unknown format '{other}'; use markdown or storage")),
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

fn page_summary(page: &Value) -> Value {
    json!({
        "id": page["id"],
        "title": page["title"],
        "spaceId": page["spaceId"],
        "parentId": page["parentId"],
        "version": page["version"]["number"],
        "url": page["_links"]["webui"],
    })
}

fn list_spaces(client: &Client, args: &Value) -> Result<Value, String> {
    let mut path = format!("/wiki/api/v2/spaces?limit={}", opt_u64(args, "limit", 50));
    if let Some(keys) = opt_str(args, "keys") {
        path.push_str(&format!("&keys={}", encode(keys)));
    }
    let data = client.get(&path)?;
    let spaces: Vec<Value> = data["results"]
        .as_array()
        .map(|list| {
            list.iter()
                .map(|s| pick(s, &["id", "key", "name", "type", "status"]))
                .collect()
        })
        .unwrap_or_default();
    Ok(json!({"spaces": spaces, "hasMore": data["_links"]["next"].is_string()}))
}

fn search(client: &Client, args: &Value) -> Result<Value, String> {
    let data = client.get(&format!(
        "/wiki/rest/api/search?cql={}&limit={}",
        encode(text(args, "cql")?),
        opt_u64(args, "limit", 25)
    ))?;
    let results: Vec<Value> = data["results"]
        .as_array()
        .map(|list| {
            list.iter()
                .map(|r| {
                    json!({
                        "id": r["content"]["id"],
                        "type": r["content"]["type"],
                        "title": r["title"],
                        "url": r["url"],
                        "excerpt": r["excerpt"],
                        "lastModified": r["lastModified"],
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(json!({"totalSize": data["totalSize"], "results": results}))
}

fn get_page(client: &Client, args: &Value) -> Result<Value, String> {
    client.get(&format!("{}?body-format=storage", page_path(args, "id")?))
}

fn get_children(client: &Client, args: &Value) -> Result<Value, String> {
    let data = client.get(&format!(
        "{}/children?limit={}",
        page_path(args, "id")?,
        opt_u64(args, "limit", 50)
    ))?;
    let children: Vec<Value> = data["results"]
        .as_array()
        .map(|list| {
            list.iter()
                .map(|c| pick(c, &["id", "title", "status"]))
                .collect()
        })
        .unwrap_or_default();
    Ok(json!({"children": children}))
}

fn create_page(client: &Client, args: &Value) -> Result<Value, String> {
    let mut body = json!({
        "spaceId": text(args, "space_id")?,
        "status": "current",
        "title": text(args, "title")?,
        "body": {"representation": "storage", "value": storage_body(args, "body")?},
    });
    if let Some(parent) = opt_str(args, "parent_id") {
        body["parentId"] = json!(parent);
    }
    client
        .request("POST", "/wiki/api/v2/pages", Some(&body))
        .map(|page| page_summary(&page))
}

const UPDATE_ATTEMPTS: u32 = 4;

fn with_conflict_retry(
    mut attempt_once: impl FnMut() -> Result<Value, String>,
) -> Result<Value, String> {
    let mut attempt = 1;
    loop {
        match attempt_once() {
            Err(error) if error.contains("HTTP 409") && attempt < UPDATE_ATTEMPTS => {
                attempt += 1;
                std::thread::sleep(std::time::Duration::from_millis(750));
            }
            result => return result,
        }
    }
}

fn update_page(client: &Client, args: &Value) -> Result<Value, String> {
    with_conflict_retry(|| {
        let path = page_path(args, "id")?;
        let current = client.get(&format!("{path}?body-format=storage"))?;
        let edit = PageEdit {
            parent_id: None,
            title: opt_str(args, "title"),
            body: match args.get("body") {
                Some(_) => Some(storage_body(args, "body")?),
                None => None,
            },
            version_message: opt_str(args, "version_message"),
        };
        let payload = page_update_payload(&current, text(args, "id")?, &edit)?;
        client
            .request("PUT", &path, Some(&payload))
            .map(|page| page_summary(&page))
    })
}

fn move_page(client: &Client, args: &Value) -> Result<Value, String> {
    with_conflict_retry(|| {
        let page_id = text(args, "id")?;
        let parent_id = text(args, "parent_id")?;
        let path = page_path(args, "id")?;
        let current = client.get(&format!("{path}?body-format=storage"))?;
        let parent = client.get(&page_path(args, "parent_id")?)?;
        let parent_space_id = parent["spaceId"]
            .as_str()
            .ok_or("parent page has no spaceId")?;
        let message = opt_str(args, "version_message");

        if current["spaceId"].as_str() == Some(parent_space_id) {
            let edit = PageEdit {
                parent_id: Some(parent_id),
                version_message: message,
                ..PageEdit::default()
            };
            let payload = page_update_payload(&current, page_id, &edit)?;
            client.request("PUT", &path, Some(&payload))?;
        } else {
            let space_key = space_key(client, parent_space_id)?;
            let payload = cross_space_payload(&current, page_id, parent_id, &space_key, message);
            client.request(
                "PUT",
                &format!("/wiki/rest/api/content/{}", encode(page_id)),
                Some(&payload),
            )?;
        }
        client.get(&path).map(|page| page_summary(&page))
    })
}

fn space_key(client: &Client, space_id: &str) -> Result<String, String> {
    let space = client.get(&format!("/wiki/api/v2/spaces/{}", encode(space_id)))?;
    space["key"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| format!("space {space_id} has no key"))
}

fn next_version_number(current: &Value) -> u64 {
    let number = current["version"]["number"].as_u64().unwrap_or(0);
    if current["status"].as_str() == Some("draft") {
        number
    } else {
        number + 1
    }
}

fn with_version_message(number: u64, message: Option<&str>) -> Value {
    let mut version = json!({"number": number});
    if let Some(message) = message {
        version["message"] = json!(message);
    }
    version
}

fn cross_space_payload(
    current: &Value,
    page_id: &str,
    parent_id: &str,
    space_key: &str,
    version_message: Option<&str>,
) -> Value {
    json!({
        "id": page_id,
        "type": "page",
        "status": current["status"].as_str().unwrap_or("current"),
        "title": current["title"],
        "space": {"key": space_key},
        "ancestors": [{"id": parent_id}],
        "version": with_version_message(next_version_number(current), version_message),
        "body": {
            "storage": {
                "value": current["body"]["storage"]["value"],
                "representation": "storage",
            }
        },
    })
}

#[derive(Default)]
struct PageEdit<'a> {
    title: Option<&'a str>,
    body: Option<String>,
    parent_id: Option<&'a str>,
    version_message: Option<&'a str>,
}

fn page_update_payload(current: &Value, id: &str, edit: &PageEdit) -> Result<Value, String> {
    let title = edit
        .title
        .or_else(|| current["title"].as_str())
        .ok_or("current page has no title")?;
    let body = edit.body.clone().unwrap_or_else(|| {
        current["body"]["storage"]["value"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    });
    let mut payload = json!({
        "id": id,
        "status": current["status"].as_str().unwrap_or("current"),
        "title": title,
        "body": {"representation": "storage", "value": body},
        "version": with_version_message(next_version_number(current), edit.version_message),
    });
    if let Some(parent) = edit.parent_id {
        payload["parentId"] = json!(parent);
    }
    Ok(payload)
}

fn delete_page(client: &Client, args: &Value) -> Result<Value, String> {
    client.request("DELETE", &page_path(args, "id")?, None)?;
    Ok(json!({"trashed": text(args, "id")?}))
}

fn add_comment(client: &Client, args: &Value) -> Result<Value, String> {
    client
        .request(
            "POST",
            "/wiki/api/v2/footer-comments",
            Some(&json!({
                "pageId": text(args, "page_id")?,
                "body": {"representation": "storage", "value": storage_body(args, "body")?},
            })),
        )
        .map(|comment| pick(&comment, &["id", "pageId"]))
}

fn get_comments(client: &Client, args: &Value) -> Result<Value, String> {
    let data = client.get(&format!(
        "{}/footer-comments?body-format=storage&limit={}",
        page_path(args, "page_id")?,
        opt_u64(args, "limit", 50)
    ))?;
    let comments: Vec<Value> = data["results"]
        .as_array()
        .map(|list| {
            list.iter()
                .map(|c| {
                    json!({
                        "id": c["id"],
                        "created": c["version"]["createdAt"],
                        "authorId": c["version"]["authorId"],
                        "body": c["body"]["storage"]["value"],
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(json!({"comments": comments}))
}

fn add_labels(client: &Client, args: &Value) -> Result<Value, String> {
    let labels = string_list(args, "labels");
    if labels.is_empty() {
        return Err("labels must contain at least one label".into());
    }
    let payload: Vec<Value> = labels
        .iter()
        .map(|name| json!({"prefix": "global", "name": name}))
        .collect();
    let data = client.request(
        "POST",
        &format!("/wiki/rest/api/content/{}/label", encode(text(args, "id")?)),
        Some(&Value::Array(payload)),
    )?;
    let names: Vec<&Value> = data["results"]
        .as_array()
        .map(|list| list.iter().map(|l| &l["name"]).collect())
        .unwrap_or_default();
    Ok(json!({"labels": names}))
}

fn get_labels(client: &Client, args: &Value) -> Result<Value, String> {
    let data = client.get(&format!("{}/labels", page_path(args, "id")?))?;
    let names: Vec<&Value> = data["results"]
        .as_array()
        .map(|list| list.iter().map(|l| &l["name"]).collect())
        .unwrap_or_default();
    Ok(json!({"labels": names}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_is_default_body_format() {
        let body = storage_body(&json!({"body": "**x**"}), "body").unwrap();
        assert_eq!(body, "<p><strong>x</strong></p>");
    }

    #[test]
    fn storage_format_passes_through_untouched() {
        let raw = "<ac:structured-macro ac:name=\"toc\"/>";
        assert_eq!(
            storage_body(&json!({"body": raw, "format": "storage"}), "body").unwrap(),
            raw
        );
    }

    #[test]
    fn unknown_format_is_rejected() {
        assert!(storage_body(&json!({"body": "x", "format": "html"}), "body").is_err());
    }

    fn current_page() -> Value {
        json!({
            "title": "Runbook",
            "body": {"storage": {"value": "<p>old</p>"}},
            "version": {"number": 7},
        })
    }

    #[test]
    fn move_payload_keeps_title_body_and_sets_parent_and_space() {
        let edit = PageEdit {
            parent_id: Some("99"),
            ..PageEdit::default()
        };
        let payload = page_update_payload(&current_page(), "42", &edit).unwrap();
        assert_eq!(payload["title"], "Runbook");
        assert_eq!(payload["body"]["value"], "<p>old</p>");
        assert_eq!(payload["parentId"], "99");
        assert_eq!(payload["version"]["number"], 8);
    }

    #[test]
    fn cross_space_payload_targets_space_key_and_ancestor_without_bumping_draft() {
        let draft = json!({
            "title": "Draft",
            "status": "draft",
            "body": {"storage": {"value": "<p>x</p>"}},
            "version": {"number": 1},
        });
        let payload = cross_space_payload(&draft, "42", "99", "~abc", Some("move"));
        assert_eq!(payload["space"]["key"], "~abc");
        assert_eq!(payload["ancestors"][0]["id"], "99");
        assert_eq!(payload["status"], "draft");
        assert_eq!(payload["version"]["number"], 1);
        assert_eq!(payload["version"]["message"], "move");
        assert_eq!(payload["body"]["storage"]["value"], "<p>x</p>");
    }

    #[test]
    fn update_payload_omits_parent_when_not_moving() {
        let edit = PageEdit {
            title: Some("Renamed"),
            body: Some("<p>new</p>".into()),
            version_message: Some("reword"),
            ..PageEdit::default()
        };
        let payload = page_update_payload(&current_page(), "42", &edit).unwrap();
        assert_eq!(payload["title"], "Renamed");
        assert_eq!(payload["body"]["value"], "<p>new</p>");
        assert!(payload.get("parentId").is_none());
        assert_eq!(payload["version"]["message"], "reword");
    }

    #[test]
    fn conflict_retry_stops_on_success_and_other_errors() {
        let mut calls = 0;
        let result = with_conflict_retry(|| {
            calls += 1;
            Err("HTTP 400: bad".into())
        });
        assert!(result.is_err());
        assert_eq!(calls, 1);
    }
}
