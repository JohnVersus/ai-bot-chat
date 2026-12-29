import React, { useCallback, useEffect, useState } from "react";
import { api } from "./api";
import { AddModal } from "./components/AddModal";
import { ChatView, getInitials } from "./components/ChatView";
import { PlusIcon, SettingsIcon, SparkIcon } from "./components/Icons";
import { Onboarding } from "./components/Onboarding";
import { SettingsModal, type SettingsTab } from "./components/SettingsModal";
import { UpdateBanner } from "./components/Updates";
import { checkOnLaunch } from "./updates";
import { UnlockScreen } from "./components/UnlockScreen";
import type { AppStatus, ConversationSummary, StoredMessage } from "./types";

function formatShortTime(ms: number | null): string {
  if (!ms) return "";
  const d = new Date(ms);
  const now = new Date();
  if (d.toDateString() === now.toDateString()) {
    return d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  }
  return d.toLocaleDateString([], { month: "short", day: "numeric" });
}

export const App: React.FC = () => {
  const [status, setStatus] = useState<AppStatus | null>(null);
  const [conversations, setConversations] = useState<ConversationSummary[]>([]);
  const [selectedRoomId, setSelectedRoomId] = useState<string | null>(null);
  const [messagesByRoom, setMessagesByRoom] = useState<Record<string, StoredMessage[]>>({});
  const [search, setSearch] = useState("");
  const [showAdd, setShowAdd] = useState<"contact" | "agent" | null>(null);
  const [showSettings, setShowSettings] = useState(false);
  const [settingsTab, setSettingsTab] = useState<SettingsTab>("profile");
  const [agentErrors, setAgentErrors] = useState<Record<string, string>>({});

  const refreshStatusAndConvs = useCallback(async (selectRoom?: string) => {
    const st = await api.getAppStatus();
    setStatus(st);
    if (st.initialized && !st.locked) {
      const list = await api.listConversations();
      setConversations(list);
      if (selectRoom) {
        setSelectedRoomId(selectRoom);
      } else {
        setSelectedRoomId((prev) => {
          if (prev && list.some((c) => c.room_id === prev)) return prev;
          return list[0]?.room_id ?? null;
        });
      }
    }
  }, []);

  useEffect(() => {
    refreshStatusAndConvs();
    // Poll briefly during startup in case auto-unlock is finishing
    const timer = setTimeout(() => {
      refreshStatusAndConvs();
    }, 600);
    return () => clearTimeout(timer);
  }, [refreshStatusAndConvs]);

  useEffect(() => {
    if (!selectedRoomId || !status?.initialized || status.locked) return;
    api
      .getMessages(selectedRoomId)
      .then((msgs) => {
        setMessagesByRoom((prev) => ({ ...prev, [selectedRoomId]: msgs }));
      })
      .catch(() => {});
  }, [selectedRoomId, status?.initialized, status?.locked]);

  useEffect(() => {
    const unlisteners: Promise<() => void>[] = [
      api.onMessage((msg) => {
        setMessagesByRoom((prev) => {
          const existing = prev[msg.room_id] ?? [];
          if (existing.some((m) => m.msg_id === msg.msg_id)) return prev;
          return { ...prev, [msg.room_id]: [...existing, msg] };
        });
        api.listConversations().then(setConversations).catch(() => {});
      }),
      api.onPeerUpdated(() => {
        api.listConversations().then(setConversations).catch(() => {});
      }),
      api.onStatusChanged((online) => {
        setStatus((prev) => (prev ? { ...prev, online } : prev));
      }),
      api.onAgentError((ev) => {
        setAgentErrors((prev) => ({
          ...prev,
          [ev.room_id]: `Agent "${ev.agent_name}" failed: ${ev.error}`,
        }));
      }),
    ];
    return () => {
      unlisteners.forEach((p) => p.then((fn) => fn()));
    };
  }, []);

  const readyForUpdates = !!status && status.initialized && !status.locked;
  useEffect(() => {
    if (readyForUpdates) checkOnLaunch();
  }, [readyForUpdates]);

  const openSettings = (tab: SettingsTab = "profile") => {
    setSettingsTab(tab);
    setShowSettings(true);
  };

  if (!status) {
    return (
      <div className="centered-shell">
        <div className="titlebar-drag" data-tauri-drag-region />
        <div className="centered-body">
          <span className="field-hint">Starting AI Bot Chat…</span>
        </div>
      </div>
    );
  }

  if (!status.initialized) {
    return (
      <Onboarding
        defaultRelayUrl={status.relay_url}
        onComplete={(roomId) => refreshStatusAndConvs(roomId)}
      />
    );
  }

  if (status.locked) {
    return <UnlockScreen onUnlocked={() => refreshStatusAndConvs()} />;
  }

  const filteredConvs = conversations.filter((c) =>
    c.name.toLowerCase().includes(search.trim().toLowerCase())
  );
  const selectedConv =
    conversations.find((c) => c.room_id === selectedRoomId) ?? null;

  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="sidebar-top" data-tauri-drag-region>
          <div className="sidebar-brand">
            <h1 className="sidebar-title">AI Bot Chat</h1>
            <div className="sidebar-status">
              <span className={`status-dot ${status.online ? "online" : "offline"}`} />
              <span>{status.display_name || "Online"}</span>
            </div>
          </div>
          <div className="sidebar-actions">
            <button
              className="icon-btn"
              title="New conversation or agent"
              onClick={() => setShowAdd("contact")}
              aria-label="New conversation"
            >
              <PlusIcon />
            </button>
            <button
              className="icon-btn"
              title="Settings"
              onClick={() => openSettings()}
              aria-label="Settings"
            >
              <SettingsIcon />
            </button>
          </div>
        </div>

        <div className="sidebar-search">
          <input
            className="input"
            placeholder="Filter conversations…"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
          />
        </div>

        <div className="conversation-list">
          {filteredConvs.length === 0 ? (
            <div className="sidebar-empty">
              <p style={{ margin: 0 }}>
                {conversations.length === 0
                  ? "No conversations yet. Add a contact by share ticket or connect an AI agent."
                  : "No matches found."}
              </p>
              {conversations.length === 0 && (
                <div style={{ display: "flex", gap: 8 }}>
                  <button
                    className="btn btn-primary"
                    style={{ padding: "7px 12px", fontSize: 13 }}
                    onClick={() => setShowAdd("contact")}
                  >
                    Add contact
                  </button>
                  <button
                    className="btn btn-secondary"
                    style={{ padding: "7px 12px", fontSize: 13 }}
                    onClick={() => setShowAdd("agent")}
                  >
                    Add agent
                  </button>
                </div>
              )}
            </div>
          ) : (
            filteredConvs.map((conv) => (
              <button
                key={conv.id}
                className={`conv-item ${conv.room_id === selectedRoomId ? "selected" : ""}`}
                onClick={() => setSelectedRoomId(conv.room_id)}
              >
                <div className={`avatar ${conv.is_agent ? "agent" : ""}`}>
                  {conv.is_agent ? <SparkIcon size={15} /> : getInitials(conv.name)}
                </div>
                <div className="conv-body">
                  <div className="conv-row">
                    <span className="conv-name">{conv.name}</span>
                    <span className="conv-time">{formatShortTime(conv.last_timestamp_ms)}</span>
                  </div>
                  <div className="conv-row">
                    <span className="conv-preview">
                      {conv.last_message ||
                        (conv.is_agent
                          ? `Agent · ${conv.agent_disclosure || "AI"}`
                          : "Encrypted peer-to-peer chat")}
                    </span>
                  </div>
                </div>
              </button>
            ))
          )}
        </div>
      </aside>

      {selectedConv && status.endpoint_id ? (
        <ChatView
          conversation={selectedConv}
          myEndpointId={status.endpoint_id}
          messages={messagesByRoom[selectedConv.room_id] ?? []}
          agentError={agentErrors[selectedConv.room_id] ?? null}
          onClearError={() =>
            setAgentErrors((prev) => {
              const copy = { ...prev };
              delete copy[selectedConv.room_id];
              return copy;
            })
          }
          onSent={(msg) => {
            setMessagesByRoom((prev) => {
              const existing = prev[msg.room_id] ?? [];
              if (existing.some((m) => m.msg_id === msg.msg_id)) return prev;
              return { ...prev, [msg.room_id]: [...existing, msg] };
            });
            api.listConversations().then(setConversations).catch(() => {});
          }}
        />
      ) : (
        <main className="chat-pane">
          <div className="titlebar-drag" data-tauri-drag-region />
          <div className="empty-pane">
            <h2>Your private inbox is ready</h2>
            <p>
              Add a contact using their share ticket, connect a local AI agent, or open
              Settings to share your own QR code.
            </p>
            <div style={{ display: "flex", gap: 10, marginTop: 4 }}>
              <button className="btn btn-primary" onClick={() => setShowAdd("contact")}>
                Add contact
              </button>
              <button className="btn btn-secondary" onClick={() => setShowAdd("agent")}>
                Add agent
              </button>
              <button className="btn btn-ghost" onClick={() => openSettings()}>
                Show my ID
              </button>
            </div>
          </div>
        </main>
      )}

      {showAdd && (
        <AddModal
          initialTab={showAdd}
          onClose={() => setShowAdd(null)}
          onAdded={(roomId) => {
            setShowAdd(null);
            refreshStatusAndConvs(roomId);
          }}
        />
      )}

      <UpdateBanner
        hidden={showSettings || showAdd !== null}
        onOpenUpdates={() => openSettings("updates")}
      />

      {showSettings && (
        <SettingsModal
          initialTab={settingsTab}
          onClose={() => setShowSettings(false)}
          onLocked={() => {
            setShowSettings(false);
            refreshStatusAndConvs();
          }}
          onUpdated={() => refreshStatusAndConvs()}
        />
      )}
    </div>
  );
};
