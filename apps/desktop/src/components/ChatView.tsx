import React, { useEffect, useRef, useState } from "react";
import { api } from "../api";
import type { ConversationSummary, StoredMessage } from "../types";
import { LockIcon, SendIcon, ShieldCheckIcon, SparkIcon } from "./Icons";

interface ChatViewProps {
  conversation: ConversationSummary;
  myEndpointId: string;
  messages: StoredMessage[];
  agentError: string | null;
  onClearError: () => void;
  onSent: (msg: StoredMessage) => void;
}

function formatTime(ms: number): string {
  return new Date(ms).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
}

function formatDay(ms: number): string {
  const d = new Date(ms);
  const now = new Date();
  const sameDay = (a: Date, b: Date) =>
    a.getFullYear() === b.getFullYear() &&
    a.getMonth() === b.getMonth() &&
    a.getDate() === b.getDate();

  if (sameDay(d, now)) return "Today";
  const yesterday = new Date(now);
  yesterday.setDate(now.getDate() - 1);
  if (sameDay(d, yesterday)) return "Yesterday";
  return d.toLocaleDateString([], { month: "short", day: "numeric", year: "numeric" });
}

export function getInitials(name: string): string {
  const parts = name.trim().split(/\s+/);
  if (parts.length >= 2) return (parts[0][0] + parts[1][0]).toUpperCase();
  return name.slice(0, 2).toUpperCase() || "?";
}

export const ChatView: React.FC<ChatViewProps> = ({
  conversation,
  myEndpointId,
  messages,
  agentError,
  onClearError,
  onSent,
}) => {
  const [draft, setDraft] = useState("");
  const [sending, setSending] = useState(false);
  const [sendError, setSendError] = useState<string | null>(null);
  const bottomRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    setSendError(null);
  }, [conversation.room_id]);

  useEffect(() => {
    bottomRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [messages.length, conversation.room_id]);

  const handleSend = async () => {
    const text = draft.trim();
    if (!text || sending) return;
    setSendError(null);
    onClearError();
    setSending(true);
    try {
      const sent = await api.sendMessage(conversation.room_id, text);
      setDraft("");
      onSent(sent);
    } catch (err) {
      setSendError(String(err));
    } finally {
      setSending(false);
    }
  };

  let lastDay = "";

  return (
    <div className="chat-pane">
      <header className="chat-header" data-tauri-drag-region>
        <div className="chat-header-left">
          <div className={`avatar ${conversation.is_agent ? "agent" : ""}`}>
            {conversation.is_agent ? <SparkIcon size={16} /> : getInitials(conversation.name)}
          </div>
          <div style={{ minWidth: 0 }}>
            <div className="chat-header-title-row">
              <h2 className="chat-header-name">{conversation.name}</h2>
              {conversation.is_agent && (
                <span className="agent-badge">
                  <SparkIcon size={11} />
                  Agent · {conversation.agent_disclosure || "Unspecified"}
                </span>
              )}
            </div>
            <div className="chat-header-meta">
              {conversation.kind === "peer" ? (
                <span className="verified-badge">
                  <ShieldCheckIcon size={13} />
                  End-to-end encrypted · Signed
                </span>
              ) : (
                <span className="muted-badge">
                  <LockIcon size={12} />
                  Encrypted locally · {conversation.backend_summary}
                </span>
              )}
            </div>
          </div>
        </div>
      </header>

      <div className="chat-messages">
        <div className="chat-thread">
          {messages.length === 0 ? (
            <div className="empty-pane" style={{ padding: "48px 16px" }}>
              <h2>Start chatting with {conversation.name}</h2>
              <p>
                {conversation.kind === "peer"
                  ? "Messages are encrypted end to end with XChaCha20-Poly1305 and signed with your Ed25519 key."
                  : `Messages you send here are passed to your local agent (${conversation.agent_disclosure || "Agent"}) and saved in your encrypted history.`}
              </p>
            </div>
          ) : (
            messages.map((m) => {
              const day = formatDay(m.timestamp_ms);
              const showDay = day !== lastDay;
              lastDay = day;
              const isMine = m.sender_id === myEndpointId;

              return (
                <React.Fragment key={m.msg_id}>
                  {showDay && (
                    <div className="day-divider">
                      <span>{day}</span>
                    </div>
                  )}
                  <div
                    className={`msg-row ${isMine ? "outgoing" : "incoming"} ${
                      m.is_agent ? "agent-msg" : ""
                    }`}
                  >
                    {!isMine && (
                      <div className="msg-sender-line">
                        <span>{m.sender_name}</span>
                        {m.is_agent && (
                          <span className="agent-badge" style={{ padding: "1px 6px", fontSize: 11 }}>
                            <SparkIcon size={10} />
                            Agent · {m.agent_disclosure || "AI"}
                          </span>
                        )}
                      </div>
                    )}
                    <div className="msg-bubble">{m.body}</div>
                    <span className="msg-time">{formatTime(m.timestamp_ms)}</span>
                  </div>
                </React.Fragment>
              );
            })
          )}
          <div ref={bottomRef} />
        </div>
      </div>

      <div className="composer-wrap">
        <div className="composer-inner">
          {(sendError || agentError) && (
            <div className="error-banner">{sendError || agentError}</div>
          )}
          <div className="composer-box">
            <textarea
              className="composer-input"
              rows={1}
              placeholder={`Message ${conversation.name}…`}
              value={draft}
              onChange={(e) => setDraft(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && !e.shiftKey) {
                  e.preventDefault();
                  handleSend();
                }
              }}
            />
            <button
              className="composer-send"
              disabled={!draft.trim() || sending}
              onClick={handleSend}
              aria-label="Send message"
            >
              <SendIcon size={15} />
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
