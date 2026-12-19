# Download Engine Architecture for a Windows Download Manager (FDM/IDM competitor), late 2026

Scope note: These notes come from ~15 tool calls (web search and fetch) made on 2026-12-19. Items marked **[unverified this session]** come from background knowledge and were not re-checked against a live source. Treat them as leads to confirm, not as facts. Engineering designs (algorithms, structs) are placed under "Inferences". They are my synthesis from the cited behaviour of aria2, IDM, Surge and others, not copied from any one source.

---

## 1. Segmented / multi-connection HTTP downloading (Range, 206, ETag/If-Range, dynamic segmentation)

### Takeaway
Segmented downloading is a set of N concurrent `GET` requests with `Range: bytes=a-b`. Each request is valid only if the server answers `206` with a matching `Content-Range`. Every response must carry the same strong validator (ETag) before the parts are stitched together. The IDM-style speed-up comes from **dynamic segmentation**: when a connection becomes free, it splits the largest remaining segment in half, so every connection stays busy until the end. aria2 and Surge implement variants of this ("min split size" and "work stealing").

### Cited Findings
**Protocol rules (RFC 9110)**
- A 206 response must include `Content-Range` (single part) or `multipart/byteranges` (multiple parts). "A client MUST inspect a 206 response's Content-Type and Content-Range field(s)". In a 206, `Content-Length` is the byte count of this message only; the full length is in `Content-Range`. — [RFC 9110 §15.3.7](https://www.rfc-editor.org/rfc/rfc9110.html#name-206-partial-content)
- A server must not send a multipart response to a single-range request. Clients must read each part's Content-Range and must not assume the order of parts or the exact ranges they asked for. — [RFC 9110 §15.3.7](https://www.rfc-editor.org/rfc/rfc9110.html#name-206-partial-content)
- Combining parts: "These ranges can only be safely combined if they all have in common the same strong validator." If the union covers the whole representation, the client treats it as a full 200. — [RFC 9110 §15.3.7.3](https://www.rfc-editor.org/rfc/rfc9110.html#name-combining-parts)
- 416 Range Not Satisfiable: the server should send `Content-Range: bytes */<length>` (e.g. `bytes */47022`). A server may also reject requests with too many small or overlapping ranges (a DoS pattern). "Servers may ignore Range and return 200", so clients cannot rely on getting a 416. — [RFC 9110 §15.5.17](https://www.rfc-editor.org/rfc/rfc9110.html#name-416-range-not-satisfiable)
- `Accept-Ranges: bytes` / `none` (§14.3), Range syntax including suffix ranges `bytes=-500` and open ranges `bytes=9500-` (§14.1.2), and `If-Range` (§13.1.5) are defined in the same RFC. If-Range carries either an ETag or a Last-Modified date and requires a *strong* validator; with a mismatch the server sends the full 200. **[§13.1.5/§14 text not retrieved this session: the fetch window missed it; content from background knowledge]** — [RFC 9110 §14](https://www.rfc-editor.org/rfc/rfc9110.html#name-range-requests), [§13.1.5](https://www.rfc-editor.org/rfc/rfc9110.html#name-if-range)

**IDM dynamic segmentation (vendor documentation)**
- When a connection finishes its segment and the next segment has not started, IDM reassigns that segment to the first connection. If the next connection has started, the free connection "helps by dividing the largest segment in half". IDM won't divide a segment that is too small for that connection type. Positions are saved several times per minute for resume after a power loss, and the segments are combined into one file at the end. — [IDM: Dynamic Segmentation and Performance](https://1mirror2.internetdownloadmanager.com/support/segmentation.html)
- IDM's default is 8 connections, configurable up to 32 (third-party source). The speed gain comes from working around per-connection server and route limits, not from adding bandwidth. — [HelpDeskGeek](https://helpdeskgeek.com/does-internet-download-manager-increase-download-speed/)

**aria2's segmentation parameters (manual)**
- `--split` (`-s`, default 5): download one file over N connections. Extra URIs become backups, and fewer URIs are reused to reach N. — [aria2c manual](https://aria2.github.io/manual/en/html/aria2c.html)
- `--min-split-size` (`-k`, default 20M, range 1M–1024M): "aria2 does not split less than 2*SIZE byte range." So with k=15M, a 20 MiB file is not split. — [aria2c manual](https://aria2.github.io/manual/en/html/aria2c.html)
- `--max-connection-per-server` (`-x`, default 1). — [aria2c manual](https://aria2.github.io/manual/en/html/aria2c.html)
- `--piece-length` (default 1M): HTTP/FTP splits always fall on multiples of this length, which gives aria2 a bitfield-of-pieces model shared with BitTorrent. — [aria2c manual](https://aria2.github.io/manual/en/html/aria2c.html)
- `--stream-piece-selector` options:
  - `default`: minimises the number of connections, since connection setup is expensive.
  - `inorder`: picks the piece nearest the start of the file, for media preview.
  - `random`.
  - `geom`: starts like inorder, then grows the gap between selected pieces exponentially.
  - Source: [aria2c manual](https://aria2.github.io/manual/en/html/aria2c.html)
- `--lowest-speed-limit`: closes connections at or below this speed (bytes/s), the basis for killing and replacing slow connections. — [aria2c manual](https://aria2.github.io/manual/en/html/aria2c.html)

**Surge (Go, MIT): modern reference**
- Up to 16 connections by default. It splits the file and fetches chunks in parallel, can spread workers across mirrors with automatic failover, has a sequential (preview) mode, and uses "work stealing" and "slow-worker handling". Detailed design is in `docs/OPTIMIZATIONS.md`. — [Surge README](https://raw.githubusercontent.com/SurgeDM/Surge/main/README.md)
- Surge uses multi-connection only when the server supports range requests, and falls back to single-threaded streaming otherwise. — [Surge (GitHub)](https://github.com/SurgeDM/Surge), [pkg.go.dev internal/engine/concurrent](https://pkg.go.dev/github.com/SurgeDM/Surge/internal/engine/concurrent)
- Self-reported benchmark, 1 GB file, Windows 11, 360 Mbps: Surge 28.93 s (35.40 MB/s), aria2c 40.04 s, curl 57.57 s, wget 61.81 s. These are vendor numbers and likely reflect aria2's conservative defaults (`-x1 -s5`). — [Surge README](https://raw.githubusercontent.com/SurgeDM/Surge/main/README.md)

### Inferences
- **Probe step.** Send `GET` with `Range: bytes=0-0`, or a normal GET that you abort, rather than HEAD, because many CDNs and signed-URL hosts mishandle HEAD.
  - `206` with `Content-Range: bytes 0-0/N` means ranges are supported and the total is N.
  - `200` means no range support: use a single stream, or the size is unknown.
  - Record `ETag`, `Last-Modified`, the final URL after redirects, `Content-Disposition` filename, and `Content-Type`.
  - Treat weak ETags (`W/"..."`) as unusable for If-Range.
- **Per-segment request.** `Range: bytes=start-end` plus `If-Range: <strong ETag>`, or the Last-Modified date if there is no ETag. Validate each response:
  - status == 206;
  - the Content-Range start equals the requested start;
  - the total length equals the probed N;
  - the ETag equals the stored ETag.
  - A `200` to a ranged request means the file changed or ranges were dropped: abort all segments and restart, or fall back to single-stream.
- **Data structure.** Use an ordered map or vector of `Segment { start: u64, end_exclusive: u64, written: u64, worker: Option<WorkerId>, state }`. The invariant is that segments partition `[0, N)`. Each worker owns one segment and writes at `start + written`.
- **Dynamic split (IDM / work stealing).** When worker W goes idle:
  1. Pick the segment S with the largest `remaining = end - (start + written)`.
  2. If `remaining < 2 * min_split` (aria2's rule; ~1–4 MiB is typical), do not split.
     - Optionally "race" the tail: let W duplicate-download the last bytes and cancel whichever worker is slower.
  3. Otherwise set `mid = align_up(start + written + remaining/2, 64 KiB)`, shrink S to `end = mid`, and create S' = `[mid, old_end)` assigned to W.
  4. The worker on S must re-check its `end` atomically on every write and stop at the new boundary. Its HTTP stream overshoots, so close the connection, or keep reading but discard bytes beyond `end`.
  - Bias the split point toward the slow worker's side: estimate time-to-finish from each worker's EWMA speed instead of using a plain halving.
- **Slow-worker replacement.** Track per-connection EWMA throughput. If a worker is below `max(lowest_speed_limit, 0.3 × median)` for T seconds, drop it and re-issue its remaining range. aria2's `--lowest-speed-limit` and `--uri-selector=feedback` are the precedents.
- **Defaults to start from.**
  - 8 connections per file (IDM's default).
  - Allow up to 16–32.
  - Cap per host at 8–16 to avoid bans.
  - Minimum segment 1 MiB.
  - Ramp connections up only when the added connections increase total throughput (Surge's "adaptive concurrency" benchmark points to this).

### Gaps
- The exact If-Range and Accept-Ranges text of RFC 9110 §13.1.5/§14 was not fetched (page too large). The details above come from background knowledge.
- Surge's `docs/OPTIMIZATIONS.md` (work-stealing specifics, buffer sizes) and the DeepWiki engine page were not retrieved (HTTP 429).
- IDM's internal minimum segment size per "connection type" is not documented.

---

## 2. Pause/resume and crash-safe persistence

### Takeaway
Every mature engine keeps a **sidecar control file or DB row** with the validator (ETag/Last-Modified), the total size and the per-segment progress. It saves this file periodically, not on every write. On resume, the engine re-validates against the server before trusting the partial data. Integrity is checked with a whole-file hash, or with chunk hashes where Metalink or BitTorrent provide them.

### Cited Findings
- **aria2 control file.**
  - Progress lives in `<file>.aria2` next to the download. It is deleted on completion and not created when resume is impossible.
  - Without it, resume is generally not possible, except for torrent/Metalink with chunk checksums plus `-V`.
  - `--auto-save-interval` (default 60 s, 0–600) controls how often it is saved during download, and it is always saved on stop.
  - Source: [aria2c manual](https://aria2.github.io/manual/en/html/aria2c.html)
- **aria2 integrity.**
  - `--check-integrity`/`-V` validates piece hashes or the whole-file hash. If a whole-file check fails, the file is re-downloaded from scratch.
  - `--checksum=<TYPE>=<DIGEST>` works for HTTP/FTP.
  - `--realtime-chunk-checksum` (default true) validates chunks during download when chunk hashes exist (Metalink).
  - Source: [aria2c manual](https://aria2.github.io/manual/en/html/aria2c.html)
- **aria2 conditional get.** `--conditional-get` uses If-Modified-Since and is ignored when a control file exists. `--remote-time` applies the server mtime to the local file. — [aria2c manual](https://aria2.github.io/manual/en/html/aria2c.html)
- **IDM** saves download positions "several times per minute" to survive power loss and combines segments at the end. — [IDM segmentation doc](https://1mirror2.internetdownloadmanager.com/support/segmentation.html)
- **Rust crates.** `bytehaul` (MIT) implements pause/resume "through control files", with DownloadManager → DownloadSession → Scheduler (piece assignment, segment reclamation) → HttpWorker×N. `gosh-dl` advertises "automatic resume with ETag validation". — [bytehaul docs.rs](https://docs.rs/crate/bytehaul/0.2.0), [gosh-dl docs.rs](https://docs.rs/crate/gosh-dl/0.4.0)
- Surge keeps a "download database" plus settings and history in the user config directory. — [Surge README](https://raw.githubusercontent.com/SurgeDM/Surge/main/README.md)

### Inferences
- **Recommended layout.** Write data to `name.ext.part` (or `.bdm`), preallocated to N. Keep state in a central SQLite DB in WAL mode (one row per download, plus a segments blob) and optionally mirror it to a sidecar `name.ext.part.meta` so you can recover if the DB is lost. Rename the file to its final name only after verification. Using `MoveFileEx(MOVEFILE_REPLACE_EXISTING)` or `SetFileInformationByHandle(FileRenameInfoEx)` makes the rename atomic on NTFS.
- **Ordering for crash safety.** Persisted progress must never claim bytes that are not on disk.
  1. Write data.
  2. Every 1–5 s, or every 16–64 MiB: `FlushFileBuffers(data)`.
  3. Then write the metadata: SQLite transaction, or temp file + `FlushFileBuffers` + `MoveFileEx` replace.
  - If you skip the data fsync, a crash can leave metadata ahead of the data, giving silent zero-filled holes. The cheap mitigation is to roll back each segment's `written` by a safety margin (e.g. 1 MiB) on resume.
- **Resume validation.** On resume:
  - re-probe, and compare total size + ETag (strong) or Last-Modified;
  - send `If-Range` on every segment request;
  - if anything mismatches, discard progress (or offer "restart").
  - This matters for signed URLs, because the URL changes but the object must not.
- **Hashes.** Compute SHA-256 incrementally only for sequential single-stream downloads. For segmented downloads, hash in a final pass (fast on NVMe), or keep per-segment hashes when Metalink supplies piece hashes. Show "verify" against user-pasted or site-provided checksums.

### Gaps
- No primary source on FDM's or IDM's on-disk metadata formats.
- No published measurements of fsync frequency vs throughput for download managers on Windows.

---

## 3. Windows disk I/O: preallocation, buffered vs unbuffered, coalescing, AV, Mark-of-the-Web

### Takeaway
On NTFS, use `SetFileInformationByHandle(FileAllocationInfo)`/`SetEndOfFile` to preallocate. Avoid `SetFileValidData`, which needs admin privilege and exposes stale disk data. Use buffered I/O with large coalesced writes from a dedicated writer thread or task. Unbuffered I/O (`FILE_FLAG_NO_BUFFERING`) brings strict sector-alignment rules and rarely helps a network-bound app. Write Mark-of-the-Web yourself, as Firefox does.

### Cited Findings
- **SetFileValidData.**
  - Requires `GENERIC_WRITE` and the `SE_MANAGE_VOLUME_NAME` privilege (admin).
  - The file cannot be network, compressed, sparse or transacted.
  - It skips zero-filling, so "existing data on disk from previously existing files can inadvertently become available to unintended readers".
  - Microsoft says it is "not recommended for general purpose use". It is faster only for large random writes into the extended region (database-like); elsewhere "there is usually no performance gain … and sometimes there can be a performance penalty."
  - Source: [Microsoft Learn: SetFileValidData](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-setfilevaliddata)
- **Three file sizes on NTFS.** NTFS tracks file size, allocation size (a cluster multiple) and valid data length (VDL). `SetEndOfFile` sets the file size. Writing non-sequentially beyond VDL forces zero-filling up to the write offset. — [Microsoft Learn: SetFileValidData remarks](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-setfilevaliddata)
- **Unbuffered I/O rules.**
  - With `FILE_FLAG_NO_BUFFERING`, access sizes and offsets must be multiples of the volume sector size.
  - Buffers should be aligned to the physical sector size, obtained from `IOCTL_STORAGE_QUERY_PROPERTY` → `STORAGE_ACCESS_ALIGNMENT_DESCRIPTOR.BytesPerPhysicalSector`.
  - `VirtualAlloc` gives page-aligned (4 KiB) buffers, which are usually sector-aligned. Advanced Format disks use 4096-byte physical sectors.
  - Source: [Microsoft Learn: File Buffering](https://learn.microsoft.com/en-us/windows/win32/fileio/file-buffering)
- **aria2 I/O options.**
  - `--file-allocation` default `prealloc` (writes the whole file, slow for large files). `falloc` is near-instant on NTFS but only in the MinGW build. `trunc` "does not allocate disk space at all" and does not prevent fragmentation. `none`.
  - `--disk-cache` (default 16M, shared across downloads) "reduces disk I/O by writing larger, offset-ordered blocks".
  - `--enable-mmap` may fail without preallocation.
  - Source: [aria2c manual](https://aria2.github.io/manual/en/html/aria2c.html)
- **Mark-of-the-Web.**
  - Firefox writes the `Zone.Identifier` alternate data stream itself (`ZoneId=3`, `HostUrl`, `ReferrerUrl`) instead of calling `IAttachmentExecute::Save()`, because the latter "triggers operations that can hang the application". — [Firefox source docs: Downloads](https://firefox-source-docs.mozilla.org/toolkit/components/downloads/index.html)
  - Private-mode downloads omit HostUrl/ReferrerUrl. — [Mozilla bug 1433179](https://bugzilla.mozilla.org/show_bug.cgi?id=1433179)
  - Format: an INI-style ADS beginning `[ZoneTransfer]` / `ZoneId=3`. Known keys are ZoneId, ReferrerUrl, HostUrl, HostIpAddress and LastWriterPackageFamilyName. — [MS-FSCC](https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-fscc/6e3f7352-d11c-4d76-8c39-2516a9df36e8), [Wikipedia: Mark of the Web](https://en.wikipedia.org/wiki/Mark_of_the_Web), [Autopsy docs](https://www.sleuthkit.org/autopsy/docs/api-docs/4.19.0/classorg_1_1sleuthkit_1_1autopsy_1_1recentactivity_1_1_extract_zone_identifier_1_1_zone_identifier_info.html)
  - Technical background and privacy concerns: WinRAR 7.10+ redacts all fields except ZoneId by default. — [SANS ISC diary 31732](https://isc.sans.edu/diary/31732), [textslashplain: MotW additional guidance](https://textslashplain.com/2022/12/02/mark-of-the-web-additional-guidance)

### Inferences
- **Preallocation recipe (no admin needed).**
  1. `CreateFileW(GENERIC_READ|GENERIC_WRITE, FILE_SHARE_READ, CREATE_NEW/OPEN_ALWAYS, FILE_ATTRIBUTE_NORMAL)`.
  2. `SetFileInformationByHandle(FileAllocationInfo, N)` reserves contiguous clusters and reduces fragmentation.
  3. `SetFilePointerEx(N)` + `SetEndOfFile` sets the size.
  - The cost is that a first write far into the file makes NTFS zero-fill from VDL up to that offset, which shows as a one-time stall on HDDs. Mitigations:
    - (a) Start segments roughly in order. Segment 0 always pushes VDL forward.
    - (b) Run a background "zero-fill ahead" pass on HDDs.
    - (c) Optionally use sparse files (`FSCTL_SET_SPARSE`), which avoid the zero-fill but fragment more and are incompatible with SetFileValidData.
  - Check free space with `GetDiskFreeSpaceExW` before starting.
  - FAT32/exFAT: 4 GiB file limit on FAT32. Detect via `GetVolumeInformationW` and warn.
- **Writer architecture.**
  - Network tasks push `(offset, Bytes)` into a bounded channel. This gives backpressure, so when the disk is slow the sockets slow down instead of RAM growing.
  - A single writer task per file, or a small pool, coalesces adjacent buffers into 1–4 MiB writes and issues positioned writes: `WriteFile` with `OVERLAPPED.Offset`, Rust `std::os::windows::fs::FileExt::seek_write`, .NET `RandomAccess.Write(SafeFileHandle, buf, offset)`.
  - Socket read buffers of 64–256 KiB per connection; total in-flight cap of ~32–64 MiB per download (aria2 uses a 16 MiB shared cache by default).
  - Buffered I/O is fine. The OS cache plus lazy writer handles write-behind, and the network is the bottleneck.
  - Consider `FILE_FLAG_NO_BUFFERING` only to avoid standby-list pollution on multi-GB downloads. If you do, you must handle the unaligned tail write (reopen buffered for the last sector).
- **Antivirus.**
  - Real-time scanners (Defender) scan on file close or rename and on executable extensions.
  - Keep the `.part` extension during download so AV does not rescan an `.exe` repeatedly.
  - Hold one handle open for the whole download instead of open/close per chunk.
  - After rename, optionally call `IAttachmentExecute` (`CheckPolicy` / `Prompt` / `Save`) on a background thread, or simply write the ADS yourself, which is Firefox's approach.
  - Expect `ERROR_SHARING_VIOLATION` on rename while AV holds the file: retry with backoff for ~5 s.
- **MotW recipe.** After the final rename, write `name.ext:Zone.Identifier` with `[ZoneTransfer]\r\nZoneId=3\r\nReferrerUrl=...\r\nHostUrl=...\r\n`. Make it a setting, and omit the URLs in private mode.

### Gaps
- No authoritative 2024–2026 benchmark found comparing `FileAllocationInfo`, `SetEndOfFile` and sparse files for download workloads on NVMe vs HDD.
- The `IAttachmentExecute` Microsoft Learn page was not fetched.
- Defender scan-trigger behaviour on `.part` files is not documented in sources found.

---

## 4. Edge cases: no-range servers, redirects, auth/cookies, expiring links, 403s, retries, mirrors, per-host limits, chunked encoding

### Takeaway
Most "403 Forbidden" failures in FDM-like apps come from expired signed URLs, or from a missing Cookie/Referer/User-Agent that the browser had. The fix is to capture the full browser request context through the extension and to support "refresh link": re-capture the URL while keeping the partial data, as long as size and ETag match. Fall back to single-stream when ranges are absent, retry with capped exponential backoff, and track mirror speed.

### Cited Findings
- aria2 `--retry-wait` (default 0) and `--max-tries` (default 5, 0 = unlimited). With retry-wait > 0, aria2 also retries on HTTP 503. — [aria2c manual](https://aria2.github.io/manual/en/html/aria2c.html)
- aria2 `--uri-selector`:
  - `feedback` (default): uses observed speeds to pick the fastest server and skip dead mirrors.
  - `adaptive`: best mirrors for first and reserved connections; supplementary connections test untried mirrors.
  - `inorder`.
  - `--server-stat-of`/`--server-stat-if` persist server speed profiles (timeout 24 h).
  - Source: [aria2c manual](https://aria2.github.io/manual/en/html/aria2c.html)
- Surge falls back to single-threaded streaming when ranges are unsupported, and fails over across mirrors. — [Surge](https://github.com/SurgeDM/Surge), [Surge README](https://raw.githubusercontent.com/SurgeDM/Surge/main/README.md)
- Servers may ignore Range and return 200, and may reject too many small or overlapping ranges with 416. — [RFC 9110 §15.5.17](https://www.rfc-editor.org/rfc/rfc9110.html#name-416-range-not-satisfiable)
- The XDM browser extension talks to the desktop app over a local-only server at `127.0.0.1:8597`. Surge's extensions send intercepted downloads to the engine on port 1700 with an auth token. These are the channels for passing cookies and headers. — [XDM](https://github.com/subhra74/xdm), [Surge README](https://raw.githubusercontent.com/SurgeDM/Surge/main/README.md)

### Inferences
- **Status handling matrix.**

  | Status | Action |
  |---|---|
  | `200` to a ranged request | Single-stream mode. If bytes already exist, restart from 0 (or keep reading and discard up to the offset, as some tools do). |
  | `206` | Validate Content-Range (see §1). |
  | `301/302/303/307/308` | Follow (cap ~10), store the final URL per segment, keep the original URL for refresh. Re-check that the probed size and ETag match across segments, because CDNs may redirect different connections to different edges. |
  | `401` | Prompt for credentials (Basic/Digest/NTLM; NTLM/Negotiate needs connection-sticky auth). |
  | `403/410` on resume | Mark "link expired" and offer "Refresh address": the user re-clicks in the browser, the extension matches by filename and size, and the new URL replaces the old one while progress is kept if the probe size and ETag match. FDM and IDM both expose this feature. |
  | `404` | Fatal (after 1 retry). |
  | `416` | If `bytes */N` equals the local size, the file is complete. Otherwise the size changed: restart. |
  | `429/503` | Honour `Retry-After`, then lower per-host concurrency. |
  | `5xx` / network errors | Retry with exponential backoff and full jitter, e.g. base 1 s, cap 60 s, max ~10 tries or unlimited for "resume forever". |

- **Chunked transfer encoding / no Content-Length.** Size is unknown, so ranges are impossible to plan: single stream, indeterminate progress, completion at end of stream. With HTTP/1.1 chunked, verify that the terminating `0\r\n\r\n` chunk arrived. A truncated connection without it is an error, not success.
- **Content-Encoding.** Send `Accept-Encoding: identity` on download requests. Otherwise byte ranges apply to the gzip-encoded representation and the sizes do not match the file on disk.
- **Per-host politeness.** Keep a global map `host → semaphore(max_conns_per_host)` shared across all downloads. On 429/503 or a connection reset storm, halve the host's limit (AIMD), and restore it slowly.
- **Cookies and auth from the browser.** The extension sends URL, method, all request headers (Cookie, Referer, User-Agent, Authorization), and for POST-initiated downloads the body. The engine must replay these exactly on every segment request. Reusing the browser User-Agent avoids many 403s from bot filters. Store secrets encrypted with DPAPI (`CryptProtectData`).

### Gaps
- FDM's 403 handling and link-refresh UX were not researched from primary sources here.
- No source found that quantifies how often CDN edges return different ETags for the same object across connections.

---

## 5. Other protocols: HTTP/2, HTTP/3, FTP/SFTP, BitTorrent, HLS/DASH (yt-dlp), Metalink, ED2K

### Takeaway
Full-featured competitors (Gopeed, XDM, Motrix Next) cover HTTP(S), FTP, BitTorrent/magnet, HLS/DASH and sometimes ED2K. Torrents are best embedded from a library: libtorrent-rasterbar (C++), librqbit (Rust) or anacrolix/torrent (Go). Streaming sites go through yt-dlp as a subprocess. Metalink is a cheap win for mirror and checksum support.

### Cited Findings
- **Gopeed** supports HTTP/HTTPS, FTP/FTPS/FTPES, HLS (m3u8), BitTorrent, magnet and ed2k. Its BitTorrent features are DHT, uTP, Web Seeds, selective files and seeding limits. HLS segments are merged into one file, and a bundled WebAssembly FFmpeg muxes separate audio and video. — [Gopeed GitHub](https://github.com/GopeedLab/gopeed)
- **XDM** detects HLS and MPEG-DASH streams and muxes them to MP4 without external tools, and also does torrents. — [XDM GitHub](https://github.com/subhra74/xdm)
- **Motrix Next** 3.9.0 added native ED2K. — [Neowin: Motrix Next 3.9.0](https://www.neowin.net/software/motrix-next-390/)
- **rqbit / librqbit (Rust).** BEP-3, BEP-5 (DHT), BEP-9 (magnet metadata), BEP-15 (UDP trackers), BEP-29 (uTP, via the separate `librqbit-utp`). It has an HTTP API on :3030, a Web UI, a Tauri desktop app, streaming with seek, UPnP, SOCKS and rate limiting. Memory use is "usually tens of megabytes". Version shown: 9.0.0-beta.1. The license was not visible on the fetched page. — [rqbit GitHub](https://github.com/ikatson/rqbit)
- **aria2** supports Metalink v3 and Metalink4 (`--follow-metalink`, `--metalink-preferred-protocol`), real-time chunk checksums, and BitTorrent. — [aria2c manual](https://aria2.github.io/manual/en/html/aria2c.html)
- The `gosh-dl` Rust crate bundles HTTP multi-connection plus BitTorrent. — [gosh-dl docs.rs](https://docs.rs/crate/gosh-dl/0.4.0)

### Inferences
- **HTTP/2.** Multiple ranges over one HTTP/2 connection share one TCP congestion window, so they do not get the per-connection bandwidth gain that motivates segmentation. Servers also often throttle per connection or IP, not per stream. Use separate TCP connections for segments; HTTP/2 helps only for many small files on one host. Make the protocol configurable per host.
- **HTTP/3/QUIC.** Per-connection throughput limits still apply; QUIC helps on lossy links. Library support: Rust `reqwest` has experimental `http3` (quinn), .NET `HttpClient` supports HTTP/3 via msquic on Windows 11, and curl supports HTTP/3 with ngtcp2/nghttp3 or quiche builds. **[unverified this session]**
- **HLS.** Parse the m3u8 master playlist, choose a variant, and download media segments in parallel, which are naturally pre-segmented. Handle AES-128 `#EXT-X-KEY`, then concatenate the TS segments, or remux with FFmpeg. **DASH**: parse the MPD, download audio and video separately, then mux. In practice, delegate site extraction to **yt-dlp** as a subprocess (`--print-json`, `--newline` progress, `--downloader` options). Keep it updatable independently, because sites change weekly.
- **FTP/SFTP.** FTP `REST <offset>` + `RETR` allows segmented FTP. SFTP supports random-offset reads natively. libcurl covers both; Rust has `suppaftp` and `russh-sftp`. **[unverified this session]**
- **ED2K** is niche. Gopeed and Motrix Next support it, which signals demand in some markets (CN).

### Gaps
- The yt-dlp license (believed to be the Unlicense) and the current subprocess and embedding API were not fetched this session.
- No measurements found on HTTP/2 multiplexed ranges vs multiple TCP connections for downloads.
- Gopeed's BitTorrent library is not named on the README (believed to be anacrolix/torrent; unverified).

---

## 6. Language/runtime choices and reusable libraries (with licenses)

### Takeaway
For a free, closed-or-permissive Windows product:
- **Rust** (tokio + hyper/reqwest + librqbit) gives the best throughput and memory profile with a permissive stack.
- **Go** has the most proven open-source download-manager codebases (Gopeed is GPLv3; Surge is MIT).
- **.NET** has the easiest native Windows integration.
- **Embedding aria2 via JSON-RPC** is the fastest route to features, but aria2 is GPL-2.0-or-later. Running it as a separate process is the usual arms-length pattern (Motrix does this), but the GPL compliance obligations for the shipped binary remain.

### Cited Findings
- **aria2 RPC.** `--enable-rpc` exposes JSON-RPC/XML-RPC on port 6800 (WebSocket supported, `wss` with `--rpc-secure`). Setting `--rpc-secret` is strongly recommended. `--on-download-complete` hooks run a command with GID, file count and path. — [aria2c manual](https://aria2.github.io/manual/en/html/aria2c.html)
- **Motrix Next** is a Tauri 2 + Vue 3 rewrite of Motrix (formerly Electron) that runs **Aria2 Next**, a maintained aria2 fork, as a bundled sidecar process. It is MIT-licensed; Aria2 Next is GPL-2.0-or-later. — [motrix-next GitHub](https://github.com/AnInsomniacy/motrix-next), [Neowin](https://www.neowin.net/software/motrix-next---modern-download-manager-with-aria2-engine/), [LinuxLinks](https://www.linuxlinks.com/motrix-next-full-featured-download-manager/), [AUR aria2-next](https://aur.archlinux.org/packages/aria2-next?all_deps=1)
- **Gopeed.** GPLv3. Go core + Flutter UI; desktop calls the Go core via Dart FFI, mobile via gomobile, web via the REST API. It has JS extensions for site resolution, webhooks, an MCP endpoint and ~30.2k stars. — [Gopeed GitHub](https://github.com/GopeedLab/gopeed)
- **Surge.** MIT, Go, Bubble Tea TUI, daemon/headless server, token-protected HTTP API, Chrome/Firefox extensions. — [Surge README](https://raw.githubusercontent.com/SurgeDM/Surge/main/README.md)
- **AB Download Manager.** Apache-2.0, Kotlin + Compose Multiplatform (Windows/Linux/macOS/Android), queues and schedulers, browser extensions, ~20k stars, with a separate `downloader` module directory. — [AB DM GitHub](https://github.com/amir1376/ab-download-manager)
- **XDM.** Now GPL-3.0; XDM ≤8 was GPLv2. `xdm-core` (the engine, no UI deps, JDK 8 compatible) was **Apache 2.0 up to v9.0.9**. The current app is Java (JDK 25, Swing + FlatLaf) and is "being rebuilt"; code PRs are paused. ~9.3k stars. — [XDM GitHub](https://github.com/subhra74/xdm)
- **FDM.** It was FOSS (GPL) for versions 2.5–3.9.7. Version 5.0+ is proprietary, with no source available and the GPL removed. The old SourceForge SVN (GPLv2) remains. — [Wikipedia: Free Download Manager](https://www.wikipedia.org/wiki/Free_Download_Manager), [SourceForge freedownload](https://sourceforge.net/projects/freedownload/), [PortableApps note](https://portableapps.com/node/53308)
- **Rust crates (versions seen, dates unverified).**
  - `bytehaul` (MIT): Range probing and fallback, control-file resume, scheduler with segment reclamation.
  - `gosh-dl`: Tokio, HTTP multi-connection + BitTorrent, ETag resume, backoff, rate limiting.
  - `tur-rs`: work-stealing scheduling.
  - `aria2-core`: a Rust rewrite of aria2.
  - `dlmgr`: early-stage.
  - `xget`: CLI.
  - Sources: [bytehaul](https://docs.rs/crate/bytehaul/0.2.0), [gosh-dl](https://docs.rs/crate/gosh-dl/0.4.0), [tur-rs](https://docs.rs/crate/tur-rs/latest/source/README.md), [aria2-core](https://docs.rs/crate/aria2-core/0.2.3), [dlmgr](https://docs.rs/crate/dlmgr/0.3.1), [xget](https://docs.rs/crate/xget/0.1.1)
- **rqbit/librqbit.** Rust, library crate, Tauri desktop app. — [rqbit GitHub](https://github.com/ikatson/rqbit)

### Inferences
- **Licenses (verify before shipping).**
  - aria2: GPL-2.0-or-later with an OpenSSL exception.
  - libtorrent-rasterbar: BSD-3-Clause.
  - librqbit: Apache-2.0.
  - anacrolix/torrent: MPL-2.0.
  - libcurl: curl license (MIT-like).
  - hyper, reqwest, tokio: MIT (reqwest and hyper are MIT/Apache).
  - yt-dlp: Unlicense.
  - FFmpeg: LGPL/GPL depending on build.
  - **[licenses for aria2, libtorrent, rqbit, anacrolix, curl and yt-dlp are unverified this session; check each repo's LICENSE]**
  - A free closed-source product can use all of these except aria2/Gopeed/XDM-app code, which can only be used as a separate GPL program with source offered. Copying Gopeed or XDM-app code makes your app GPLv3.
- **Stack comparison.**

  | Stack | Strengths | Costs |
  |---|---|---|
  | Rust: tokio + hyper (or reqwest) + rustls/schannel + librqbit + SQLite (rusqlite) | Lowest memory, zero-copy `Bytes`, positioned writes via `FileExt::seek_write`, permissive licenses. UI via Tauri, WinUI over FFI, or Slint. | Steeper learning curve. NTLM/Negotiate proxy auth is weak in reqwest. |
  | Go: net/http + anacrolix/torrent | Proven by Surge and Gopeed. Goroutine-per-segment is simple. | GC pauses are negligible here. Larger binaries. Gopeed's GPL means study only, no copying. |
  | C#/.NET 8–10: `HttpClient`/`SocketsHttpHandler` (`MaxConnectionsPerServer`), `RandomAccess.Write`, `System.Threading.RateLimiting.TokenBucketRateLimiter` | Native WinUI/WPF, DPAPI, Windows auth (NTLM/Kerberos) built in. | Torrent options weaker (MonoTorrent, MIT). |
  | C++ + libcurl multi (`CURLMOPT_MAX_HOST_CONNECTIONS`, `CURLOPT_RANGE`, `CURLOPT_MAX_RECV_SPEED_LARGE`) + libtorrent-rasterbar | Maximal protocol coverage (FTP, SFTP, HTTP/3). This is IDM/FDM's world. | Most effort, memory-safety risk. |

- **Throughput.** Any of these saturates 1–10 Gbps with 8–16 connections. The bottlenecks are server per-connection limits and disk write path design, not language choice.

### Gaps
- No independent 2025–2026 benchmark comparing Rust, Go, .NET and libcurl download engines.
- The licenses flagged above were not checked against LICENSE files this session.

---

## 7. Real open-source managers: architectures and lessons

### Takeaway
There are two dominant patterns:
- **(a) UI + separate engine process over RPC**: Motrix/Motrix Next → aria2; Persepolis → aria2; Surge daemon; Gopeed REST.
- **(b) In-process engine module**: AB DM `downloader` module, XDM `xdm-core`, Gopeed via FFI.

For a new Windows app, an **in-process or sidecar engine with a local authenticated HTTP/WebSocket API** gives both a browser-extension endpoint and UI decoupling.

### Cited Findings
- **aria2** (C++, GPL-2.0+). It is a mature reference for piece bitfield, control file, disk cache, URI selector, Metalink and RPC. Study its option set as a feature checklist. — [aria2c manual](https://aria2.github.io/manual/en/html/aria2c.html)
- **Gopeed** (Go/Flutter, GPLv3). Its lessons are the protocol plug-in breadth, JS extension system for site resolvers, WASM FFmpeg for muxing, REST API and webhooks, and MCP endpoint for AI agents. — [Gopeed GitHub](https://github.com/GopeedLab/gopeed)
- **AB Download Manager** (Kotlin/Compose, Apache-2.0). It is the most popular permissive modern IDM-like app (~20k stars) and is reusable under Apache-2.0. — [AB DM GitHub](https://github.com/amir1376/ab-download-manager)
- **XDM** (Java, GPL-3.0 app; `xdm-core` Apache 2.0 up to v9.0.9). It has an engine/UI split, a local extension server at `127.0.0.1:8597`, and a built-in HLS/DASH muxer. — [XDM GitHub](https://github.com/subhra74/xdm)
- **Motrix / Motrix Next** (MIT UI + GPL aria2 sidecar). It shows the sidecar pattern, Tauri 2 for small binaries, and a maintained aria2 fork. — [motrix-next](https://github.com/AnInsomniacy/motrix-next), [Neowin](https://www.neowin.net/software/motrix-next-390/)
- **Persepolis.** A Python frontend for aria2 (current maintenance status not found). — [LinuxLinks Motrix Next listing (mentions Persepolis)](https://www.linuxlinks.com/motrix-next-full-featured-download-manager/)
- **Surge** (Go, MIT). Work stealing, slow-worker handling, adaptive concurrency, mirrors, sequential mode, daemon + remote TUI, token-protected API. — [Surge README](https://raw.githubusercontent.com/SurgeDM/Surge/main/README.md)
- **rqbit** (Rust). A torrent engine with HTTP API and Tauri desktop app. — [rqbit GitHub](https://github.com/ikatson/rqbit)
- **FDM.** Proprietary since 5.0. Only the old GPL 3.x code on SourceForge is open. — [Wikipedia](https://www.wikipedia.org/wiki/Free_Download_Manager)

### Inferences
- **Suggested architecture.**
  - `Engine` (library): DownloadManager → Download (state machine: Queued → Probing → Downloading ↔ Paused → Verifying → Completed | Failed(reason) | NeedsRefresh) → Scheduler (segments, work stealing) → Workers (protocol adapters: HTTP, FTP, HLS, Torrent via librqbit, yt-dlp subprocess) → DiskWriter (per file, coalescing) → Store (SQLite WAL).
  - `Bus`: event stream (progress at 4–10 Hz, aggregated) to the UI and extension.
  - `Local API` on 127.0.0.1 with a random port and token, used by the browser extension (native messaging is safer than an open port on Windows).
  - UI process separate or same.
- **What to borrow.**
  - aria2: `min-split-size`, `lowest-speed-limit`, `uri-selector=feedback` with persisted server stats, shared disk cache.
  - IDM: split-largest-in-half.
  - Surge: adaptive connection count.
  - Gopeed: extension/resolver system.
  - XDM: native HLS/DASH muxing.

### Gaps
- AB Download Manager's downloader internals (HTTP library, segmentation algorithm) were not visible from the README. Read `downloader/` source directly.
- Persepolis' current status was not confirmed.

---

## 8. Scheduler/queue design and speed limiting

### Takeaway
Use a two-level design: a queue manager that enforces max active downloads by priority and schedule, and a bandwidth allocator built on hierarchical token buckets (global → per download → per connection). aria2 exposes the canonical knobs; .NET ships a token-bucket limiter.

### Cited Findings
- aria2 `--max-overall-download-limit` (global, bytes/s, 0 = unlimited) and `--max-download-limit` (per download). — [aria2c manual](https://aria2.github.io/manual/en/html/aria2c.html)
- AB Download Manager ships "Queues and Schedulers". — [AB DM GitHub](https://github.com/amir1376/ab-download-manager)
- rqbit has rate limiting; gosh-dl lists rate limiting in its HTTP module. — [rqbit](https://github.com/ikatson/rqbit), [gosh-dl](https://docs.rs/crate/gosh-dl/0.4.0/source/src/http/mod.rs)
- XDM includes a scheduler. — [XDM GitHub](https://github.com/subhra74/xdm)

### Inferences
- **Queue.**
  - Model `Queue { id, max_active, schedule: Option<CronLike{start, stop, days}>, on_complete: {none|shutdown|sleep|run_cmd} }` with download items of `priority: i32` and `order: u64`.
  - Scheduler loop: on any state change, for each queue, fill active slots with the highest-priority Queued items whose host semaphore has capacity.
  - Also apply a global `max_active` (default 3–5).
  - Retrying items wait in a timer wheel with `next_attempt_at`.
- **Token bucket.**
  - Each bucket has `rate` (bytes/s) and `burst` (e.g. rate × 0.25 s, at least 64 KiB).
  - A worker awaits `acquire(n)` on its download bucket, then on the global bucket, before handing bytes to the writer. Throttling the read side makes TCP flow control slow the sender.
  - Read in chunks of `min(buffer, available_tokens)` to keep the throttle smooth. Rust has the `governor` crate; .NET has `TokenBucketRateLimiter`. **[library details unverified this session]**
- **Fair share.** With a global cap, give each active download `rate × weight / Σweights`, and redistribute unused allocation every ~250 ms. This is better than first-come contention on one global bucket.
- **Bandwidth scheduling.** Time-of-day rules (e.g. 50% cap 09:00–17:00, unlimited at night), plus an "auto" mode that measures foreground usage and backs off. The second is novel and unproven.

### Gaps
- No primary sources found describing IDM or FDM scheduler internals.
- No research located on optimal per-host connection defaults to avoid server bans.
