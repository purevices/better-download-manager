import { tr, locale } from "./appearance";
import type { Category, Download } from "./types";

const UNITS = ["B", "KB", "MB", "GB", "TB"];

/** Splits a byte count into a number and unit so the number can animate on its own. */
export function bytesParts(bytes: number | null | undefined): { value: number; unit: string; digits: number } {
  if (bytes == null || !isFinite(bytes) || bytes < 0) return { value: 0, unit: "B", digits: 0 };
  let i = 0;
  let v = bytes;
  while (v >= 1024 && i < UNITS.length - 1) {
    v /= 1024;
    i++;
  }
  const digits = i === 0 ? 0 : v >= 100 ? 0 : v >= 10 ? 1 : 2;
  return { value: Number(v.toFixed(digits)), unit: UNITS[i], digits };
}

export function formatBytes(bytes: number | null | undefined): string {
  if (bytes == null) return "—";
  const { value, unit, digits } = bytesParts(bytes);
  return `${value.toFixed(digits)} ${unit}`;
}

export function formatSpeed(bps: number): string {
  return `${formatBytes(bps)}/s`;
}

export function formatMbps(bps: number): string {
  const mbps = (bps * 8) / 1_000_000;
  return `${mbps >= 100 ? mbps.toFixed(0) : mbps.toFixed(1)} Mbps`;
}

export function formatEta(secs: number | null | undefined): string {
  if (secs == null || !isFinite(secs)) return "—";
  if (secs < 1) return "<1s";
  const h = Math.floor(secs / 3600);
  const m = Math.floor((secs % 3600) / 60);
  const s = Math.floor(secs % 60);
  if (h > 0) return `${h}h ${m.toString().padStart(2, "0")}m`;
  if (m > 0) return `${m}m ${s.toString().padStart(2, "0")}s`;
  return `${s}s`;
}

function makeDates(language: string) {
  return {
    language,
    date: new Intl.DateTimeFormat(language, { month: "short", day: "numeric" }),
    time: new Intl.DateTimeFormat(language, { hour: "numeric", minute: "2-digit" }),
    full: new Intl.DateTimeFormat(language, {
      month: "short", day: "numeric", year: "numeric", hour: "numeric", minute: "2-digit",
    }),
  };
}

let current = makeDates(locale());
function dates() {
  if (current.language !== locale()) current = makeDates(locale());
  return current;
}

export function formatAdded(ms: number): string {
  const d = new Date(ms);
  const today = new Date();
  if (d.toDateString() === today.toDateString()) return dates().time.format(d);
  const y = new Date(today);
  y.setDate(today.getDate() - 1);
  if (d.toDateString() === y.toDateString()) return tr("Yesterday");
  return dates().date.format(d);
}

export function formatFullDate(ms: number | null): string {
  return ms == null ? "—" : dates().full.format(new Date(ms));
}

export function hostOf(url: string | null | undefined): string {
  if (!url) return "";
  try {
    return new URL(url).hostname.replace(/^www\./, "");
  } catch {
    return "";
  }
}

const EXT: Record<string, Category> = {};
const add = (cat: Category, exts: string) => exts.split(" ").forEach((e) => (EXT[e] = cat));
add("video", "mp4 mkv webm mov avi wmv flv m4v ts m3u8");
add("audio", "mp3 flac wav aac ogg opus m4a wma");
add("archive", "zip rar 7z tar gz bz2 xz zst iso tgz cab");
add("program", "exe msi msix appx dmg pkg deb rpm apk bat");
add("document", "pdf doc docx xls xlsx ppt pptx txt md epub csv rtf odt");
add("image", "jpg jpeg png gif webp svg bmp heic avif tiff ico");

export function extOf(name: string): string {
  const i = name.lastIndexOf(".");
  return i > 0 ? name.slice(i + 1).toLowerCase() : "";
}

export function categoryFromName(name: string): Category {
  return EXT[extOf(name)] ?? "other";
}

export function percent(done: number, total: number | null): number | null {
  if (!total || total <= 0) return null;
  return Math.max(0, Math.min(100, (done / total) * 100));
}

export function downloadPercent(d: Download) {
  if (d.kind === "media" && d.fragmentCount && d.status !== "completed") {
    return percent(d.fragmentsDone || 0, d.fragmentCount);
  }
  return percent(d.downloadedBytes, d.totalBytes);
}

export function checksumWarning(d: Download): boolean {
  const expected = d.expectedChecksum || d.serverChecksum;
  return !!d.checksum && !!expected && d.checksum !== expected;
}
