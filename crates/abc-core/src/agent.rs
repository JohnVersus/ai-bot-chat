//! Agents as first-class room members.
//!
//! Agents can be backed by a local process (piping incoming message text to
//! stdin and sending stdout back) or an HTTP webhook. Every agent carries an
//! explicit disclosure badge (e.g. Local-Only, Cloud LLM (Grok), or
//! External Webhook).

use std::path::Path;
use std::process::Stdio;

use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

use crate::{Error, Result};

const AGENTS_FILE: &str = "agents.json";

/// How an agent generates replies.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AgentBackend {
    /// Spawn a local shell command, write incoming text to stdin, read stdout.
    Command { command: String },
    /// POST incoming JSON to an HTTP(S) webhook and read {"reply": "..."} or plain text.
    Webhook { url: String },
}

/// Persisted configuration for a registered local agent.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AgentConfig {
    pub name: String,
    pub disclosure: String,
    pub backend: AgentBackend,
}

/// JSON payload sent to webhook agents.
#[derive(Debug, Serialize, Deserialize)]
pub struct AgentIncoming {
    pub room_id: String,
    pub sender_id: String,
    pub sender_name: String,
    pub body: String,
}

/// Loads registered agents from data_dir/agents.json.
pub fn load_agents(data_dir: &Path) -> Result<Vec<AgentConfig>> {
    let path = data_dir.join(AGENTS_FILE);
    if !path.exists() {
        return Ok(Vec::new());
    }
    let raw = std::fs::read(path)?;
    Ok(serde_json::from_slice(&raw)?)
}

/// Saves or replaces an agent configuration by name.
pub fn save_agent(data_dir: &Path, agent: AgentConfig) -> Result<()> {
    std::fs::create_dir_all(data_dir)?;
    let mut list = load_agents(data_dir)?;
    if let Some(existing) = list.iter_mut().find(|a| a.name == agent.name) {
        *existing = agent;
    } else {
        list.push(agent);
    }
    std::fs::write(
        data_dir.join(AGENTS_FILE),
        serde_json::to_vec_pretty(&list)?,
    )?;
    Ok(())
}

/// Finds a registered agent by name.
pub fn find_agent(data_dir: &Path, name: &str) -> Result<AgentConfig> {
    load_agents(data_dir)?
        .into_iter()
        .find(|a| a.name == name)
        .ok_or_else(|| Error::Agent(format!("agent '{name}' not found")))
}

/// Invokes an agent backend with an incoming message and returns its reply text.
pub async fn invoke_agent(agent: &AgentConfig, incoming: &AgentIncoming) -> Result<String> {
    match &agent.backend {
        AgentBackend::Command { command } => {
            let mut child = Command::new("sh")
                .arg("-c")
                .arg(command)
                .env("ABC_ROOM_ID", &incoming.room_id)
                .env("ABC_SENDER_ID", &incoming.sender_id)
                .env("ABC_SENDER_NAME", &incoming.sender_name)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|e| Error::Agent(format!("failed to spawn command: {e}")))?;

            if let Some(mut stdin) = child.stdin.take() {
                stdin.write_all(incoming.body.as_bytes()).await?;
                stdin.shutdown().await?;
            }
            let output = child
                .wait_with_output()
                .await
                .map_err(|e| Error::Agent(format!("command failed: {e}")))?;
            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                return Err(Error::Agent(format!(
                    "command exited with {}: {}",
                    output.status,
                    stderr.trim()
                )));
            }
            Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
        }
        AgentBackend::Webhook { url } => {
            let client = reqwest::Client::new();
            let resp = client
                .post(url)
                .json(incoming)
                .send()
                .await
                .map_err(|e| Error::Agent(format!("webhook request failed: {e}")))?;
            if !resp.status().is_success() {
                return Err(Error::Agent(format!(
                    "webhook returned status {}",
                    resp.status()
                )));
            }
            let text = resp
                .text()
                .await
                .map_err(|e| Error::Agent(format!("webhook body read failed: {e}")))?;
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&text) {
                if let Some(reply) = val.get("reply").and_then(|v| v.as_str()) {
                    return Ok(reply.to_string());
                }
            }
            Ok(text.trim().to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn command_agent_pipes_stdin_to_stdout() {
        let cfg = AgentConfig {
            name: "echo-bot".into(),
            disclosure: "Local-Only".into(),
            backend: AgentBackend::Command {
                command: "tr 'a-z' 'A-Z'".into(),
            },
        };
        let reply = invoke_agent(
            &cfg,
            &AgentIncoming {
                room_id: "r1".into(),
                sender_id: "s1".into(),
                sender_name: "Alice".into(),
                body: "hello bot".into(),
            },
        )
        .await
        .unwrap();
        assert_eq!(reply, "HELLO BOT");
    }
}
