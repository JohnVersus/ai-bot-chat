import React, { useEffect, useState } from "react";
import {
  checkForUpdates,
  dismissUpdateBanner,
  installUpdate,
  loadUpdateInfo,
  openReleasePage,
  releasePageUrl,
  restartApp,
  retryUpdate,
  useUpdates,
} from "../updates";

function formatBytes(bytes: number): string {
  return (bytes / (1024 * 1024)).toFixed(1) + " MB";
}

const ReleaseLink: React.FC<{ version: string | null; primary?: boolean }> = ({
  version,
  primary = false,
}) => {
  const [failed, setFailed] = useState(false);
  const url = releasePageUrl(version);
  return (
    <>
      <a
        className={"btn " + (primary ? "btn-primary" : "btn-secondary")}
        href={url}
        onClick={(e) => {
          e.preventDefault();
          setFailed(false);
          openReleasePage(version).catch(() => setFailed(true));
        }}
      >
        Open releases page
      </a>
      {failed && (
        <p className="error-banner updates-full" role="alert">
          Could not open your browser. Visit {url} to download the update.
        </p>
      )}
    </>
  );
};

export const UpdatesPanel: React.FC = () => {
  const u = useUpdates();
  const [infoError, setInfoError] = useState(false);

  useEffect(() => {
    if (!u.currentVersion) {
      loadUpdateInfo().catch(() => setInfoError(true));
    }
  }, [u.currentVersion]);

  const working =
    u.phase === "checking" || u.phase === "downloading" || u.phase === "installing";
  const percent =
    u.total && u.total > 0
      ? Math.min(100, Math.floor((u.downloaded / u.total) * 100))
      : null;
  const showRelease =
    !!u.version &&
    ["available", "downloading", "installing", "ready", "error"].includes(u.phase);

  return (
    <section className="updates-panel" aria-labelledby="updates-title">
      <div className="updates-summary">
        <div>
          <h3 id="updates-title">AI Bot Chat</h3>
          <p className="field-hint">
            {u.currentVersion
              ? "Current version: " + u.currentVersion
              : infoError
              ? "Current version is unavailable. Check for updates to try again."
              : "Loading current version…"}
          </p>
        </div>
        {u.phase !== "ready" && u.phase !== "error" && (
          <button
            type="button"
            className="btn btn-secondary"
            disabled={working}
            onClick={() => void checkForUpdates()}
          >
            Check for updates
          </button>
        )}
      </div>

      <div className="updates-status" role="status" aria-live="polite">
        {u.phase === "idle" && (
          <p className="field-hint">Check for a newer version of AI Bot Chat.</p>
        )}
        {u.phase === "checking" && <p className="updates-heading">Checking for updates…</p>}
        {u.phase === "current" && (
          <p className="updates-heading updates-success">You're up to date.</p>
        )}
        {u.phase === "available" && (
          <p className="updates-heading">Version {u.version} is available</p>
        )}
        {u.phase === "downloading" && (
          <p className="updates-heading">Downloading version {u.version}…</p>
        )}
        {u.phase === "installing" && (
          <p className="updates-heading">Installing version {u.version}…</p>
        )}
        {u.phase === "ready" && (
          <p className="updates-heading updates-success">
            Version {u.version} is installed and ready. Restart to start using it.
          </p>
        )}
      </div>

      {(u.phase === "downloading" || u.phase === "installing") && (
        <div className="updates-progress">
          <progress
            className="updates-progress-bar"
            max={100}
            value={u.phase === "installing" ? 100 : percent ?? undefined}
            aria-label="Update download progress"
          />
          <span className="field-hint">
            {percent !== null
              ? percent + "% · " + formatBytes(u.downloaded) + " of " + formatBytes(u.total ?? 0)
              : u.downloaded > 0
              ? formatBytes(u.downloaded) + " downloaded"
              : "Starting download…"}
          </span>
        </div>
      )}

      {u.error && (
        <div className="error-banner" role="alert">
          <p className="updates-error-text">{u.error}</p>
          {u.errorDetail && (
            <details className="updates-details">
              <summary>Technical details</summary>
              <span>{u.errorDetail}</span>
            </details>
          )}
        </div>
      )}

      {showRelease && (
        <div className="updates-notes">
          <div className="updates-notes-header">
            <h4>Release notes</h4>
            {u.date && !Number.isNaN(Date.parse(u.date)) && (
              <span className="field-hint">
                {new Date(u.date).toLocaleDateString("en-IN", {
                  day: "numeric",
                  month: "short",
                  year: "numeric",
                })}
              </span>
            )}
          </div>
          <div className="updates-notes-body" tabIndex={0}>
            {u.notes || "No release notes were provided for this version."}
          </div>
        </div>
      )}

      {!u.canInstall && u.currentVersion && (
        <p className="field-hint">
          This installation does not support in-app updates. On Linux, in-app updates work
          with the AppImage. Download new versions from the releases page.
        </p>
      )}

      {(u.phase === "available" ||
        u.phase === "ready" ||
        u.phase === "error" ||
        (!u.canInstall &&
          !!u.currentVersion &&
          u.phase !== "downloading" &&
          u.phase !== "installing")) && (
        <div className="updates-actions">
          {u.phase === "available" && u.canInstall && (
            <button
              type="button"
              className="btn btn-primary"
              onClick={() => void installUpdate()}
            >
              Download and install
            </button>
          )}
          {u.phase === "ready" && (
            <button type="button" className="btn btn-primary" onClick={() => void restartApp()}>
              {u.error ? "Retry restart" : "Restart now"}
            </button>
          )}
          {u.phase === "error" && (
            <button type="button" className="btn btn-primary" onClick={retryUpdate}>
              Retry
            </button>
          )}
          {(u.phase === "error" || !u.canInstall) && (
            <ReleaseLink version={u.version} primary={!u.canInstall && u.phase === "available"} />
          )}
        </div>
      )}

      <p className="field-hint updates-privacy">
        AI Bot Chat checks GitHub for updates after you unlock the app. Update checks do not
        send your messages, contacts or keys. Every download is checked against the app's
        update signing key before installation.
      </p>
    </section>
  );
};

interface UpdateBannerProps {
  hidden: boolean;
  onOpenUpdates: () => void;
}

export const UpdateBanner: React.FC<UpdateBannerProps> = ({ hidden, onOpenUpdates }) => {
  const u = useUpdates();
  if (hidden || !u.banner || !u.version) return null;

  return (
    <div className="update-banner" role="status" aria-live="polite">
      <span className="update-banner-text">
        {u.phase === "ready"
          ? "Version " + u.version + " is ready to use"
          : "Version " + u.version + " is available"}
      </span>
      <div className="update-banner-actions">
        <button
          type="button"
          className="btn btn-primary btn-compact"
          onClick={() => {
            dismissUpdateBanner();
            onOpenUpdates();
            if (u.canInstall && u.phase === "available") void installUpdate();
          }}
        >
          Update
        </button>
        <button
          type="button"
          className="btn btn-ghost btn-compact"
          onClick={dismissUpdateBanner}
        >
          Later
        </button>
      </div>
    </div>
  );
};
