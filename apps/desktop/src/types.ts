export interface AppStatus {
  initialized: boolean;
  locked: boolean;
  needs_passphrase: boolean;
  data_dir: string;
  display_name: string | null;
  endpoint_id: string | null;
  relay_url: string;
  online: boolean;
}

export interface MyIdInfo {
  display_name: string;
  endpoint_id: string;
  device_id: string;
  relay_url: string;
  ticket: string;
  qr_svg: string;
  online: boolean;
  has_passphrase: boolean;
}

export interface ConversationSummary {
  id: string;
  room_id: string;
  kind: "peer" | "agent";
  name: string;
  is_agent: boolean;
  agent_disclosure: string | null;
  peer_endpoint_id: string | null;
  ticket_encoded: string | null;
  backend_summary: string | null;
  last_message: string | null;
  last_timestamp_ms: number | null;
  connected: boolean;
}

export interface StoredMessage {
  msg_id: string;
  room_id: string;
  sender_id: string;
  sender_name: string;
  is_agent: boolean;
  agent_disclosure: string | null;
  timestamp_ms: number;
  body: string;
}

export type AgentBackend =
  | { kind: "command"; command: string }
  | { kind: "webhook"; url: string };

export interface AgentConfig {
  name: string;
  disclosure: string;
  backend: AgentBackend;
}

export interface AgentErrorEvent {
  room_id: string;
  agent_name: string;
  error: string;
}
