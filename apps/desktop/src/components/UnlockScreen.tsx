import React, { useState } from "react";
import { api } from "../api";
import { LockIcon } from "./Icons";

interface UnlockScreenProps {
  onUnlocked: () => void;
}

export const UnlockScreen: React.FC<UnlockScreenProps> = ({ onUnlocked }) => {
  const [passphrase, setPassphrase] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const handleUnlock = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setBusy(true);
    try {
      await api.unlockProfile(passphrase);
      onUnlocked();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="centered-shell">
      <div className="titlebar-drag" data-tauri-drag-region />
      <div className="centered-body">
        <form className="onboarding-card" style={{ maxWidth: 420 }} onSubmit={handleUnlock}>
          <div className="feature-icon" style={{ width: 42, height: 42 }}>
            <LockIcon size={20} />
          </div>
          <div>
            <h1 className="onboarding-title">Unlock AI Bot Chat</h1>
            <p className="onboarding-subtitle" style={{ marginTop: 6 }}>
              Enter your passphrase to decrypt your keys and local message history.
            </p>
          </div>
          <div className="field">
            <label className="field-label" htmlFor="unlock-pass">
              Passphrase
            </label>
            <input
              id="unlock-pass"
              type="password"
              className="input"
              autoFocus
              value={passphrase}
              onChange={(e) => setPassphrase(e.target.value)}
              placeholder="Enter passphrase"
            />
          </div>
          {error && <div className="error-banner">{error}</div>}
          <button className="btn btn-primary" type="submit" disabled={busy || !passphrase}>
            {busy ? "Unlocking…" : "Unlock"}
          </button>
        </form>
      </div>
    </div>
  );
};
