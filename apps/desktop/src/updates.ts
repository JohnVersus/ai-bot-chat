import { useSyncExternalStore } from "react";
import { invoke } from "@tauri-apps/api/core";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";

export const RELEASES_URL = "https://github.com/JohnVersus/ai-bot-chat/releases";

export type UpdatePhase =
  | "idle"
  | "checking"
  | "current"
  | "available"
  | "downloading"
  | "installing"
  | "ready"
  | "error";

interface UpdateInfo {
  version: string;
  can_install: boolean;
}

interface UpdateState {
  phase: UpdatePhase;
  currentVersion: string;
  canInstall: boolean;
  version: string | null;
  notes: string;
  date: string | null;
  downloaded: number;
  total: number | null;
  error: string | null;
  errorDetail: string | null;
  failedStep: "check" | "install" | "restart" | null;
  banner: boolean;
}

let state: UpdateState = {
  phase: "idle",
  currentVersion: "",
  canInstall: false,
  version: null,
  notes: "",
  date: null,
  downloaded: 0,
  total: null,
  error: null,
  errorDetail: null,
  failedStep: null,
  banner: false,
};

const listeners = new Set<() => void>();
let pending: Update | null = null;
let busy = false;
let launchChecked = false;

function set(patch: Partial<UpdateState>) {
  state = { ...state, ...patch };
  listeners.forEach((l) => l());
}

export function useUpdates(): UpdateState {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    () => state
  );
}

// Outside content and errors should still respect the app's copy rules.
export function cleanText(text: string): string {
  return text.replace(/\s*[\u2014\u2013]\s*/g, ", ");
}

export function formatReleaseNotes(notes: string): string {
  return cleanText(notes)
    .split(/\r?\n/)
    .filter((line) => !/^\s*```/.test(line))
    .map((line) =>
      line
        .replace(/^\s*#{1,6}\s+/, "")
        .replace(/^\s*[-*]\s+/, "• ")
        .replace(/\*\*([^*]+)\*\*/g, "$1")
        .replace(/`([^`]+)`/g, "$1")
    )
    .join("\n")
    .trim();
}

export async function loadUpdateInfo(): Promise<UpdateInfo> {
  const info = await invoke<UpdateInfo>("get_update_info");
  set({ currentVersion: info.version, canInstall: info.can_install });
  return info;
}

function detail(err: unknown): string {
  return cleanText(err instanceof Error ? err.message : String(err));
}

function closePending() {
  const old = pending;
  pending = null;
  if (old) old.close().catch(() => {});
}

export async function checkForUpdates(silent = false): Promise<void> {
  if (busy || state.phase === "ready") return;
  busy = true;
  const previousBanner = state.banner;
  set({ phase: "checking", error: null, errorDetail: null, failedStep: null });
  try {
    await loadUpdateInfo();
    const found = await check({ timeout: 15000 });
    closePending();
    pending = found;
    if (found) {
      set({
        phase: "available",
        version: found.version,
        notes: formatReleaseNotes(found.body ?? ""),
        date: found.date ?? null,
        downloaded: 0,
        total: null,
        banner: silent || previousBanner,
      });
    } else {
      set({
        phase: "current",
        version: null,
        notes: "",
        date: null,
        banner: false,
      });
    }
  } catch (err) {
    closePending();
    if (silent) {
      set({ phase: "idle", version: null, notes: "", banner: false });
    } else {
      set({
        phase: "error",
        version: null,
        notes: "",
        banner: false,
        error: "Could not check for updates. Check your internet connection and try again.",
        errorDetail: detail(err),
        failedStep: "check",
      });
    }
  } finally {
    busy = false;
  }
}

export function checkOnLaunch(): void {
  if (launchChecked) return;
  launchChecked = true;
  void checkForUpdates(true);
}

export async function installUpdate(): Promise<void> {
  if (busy || !pending || state.phase === "ready") return;
  busy = true;
  try {
    const info = await loadUpdateInfo();
    if (!info.can_install) {
      set({ phase: "available" });
      return;
    }
    set({
      phase: "downloading",
      downloaded: 0,
      total: null,
      error: null,
      errorDetail: null,
      failedStep: null,
    });
    let downloaded = 0;
    await pending.download((event) => {
      if (event.event === "Started") {
        downloaded = 0;
        set({ downloaded: 0, total: event.data.contentLength ?? null });
      } else if (event.event === "Progress") {
        downloaded += event.data.chunkLength;
        set({ downloaded });
      } else if (event.event === "Finished") {
        set({ phase: "installing" });
      }
    });
    set({ phase: "installing" });
    await pending.install();
    set({ phase: "ready" });
  } catch (err) {
    const message = detail(err);
    const unsupported = /appimage/i.test(message) && navigator.userAgent.includes("Linux");
    if (unsupported) {
      set({ phase: "available", canInstall: false });
    } else {
      const signature = /signature|signed/i.test(message);
      set({
        phase: "error",
        error: signature
          ? "The downloaded update failed signature verification and was not installed. Try again or download it from the releases page."
          : "Could not download or install the update. Check your internet connection and try again, or download it from the releases page.",
        errorDetail: message,
        failedStep: "install",
      });
    }
  } finally {
    busy = false;
  }
}

export async function restartApp(): Promise<void> {
  if (busy) return;
  busy = true;
  try {
    await relaunch();
  } catch (err) {
    set({
      phase: "ready",
      error: "Could not restart automatically. Quit and reopen AI Bot Chat, or try again.",
      errorDetail: detail(err),
      failedStep: "restart",
    });
  } finally {
    busy = false;
  }
}

export function retryUpdate(): void {
  if (state.failedStep === "install" && pending) void installUpdate();
  else if (state.failedStep === "restart") void restartApp();
  else void checkForUpdates();
}

export function dismissUpdateBanner(): void {
  set({ banner: false });
}

export function releasePageUrl(version: string | null): string {
  return version && /^\d+\.\d+\.\d+$/.test(version)
    ? RELEASES_URL + "/tag/desktop-v" + version
    : RELEASES_URL;
}

export async function openReleasePage(version: string | null): Promise<void> {
  await invoke("open_release_page", {
    version: version && /^\d+\.\d+\.\d+$/.test(version) ? version : null,
  });
}
