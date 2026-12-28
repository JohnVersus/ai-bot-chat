import React, { useState } from "react";
import { api } from "../api";
import { CloseIcon } from "./Icons";

interface AddModalProps {
  initialTab?: "contact" | "agent";
  onClose: () => void;
  onAdded: (roomId: string) => void;
}

export const AddModal: React.FC<AddModalProps> = ({
  initialTab = "contact",
  onClose,
  onAdded,
}) => {
  const [tab, setTab] = useState<"contact" | "agent">(initialTab);
  const [ticket, setTicket] = useState("");
  const [agentName, setAgentName] = useState("");
  const [disclosure, setDisclosure] = useState("Local-Only");
  const [kind, setKind] = useState<"command" | "webhook">("command");
  const [target, setTarget] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setBusy(true);
    try {
      if (tab === "contact") {
        const conv = await api.addContact(ticket.trim());
        onAdded(conv.room_id);
      } else {
        const cfg = await api.saveAgent({
          name: agentName.trim(),
          disclosure: disclosure.trim(),
          kind,
          target: target.trim(),
        });
        onAdded(`agent-${cfg.name}`);
      }
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-card" onClick={(e) => e.stopPropagation()}>
        <div className="modal-header">
          <h2>New conversation</h2>
          <button className="icon-btn" onClick={onClose} aria-label="Close">
            <CloseIcon />
          </button>
        </div>
        <form className="modal-body" onSubmit={handleSubmit}>
          <div className="tabs">
            <button
              type="button"
              className={`tab-btn ${tab === "contact" ? "active" : ""}`}
              onClick={() => {
                setTab("contact");
                setError(null);
              }}
            >
              Add contact
            </button>
            <button
              type="button"
              className={`tab-btn ${tab === "agent" ? "active" : ""}`}
              onClick={() => {
                setTab("agent");
                setError(null);
              }}
            >
              Add agent
            </button>
          </div>

          {tab === "contact" ? (
            <div className="field">
              <label className="field-label" htmlFor="add-ticket">
                Peer share ticket
              </label>
              <textarea
                id="add-ticket"
                className="textarea input-mono"
                rows={4}
                autoFocus
                placeholder="abc1:..."
                value={ticket}
                onChange={(e) => setTicket(e.target.value)}
              />
              <span className="field-hint">
                Paste a ticket from another AI Bot Chat desktop app or the <code>abc</code> CLI.
              </span>
            </div>
          ) : (
            <>
              <div className="field">
                <label className="field-label" htmlFor="add-agent-name">
                  Agent name
                </label>
                <input
                  id="add-agent-name"
                  className="input"
                  autoFocus
                  placeholder="e.g. echo-bot"
                  value={agentName}
                  onChange={(e) => setAgentName(e.target.value)}
                />
              </div>
              <div className="field">
                <label className="field-label" htmlFor="add-agent-disc">
                  Disclosure badge
                </label>
                <input
                  id="add-agent-disc"
                  className="input"
                  placeholder="Local-Only, Cloud LLM (Grok), External Webhook"
                  value={disclosure}
                  onChange={(e) => setDisclosure(e.target.value)}
                />
              </div>
              <div className="tabs">
                <button
                  type="button"
                  className={`tab-btn ${kind === "command" ? "active" : ""}`}
                  onClick={() => setKind("command")}
                >
                  Local command
                </button>
                <button
                  type="button"
                  className={`tab-btn ${kind === "webhook" ? "active" : ""}`}
                  onClick={() => setKind("webhook")}
                >
                  HTTP webhook
                </button>
              </div>
              <div className="field">
                <label className="field-label" htmlFor="add-agent-target">
                  {kind === "command" ? "Command (stdin → stdout)" : "Webhook URL"}
                </label>
                <input
                  id="add-agent-target"
                  className="input input-mono"
                  placeholder={
                    kind === "command"
                      ? "sh -c 'cat | sed s/^/echo:\ /'"
                      : "https://example.com/webhook"
                  }
                  value={target}
                  onChange={(e) => setTarget(e.target.value)}
                />
              </div>
            </>
          )}

          {error && <div className="error-banner">{error}</div>}
          <div style={{ display: "flex", justifyContent: "flex-end", gap: 8 }}>
            <button type="button" className="btn btn-ghost" onClick={onClose}>
              Cancel
            </button>
            <button type="submit" className="btn btn-primary" disabled={busy}>
              {busy ? "Saving…" : tab === "contact" ? "Add contact" : "Save agent"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
};
