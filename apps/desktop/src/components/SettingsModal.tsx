import React, { useEffect, useState } from "react";
import { api } from "../api";
import type { AgentConfig, MyIdInfo } from "../types";
import { CheckIcon, CloseIcon, CopyIcon, LockIcon, SparkIcon, TrashIcon } from "./Icons";

interface SettingsModalProps {
  onClose: () => void;
  onLocked: () => void;
  onUpdated: () => void;
}

type SettingsTab = "profile" | "network" | "security" | "agents";

export const SettingsModal: React.FC<SettingsModalProps> = ({
  onClose,
  onLocked,
  onUpdated,
}) => {
  const [tab, setTab] = useState<SettingsTab>("profile");
  const [myId, setMyId] = useState<MyIdInfo | null>(null);
  const [agents, setAgents] = useState<AgentConfig[]>([]);
  const [displayName, setDisplayName] = useState("");
  const [relayUrl, setRelayUrl] = useState("");
  const [copied, setCopied] = useState(false);

  // Security tab
  const [currentPass, setCurrentPass] = useState("");
  const [newPass, setNewPass] = useState("");
  const [confirmPass, setConfirmPass] = useState("");

  // New agent quick form
  const [agentName, setAgentName] = useState("");
  const [agentDisc, setAgentDisc] = useState("Local-Only");
  const [agentKind, setAgentKind] = useState<"command" | "webhook">("command");
  const [agentTarget, setAgentTarget] = useState("");

  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const loadAll = async () => {
    try {
      const [idInfo, agentList] = await Promise.all([
        api.getMyId(),
        api.listAgents(),
      ]);
      setMyId(idInfo);
      setDisplayName(idInfo.display_name);
      setRelayUrl(idInfo.relay_url);
      setAgents(agentList);
    } catch (err) {
      setError(String(err));
    }
  };

  useEffect(() => {
    loadAll();
  }, []);

  const handleCopy = async () => {
    if (!myId) return;
    try {
      await navigator.clipboard.writeText(myId.ticket);
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    } catch {
      setError("Could not copy automatically. Select the ticket and press Cmd/Ctrl+C.");
    }
  };

  const handleSaveSettings = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setNotice(null);
    setBusy(true);
    try {
      const updated = await api.updateSettings({
        relayUrl,
        displayName,
      });
      setMyId(updated);
      setNotice("Settings saved.");
      onUpdated();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleUpdatePassphrase = async (remove: boolean) => {
    setError(null);
    setNotice(null);
    if (!remove) {
      if (newPass.length < 4) {
        setError("New passphrase should be at least 4 characters.");
        return;
      }
      if (newPass !== confirmPass) {
        setError("New passphrases do not match.");
        return;
      }
    }
    setBusy(true);
    try {
      const hasPass = await api.changePassphrase({
        currentPassphrase: currentPass || null,
        newPassphrase: remove ? null : newPass,
      });
      setCurrentPass("");
      setNewPass("");
      setConfirmPass("");
      setNotice(hasPass ? "Chat lock passphrase enabled." : "Chat lock passphrase removed.");
      await loadAll();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleLockNow = async () => {
    await api.lockProfile();
    onLocked();
  };

  const handleAddAgent = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setNotice(null);
    setBusy(true);
    try {
      await api.saveAgent({
        name: agentName,
        disclosure: agentDisc,
        kind: agentKind,
        target: agentTarget,
      });
      setAgentName("");
      setAgentTarget("");
      setNotice("Agent saved.");
      await loadAll();
      onUpdated();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleDeleteAgent = async (name: string) => {
    setError(null);
    try {
      await api.deleteAgent(name);
      await loadAll();
      onUpdated();
    } catch (err) {
      setError(String(err));
    }
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-card" style={{ maxWidth: 560 }} onClick={(e) => e.stopPropagation()}>
        <div className="modal-header">
          <h2>Settings</h2>
          <button className="icon-btn" onClick={onClose} aria-label="Close settings">
            <CloseIcon />
          </button>
        </div>
        <div className="modal-body">
          <div className="tabs">
            {(["profile", "network", "security", "agents"] as SettingsTab[]).map((t) => (
              <button
                key={t}
                className={`tab-btn ${tab === t ? "active" : ""}`}
                onClick={() => {
                  setTab(t);
                  setError(null);
                  setNotice(null);
                }}
              >
                {t === "profile"
                  ? "Profile & ID"
                  : t === "network"
                  ? "Relay"
                  : t === "security"
                  ? "Lock"
                  : "Agents"}
              </button>
            ))}
          </div>

          {error && <div className="error-banner">{error}</div>}
          {notice && <div className="success-banner">{notice}</div>}

          {tab === "profile" && myId && (
            <form onSubmit={handleSaveSettings} style={{ display: "flex", flexDirection: "column", gap: 16 }}>
              <div className="qr-card">
                <div
                  className="qr-svg"
                  style={{ width: 156, height: 156 }}
                  dangerouslySetInnerHTML={{ __html: myId.qr_svg }}
                />
                <div className="ticket-row">
                  <div className="ticket-box" title={myId.ticket}>
                    {myId.ticket}
                  </div>
                  <button type="button" className="btn btn-secondary" onClick={handleCopy}>
                    {copied ? <CheckIcon /> : <CopyIcon />}
                    {copied ? "Copied" : "Copy"}
                  </button>
                </div>
              </div>
              <div className="field">
                <label className="field-label" htmlFor="set-name">Display name</label>
                <input
                  id="set-name"
                  className="input"
                  value={displayName}
                  onChange={(e) => setDisplayName(e.target.value)}
                />
              </div>
              <div className="field">
                <span className="field-label">Endpoint ID</span>
                <div className="ticket-box">{myId.endpoint_id}</div>
              </div>
              <div style={{ display: "flex", justifyContent: "flex-end" }}>
                <button className="btn btn-primary" type="submit" disabled={busy}>
                  {busy ? "Saving…" : "Save profile"}
                </button>
              </div>
            </form>
          )}

          {tab === "network" && myId && (
            <form onSubmit={handleSaveSettings} style={{ display: "flex", flexDirection: "column", gap: 16 }}>
              <div className="field">
                <label className="field-label" htmlFor="set-relay">Relay URL</label>
                <input
                  id="set-relay"
                  className="input input-mono"
                  value={relayUrl}
                  onChange={(e) => setRelayUrl(e.target.value)}
                  placeholder="https://relay.144.24.142.127.sslip.io"
                />
                <span className="field-hint">
                  The relay only helps peers find each other and forward encrypted packets when
                  direct hole-punching is blocked. It can never read your messages.
                </span>
              </div>
              <div className="sidebar-status">
                <span className={`status-dot ${myId.online ? "online" : "offline"}`} />
                <span>{myId.online ? "Connected to relay" : "Connecting or offline"}</span>
              </div>
              <div style={{ display: "flex", justifyContent: "flex-end" }}>
                <button className="btn btn-primary" type="submit" disabled={busy}>
                  {busy ? "Reconnecting…" : "Save & reconnect"}
                </button>
              </div>
            </form>
          )}

          {tab === "security" && myId && (
            <div style={{ display: "flex", flexDirection: "column", gap: 16 }}>
              <div className="feature-item" style={{ justifyContent: "space-between", alignItems: "center" }}>
                <div>
                  <p className="feature-title">
                    {myId.has_passphrase ? "Chat lock is on" : "Chat lock is off"}
                  </p>
                  <p className="feature-desc">
                    {myId.has_passphrase
                      ? "Your identity and message key are protected with Argon2id."
                      : "Your identity is encrypted with a local 0600 keyfile."}
                  </p>
                </div>
                {myId.has_passphrase && (
                  <button className="btn btn-secondary" onClick={handleLockNow}>
                    <LockIcon size={14} /> Lock now
                  </button>
                )}
              </div>

              {myId.has_passphrase && (
                <div className="field">
                  <label className="field-label" htmlFor="sec-cur">Current passphrase</label>
                  <input
                    id="sec-cur"
                    type="password"
                    className="input"
                    value={currentPass}
                    onChange={(e) => setCurrentPass(e.target.value)}
                  />
                </div>
              )}

              <div className="field">
                <label className="field-label" htmlFor="sec-new">New passphrase</label>
                <input
                  id="sec-new"
                  type="password"
                  className="input"
                  value={newPass}
                  onChange={(e) => setNewPass(e.target.value)}
                />
              </div>
              <div className="field">
                <label className="field-label" htmlFor="sec-conf">Confirm new passphrase</label>
                <input
                  id="sec-conf"
                  type="password"
                  className="input"
                  value={confirmPass}
                  onChange={(e) => setConfirmPass(e.target.value)}
                />
              </div>

              <div style={{ display: "flex", justifyContent: "space-between", gap: 8 }}>
                {myId.has_passphrase ? (
                  <button
                    className="btn btn-danger"
                    disabled={busy}
                    onClick={() => handleUpdatePassphrase(true)}
                  >
                    Remove passphrase
                  </button>
                ) : (
                  <span />
                )}
                <button
                  className="btn btn-primary"
                  disabled={busy}
                  onClick={() => handleUpdatePassphrase(false)}
                >
                  {myId.has_passphrase ? "Change passphrase" : "Enable chat lock"}
                </button>
              </div>
            </div>
          )}

          {tab === "agents" && (
            <div style={{ display: "flex", flexDirection: "column", gap: 16 }}>
              {agents.length === 0 ? (
                <p className="field-hint" style={{ margin: 0 }}>
                  No local agents configured yet. Add a local command or HTTP webhook agent below.
                </p>
              ) : (
                <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
                  {agents.map((a) => (
                    <div key={a.name} className="agent-row">
                      <div className="agent-row-meta">
                        <div className="agent-row-top">
                          <strong style={{ fontSize: 14 }}>{a.name}</strong>
                          <span className="agent-badge">
                            <SparkIcon size={11} /> Agent · {a.disclosure}
                          </span>
                        </div>
                        <span className="agent-row-target">
                          {a.backend.kind === "command"
                            ? `Command: ${a.backend.command}`
                            : `Webhook: ${a.backend.url}`}
                        </span>
                      </div>
                      <button
                        className="icon-btn"
                        title="Delete agent"
                        onClick={() => handleDeleteAgent(a.name)}
                      >
                        <TrashIcon />
                      </button>
                    </div>
                  ))}
                </div>
              )}

              <form onSubmit={handleAddAgent} style={{ display: "flex", flexDirection: "column", gap: 10, paddingTop: 12, borderTop: "1px solid var(--abc-border)" }}>
                <span className="field-label">Add or update agent</span>
                <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 8 }}>
                  <input
                    className="input"
                    placeholder="Agent name"
                    value={agentName}
                    onChange={(e) => setAgentName(e.target.value)}
                  />
                  <input
                    className="input"
                    placeholder="Disclosure (e.g. Local-Only)"
                    value={agentDisc}
                    onChange={(e) => setAgentDisc(e.target.value)}
                  />
                </div>
                <div className="tabs">
                  <button
                    type="button"
                    className={`tab-btn ${agentKind === "command" ? "active" : ""}`}
                    onClick={() => setAgentKind("command")}
                  >
                    Local command
                  </button>
                  <button
                    type="button"
                    className={`tab-btn ${agentKind === "webhook" ? "active" : ""}`}
                    onClick={() => setAgentKind("webhook")}
                  >
                    HTTP webhook
                  </button>
                </div>
                <input
                  className="input input-mono"
                  placeholder={agentKind === "command" ? "Shell command" : "https://..."}
                  value={agentTarget}
                  onChange={(e) => setAgentTarget(e.target.value)}
                />
                <div style={{ display: "flex", justifyContent: "flex-end" }}>
                  <button className="btn btn-primary" type="submit" disabled={busy}>
                    Save agent
                  </button>
                </div>
              </form>
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
