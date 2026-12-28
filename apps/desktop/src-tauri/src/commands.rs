use std::time::Duration;

use abc_core::agent::{
    find_agent, invoke_agent, load_agents, save_agent as core_save_agent, AgentBackend,
    AgentConfig, AgentIncoming,
};
use abc_core::crypto::room_id_for_pair;
use abc_core::identity::{Identity, ShareTicket};
use abc_core::net::{
    build_encrypted_message, decrypt_incoming_message, live_share_ticket, read_frame, write_frame,
    ChatFrame, ALPN_CHAT,
};
use abc_core::storage::{Store, StoredMessage};
use chrono::Utc;
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::state::{
    identity_needs_passphrase, remove_agent, render_qr_svg, save_and_emit, save_settings, AppState,
    DesktopSettings,
};

#[derive(Debug, Clone, Serialize)]
pub struct AppStatus {
    pub initialized: bool,
    pub locked: bool,
    pub needs_passphrase: bool,
    pub data_dir: String,
    pub display_name: Option<String>,
    pub endpoint_id: Option<String>,
    pub relay_url: String,
    pub online: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct MyIdInfo {
    pub display_name: String,
    pub endpoint_id: String,
    pub device_id: String,
    pub relay_url: String,
    pub ticket: String,
    pub qr_svg: String,
    pub online: bool,
    pub has_passphrase: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ConversationSummary {
    pub id: String,
    pub room_id: String,
    pub kind: String, // "peer" or "agent"
    pub name: String,
    pub is_agent: bool,
    pub agent_disclosure: Option<String>,
    pub peer_endpoint_id: Option<String>,
    pub ticket_encoded: Option<String>,
    pub backend_summary: Option<String>,
    pub last_message: Option<String>,
    pub last_timestamp_ms: Option<i64>,
    pub connected: bool,
}

#[tauri::command]
pub async fn get_app_status(state: State<'_, AppState>) -> Result<AppStatus, String> {
    let initialized = Identity::exists(&state.data_dir);
    let needs_passphrase = identity_needs_passphrase(&state.data_dir);
    let guard = state.session.lock().await;
    let locked = initialized && guard.identity.is_none();
    Ok(AppStatus {
        initialized,
        locked,
        needs_passphrase,
        data_dir: state.data_dir.display().to_string(),
        display_name: guard.identity.as_ref().map(|i| i.display_name.clone()),
        endpoint_id: guard.identity.as_ref().map(|i| i.endpoint_id().to_string()),
        relay_url: guard.settings.relay_url.clone(),
        online: guard.online,
    })
}

#[tauri::command]
pub async fn init_profile(
    app: AppHandle,
    state: State<'_, AppState>,
    display_name: String,
    passphrase: Option<String>,
    relay_url: Option<String>,
) -> Result<MyIdInfo, String> {
    let trimmed_name = display_name.trim().to_string();
    if trimmed_name.is_empty() {
        return Err("Please enter a display name.".into());
    }

    let clean_pass = passphrase
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty());

    let id = Identity::generate(&trimmed_name);
    id.save(&state.data_dir, clean_pass.as_deref())
        .map_err(|e| format!("Failed to save identity: {e}"))?;
    let store = Store::open(&state.data_dir, id.storage_key)
        .map_err(|e| format!("Failed to open encrypted store: {e}"))?;

    let effective_relay = {
        let mut guard = state.session.lock().await;
        if let Some(url) = relay_url {
            let trimmed = url.trim().to_string();
            if !trimmed.is_empty() {
                guard.settings.relay_url = trimmed;
            }
        }
        save_settings(&state.data_dir, &guard.settings)?;
        let relay = guard.settings.relay_url.clone();
        guard.identity = Some(id.clone());
        guard.store = Some(std::sync::Arc::new(Mutex::new(store)));
        relay
    };

    let ticket = match state.start_network(app).await {
        Ok(t) => t,
        Err(_) => id.share_ticket(Some(effective_relay.clone()), vec![], false, None),
    };
    let encoded = ticket
        .encode()
        .map_err(|e| format!("Failed to encode ticket: {e}"))?;
    let qr_svg = render_qr_svg(&encoded)?;
    let online = state.session.lock().await.online;

    Ok(MyIdInfo {
        display_name: id.display_name.clone(),
        endpoint_id: id.endpoint_id().to_string(),
        device_id: id.device_id.clone(),
        relay_url: effective_relay,
        ticket: encoded,
        qr_svg,
        online,
        has_passphrase: clean_pass.is_some(),
    })
}

#[tauri::command]
pub async fn unlock_profile(
    app: AppHandle,
    state: State<'_, AppState>,
    passphrase: Option<String>,
) -> Result<AppStatus, String> {
    let clean_pass = passphrase.filter(|p| !p.is_empty());
    let id = Identity::load(&state.data_dir, clean_pass.as_deref()).map_err(|e| {
        let msg = e.to_string();
        if msg.contains("aead decrypt failed") {
            "Incorrect passphrase. Please try again.".to_string()
        } else {
            msg
        }
    })?;

    let store = Store::open(&state.data_dir, id.storage_key)
        .map_err(|e| format!("Failed to open encrypted store: {e}"))?;

    {
        let mut guard = state.session.lock().await;
        guard.identity = Some(id);
        guard.store = Some(std::sync::Arc::new(Mutex::new(store)));
    }

    let _ = state.start_network(app).await;
    get_app_status(state).await
}

#[tauri::command]
pub async fn lock_profile(state: State<'_, AppState>) -> Result<(), String> {
    let mut guard = state.session.lock().await;
    guard.stop_network().await;
    guard.identity = None;
    guard.store = None;
    Ok(())
}

#[tauri::command]
pub async fn get_my_id(state: State<'_, AppState>) -> Result<MyIdInfo, String> {
    let (id, ticket, relay_url, online) = {
        let guard = state.session.lock().await;
        let id = guard
            .identity
            .clone()
            .ok_or_else(|| "Profile is locked.".to_string())?;
        let relay = guard.settings.relay_url.clone();
        let ticket = if let Some(ref ep) = guard.endpoint {
            live_share_ticket(&id, ep, false, None)
        } else if let Some(ref t) = guard.live_ticket {
            t.clone()
        } else {
            id.share_ticket(Some(relay.clone()), vec![], false, None)
        };
        (id, ticket, relay, guard.online)
    };

    let encoded = ticket
        .encode()
        .map_err(|e| format!("Failed to encode share ticket: {e}"))?;
    let qr_svg = render_qr_svg(&encoded)?;

    Ok(MyIdInfo {
        display_name: id.display_name.clone(),
        endpoint_id: id.endpoint_id().to_string(),
        device_id: id.device_id.clone(),
        relay_url,
        ticket: encoded,
        qr_svg,
        online,
        has_passphrase: identity_needs_passphrase(&state.data_dir),
    })
}

#[tauri::command]
pub async fn list_conversations(
    state: State<'_, AppState>,
) -> Result<Vec<ConversationSummary>, String> {
    let (me, store_arc, active_senders) = {
        let guard = state.session.lock().await;
        let id = guard
            .identity
            .as_ref()
            .ok_or_else(|| "Profile is locked.".to_string())?;
        let store = guard
            .store
            .clone()
            .ok_or_else(|| "Store is not open.".to_string())?;
        (
            id.endpoint_id().to_string(),
            store,
            guard.active_senders.clone(),
        )
    };

    let connected_ids: std::collections::HashSet<String> =
        { active_senders.lock().await.keys().cloned().collect() };

    let (peers, all_msgs) = {
        let st = store_arc.lock().await;
        let peers = st
            .list_peers()
            .map_err(|e| format!("Failed to list contacts: {e}"))?;
        let msgs = st
            .list_all_messages()
            .map_err(|e| format!("Failed to list messages: {e}"))?;
        (peers, msgs)
    };

    let mut last_by_room: std::collections::HashMap<String, StoredMessage> =
        std::collections::HashMap::new();
    for m in all_msgs {
        last_by_room.insert(m.room_id.clone(), m);
    }

    let mut convs = Vec::new();

    for peer in peers {
        let room_id = room_id_for_pair(&me, &peer.endpoint_id);
        let last = last_by_room.get(&room_id);
        let encoded = peer.encode().ok();
        let connected = connected_ids.contains(&peer.endpoint_id);
        convs.push(ConversationSummary {
            id: format!("peer:{}", peer.endpoint_id),
            room_id,
            kind: "peer".to_string(),
            name: peer.display_name.clone(),
            is_agent: peer.is_agent,
            agent_disclosure: peer.agent_disclosure.clone(),
            peer_endpoint_id: Some(peer.endpoint_id.clone()),
            ticket_encoded: encoded,
            backend_summary: None,
            last_message: last.map(|m| m.body.clone()),
            last_timestamp_ms: last.map(|m| m.timestamp_ms),
            connected,
        });
    }

    let agents = load_agents(&state.data_dir).unwrap_or_default();
    for agent in agents {
        let room_id = format!("agent-{}", agent.name);
        let last = last_by_room.get(&room_id);
        let backend_summary = match &agent.backend {
            AgentBackend::Command { command } => format!("Command: {command}"),
            AgentBackend::Webhook { url } => format!("Webhook: {url}"),
        };
        convs.push(ConversationSummary {
            id: format!("agent:{}", agent.name),
            room_id,
            kind: "agent".to_string(),
            name: agent.name.clone(),
            is_agent: true,
            agent_disclosure: Some(agent.disclosure.clone()),
            peer_endpoint_id: None,
            ticket_encoded: None,
            backend_summary: Some(backend_summary),
            last_message: last.map(|m| m.body.clone()),
            last_timestamp_ms: last.map(|m| m.timestamp_ms),
            connected: true,
        });
    }

    convs.sort_by(|a, b| {
        b.last_timestamp_ms
            .unwrap_or(0)
            .cmp(&a.last_timestamp_ms.unwrap_or(0))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    Ok(convs)
}

#[tauri::command]
pub async fn add_contact(
    app: AppHandle,
    state: State<'_, AppState>,
    ticket: String,
) -> Result<ConversationSummary, String> {
    let decoded = ShareTicket::decode(ticket.trim()).map_err(|e| {
        format!("Invalid share ticket ({e}). Ask your contact for a ticket starting with abc1:.")
    })?;

    let (me, store_arc) = {
        let guard = state.session.lock().await;
        let id = guard
            .identity
            .as_ref()
            .ok_or_else(|| "Profile is locked.".to_string())?;
        let store = guard
            .store
            .clone()
            .ok_or_else(|| "Store is not open.".to_string())?;
        (id.endpoint_id().to_string(), store)
    };

    if decoded.endpoint_id == me {
        return Err(
            "That is your own share ticket. Paste a ticket from another person or agent.".into(),
        );
    }

    {
        let st = store_arc.lock().await;
        st.save_peer(&decoded)
            .map_err(|e| format!("Failed to save contact: {e}"))?;
    }

    let _ = app.emit("abc:peer-updated", &decoded.endpoint_id);
    let room_id = room_id_for_pair(&me, &decoded.endpoint_id);

    Ok(ConversationSummary {
        id: format!("peer:{}", decoded.endpoint_id),
        room_id,
        kind: "peer".to_string(),
        name: decoded.display_name.clone(),
        is_agent: decoded.is_agent,
        agent_disclosure: decoded.agent_disclosure.clone(),
        peer_endpoint_id: Some(decoded.endpoint_id.clone()),
        ticket_encoded: decoded.encode().ok(),
        backend_summary: None,
        last_message: None,
        last_timestamp_ms: None,
        connected: false,
    })
}

#[tauri::command]
pub async fn get_messages(
    state: State<'_, AppState>,
    room_id: String,
) -> Result<Vec<StoredMessage>, String> {
    let store_arc = {
        let guard = state.session.lock().await;
        guard
            .store
            .clone()
            .ok_or_else(|| "Profile is locked.".to_string())?
    };
    let st = store_arc.lock().await;
    st.list_room_messages(&room_id)
        .map_err(|e| format!("Failed to load messages: {e}"))
}

#[tauri::command]
pub async fn send_message(
    app: AppHandle,
    state: State<'_, AppState>,
    room_id: String,
    body: String,
) -> Result<StoredMessage, String> {
    let trimmed = body.trim().to_string();
    if trimmed.is_empty() {
        return Err("Message cannot be empty.".into());
    }

    let (identity, store_arc, endpoint_opt, active_senders) = {
        let guard = state.session.lock().await;
        let id = guard
            .identity
            .clone()
            .ok_or_else(|| "Profile is locked.".to_string())?;
        let store = guard
            .store
            .clone()
            .ok_or_else(|| "Store is not open.".to_string())?;
        (
            id,
            store,
            guard.endpoint.clone(),
            guard.active_senders.clone(),
        )
    };

    // Case 1: Local agent room ("agent-<name>")
    if let Some(agent_name) = room_id.strip_prefix("agent-") {
        let agent =
            find_agent(&state.data_dir, agent_name).map_err(|e| format!("Agent not found: {e}"))?;

        let my_msg = StoredMessage {
            msg_id: Uuid::new_v4().to_string(),
            room_id: room_id.clone(),
            sender_id: identity.endpoint_id().to_string(),
            sender_name: identity.display_name.clone(),
            is_agent: false,
            agent_disclosure: None,
            timestamp_ms: Utc::now().timestamp_millis(),
            body: trimmed.clone(),
        };
        save_and_emit(&store_arc, &app, &my_msg).await;

        let incoming = AgentIncoming {
            room_id: room_id.clone(),
            sender_id: my_msg.sender_id.clone(),
            sender_name: my_msg.sender_name.clone(),
            body: trimmed,
        };
        let store_for_reply = store_arc.clone();
        let app_for_reply = app.clone();
        let room_for_reply = room_id.clone();

        tokio::spawn(async move {
            match invoke_agent(&agent, &incoming).await {
                Ok(reply_text) => {
                    let reply_body = if reply_text.trim().is_empty() {
                        "(empty reply)".to_string()
                    } else {
                        reply_text
                    };
                    let reply_msg = StoredMessage {
                        msg_id: Uuid::new_v4().to_string(),
                        room_id: room_for_reply,
                        sender_id: format!("agent:{}", agent.name),
                        sender_name: agent.name.clone(),
                        is_agent: true,
                        agent_disclosure: Some(agent.disclosure.clone()),
                        timestamp_ms: Utc::now().timestamp_millis(),
                        body: reply_body,
                    };
                    save_and_emit(&store_for_reply, &app_for_reply, &reply_msg).await;
                }
                Err(err) => {
                    let _ = app_for_reply.emit(
                        "abc:agent-error",
                        serde_json::json!({
                            "room_id": room_for_reply,
                            "agent_name": agent.name,
                            "error": err.to_string(),
                        }),
                    );
                }
            }
        });

        return Ok(my_msg);
    }

    // Case 2: P2P peer room
    let me = identity.endpoint_id().to_string();
    let peer_ticket = {
        let st = store_arc.lock().await;
        st.list_peers()
            .map_err(|e| format!("Failed to read contacts: {e}"))?
            .into_iter()
            .find(|p| room_id_for_pair(&me, &p.endpoint_id) == room_id)
            .ok_or_else(|| "Contact not found for this conversation.".to_string())?
    };

    let (frame, stored) = build_encrypted_message(&identity, &peer_ticket, &trimmed, false, None)
        .map_err(|e| format!("Encryption failed: {e}"))?;

    // Fast path: reuse an already open bidirectional stream if the peer is connected
    if let Some(tx) = active_senders
        .lock()
        .await
        .get(&peer_ticket.endpoint_id)
        .cloned()
    {
        if tx.send(frame.clone()).is_ok() {
            save_and_emit(&store_arc, &app, &stored).await;
            return Ok(stored);
        }
    }

    // Otherwise dial the peer over iroh P2P
    let ep = endpoint_opt.ok_or_else(|| {
        "P2P network is not running. Check your relay URL in Settings.".to_string()
    })?;
    let peer_addr = peer_ticket
        .endpoint_addr()
        .map_err(|e| format!("Contact ticket has an invalid address: {e}"))?;

    let conn = tokio::time::timeout(Duration::from_secs(12), ep.connect(peer_addr, ALPN_CHAT))
        .await
        .map_err(|_| {
            format!(
                "Could not reach {} (timed out). Make sure they are online and sharing the same relay.",
                peer_ticket.display_name
            )
        })?
        .map_err(|e| format!("Could not connect to {}: {e}", peer_ticket.display_name))?;

    let (mut send, mut recv) = conn
        .open_bi()
        .await
        .map_err(|e| format!("Failed to open chat stream: {e}"))?;

    let my_ticket = live_share_ticket(&identity, &ep, false, None);
    write_frame(&mut send, &ChatFrame::Hello { ticket: my_ticket })
        .await
        .map_err(|e| format!("Handshake failed: {e}"))?;

    let remote_ticket = match read_frame::<_, ChatFrame>(&mut recv)
        .await
        .map_err(|e| format!("Handshake reply failed: {e}"))?
    {
        Some(ChatFrame::Hello { ticket }) => ticket,
        _ => return Err("Peer did not complete handshake.".into()),
    };

    {
        let st = store_arc.lock().await;
        let _ = st.save_peer(&remote_ticket);
    }

    write_frame(&mut send, &frame)
        .await
        .map_err(|e| format!("Failed to send encrypted message: {e}"))?;

    save_and_emit(&store_arc, &app, &stored).await;

    // Keep this live stream open for follow-up messages and replies
    let peer_id = remote_ticket.endpoint_id.clone();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<ChatFrame>();
    {
        active_senders.lock().await.insert(peer_id.clone(), tx);
    }
    let _ = app.emit("abc:peer-updated", &peer_id);

    let send_task = tokio::spawn(async move {
        while let Some(next_frame) = rx.recv().await {
            if write_frame(&mut send, &next_frame).await.is_err() {
                break;
            }
        }
        let _ = send.finish();
    });

    let senders_cleanup = active_senders.clone();
    tokio::spawn(async move {
        while let Ok(Some(inc_frame)) = read_frame::<_, ChatFrame>(&mut recv).await {
            if let ChatFrame::Message { .. } = inc_frame {
                if let Ok(reply) = decrypt_incoming_message(&identity, &remote_ticket, &inc_frame) {
                    save_and_emit(&store_arc, &app, &reply).await;
                }
            }
        }
        senders_cleanup.lock().await.remove(&peer_id);
        send_task.abort();
        let _ = app.emit("abc:peer-updated", &peer_id);
    });

    Ok(stored)
}

#[tauri::command]
pub async fn list_agents(state: State<'_, AppState>) -> Result<Vec<AgentConfig>, String> {
    load_agents(&state.data_dir).map_err(|e| format!("Failed to load agents: {e}"))
}

#[tauri::command]
pub async fn save_agent(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    disclosure: String,
    kind: String,
    target: String,
) -> Result<AgentConfig, String> {
    let clean_name = name.trim().to_string();
    let clean_disclosure = disclosure.trim().to_string();
    let clean_target = target.trim().to_string();

    if clean_name.is_empty() {
        return Err("Please enter an agent name.".into());
    }
    if clean_disclosure.is_empty() {
        return Err("Please provide a disclosure label (e.g. Local-Only or Cloud LLM).".into());
    }
    if clean_target.is_empty() {
        return Err("Please enter a command or webhook URL.".into());
    }

    let backend = match kind.as_str() {
        "command" => AgentBackend::Command {
            command: clean_target,
        },
        "webhook" => {
            if !clean_target.starts_with("http://") && !clean_target.starts_with("https://") {
                return Err("Webhook URL must start with http:// or https://".into());
            }
            AgentBackend::Webhook { url: clean_target }
        }
        _ => return Err("Unknown agent backend type.".into()),
    };

    let cfg = AgentConfig {
        name: clean_name,
        disclosure: clean_disclosure,
        backend,
    };
    core_save_agent(&state.data_dir, cfg.clone())
        .map_err(|e| format!("Failed to save agent: {e}"))?;
    let _ = app.emit("abc:peer-updated", format!("agent:{}", cfg.name));
    Ok(cfg)
}

#[tauri::command]
pub async fn delete_agent(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
) -> Result<bool, String> {
    let removed = remove_agent(&state.data_dir, name.trim())?;
    let _ = app.emit("abc:peer-updated", format!("agent:{name}"));
    Ok(removed)
}

#[tauri::command]
pub async fn update_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    relay_url: String,
    display_name: Option<String>,
) -> Result<MyIdInfo, String> {
    let clean_relay = relay_url.trim().to_string();
    if !clean_relay.is_empty()
        && !clean_relay.starts_with("https://")
        && !clean_relay.starts_with("http://")
    {
        return Err("Relay URL must start with https:// or http://".into());
    }

    let relay_changed = {
        let mut guard = state.session.lock().await;
        let changed = guard.settings.relay_url != clean_relay;
        guard.settings = DesktopSettings {
            relay_url: clean_relay,
        };
        save_settings(&state.data_dir, &guard.settings)?;

        if let Some(new_name) = display_name {
            let trimmed = new_name.trim().to_string();
            if !trimmed.is_empty() {
                if let Some(ref mut id) = guard.identity {
                    if id.display_name != trimmed {
                        id.display_name = trimmed;
                        // Only re-save automatically if using local keyfile; passphrase-protected
                        // profiles are re-saved via change_passphrase so we don't store passphrases.
                        if !identity_needs_passphrase(&state.data_dir) {
                            id.save(&state.data_dir, None)
                                .map_err(|e| format!("Failed to update profile name: {e}"))?;
                        }
                    }
                }
            }
        }
        changed
    };

    if relay_changed {
        let _ = state.start_network(app).await;
    }

    get_my_id(state).await
}

#[tauri::command]
pub async fn change_passphrase(
    state: State<'_, AppState>,
    current_passphrase: Option<String>,
    new_passphrase: Option<String>,
) -> Result<bool, String> {
    let needs_current = identity_needs_passphrase(&state.data_dir);
    let current_clean = current_passphrase.filter(|p| !p.is_empty());

    // Verify current passphrase if the profile is currently protected
    if needs_current {
        Identity::load(&state.data_dir, current_clean.as_deref())
            .map_err(|_| "Current passphrase is incorrect.".to_string())?;
    }

    let new_clean = new_passphrase
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty());

    let id = {
        let guard = state.session.lock().await;
        guard
            .identity
            .clone()
            .ok_or_else(|| "Profile is locked.".to_string())?
    };

    id.save(&state.data_dir, new_clean.as_deref())
        .map_err(|e| format!("Failed to update chat lock: {e}"))?;

    Ok(new_clean.is_some())
}
