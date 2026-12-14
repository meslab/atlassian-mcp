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

fn update_page(client: &Client, args: &Value) -> Result<Value, String> {
    let mut attempt = 1;
    loop {
        match update_page_once(client, args) {
            Err(error) if error.contains("HTTP 409") && attempt < UPDATE_ATTEMPTS => {
                attempt += 1;
                std::thread::sleep(std::time::Duration::from_millis(750));
            }
            result => return result,
        }
    }
}

fn update_page_once(client: &Client, args: &Value) -> Result<Value, String> {
    let path = page_path(args, "id")?;
    let current = client.get(&format!("{path}?body-format=storage"))?;
    let title = opt_str(args, "title")
        .or_else(|| current["title"].as_str())
        .ok_or("current page has no title")?;
    let body = if args.get("body").is_some() {
        storage_body(args, "body")?
    } else {
        current["body"]["storage"]["value"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    };
    let next_version = current["version"]["number"].as_u64().unwrap_or(0) + 1;
    let mut version = json!({"number": next_version});
    if let Some(message) = opt_str(args, "version_message") {
        version["message"] = json!(message);
    }
    let payload = json!({
        "id": text(args, "id")?,
        "status": "current",
        "title": title,
        "body": {"representation": "storage", "value": body},
        "version": version,
    });
    client
        .request("PUT", &path, Some(&payload))
        .map(|page| page_summary(&page))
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
}
