// Build the complete updater manifest only after every platform has published.
const fs = require("fs");
const os = require("os");
const path = require("path");
const crypto = require("crypto");
const { execFileSync } = require("child_process");

function gh(args, input) {
  return execFileSync("gh", args, {
    input,
    maxBuffer: 20 * 1024 * 1024,
  });
}
function api(endpoint) {
  return JSON.parse(gh(["api", endpoint]).toString());
}
function list(endpoint) {
  return gh(["api", "--paginate", endpoint, "--jq", ".[]"]).toString().trim().split("\n").filter(Boolean).map((l) => JSON.parse(l));
}
function parseVersion(v) {
  const m = /^(\d+)\.(\d+)\.(\d+)$/.exec(v);
  if (!m) throw new Error("Unsupported release version: " + v);
  return m.slice(1).map(Number);
}
function compare(a, b) {
  const x = parseVersion(a), y = parseVersion(b);
  for (let i = 0; i < 3; i++) if (x[i] !== y[i]) return x[i] - y[i];
  return 0;
}

function verifySignature(data, encoded, publicKey, version) {
  const pubLines = Buffer.from(publicKey, "base64").toString("utf8").trim().split(/\r?\n/);
  const pub = Buffer.from(pubLines[1], "base64");
  const lines = Buffer.from(encoded.trim(), "base64").toString("utf8").trim().split(/\r?\n/);
  const sig = Buffer.from(lines[1], "base64");
  if (pub.length !== 42 || sig.length !== 74) throw new Error("Malformed update signature.");
  if (!pub.subarray(2, 10).equals(sig.subarray(2, 10))) throw new Error("Update signature uses a different key.");
  const key = crypto.createPublicKey({
    key: Buffer.concat([Buffer.from("302a300506032b6570032100", "hex"), pub.subarray(10)]),
    format: "der",
    type: "spki",
  });
  const alg = sig.subarray(0, 2).toString();
  let message;
  if (alg === "ED") message = crypto.createHash("blake2b512").update(data).digest();
  else if (alg === "Ed") message = data;
  else throw new Error("Unsupported update signature algorithm.");
  const rawSig = sig.subarray(10);
  if (!crypto.verify(null, message, key, rawSig)) throw new Error("Update signature verification failed.");
  const prefix = "trusted comment: ";
  if (!lines[2].startsWith(prefix)) throw new Error("Missing trusted signature comment.");
  const trusted = lines[2].slice(prefix.length);
  if (!crypto.verify(null, Buffer.concat([rawSig, Buffer.from(trusted)]), key, Buffer.from(lines[3], "base64"))) {
    throw new Error("Update signature comment verification failed.");
  }
  const signedVersion = trusted.split("\t").find((part) => part.startsWith("version:"));
  if (!signedVersion || signedVersion.slice(8) !== version) {
    throw new Error("Update signature does not match version " + version + ".");
  }
}

