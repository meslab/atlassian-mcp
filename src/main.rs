mod client;
mod config;
mod confluence;
mod jira;
mod markdown;
mod tools;

use client::Client;
use config::Config;
use serde_json::{Value, json};
use std::io::{BufRead, Write};

fn handle(client: &Client, method: &str, params: &Value) -> Result<Value, (i64, String)> {
    match method {
        "initialize" => Ok(json!({
            "protocolVersion": params["protocolVersion"].as_str().unwrap_or("2025-06-18"),
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "atlassian-mcp", "version": env!("CARGO_PKG_VERSION")},
            "instructions": tools::INSTRUCTIONS
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({"tools": tools::definitions()})),
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or_default();
            let result = tools::call(client, name, &params["arguments"]);
            Ok(match result {
                Ok(value) => json!({
                    "content": [{"type": "text", "text": serde_json::to_string_pretty(&value).unwrap()}]
                }),
                Err(message) => json!({
                    "isError": true,
                    "content": [{"type": "text", "text": message}]
                }),
            })
        }
        other => Err((-32601, format!("method not found: {other}"))),
    }
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("--list-tools") => {
            println!("{}", tools::markdown_table());
            return;
        }
        Some("--version") => {
            println!("{}", env!("CARGO_PKG_VERSION"));
            return;
        }
        _ => {}
    }

    let config = match Config::load() {
        Ok(config) => config,
        Err(message) => {
            eprintln!("atlassian-mcp: {message}");
            eprintln!(
                "expected {} with {{\"site\",\"email\",\"api_token\"}} or ATLASSIAN_SITE/EMAIL/API_TOKEN env vars",
                config::config_path().display()
            );
            std::process::exit(1);
        }
    };
    let client = Client::new(&config);
    let mut stdout = std::io::stdout().lock();

    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let Ok(message) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let Some(method) = message["method"].as_str() else {
            continue;
        };
        let Some(id) = message.get("id").cloned() else {
            continue;
        };
        let reply = match handle(&client, method, &message["params"]) {
            Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
            Err((code, msg)) => {
                json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": msg}})
            }
        };
        writeln!(stdout, "{reply}")
            .and_then(|_| stdout.flush())
            .ok();
    }
}
