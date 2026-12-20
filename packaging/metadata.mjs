// Run after staging all Windows artifacts. No uploads from this script.
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync, existsSync, readdirSync, mkdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
const root = fileURLToPath(new URL("../", import.meta.url));
const version = JSON.parse(readFileSync(join(root, "package.json"))).version;
const out = resolve(process.argv[2] || join(root, "dist-release", version));
const repo = "https://github.com/purevices/better-download-manager";
const base = repo + "/releases/download/v" + version + "/";
const prefix = "BetterDownloadManager-" + version;
const files = new Map();
for (const name of readdirSync(out, { recursive: true })) {
  const file = name.split(/[\\/]/).at(-1);
  if (file.startsWith(prefix + "-") && /\.(exe|msi|zip|sig)$/.test(file)) {
    if (files.has(file)) throw Error("Duplicate artifact " + file);
    files.set(file, join(out, name));
  }
}
const sha = (name) => createHash("sha256").update(readFileSync(files.get(name))).digest("hex");
const platforms = {};
const installers = [];
const architectures = ["x64", "arm64"].filter((arch) => files.has(prefix + "-setup-" + arch + ".exe"));
if (!architectures.length) throw Error("No installers found.");
const signed = [...files.keys()].some(name => name.endsWith(".sig"));
for (const arch of architectures) {
  const name = prefix + "-setup-" + arch + ".exe";
  if (signed) {
    const signature = readFileSync(files.get(name + ".sig"), "utf8").trim();
    const comment = Buffer.from(signature, "base64").toString("utf8").split("\n").find(line => line.startsWith("trusted comment:"));
    if (!comment?.split(/\s+/).includes("version:" + version)) throw Error("Missing signed version for " + name);
    platforms["windows-" + (arch === "arm64" ? "aarch64" : "x86_64")] = { url: base + name, signature };
  }
  installers.push('  - Architecture: ' + arch + '\n    InstallerUrl: ' + base + name + '\n    InstallerSha256: ' + sha(name).toUpperCase());
}
if (signed) {
  writeFileSync(join(out,"latest.json"), JSON.stringify({ version, notes: "Better Download Manager " + version, platforms }, null, 2) + "\n");
} else if (existsSync(join(out, "latest.json"))) {
  throw Error("Refusing to reuse an old update manifest for unsigned artifacts.");
}
const manifest = [
  "# yaml-language-server: $schema=https://aka.ms/winget-manifest.singleton.1.9.0.schema.json",
  "PackageIdentifier: purevices.BetterDownloadManager",
  "PackageVersion: " + version,
  "PackageLocale: en-US",
  "Publisher: purevices",
  "PackageName: Better Download Manager",
  "PackageUrl: " + repo,
  "License: MIT",
  "LicenseUrl: " + repo + "/blob/main/LICENSE",
  "ShortDescription: A free Windows download manager with segmented transfers and resumable downloads.",
  "InstallerType: nullsoft",
  "Scope: user",
  "Installers:", ...installers,
  "ManifestType: singleton", "ManifestVersion: 1.9.0", "",
].join("\n");
mkdirSync(join(out, "winget"), { recursive: true });
writeFileSync(join(out, "winget", "purevices.BetterDownloadManager.yaml"), manifest);
if (signed) files.set("latest.json", join(out,"latest.json"));
writeFileSync(join(out, "SHA256SUMS.txt"), [...files.keys()].sort().map(n => sha(n) + "  " + n + "\n").join(""));
console.log("Staged", architectures.join(", "), signed ? "with signed updater metadata" : "without updater metadata", out);