function main() {
  const repo = process.env.GITHUB_REPOSITORY;
  const tag = process.env.RELEASE_TAG;
  if (!repo || !tag || !tag.startsWith("desktop-v")) throw new Error("Expected a desktop-v* release tag.");
  const version = tag.slice("desktop-v".length);
  parseVersion(version);
  const conf = JSON.parse(fs.readFileSync(path.join(__dirname, "../src-tauri/tauri.conf.json"), "utf8"));
  if (conf.version !== version) throw new Error("Tag " + tag + " does not match app version " + conf.version + ".");

  const release = api("repos/" + repo + "/releases/tags/" + encodeURIComponent(tag));
  if (release.draft || release.prerelease) throw new Error("Stable updater releases must be published and not prereleases.");
  const assets = list("repos/" + repo + "/releases/" + release.id + "/assets?per_page=100");
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "abc-release-"));
  try {
    function platform(suffix, required) {
      const matches = assets.filter((a) => a.name.endsWith(suffix) && a.name.includes(required));
      if (matches.length !== 1) throw new Error("Expected one release asset ending in " + suffix + ", found " + matches.length + ".");
      const asset = matches[0];
      const sigAsset = assets.find((a) => a.name === asset.name + ".sig");
      if (!sigAsset) throw new Error("Missing signature for " + asset.name);
      const dir = fs.mkdtempSync(path.join(tmp, "asset-"));
      for (const a of [asset, sigAsset]) {
        const fd = fs.openSync(path.join(dir, a.name), "w");
        try {
          // Release bundles can exceed the subprocess buffer limit.
          execFileSync("gh", ["api", "repos/" + repo + "/releases/assets/" + a.id, "-H", "Accept: application/octet-stream"], {
            stdio: ["ignore", fd, "inherit"],
          });
        } finally {
          fs.closeSync(fd);
        }
      }
      const signature = fs.readFileSync(path.join(dir, sigAsset.name), "utf8").trim();
      verifySignature(fs.readFileSync(path.join(dir, asset.name)), signature, conf.plugins.updater.pubkey, version);
      return { signature, url: asset.browser_download_url };
    }

    const mac = platform(".app.tar.gz", "universal");
    const linux = platform(".AppImage", "amd64");
    const notesFile = path.join(__dirname, "../release-notes.json");
    const releaseNotes = JSON.parse(fs.readFileSync(notesFile, "utf8"));
    const notes =
      releaseNotes.version === version && releaseNotes.notes
        ? releaseNotes.notes
        : "AI Bot Chat Desktop " + version + " is available.";

    const manifest = {
      version,
      notes,
      pub_date: release.published_at || new Date().toISOString(),
      platforms: {
        "darwin-aarch64": mac,
        "darwin-x86_64": mac,
        "linux-x86_64": linux,
        "darwin-aarch64-app": mac,
        "darwin-x86_64-app": mac,
        "linux-x86_64-appimage": linux,
      },
    };
    const text = JSON.stringify(manifest, null, 2) + "\n";
    const file = path.join(tmp, "latest.json");
    fs.writeFileSync(file, text);
    gh(["release", "upload", tag, file, "--repo", repo, "--clobber"]);

    // Rebuilding an older release must not move the update channel backwards.
    const releases = list("repos/" + repo + "/releases?per_page=100");
    const newer = releases.filter((r) => {
      const v = r.tag_name.startsWith("desktop-v") ? r.tag_name.slice(9) : "";
      return !r.draft && !r.prerelease && /^\d+\.\d+\.\d+$/.test(v) &&
        compare(v, version) > 0 && r.assets.some((a) => a.name === "latest.json");
    });
    if (newer.length) {
      console.log("A newer desktop release exists. Leaving the update channel unchanged.");
      return;
    }

    // Dedicated channel: remains available even if another product release becomes
    // the repository's overall latest release.
    const channel = "desktop-updates";
    const refs = api("repos/" + repo + "/git/matching-refs/heads/" + channel);
    const exact = refs.find((r) => r.ref === "refs/heads/" + channel);
    const content = Buffer.from(text).toString("base64");
    const post = (endpoint, body, method = "POST") =>
      JSON.parse(gh(["api", "--method", method, "repos/" + repo + "/" + endpoint, "--input", "-"], JSON.stringify(body)).toString());

    if (exact) {
      post("contents/latest.json", {
        message: "Publish desktop update manifest for " + tag,
        content,
        branch: channel,
        sha: api("repos/" + repo + "/contents/latest.json?ref=" + channel).sha,
      }, "PUT");
    } else {
      const tree = post("git/trees", {
        tree: [{ path: "latest.json", mode: "100644", type: "blob", content: text }],
      });
      const commit = post("git/commits", {
        message: "Publish desktop update manifest for " + tag,
        tree: tree.sha,
        parents: [],
      });
      post("git/refs", { ref: "refs/heads/" + channel, sha: commit.sha });
    }

    gh(["api", "--method", "PATCH", "repos/" + repo + "/releases/" + release.id,
      "-F", "draft=false", "-f", "make_latest=true"]);
    console.log("Published updater manifest for " + tag + ".");
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
}

if (require.main === module) main();
module.exports = { verifySignature };
