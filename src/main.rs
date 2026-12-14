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

fn help_text() -> String {
    format!(
        "\
atlassian-mcp {version}
Local MCP server for Jira and Confluence Cloud, speaking JSON-RPC over stdio.

USAGE:
    atlassian-mcp                run the server on stdin/stdout (what an MCP harness starts)
    atlassian-mcp --list-tools   print the tool table as markdown and exit
    atlassian-mcp --version      print the version and exit
    atlassian-mcp --help         print this help and exit

CONFIGURATION:
    ~/.config/atlassian-mcp/config.json
        {{\"site\": \"example.atlassian.net\", \"email\": \"you@example.com\", \"api_token\": \"...\"}}
        must not be readable by group or others (chmod 600).
    ATLASSIAN_MCP_CONFIG
        path of an alternative config file.
    ATLASSIAN_SITE, ATLASSIAN_EMAIL, ATLASSIAN_API_TOKEN
        override the file when all three are set.
    The credentials are re-read once after a 401, so a rotated token needs no restart.

REGISTER WITH A HARNESS:
    Claude Code:  claude mcp add atlassian -- atlassian-mcp
    OpenCode:     {{\"mcp\": {{\"atlassian\": {{\"type\": \"local\", \"command\": [\"atlassian-mcp\"]}}}}}}
    If the harness does not find the command on its PATH, use the absolute path
    printed by `command -v atlassian-mcp`.

INSTALL:
    brew install meslab/tap/atlassian-mcp

Documentation: https://github.com/meslab/atlassian-mcp
",
        version = env!("CARGO_PKG_VERSION")
    )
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
        Some("--help" | "-h") => {
            print!("{}", help_text());
            return;
        }
        Some(unknown) => {
            eprintln!("atlassian-mcp: unknown argument '{unknown}'\n");
            eprint!("{}", help_text());
            std::process::exit(2);
        }
        None => {}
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn help_documents_every_flag_and_setting() {
        let help = help_text();
        for expected in [
            "--list-tools",
            "--version",
            "--help",
            "ATLASSIAN_MCP_CONFIG",
            "ATLASSIAN_SITE",
            "ATLASSIAN_EMAIL",
            "ATLASSIAN_API_TOKEN",
            "~/.config/atlassian-mcp/config.json",
            "brew install meslab/tap/atlassian-mcp",
            env!("CARGO_PKG_VERSION"),
        ] {
            assert!(help.contains(expected), "help is missing {expected}");
        }
    }

    #[test]
    fn help_stays_within_one_screen() {
        assert!(help_text().lines().count() <= 40);
    }
}
