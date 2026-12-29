use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use abc_core::agent::{load_agents, AgentConfig};
use abc_core::identity::{default_data_dir, Identity, ShareTicket};
use abc_core::net::{
    bind_endpoint, decrypt_incoming_message, live_share_ticket, read_frame, write_frame, ChatFrame,
    ALPN_CHAT,
};
use abc_core::storage::{Store, StoredMessage};
use qrcode::render::svg;
use qrcode::QrCode;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};
use tokio::sync::{mpsc, Mutex};
use tokio::task::JoinHandle;
use tracing::{info, warn};

pub const DEFAULT_RELAY_URL: &str = "https://relay.144.24.142.127.sslip.io";
const SETTINGS_FILE: &str = "desktop-settings.json";
const IDENTITY_FILE: &str = "identity.enc.json";
const AGENTS_FILE: &str = "agents.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DesktopSettings {
    pub relay_url: String,
}

impl Default for DesktopSettings {
    fn default() -> Self {
        Self {
            relay_url: std::env::var("ABC_RELAY_URL")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| DEFAULT_RELAY_URL.to_string()),
        }
    }
}

pub fn resolve_data_dir() -> PathBuf {
    if let Ok(custom) = std::env::var("ABC_DATA_DIR") {
        if !custom.trim().is_empty() {
            return PathBuf::from(custom);
        }
    }
    default_data_dir()
}

pub fn load_settings(data_dir: &Path) -> DesktopSettings {
    let path = data_dir.join(SETTINGS_FILE);
    if let Ok(raw) = std::fs::read(&path) {
        if let Ok(settings) = serde_json::from_slice::<DesktopSettings>(&raw) {
            if !settings.relay_url.trim().is_empty() {
                return settings;
            }
        }
    }
    DesktopSettings::default()
}

pub fn save_settings(data_dir: &Path, settings: &DesktopSettings) -> Result<(), String> {
    std::fs::create_dir_all(data_dir).map_err(|e| format!("failed to create data dir: {e}"))?;
    let path = data_dir.join(SETTINGS_FILE);
    let data = serde_json::to_vec_pretty(settings)
        .map_err(|e| format!("failed to serialize settings: {e}"))?;
    std::fs::write(path, data).map_err(|e| format!("failed to write settings: {e}"))
}

#[derive(Deserialize)]
struct IdentityHeader {
    kdf: String,
}

/// Returns true if an existing identity file uses an Argon2id passphrase.
pub fn identity_needs_passphrase(data_dir: &Path) -> bool {
    let path = data_dir.join(IDENTITY_FILE);
    let Ok(raw) = std::fs::read(path) else {
        return false;
    };
    let Ok(header) = serde_json::from_slice::<IdentityHeader>(&raw) else {
        return false;
    };
    header.kdf == "argon2id"
}

/// Removes an agent by name from data_dir/agents.json.
pub fn remove_agent(data_dir: &Path, name: &str) -> Result<bool, String> {
    let mut list: Vec<AgentConfig> =
        load_agents(data_dir).map_err(|e| format!("failed to load agents: {e}"))?;
    let before = list.len();
    list.retain(|a| a.name != name);
    if list.len() == before {
        return Ok(false);
    }
    std::fs::create_dir_all(data_dir).map_err(|e| format!("failed to create data dir: {e}"))?;
    let raw =
        serde_json::to_vec_pretty(&list).map_err(|e| format!("failed to serialize agents: {e}"))?;
    std::fs::write(data_dir.join(AGENTS_FILE), raw)
        .map_err(|e| format!("failed to save agents: {e}"))?;
    Ok(true)
}

/// Generates a crisp, scalable SVG QR code for a ticket string.
pub fn render_qr_svg(data: &str) -> Result<String, String> {
    let code = QrCode::new(data.as_bytes()).map_err(|e| format!("QR generation failed: {e}"))?;
    Ok(code
        .render::<svg::Color>()
        .quiet_zone(true)
        .min_dimensions(200, 200)
        .dark_color(svg::Color("#000000"))
        .light_color(svg::Color("#ffffff"))
        .build())
}

