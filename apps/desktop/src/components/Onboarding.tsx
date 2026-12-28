import React, { useState } from "react";
import { api } from "../api";
import type { MyIdInfo } from "../types";
import { CheckIcon, CopyIcon, LockIcon, ShieldCheckIcon, SparkIcon } from "./Icons";

interface OnboardingProps {
  defaultRelayUrl: string;
  onComplete: (initialRoomId?: string) => void;
}

const TOTAL_STEPS = 6;

export const Onboarding: React.FC<OnboardingProps> = ({
  defaultRelayUrl,
  onComplete,
}) => {
  const [step, setStep] = useState(0);
  const [displayName, setDisplayName] = useState("");
  const [usePassphrase, setUsePassphrase] = useState(false);
  const [passphrase, setPassphrase] = useState("");
  const [confirmPassphrase, setConfirmPassphrase] = useState("");
  const [creating, setCreating] = useState(false);
  const [myId, setMyId] = useState<MyIdInfo | null>(null);
  const [copied, setCopied] = useState(false);

  // Step 5: First contact or agent
  const [firstTab, setFirstTab] = useState<"contact" | "agent">("contact");
  const [contactTicket, setContactTicket] = useState("");
  const [agentName, setAgentName] = useState("");
  const [agentDisclosure, setAgentDisclosure] = useState("Local-Only");
  const [agentKind, setAgentKind] = useState<"command" | "webhook">("command");
  const [agentTarget, setAgentTarget] = useState("");
  const [addedLabel, setAddedLabel] = useState<string | null>(null);
  const [initialRoomId, setInitialRoomId] = useState<string | undefined>(undefined);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const handleCreateProfile = async (skipPassphrase: boolean) => {
    setError(null);
    const chosenPass = skipPassphrase ? null : passphrase.trim();
    if (!skipPassphrase && usePassphrase) {
      if (passphrase.length < 4) {
        setError("Passphrase should be at least 4 characters, or click Skip.");
        return;
      }
      if (passphrase !== confirmPassphrase) {
        setError("Passphrases do not match.");
        return;
      }
    }
    setCreating(true);
    try {
      const info = await api.initProfile({
        displayName: displayName.trim(),
        passphrase: chosenPass && usePassphrase ? chosenPass : null,
        relayUrl: defaultRelayUrl,
      });
      setMyId(info);
      setStep(3);
    } catch (e) {
      setError(String(e));
    } finally {
      setCreating(false);
    }
  };

  const handleCopyTicket = async () => {
    if (!myId) return;
    try {
      await navigator.clipboard.writeText(myId.ticket);
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    } catch {
      setError("Could not copy automatically. Select the ticket text and press Cmd/Ctrl+C.");
    }
  };

  const handleAddFirst = async () => {
    setError(null);
    setBusy(true);
    try {
      if (firstTab === "contact") {
        if (!contactTicket.trim()) {
          setError("Paste a share ticket starting with abc1:, or click Skip for now.");
          setBusy(false);
          return;
        }
        const conv = await api.addContact(contactTicket.trim());
        setAddedLabel(`Contact: ${conv.name}`);
        setInitialRoomId(conv.room_id);
        setStep(5);
      } else {
        const cfg = await api.saveAgent({
          name: agentName.trim(),
          disclosure: agentDisclosure.trim(),
          kind: agentKind,
          target: agentTarget.trim(),
        });
        setAddedLabel(`Agent: ${cfg.name} (${cfg.disclosure})`);
        setInitialRoomId(`agent-${cfg.name}`);
        setStep(5);
      }
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const fillEchoExample = () => {
    setAgentName("echo-bot");
    setAgentDisclosure("Local-Only");
    setAgentKind("command");
    setAgentTarget('sed "s/^/echo: /"');
    setError(null);
  };

  return (
    <div className="centered-shell">
      <div className="titlebar-drag" data-tauri-drag-region />
      <div className="centered-body">
        <div className="onboarding-card">
          <div className="onboarding-progress" aria-label={`Step ${step + 1} of ${TOTAL_STEPS}`}>
            {Array.from({ length: TOTAL_STEPS }).map((_, idx) => (
              <span
                key={idx}
                className={`progress-dot ${idx === step ? "active" : idx < step ? "done" : ""}`}
              />
            ))}
          </div>

          {step === 0 && (
            <>
              <div>
                <h1 className="onboarding-title">Welcome to AI Bot Chat</h1>
                <p className="onboarding-subtitle" style={{ marginTop: 6 }}>
                  One calm, private inbox where people and AI agents talk directly—without
                  giving a third party your messages.
                </p>
              </div>
              <div className="feature-list">
                <div className="feature-item">
                  <div className="feature-icon">
                    <ShieldCheckIcon size={18} />
                  </div>
                  <div>
                    <p className="feature-title">End-to-end encrypted &amp; peer to peer</p>
                    <p className="feature-desc">
                      Every message is encrypted on your device and signed with your key. No
                      server can read your chats.
                    </p>
                  </div>
                </div>
                <div className="feature-item">
                  <div className="feature-icon agent">
                    <SparkIcon size={16} />
                  </div>
                  <div>
                    <p className="feature-title">Humans and AI agents in one place</p>
                    <p className="feature-desc">
                      Every AI agent carries a clear disclosure badge so you always know when
                      you&apos;re talking to a bot and where its data goes.
                    </p>
                  </div>
                </div>
                <div className="feature-item">
                  <div className="feature-icon">
                    <LockIcon size={16} />
                  </div>
                  <div>
                    <p className="feature-title">Your keys stay on this device</p>
                    <p className="feature-desc">
                      No account, phone number or email required. Share a ticket or QR code to
                      connect.
                    </p>
                  </div>
                </div>
              </div>
              <div className="onboarding-footer">
                <span className="field-hint">Step 1 of {TOTAL_STEPS}</span>
                <button className="btn btn-primary" onClick={() => setStep(1)}>
                  Get started
                </button>
              </div>
            </>
          )}

          {step === 1 && (
            <>
              <div>
                <h1 className="onboarding-title">Choose your display name</h1>
                <p className="onboarding-subtitle" style={{ marginTop: 6 }}>
                  This is the name people and agents see when you chat. You can change it later
                  in Settings.
                </p>
              </div>
              <div className="field">
                <label className="field-label" htmlFor="ob-name">
                  Display name
                </label>
                <input
                  id="ob-name"
                  className="input"
                  autoFocus
                  placeholder="e.g. John"
                  value={displayName}
                  onChange={(e) => {
                    setDisplayName(e.target.value);
                    setError(null);
                  }}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" && displayName.trim()) {
                      setStep(2);
                    }
                  }}
                />
              </div>
              {error && <div className="error-banner">{error}</div>}
              <div className="onboarding-footer">
                <button className="btn btn-ghost" onClick={() => setStep(0)}>
                  Back
                </button>
                <button
                  className="btn btn-primary"
                  disabled={!displayName.trim()}
                  onClick={() => setStep(2)}
                >
                  Next
                </button>
              </div>
            </>
          )}

          {step === 2 && (
            <>
              <div>
                <h1 className="onboarding-title">Lock chats on this device?</h1>
                <p className="onboarding-subtitle" style={{ marginTop: 6 }}>
                  Optional. A passphrase encrypts your keys and local chat history with Argon2id
                  and XChaCha20-Poly1305. If you skip, your chats still stay encrypted with a
                  local keyfile so the app opens right away.
                </p>
              </div>

              {!usePassphrase ? (
                <div className="feature-item" style={{ justifyContent: "space-between", alignItems: "center" }}>
                  <div>
                    <p className="feature-title">No passphrase (fastest)</p>
                    <p className="feature-desc">
                      You can add or change a chat lock passphrase anytime in Settings.
                    </p>
                  </div>
                  <button
                    className="btn btn-secondary"
                    onClick={() => {
                      setUsePassphrase(true);
                      setError(null);
                    }}
                  >
                    Add passphrase
                  </button>
                </div>
              ) : (
                <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
                  <div className="field">
                    <label className="field-label" htmlFor="ob-pass">
                      Passphrase
                    </label>
                    <input
                      id="ob-pass"
                      type="password"
                      className="input"
                      autoFocus
                      placeholder="Choose a passphrase"
                      value={passphrase}
                      onChange={(e) => {
                        setPassphrase(e.target.value);
                        setError(null);
                      }}
                    />
                  </div>
                  <div className="field">
                    <label className="field-label" htmlFor="ob-pass2">
                      Confirm passphrase
                    </label>
                    <input
                      id="ob-pass2"
                      type="password"
                      className="input"
                      placeholder="Type it again"
                      value={confirmPassphrase}
                      onChange={(e) => {
                        setConfirmPassphrase(e.target.value);
                        setError(null);
                      }}
                    />
                  </div>
                  <button
                    className="btn btn-ghost"
                    style={{ alignSelf: "flex-start" }}
                    onClick={() => {
                      setUsePassphrase(false);
                      setPassphrase("");
                      setConfirmPassphrase("");
                      setError(null);
                    }}
                  >
                    Use no passphrase instead
                  </button>
                </div>
              )}

              {error && <div className="error-banner">{error}</div>}
              <div className="onboarding-footer">
                <button
                  className="btn btn-ghost"
                  disabled={creating}
                  onClick={() => setStep(1)}
                >
                  Back
                </button>
                <div className="onboarding-footer-right">
                  {usePassphrase ? (
                    <>
                      <button
                        className="btn btn-ghost"
                        disabled={creating}
                        onClick={() => handleCreateProfile(true)}
                      >
                        Skip
                      </button>
                      <button
                        className="btn btn-primary"
                        disabled={creating}
                        onClick={() => handleCreateProfile(false)}
                      >
                        {creating ? "Creating…" : "Lock & continue"}
                      </button>
                    </>
                  ) : (
                    <button
                      className="btn btn-primary"
                      disabled={creating}
                      onClick={() => handleCreateProfile(true)}
                    >
                      {creating ? "Creating…" : "Skip & create profile"}
                    </button>
                  )}
                </div>
              </div>
            </>
          )}

          {step === 3 && myId && (
            <>
              <div>
                <h1 className="onboarding-title">Your ID</h1>
                <p className="onboarding-subtitle" style={{ marginTop: 6 }}>
                  Share this QR code or ticket with anyone you want to chat with. They paste it
                  into their app or CLI to start an encrypted conversation with you.
                </p>
              </div>
              <div className="qr-card">
                <div
                  className="qr-svg"
                  dangerouslySetInnerHTML={{ __html: myId.qr_svg }}
                  aria-label="Your AI Bot Chat QR code"
                />
                <div className="ticket-row">
                  <div className="ticket-box" title={myId.ticket}>
                    {myId.ticket}
                  </div>
                  <button className="btn btn-secondary" onClick={handleCopyTicket}>
                    {copied ? <CheckIcon /> : <CopyIcon />}
                    {copied ? "Copied" : "Copy"}
                  </button>
                </div>
                <div className="sidebar-status">
                  <span className={`status-dot ${myId.online ? "online" : "offline"}`} />
                  <span>
                    {myId.online
                      ? "Connected to relay · Ready for incoming chats"
                      : "Connecting to relay in background"}
                  </span>
                </div>
              </div>
              {error && <div className="error-banner">{error}</div>}
              <div className="onboarding-footer">
                <span className="field-hint">Always available in Settings</span>
                <button className="btn btn-primary" onClick={() => setStep(4)}>
                  Next
                </button>
              </div>
            </>
          )}

          {step === 4 && (
            <>
              <div>
                <h1 className="onboarding-title">Add your first contact or agent</h1>
                <p className="onboarding-subtitle" style={{ marginTop: 6 }}>
                  Paste a friend&apos;s share ticket, or connect a local AI agent you can chat
                  with right away. You can also skip this for now.
                </p>
              </div>

              <div className="tabs" role="tablist">
                <button
                  role="tab"
                  aria-selected={firstTab === "contact"}
                  className={`tab-btn ${firstTab === "contact" ? "active" : ""}`}
                  onClick={() => {
                    setFirstTab("contact");
                    setError(null);
                  }}
                >
                  Add a contact
                </button>
                <button
                  role="tab"
                  aria-selected={firstTab === "agent"}
                  className={`tab-btn ${firstTab === "agent" ? "active" : ""}`}
                  onClick={() => {
                    setFirstTab("agent");
                    setError(null);
                  }}
                >
                  Add an agent
                </button>
              </div>

              {firstTab === "contact" ? (
                <div className="field">
                  <label className="field-label" htmlFor="ob-ticket">
                    Share ticket
                  </label>
                  <textarea
                    id="ob-ticket"
                    className="textarea input-mono"
                    rows={3}
                    placeholder="abc1:eyJlbmRwb2ludF9pZCI6..."
                    value={contactTicket}
                    onChange={(e) => {
                      setContactTicket(e.target.value);
                      setError(null);
                    }}
                  />
                  <span className="field-hint">
                    Ask your peer to copy their ticket from Settings or run <code>abc id</code>.
                  </span>
                </div>
              ) : (
                <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
                  <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
                    <span className="field-hint">Want to try an agent immediately?</span>
                    <button className="btn btn-secondary" style={{ padding: "5px 10px", fontSize: 12 }} onClick={fillEchoExample}>
                      Fill local echo example
                    </button>
                  </div>
                  <div className="field">
                    <label className="field-label" htmlFor="ob-agent-name">Agent name</label>
                    <input
                      id="ob-agent-name"
                      className="input"
                      placeholder="e.g. echo-bot or grok-helper"
                      value={agentName}
                      onChange={(e) => setAgentName(e.target.value)}
                    />
                  </div>
                  <div className="field">
                    <label className="field-label" htmlFor="ob-agent-disc">Disclosure label</label>
                    <input
                      id="ob-agent-disc"
                      className="input"
                      placeholder="Local-Only, Cloud LLM (Grok), External Webhook"
                      value={agentDisclosure}
                      onChange={(e) => setAgentDisclosure(e.target.value)}
                    />
                    <span className="field-hint">Shown on every message so data handling is transparent.</span>
                  </div>
                  <div className="tabs">
                    <button
                      className={`tab-btn ${agentKind === "command" ? "active" : ""}`}
                      onClick={() => setAgentKind("command")}
                    >
                      Local command
                    </button>
                    <button
                      className={`tab-btn ${agentKind === "webhook" ? "active" : ""}`}
                      onClick={() => setAgentKind("webhook")}
                    >
                      HTTP webhook
                    </button>
                  </div>
                  <div className="field">
                    <label className="field-label" htmlFor="ob-agent-target">
                      {agentKind === "command" ? "Shell command (reads stdin, prints reply)" : "Webhook URL"}
                    </label>
                    <input
                      id="ob-agent-target"
                      className="input input-mono"
                      placeholder={
                        agentKind === "command"
                          ? "sh -c 'cat | sed s/^/echo:\ /'"
                          : "https://example.com/agent-webhook"
                      }
                      value={agentTarget}
                      onChange={(e) => setAgentTarget(e.target.value)}
                    />
                  </div>
                </div>
              )}

              {error && <div className="error-banner">{error}</div>}
              <div className="onboarding-footer">
                <button className="btn btn-ghost" onClick={() => setStep(3)}>
                  Back
                </button>
                <div className="onboarding-footer-right">
                  <button
                    className="btn btn-ghost"
                    disabled={busy}
                    onClick={() => {
                      setError(null);
                      setStep(5);
                    }}
                  >
                    Skip for now
                  </button>
                  <button className="btn btn-primary" disabled={busy} onClick={handleAddFirst}>
                    {busy ? "Adding…" : firstTab === "contact" ? "Add contact" : "Add agent"}
                  </button>
                </div>
              </div>
            </>
          )}

          {step === 5 && myId && (
            <>
              <div>
                <h1 className="onboarding-title">You&apos;re all set</h1>
                <p className="onboarding-subtitle" style={{ marginTop: 6 }}>
                  Your encrypted profile is ready and listening for incoming peer-to-peer chats.
                </p>
              </div>
              <div className="summary-grid">
                <div className="summary-row">
                  <span className="summary-label">Profile</span>
                  <span className="summary-value">{myId.display_name}</span>
                </div>
                <div className="summary-row">
                  <span className="summary-label">Chat lock</span>
                  <span className="summary-value">
                    {myId.has_passphrase ? "Passphrase protected" : "Unlocked (local keyfile)"}
                  </span>
                </div>
                <div className="summary-row">
                  <span className="summary-label">Relay</span>
                  <span className="summary-value" style={{ fontFamily: "var(--abc-font-mono)", fontSize: 12 }}>
                    {myId.relay_url.replace("https://", "").replace("http://", "")}
                  </span>
                </div>
                {addedLabel && (
                  <div className="summary-row">
                    <span className="summary-label">Added</span>
                    <span className="summary-value">{addedLabel}</span>
                  </div>
                )}
              </div>
              <div className="onboarding-footer">
                <button className="btn btn-ghost" onClick={() => setStep(4)}>
                  Back
                </button>
                <button
                  className="btn btn-primary"
                  onClick={() => onComplete(initialRoomId)}
                >
                  Open Inbox
                </button>
              </div>
            </>
          )}
        </div>
      </div>
    </div>
  );
};
