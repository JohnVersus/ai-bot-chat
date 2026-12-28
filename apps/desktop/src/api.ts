import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AgentConfig,
  AgentErrorEvent,
  AppStatus,
  ConversationSummary,
  MyIdInfo,
  StoredMessage,
} from "./types";

export const api = {
  getAppStatus: () => invoke<AppStatus>("get_app_status"),

  initProfile: (params: {
    displayName: string;
    passphrase?: string | null;
    relayUrl?: string | null;
  }) =>
    invoke<MyIdInfo>("init_profile", {
      displayName: params.displayName,
      passphrase: params.passphrase ?? null,
      relayUrl: params.relayUrl ?? null,
    }),

  unlockProfile: (passphrase?: string | null) =>
    invoke<AppStatus>("unlock_profile", { passphrase: passphrase ?? null }),

  lockProfile: () => invoke<void>("lock_profile"),

  getMyId: () => invoke<MyIdInfo>("get_my_id"),

  listConversations: () => invoke<ConversationSummary[]>("list_conversations"),

  addContact: (ticket: string) =>
    invoke<ConversationSummary>("add_contact", { ticket }),

  getMessages: (roomId: string) =>
    invoke<StoredMessage[]>("get_messages", { roomId }),

  sendMessage: (roomId: string, body: string) =>
    invoke<StoredMessage>("send_message", { roomId, body }),

  listAgents: () => invoke<AgentConfig[]>("list_agents"),

  saveAgent: (params: {
    name: string;
    disclosure: string;
    kind: "command" | "webhook";
    target: string;
  }) => invoke<AgentConfig>("save_agent", params),

  deleteAgent: (name: string) => invoke<boolean>("delete_agent", { name }),

  updateSettings: (params: { relayUrl: string; displayName?: string | null }) =>
    invoke<MyIdInfo>("update_settings", {
      relayUrl: params.relayUrl,
      displayName: params.displayName ?? null,
    }),

  changePassphrase: (params: {
    currentPassphrase?: string | null;
    newPassphrase?: string | null;
  }) =>
    invoke<boolean>("change_passphrase", {
      currentPassphrase: params.currentPassphrase ?? null,
      newPassphrase: params.newPassphrase ?? null,
    }),

  onMessage: (cb: (msg: StoredMessage) => void): Promise<UnlistenFn> =>
    listen<StoredMessage>("abc:message", (e) => cb(e.payload)),

  onPeerUpdated: (cb: (id: string) => void): Promise<UnlistenFn> =>
    listen<string>("abc:peer-updated", (e) => cb(e.payload)),

  onStatusChanged: (cb: (online: boolean) => void): Promise<UnlistenFn> =>
    listen<boolean>("abc:status-changed", (e) => cb(e.payload)),

  onAgentError: (cb: (err: AgentErrorEvent) => void): Promise<UnlistenFn> =>
    listen<AgentErrorEvent>("abc:agent-error", (e) => cb(e.payload)),
};