pub struct SessionState {
    pub identity: Option<Identity>,
    pub store: Option<Arc<Mutex<Store>>>,
    pub settings: DesktopSettings,
    pub endpoint: Option<iroh::Endpoint>,
    pub listener_task: Option<JoinHandle<()>>,
    pub live_ticket: Option<ShareTicket>,
    pub online: bool,
    pub active_senders: Arc<Mutex<HashMap<String, mpsc::UnboundedSender<ChatFrame>>>>,
}

impl SessionState {
    pub fn new(settings: DesktopSettings) -> Self {
        Self {
            identity: None,
            store: None,
            settings,
            endpoint: None,
            listener_task: None,
            live_ticket: None,
            online: false,
            active_senders: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub async fn stop_network(&mut self) {
        if let Some(handle) = self.listener_task.take() {
            handle.abort();
        }
        self.active_senders.lock().await.clear();
        if let Some(ep) = self.endpoint.take() {
            ep.close().await;
        }
        self.live_ticket = None;
        self.online = false;
    }
}

pub struct AppState {
    pub data_dir: PathBuf,
    pub session: Arc<Mutex<SessionState>>,
}

impl AppState {
    pub fn new() -> Self {
        let data_dir = resolve_data_dir();
        let settings = load_settings(&data_dir);
        Self {
            data_dir,
            session: Arc::new(Mutex::new(SessionState::new(settings))),
        }
    }

    /// Starts (or restarts) the iroh P2P endpoint and background incoming connection listener.
    pub async fn start_network(&self, app: AppHandle) -> Result<ShareTicket, String> {
        let (identity, store, relay_url, active_senders) = {
            let mut guard = self.session.lock().await;
            guard.stop_network().await;
            let id = guard
                .identity
                .clone()
                .ok_or_else(|| "profile is locked".to_string())?;
            let store = guard
                .store
                .clone()
                .ok_or_else(|| "store is not open".to_string())?;
            let relay = guard.settings.relay_url.clone();
            let senders = guard.active_senders.clone();
            (id, store, relay, senders)
        };

        let relay_opt = if relay_url.trim().is_empty() {
            None
        } else {
            Some(relay_url.as_str())
        };

        let ep = bind_endpoint(&identity, relay_opt, vec![ALPN_CHAT.to_vec()])
            .await
            .map_err(|e| format!("failed to start P2P endpoint: {e}"))?;

        let went_online = tokio::time::timeout(Duration::from_secs(4), ep.online())
            .await
            .is_ok();
        let ticket = live_share_ticket(&identity, &ep, false, None);

        let ep_clone = ep.clone();
        let id_clone = identity.clone();
        let store_clone = store.clone();
        let senders_clone = active_senders.clone();
        let app_clone = app.clone();

        let listener = tokio::spawn(async move {
            info!("AI Bot Chat P2P listener started");
            while let Some(incoming) = ep_clone.accept().await {
                let id_conn = id_clone.clone();
                let store_conn = store_clone.clone();
                let senders_conn = senders_clone.clone();
                let app_conn = app_clone.clone();
                let ep_conn = ep_clone.clone();
                tokio::spawn(async move {
                    if let Err(err) = handle_incoming_connection(
                        incoming,
                        id_conn,
                        ep_conn,
                        store_conn,
                        senders_conn,
                        app_conn,
                    )
                    .await
                    {
                        warn!("incoming peer session ended: {err}");
                    }
                });
            }
        });

        {
            let mut guard = self.session.lock().await;
            guard.endpoint = Some(ep);
            guard.listener_task = Some(listener);
            guard.live_ticket = Some(ticket.clone());
            guard.online = went_online;
        }

        let _ = app.emit("abc:status-changed", went_online);
        Ok(ticket)
    }
}

async fn handle_incoming_connection(
    incoming: iroh::endpoint::Incoming,
    identity: Identity,
    endpoint: iroh::Endpoint,
    store: Arc<Mutex<Store>>,
    active_senders: Arc<Mutex<HashMap<String, mpsc::UnboundedSender<ChatFrame>>>>,
    app: AppHandle,
) -> Result<(), String> {
    let conn = incoming
        .await
        .map_err(|e| format!("connection accept failed: {e}"))?;
    let (mut send, mut recv) = conn
        .accept_bi()
        .await
        .map_err(|e| format!("stream accept failed: {e}"))?;

    let remote_ticket = match read_frame::<_, ChatFrame>(&mut recv)
        .await
        .map_err(|e| format!("failed to read Hello: {e}"))?
    {
        Some(ChatFrame::Hello { ticket }) => ticket,
        _ => return Err("peer did not send Hello frame".into()),
    };

    let my_ticket = live_share_ticket(&identity, &endpoint, false, None);
    write_frame(&mut send, &ChatFrame::Hello { ticket: my_ticket })
        .await
        .map_err(|e| format!("failed to reply Hello: {e}"))?;

    {
        let st = store.lock().await;
        let _ = st.save_peer(&remote_ticket);
    }
    let _ = app.emit("abc:peer-updated", &remote_ticket.endpoint_id);

    let peer_id = remote_ticket.endpoint_id.clone();
    let (tx, mut rx) = mpsc::unbounded_channel::<ChatFrame>();
    {
        active_senders.lock().await.insert(peer_id.clone(), tx);
    }

    let send_task = tokio::spawn(async move {
        while let Some(frame) = rx.recv().await {
            if write_frame(&mut send, &frame).await.is_err() {
                break;
            }
        }
        let _ = send.finish();
    });

    while let Ok(Some(frame)) = read_frame::<_, ChatFrame>(&mut recv).await {
        if let ChatFrame::Message { .. } = frame {
            match decrypt_incoming_message(&identity, &remote_ticket, &frame) {
                Ok(msg) => {
                    save_and_emit(&store, &app, &msg).await;
                }
                Err(e) => {
                    warn!("failed to decrypt incoming message from {peer_id}: {e}");
                }
            }
        }
    }

    active_senders.lock().await.remove(&peer_id);
    send_task.abort();
    Ok(())
}

pub async fn save_and_emit(store: &Arc<Mutex<Store>>, app: &AppHandle, msg: &StoredMessage) {
    let saved = {
        let st = store.lock().await;
        st.save_message(msg).unwrap_or(false)
    };
    if saved {
        let _ = app.emit("abc:message", msg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use abc_core::agent::{save_agent, AgentBackend};

    #[test]
    fn settings_roundtrip_and_default() {
        let dir = std::env::temp_dir().join(format!("abc-desktop-test-{}", uuid::Uuid::new_v4()));
        let def = load_settings(&dir);
        assert!(!def.relay_url.is_empty());

        let custom = DesktopSettings {
            relay_url: "https://relay.example.org".into(),
        };
        save_settings(&dir, &custom).unwrap();
        let loaded = load_settings(&dir);
        assert_eq!(loaded, custom);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn detects_passphrase_protection() {
        let dir_plain =
            std::env::temp_dir().join(format!("abc-desktop-plain-{}", uuid::Uuid::new_v4()));
        let dir_locked =
            std::env::temp_dir().join(format!("abc-desktop-locked-{}", uuid::Uuid::new_v4()));
        let id = Identity::generate("Tester");
        id.save(&dir_plain, None).unwrap();
        id.save(&dir_locked, Some("s3cr3t")).unwrap();

        assert!(!identity_needs_passphrase(&dir_plain));
        assert!(identity_needs_passphrase(&dir_locked));

        let _ = std::fs::remove_dir_all(&dir_plain);
        let _ = std::fs::remove_dir_all(&dir_locked);
    }

    #[test]
    fn renders_valid_qr_svg() {
        let svg = render_qr_svg("abc1:test-ticket-payload").unwrap();
        assert!(svg.contains("<svg"));
        assert!(svg.contains("</svg>"));
        assert!(svg.contains("#000000"));
        assert!(svg.contains("#ffffff"));
    }

    #[test]
    fn removes_agent_from_json() {
        let dir = std::env::temp_dir().join(format!("abc-desktop-agent-{}", uuid::Uuid::new_v4()));
        save_agent(
            &dir,
            AgentConfig {
                name: "echo-bot".into(),
                disclosure: "Local-Only".into(),
                backend: AgentBackend::Command {
                    command: "cat".into(),
                },
            },
        )
        .unwrap();
        assert!(remove_agent(&dir, "echo-bot").unwrap());
        assert!(!remove_agent(&dir, "echo-bot").unwrap());
        assert!(load_agents(&dir).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
