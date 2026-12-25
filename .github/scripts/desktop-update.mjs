// Run at repository root with Node 22. The local signing key stays outside Git.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";

const mode = process.argv[2];
assert(["sign", "publish", "ci"].includes(mode));
const repo = "MinQuan-kun/TodoApp";
const config = JSON.parse(
  readFileSync("desktop/src-tauri/tauri.conf.json", "utf8"),
);
const { version } = config;
assert.match(version, /^\d+\.\d+\.\d+$/);
const tag = "desktop-v" + version;
const api = "https://api.github.com/repos/" + repo;
const manifest = ".github/updates/latest.json";
const dir = join("target", "updates", tag);
mkdirSync(dir, { recursive: true });
const key = join(homedir(), ".tauri", "TodoApp", "updater.key");
if (mode === "sign") {
  assert.equal(
    readFileSync(key + ".pub", "utf8").trim(),
    config.plugins.updater.pubkey,
  );
}
async function get(url) {
  const headers =
    mode !== "sign" && url.startsWith(api + "/")
      ? { Authorization: "Bearer " + process.env.GH_TOKEN }
      : {};
  const response = await fetch(url, {
    headers,
    signal: AbortSignal.timeout(120000),
  });
  if (!response.ok) throw new Error(url + " HTTP " + response.status);
  return response;
}
const release = await (await get(api + "/releases/tags/" + tag)).json();
assert.equal(release.tag_name, tag);
assert(!release.draft && !release.prerelease);
const git = (...args) => execFileSync("git", args, { encoding: "utf8" }).trim();
const commit = git("rev-parse", tag + "^{commit}");
assert.equal((await (await get(api + "/commits/" + tag)).json()).sha, commit);
if (mode !== "publish") assert.equal(git("rev-parse", "HEAD"), commit);
const feed =
  mode === "publish"
    ? JSON.parse(readFileSync(manifest, "utf8"))
    : {
        version,
        commit,
        pub_date: release.published_at,
        platforms: {},
      };
assert.equal(feed.version, version);
assert.equal(feed.commit, commit);
const signatures = [];
for (const [kind, suffix] of [
  ["nsis", "-setup.exe"],
  ["msi", "_en-US.msi"],
]) {
  const name = "TodoApp_" + version + "_x64" + suffix;
  const file = join(dir, name);
  const asset = release.assets.find((a) => a.name === name);
  assert.equal(asset?.state, "uploaded");
  const url =
    "https://github.com/" + repo + "/releases/download/" + tag + "/" + name;
  assert.equal(asset.browser_download_url, url);
  const bytes = Buffer.from(await (await get(url)).arrayBuffer());
  const digest = "sha256:" + createHash("sha256").update(bytes).digest("hex");
  assert.equal(digest, asset.digest);
  assert.equal(bytes.length, asset.size);
  if (mode === "ci") {
    const built = readFileSync(
      join("desktop/src-tauri/target/release/bundle", kind, name),
    );
    assert(bytes.equals(built), "Published installer differs from this build");
  }
  console.log(name, digest);
  const target = "windows-x86_64-" + kind;
  if (mode !== "publish") {
    writeFileSync(file, bytes);
    const args = mode === "sign" ? ["-f", key, "-p", ""] : [];
    execFileSync(
      process.execPath,
      [
        "desktop/node_modules/@tauri-apps/cli/tauri.js",
        "signer",
        "sign",
        ...args,
        "--app-version",
        version,
        file,
      ],
      { stdio: "ignore" },
    );
    const signature = readFileSync(file + ".sig", "utf8").trim();
    feed.platforms[target] = { url, signature, digest };
  }
  const entry = feed.platforms[target];
  assert.equal(entry.url, url);
  assert.equal(entry.digest, digest);
  assert.match(entry.signature, /^[A-Za-z0-9+/]+=*$/);
  assert(
    Buffer.from(entry.signature, "base64")
      .toString()
      .split(/\s/)
      .includes("version:" + version),
  );
  writeFileSync(file + ".sig", entry.signature);
  signatures.push(file + ".sig");
}
if (mode !== "publish") {
  feed.platforms["windows-x86_64"] = feed.platforms["windows-x86_64-nsis"];
  const staged = join(dir, "latest.json");
  writeFileSync(staged, JSON.stringify(feed));
  const {
    TAURI_SIGNING_PRIVATE_KEY,
    TAURI_SIGNING_PRIVATE_KEY_PASSWORD,
    GH_TOKEN,
    ...env
  } = process.env;
  execFileSync(
    "cargo",
    [
      "test",
      "--manifest-path",
      "desktop/src-tauri/Cargo.toml",
      "verify_published_update",
      "--",
      "--ignored",
      "--nocapture",
    ],
    {
      env: { ...env, TODOAPP_STAGED_FEED: join(process.cwd(), staged) },
      stdio: "inherit",
    },
  );
  mkdirSync(".github/updates", { recursive: true });
  writeFileSync(manifest, JSON.stringify(feed, null, 2) + "\n");
}
assert.deepEqual(
  feed.platforms["windows-x86_64"],
  feed.platforms["windows-x86_64-nsis"],
);
if (mode !== "sign") {
  execFileSync(
    "gh",
    ["release", "upload", tag, ...signatures, manifest, "--repo", repo],
    { stdio: "inherit" },
  );
}
