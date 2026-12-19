# Speed and Wi-Fi Optimization for a Windows Download Manager (state as of late 2026)

Scope: the real levers a desktop download manager on Windows 10/11 has to raise throughput, especially over Wi-Fi; what needs admin rights; and what is myth. Researched 2026-12-19. Classification used throughout: **(a)** app can do in code without admin; **(b)** needs admin or system changes; **(c)** myth or snake oil.

---

## 1. Why multiple parallel connections speed up downloads, and how many to use

### Takeaway
Parallel HTTP range connections help mainly when a single TCP flow can't fill the path. That happens with per-connection server or CDN throttling, high-RTT paths where loss keeps one CUBIC flow's window small, slow-start ramp time, and small receive windows. The gains flatten quickly: models and measurements show a few connections (roughly 4 to 8) capture most of the benefit. Existing tools ship conservative defaults (aria2: 1 connection per server and split=5 by default; IDM: up to 32). More connections mostly trade fairness and server goodwill for small extra gains, and can get users throttled or banned.

### Cited Findings
- **Analytical evidence of diminishing returns.** A Microsoft Research model of N parallel TCP sockets sharing a bottleneck shows a small number of connections already gets close to full link utilization. The authors present this as an incentive for "throughput-greedy users to limit the number of their parallel TCP sockets." — [Microsoft Research TR-2005-130](https://microsoft.com/en-us/research/wp-content/uploads/2016/02/tr-2005-130.pdf)
- **Mechanism: faster loss recovery.** Parallel TCP raises aggregate throughput by recovering faster from a loss event when the network is not congested (Hacker et al., as cited by Lu et al.). The simple model says n connections get about n times one connection's throughput if all see equal loss, but that breaks down because loss rises as n grows and the bottleneck congests. — [Lu et al. / Northwestern NWU-CS-04-35](https://users.cs.northwestern.edu/~pdinda/Papers/NWU-CS-04-35.pdf)
- **Stream count vs. buffer size.** Data-transfer research (Yildirim, Yin, Kosar, LSU) treats parallel stream count and TCP buffer size as joint tuning parameters. More streams partly make up for an undersized buffer, and too many streams reduce throughput. — [Kosar slides, LSU](https://www.cct.lsu.edu/~kosar/dadc09/slides/Kosar.pdf); [Yildirim et al., IEEE TPDS](https://cse.buffalo.edu/faculty/tkosar/papers/jrnl_tpds_2011-2.pdf)
- **Slow start.** Theoretical download speed "is only reached after a period of slowness at the beginning of a TCP connection." This is Cloudflare's argument for reusing a few warm connections instead of opening many new ones. — [Cloudflare blog: What makes SPDY speedy](https://blog.cloudflare.com/what-makes-spdy-speedy)
- **Effect of a static receive buffer (BDP-limited single flow).** At about 173 ms RTT, a socket with SO_RCVBUF fixed at about 278,775 bytes averaged 11.3 Mbps (peak 12.6 Mbps). The same path with autotuned buffers averaged 126 Mbps (peak 151 Mbps), about 10x. This shows why parallelism "helped" historically: it multiplied undersized windows. — [Microsoft Networking Blog: Windows network performance suffering from bad buffering](https://techcommunity.microsoft.com/blog/networkingblog/windows-network-performance-suffering-from-bad-buffering/339668)
- **aria2 defaults (official manual):**
  - `--max-connection-per-server` (-x): "The maximum number of connections to one server for each download." Default **1**.
  - `--split` (-s): "Download a file using N connections." Default **5**. Extra URIs beyond N are used as backups.
  - `--min-split-size` (-k): "aria2 does not split less than 2*SIZE byte range." Values 1M to 1024M, default **20M**. Example: with 10M a 20 MiB file splits into 2 ranges; with 15M it is not split.
  - `--piece-length` default 1M.
  - `--lowest-speed-limit`: "Close connection if download speed is lower than or equal to this value." Default 0 (off).
  - `--enable-http-pipelining`: default false, and "There is usually no performance gain from enabling this option."
  - `--disk-cache`: default 16M.
  - `--file-allocation`: default `prealloc`. `falloc` is near-instant on NTFS in the MinGW build. `trunc` only sets the length and does not prevent fragmentation.
  - A Metalink `maxconnections` attribute lower than `--split` caps connections, and aria2 respects it.

  — [aria2c manual](https://aria2.github.io/manual/en/html/aria2c.html)
- **IDM.** IDM 6.18.8.1 raised the maximum to "32 simultaneous connections per download." — [Neowin release notes](https://www.neowin.net/software/internet-download-manager-61881/). IDM documents a per-server "Exceptions" table for "servers that limit the number of connections from the same client." — [IDM support: options](https://mirror5.internetdownloadmanager.com/support/options.html). Third-party guides recommend starting with 8 connections and testing higher, but this is not an official default. — [titikey guide](https://www.titikey.com/en/article/tjes7k-nfl6q)
- **Ban and ToS risk.** Using the maximum connection count "may get your IP address blacklisted on some download sites if you download more than one file at a time." — [Tom's Guide forum FAQ](https://forums.tomsguide.com/faq/internet-download-manager-doesn%E2%80%99t-download-more-than-one-file-at-a-time.337984/). Firefox caps persistent connections per server at 6 by default, and its support answer warns that too many connections to a server may get you banned. — [Mozilla support](https://support.mozilla.org/en-US/questions/992338)

### Inferences
- A sensible default is 4 to 8 connections per server, with adaptive growth (section 2) up to about 16 only while each added connection still raises aggregate throughput meaningfully. Respect per-host caps: a user-editable exceptions table, Metalink `maxconnections`, and backing off on HTTP 429 or 503 and `Retry-After`.
- Benefit is largest for high-RTT, lossy, or per-connection-throttled origins (overseas mirrors, file hosts). It is near zero when one flow already saturates the access link, which is common on modern CDNs with BBR senders and Windows autotuning.
- On Wi-Fi, the bottleneck is usually airtime, not TCP windowing. Extra connections add little once the radio link is saturated and can add latency (bufferbloat) for other apps.
- Do not enable HTTP/1.1 pipelining. aria2's own docs say it brings no gain.

### Gaps
- I could not fetch primary documentation confirming that aria2 hard-caps `-x` at **16**. It is widely reported (the manual's "Possible Values: 1-16"), but this pass did not verify it.
- I found no official statement of IDM's or FDM's shipped default connection count (commonly cited as 8 for IDM, unverified). The FDM search returned nothing usable.
- I found no recent (2023 to 2026), rigorous public benchmark of "8 vs 16 vs 32 connections" against modern CDNs. Forum and Reddit anecdotes exist but are not controlled.

---

## 2. Adaptive connection tuning, slow-connection replacement, mirror selection, DNS and multiple IPs

### Takeaway
The proven designs are IDM-style dynamic segmentation (split the largest remaining segment in half when a connection frees up or a new one opens) and aria2-style per-server speed feedback for mirror choice, plus killing connections below a speed floor. Happy Eyeballs (RFC 8305) gives a standard way to race IPv6 and IPv4 and to try multiple resolved addresses.

### Cited Findings
- **IDM dynamic segmentation (vendor description).** IDM "divides downloaded file on file segments dynamically," unlike accelerators that split once at the start. When a new connection opens, it finds the largest segment still downloading and splits it in half, starting the new connection at the midpoint. Finished connections are reused "without additional connect and login stages." IDM saves file positions several times per minute so downloads can resume. — [IDM: Dynamic Segmentation and Performance](https://1mirror2.internetdownloadmanager.com/support/segmentation.html)
- **aria2 mirror selection.**
  - `--uri-selector` defaults to `feedback`, which uses observed speeds from previous downloads to pick the fastest server and skips dead mirrors.
  - `adaptive` "selects one of the best mirrors for the first and reserved connections," uses extra connections to probe untested mirrors, and re-tests them later.
  - Server performance profiles can be saved and loaded (`--server-stat-of` / `--server-stat-if`, timeout 86,400 s).
  - `--stream-piece-selector=geom` starts near the beginning of the file, then widens gaps exponentially to reduce connection count.

  — [aria2c manual](https://aria2.github.io/manual/en/html/aria2c.html)
- **Slow-connection kill.** aria2's `--lowest-speed-limit` closes any connection at or below a bytes/sec floor. — [aria2c manual](https://aria2.github.io/manual/en/html/aria2c.html)
- **Happy Eyeballs v2 (RFC 8305, Standards Track, Dec 2017, obsoletes RFC 6555).** The recommended "Resolution Delay" is 50 ms: if A arrives before AAAA, wait up to 50 ms for AAAA, then sort addresses and make staggered connection attempts. — [RFC 8305](https://www.rfc-editor.org/rfc/rfc8305)

### Inferences
- **Adaptive algorithm sketch (a, no admin):**
  1. Start with 2 to 4 connections.
  2. Every 1 to 2 s, compute aggregate EWMA throughput.
  3. Add a connection, by splitting the largest remaining segment, while the last addition raised aggregate throughput by more than about 5 to 10%.
  4. Stop at a per-host cap (default 8, user max about 16) or on HTTP 429/503 or connection resets.
  5. Replace any connection running well below the median per-connection rate (for example under 25% for more than 10 s) by closing it and re-splitting. This is "work stealing," as done by IDM and aria2.
  6. Keep a minimum segment size (aria2 uses 20 MiB by default) so small files don't pay handshake costs.
- **Multiple IPs.** When DNS returns several A/AAAA records (common for CDNs), spreading connections across distinct IPs can avoid a single overloaded edge or per-IP throttling. This is an inference. TLS SNI and Host must remain the original hostname.
- **Mirror/edge choice.** Measure time-to-first-byte and first-2-second throughput per candidate (mirror or IP), then keep the best. aria2's `adaptive` mode is a working reference design.

### Gaps
- I did not retrieve RFC 8305's recommended Connection Attempt Delay (commonly cited as 250 ms) from the RFC text in this pass.
- I found no source quantifying gains from connecting to different A records of the same CDN hostname.
- DNS resolver choice (ISP vs. 1.1.1.1 vs. 8.8.8.8) affecting CDN edge selection and download speed was not researched here, so there is no citation.

---

## 3. TCP and OS-level factors on Windows: what an app can set vs. what needs admin, and TCP-optimizer myths

### Takeaway
Windows' TCP stack already autotunes the receive window ("normal" allows a window scale factor of 8), uses CUBIC by default, and has modern loss recovery (HyStart++, PRR, RACK, TLP). The most important per-socket rule is negative: do **not** set SO_RCVBUF, because static buffers can cut throughput about 10x. Changing congestion control (BBR2) or autotuning is system-wide and admin-only, and BBR2 on Windows 11 has known application breakage. Most "TCP optimizer" registry tweaks are obsolete or harmful.

### Cited Findings
- **Autotuning levels (Microsoft).** `netsh interface tcp set global autotuninglevel=` accepts disabled, highlyrestricted, restricted, normal (default), and experimental. Window scale factors observed in captures:

  | Level | Scale factor |
  |---|---|
  | Normal (default) | 8 |
  | Restricted | 4 |
  | Highly restricted | 2 |
  | Disabled | none |
  | Experimental | 14 |

  When autotuning is disabled, the default receive window depends on link speed: under 1 Mbps, 8 KB; 1 to 100 Mbps, 17 KB; 100 Mbps to 10 Gbps, 64 KB; 10 Gbps and up, 128 KB. Settings are changed from an elevated prompt (admin). Sample `netsh int tcp show global` output includes "Fast Open: enabled", "Receive Segment Coalescing State: enabled", "Receive-Side Scaling State: enabled" and "Pacing Profile: off". — [Microsoft Learn archive: A word about AutoTuningLevel](https://learn.microsoft.com/en-us/archive/blogs/netgeeks/a-word-about-autotuninglevel-tcp-receive-auto-tuning-level-explained)
- **SO_RCVBUF/SO_SNDBUF static buffers are a myth for speed.** Microsoft's transports team says the belief that static buffers make networking faster is a myth. Buffers must track the bandwidth-delay product (BDP), which the app doesn't know. Measured result: 11.3 Mbps with static buffers vs. 126 Mbps with autotuning on a 173 ms RTT path. Their advice: "Let the autotuning algorithm manage the TCP buffers." — [Microsoft Networking Blog](https://techcommunity.microsoft.com/blog/networkingblog/windows-network-performance-suffering-from-bad-buffering/339668). A Cygwin developer independently reported that manually setting SO_RCVBUF/SO_SNDBUF on Windows disables autotuning and caps throughput. — [Cygwin mailing list](https://sourceware.org/pipermail/cygwin/2016-November/230674.html)
- **Winsock docs:** SO_RCVBUF is the per-socket buffer space reserved for receives and "does not necessarily correspond to the size of the TCP receive window." — [Microsoft Learn: SOL_SOCKET options](https://learn.microsoft.com/en-ie/Windows/Win32/winsock/sol-socket-socket-options)
- **Windows TCP algorithm improvements.**
  - HyStart++ moves to "Limited Slow Start" to avoid premature slow-start exit on jittery networks.
  - PRR has been on by default since Windows 10 19H1.
  - A new RACK implementation shipped with Server 2022, and TLP has been on by default since Server 2016.
  - Benchmarks (100 Mbps, 25 to 200 ms RTT): Server 2022 goodput up to 60% higher than Server 2016; with 1% reordering, over 40x goodput in the 128 MB / 200 ms case.

  — [Microsoft Networking Blog: Algorithmic improvements boost TCP performance](https://techcommunity.microsoft.com/blog/networkingblog/algorithmic-improvements-boost-tcp-performance-on-the-internet/2347061)
- **BBR2 on Windows 11.** It is available as an optional congestion provider on 22H2+ (build 22621+) and Server 2025. It is enabled per TCP template with `netsh int tcp set supplemental template=Internet congestionprovider=bbr2` (elevated), and reverted with `congestionprovider=cubic`. — [Coxxs: Enable TCP BBR v2 on Windows 11](https://hn.jakechampion.name/reader/https://dev.moe/en/3021); [bbr-dev mailing list](https://groups.google.com/g/bbr-dev/c/KBe_o3HGgcc)
  - **Breakage:** users report that BBR2 "is broken on windows 11" and many programs stop working (Steam, Listary cited). — [Microsoft Q&A](https://learn.microsoft.com/en-us/answers/questions/3879946/fix-bbr2-bugs-on-windows-11)
  - CEF-based apps reportedly crash or hang under BBR2. — [Windows 11 basic optimizer page](https://sites.google.com/view/melodystweaks/windows-11-basic-optimizer)
  - Loopback and Hyper-V TCP may be affected. — [Coxxs guide](https://hn.jakechampion.name/reader/https://dev.moe/en/3021)
- **BBR in general (sender-side).** Google reported that BBR raised YouTube throughput by 4% on average globally and by more than 14% in some countries. Synthetic microbenchmarks showing up to 2,700x illustrate "the nature (though not necessarily the typical magnitude)" of the gains. — [Google Cloud blog](https://cloud.google.com/blog/products/networking/tcp-bbr-congestion-control-comes-to-gcp-your-internet-just-got-faster)

### Inferences
- **(a) The app can, without admin:**
  - Leave SO_RCVBUF unset.
  - Keep several large overlapped or async receives outstanding (for example via IOCP or the RIO-free default path) so the socket buffer drains promptly.
  - Use large read buffers (256 KB to 1 MB) per connection.
  - Reuse warm keep-alive connections across segments (avoids handshakes and slow start).
  - Disable Nagle (TCP_NODELAY). This is irrelevant to download throughput, though harmless.
- **Congestion control is mostly the sender's choice.** For downloads, the server's congestion control (often BBR at Google, Cloudflare and others) matters far more than the client's. Switching the Windows client to BBR2 mainly affects uploads and ACK behavior. That is an inference from how TCP works: the receiver doesn't run the congestion window.
- **(b) Admin or system level:** autotuning level, the congestion provider (BBR2), RSS/RSC, and TCP template settings. An app should **not** change these silently. At most it can offer a diagnostic: "autotuning is set to disabled/restricted; restore to normal?" with an elevated helper and the exact `netsh` command shown.
- **(c) Myths:**
  - "TCP Optimizer"-style registry tweaks such as TcpWindowSize, GlobalMaxTcpWindowSize and TcpAckFrequency are pre-Vista concepts. Since Vista the receive window is autotuned, and the old static keys are not how modern Windows sizes windows.
  - Disabling autotuning reduces throughput on high-BDP paths.
  - Forcing BBR2 client-side risks app breakage for little download benefit.
  - The "experimental" autotuning level only matters for extreme BDP paths.

### Gaps
- I found no Microsoft document stating whether a per-socket congestion-control choice is exposed to Win32 apps (Linux has TCP_CONGESTION). None was found, which suggests it isn't.
- No official Microsoft statement on BBR2 being "supported" vs. "experimental" in late 2026 was found. Sources are community guides and Q&A.
- I did not verify the current behavior of the TCP Fast Open client API (TCP_FASTOPEN via ConnectEx) on Windows 11. netsh shows Fast Open enabled by default, but the gain for bulk downloads is negligible since it only saves one RTT at connect.

---

## 4. HTTP/1.1 multiple connections vs. HTTP/2 vs. HTTP/3 (QUIC) for bulk throughput

### Takeaway
For bulk file throughput, several HTTP/1.1 (or HTTP/2) range requests over separate TCP connections remain the most robust choice. HTTP/2 multiplexing puts all streams in one TCP congestion window, so it gets no parallel-flow benefit. HTTP/3/QUIC trails TCP at high bandwidth because of user-space UDP processing CPU cost: measured as up to 45% lower throughput over fast links. On Windows, MsQuic plus UDP offloads (USO, and URO in 24H2) narrow but do not erase the gap.

### Cited Findings
- **"QUIC is not Quick Enough over Fast Internet" (arXiv 2310.09423, WWW 2024).** On fast links, the QUIC stack's data rate was up to 45.2% lower than TCP+TLS+HTTP/2 for file downloads. In Chrome, QUIC fell behind HTTP/2 above roughly 500 Mbps. The authors attribute the gap largely to receiver-side UDP packet processing and higher CPU. — [arXiv abs](https://arxiv.org/abs/2310.09423?context=cs); [HTML v2](https://arxiv.org/html/2310.09423v2)
- **IFIP Networking 2025.** On 10 Gbit/s links, TCP and raw UDP can saturate the link, while the tested QUIC implementations stayed below TCP and used much more CPU. — [IFIP Networking 2025 paper](https://networking.ifip.org/2025/images/Net25_papers/1571125566.pdf)
- **Older measurement work** found HTTP/3 slightly slower than HTTP/2 in some setups and mixed results overall. — [arXiv 2004.01978](https://arxiv.org/pdf/2004.01978)
- **HTTP/2 single connection vs. parallel TCP under loss.** H2-Parallel, which uses multiple TCP connections for HTTP/2, reduced average page load time by 55% under high loss using 2 parallel connections. With low loss, single-connection SPDY/H2 performs better. — [IFIP CNSM 2016](https://dl.ifip.org/index.html/db/conf/cnsm/cnsm2016/1570287809.pdf)
- **MsQuic on Windows.** Microsoft added UDP send segmentation and receive coalescing support, which "greatly increased bulk throughput." Single-connection upload went from 1.67 Gbps (July 2020) to as high as 7.99 Gbps. — [Microsoft Networking Blog: Making MsQuic blazing fast](https://techcommunity.microsoft.com/blog/networkingblog/making-msquic-blazing-fast/2268963)
- **URO (UDP Receive Segment Coalescing Offload)** starts in Windows 11 24H2 and reduces "CPU cost to process packets in high-bandwidth flows, resulting in higher throughput and fewer cycles per byte." It needs NIC and driver support, and NDIS disables it if a non-URO-aware filter driver (for example some VPN or AV drivers) is bound. — [Microsoft Learn: URO](https://learn.microsoft.com/en-us/windows-hardware/drivers/network/udp-rsc-offload). USO has been supported since Windows 10 2004. — [Microsoft Learn: USO](https://learn.microsoft.com/en-us/windows-hardware/drivers/network/udp-segmentation-offload-uso-)

### Inferences
- **Default to HTTP/1.1 (or HTTP/2 with one stream per connection) and multiple TCP connections for segmented downloads.** If the server negotiates HTTP/2, opening N separate connections (not N streams on one) is what yields the parallel-flow benefit. Note that some servers or CDNs coalesce or limit H2 connections per client.
- **HTTP/3 is not a speed lever for bulk downloads on Windows** above about 500 Mbps. It may help on lossy mobile or Wi-Fi paths (no TCP head-of-line blocking, connection migration on network change), but no download-manager-specific benchmark was found. Make it opt-in or experimental.
- **Head-of-line blocking** matters little for a single bulk stream, since every byte is needed in order anyway. It mostly matters for multiplexed web pages.

### Gaps
- No benchmark specific to Windows/MsQuic download throughput vs. Windows TCP on consumer Wi-Fi was found.
- Most QUIC benchmarks are Linux-based. Windows CPU cost per byte for QUIC client receive was not quantified in sources found.

---

## 5. Wi-Fi specifics: what limits Wi-Fi speed and what an app can legitimately do

### Takeaway
An app cannot make the radio faster. Wi-Fi throughput is set by signal (RSSI/MCS), band, channel width, interference and airtime contention, and real TCP throughput is typically about 60 to 70% of the negotiated PHY rate in good conditions, much less in poor ones. What the app **can** do:
- Read live link quality through the documented WLAN API: PHY type, link quality %, which maps to RSSI -100 to -50 dBm, Rx/Tx rate, and Wi-Fi 7 MLO links.
- Warn and suggest fixes, such as moving to 5/6 GHz, getting closer, using Ethernet, or plugging in.
- Prevent sleep during downloads.
- Opt out of EcoQoS throttling.

Adapter power plans and driver settings require admin or Device Manager and are often locked on modern Windows. Bonding Wi-Fi with Ethernet for one download is possible in principle (bind connections to different interfaces) but is a niche feature with real caveats.

### Cited Findings
- **PHY rate vs. real throughput.** Cisco's planning rule is "Expected throughput = Data Rate x 0.65" for 802.11ac and "Data Rate x 0.7" for 802.11ax, assuming about 65% MAC efficiency at the highest MCS. — [Cisco 802.11ac/ax throughput testing](https://www.cisco.com/c/en/us/support/docs/wireless-mobility/wireless-lan-wlan/212892-802-11ac-wireless-throughput-testing-and.html)
- **Measured Wi-Fi 6.** A 2024 IFIP Networking study on commercial hardware measured about 1.63 to 1.69 Gbps at 160 MHz vs. about 0.93 Gbps at 80 MHz. 160 MHz throughput "drops fast" with AP-client distance. — [IFIP Networking 2024](https://dl.ifip.org/db/conf/networking/networking2024/1571003562.pdf)
- **Wider channels.** Going from 80 to 160 MHz gave about 70% more throughput, not 2x. — [Interline Wi-Fi 6 vs Wi-Fi 7 test](https://interline.pl/Tests-and-Comparisionson/Wi-Fi-6-vs-Wi-Fi-7-160-MHz-vs-320-MHz)
- **Lower-quality consumer guidance.** A 300 Mbps link rate typically gives 50 to 90 Mbps at TCP/UDP. — [Netgear KB](https://kb.netgear.com/en_US/19668/)
- **WLAN API: real-time connection quality.** `WlanQueryInterface(..., wlan_intf_opcode_realtime_connection_quality, ...)` returns `WLAN_REALTIME_CONNECTION_QUALITY`, with these fields:
  - `dot11PhyType`
  - `ulLinkQuality`: 0 to 100. 0 corresponds to -100 dBm and 100 to -50 dBm, linear in between.
  - `ulRxRate`, `ulTxRate`
  - `bIsMLOConnection` and `ulNumLinks`
  - `linksInfo[]`, with per-link `lRssi` and `ulChannelCenterFrequencyMhz`, so the band can be derived from frequency

  The doc carries a "prerelease" notice and includes sample code checking link speed sufficiency. — [Microsoft Learn: WLAN_REALTIME_CONNECTION_QUALITY](https://learn.microsoft.com/en-us/windows/win32/api/wlanapi/ns-wlanapi-wlan_realtime_connection_quality)
- **RSSI opcode.** `wlan_intf_opcode_rssi` returns a LONG RSSI. `wlan_intf_opcode_current_connection` returns ERROR_INVALID_STATE when disconnected. — [Microsoft Learn: WLAN_INTF_OPCODE](https://learn.microsoft.com/en-us/windows/win32/api/wlanapi/ne-wlanapi-wlan_intf_opcode)
- **Location-consent gating (Windows 11 24H2+).** WLAN APIs that expose BSSID or location-revealing data, such as `WlanGetNetworkBssList`, return access denied without location consent, and `netsh wlan` commands are affected too. The realtime connection quality opcode omits location-sensitive data and so does not need location access. — [Microsoft Learn: Wi-Fi access location changes](https://learn.microsoft.com/en-us/windows/win32/nativewifi/wi-fi-access-location-changes); [ElevenForum: netsh wlan access denied](https://www.elevenforum.com/t/netsh-wlan-query-access-is-denied.45302/latest); [Microsoft Learn: WLAN_INTF_OPCODE (zh-tw)](https://learn.microsoft.com/zh-tw/windows/win32/api/wlanapi/ne-wlanapi-wlan_intf_opcode)
- **Adapter power and driver settings (Intel/Dell).**
  - Intel: "Maximum Performance" favors performance over power saving but drains battery faster. Intel also notes that recent Windows 10/11 versions disable access to the wireless adapter's Advanced Power Options.
  - MIMO Power Save (SMPS) keeps one antenna idle to save power.
  - Roaming Aggressiveness sets the signal threshold at which the adapter starts scanning for another AP.
  - Intel "strongly recommends not to modify" default wireless power settings.

  — [Intel support 000005585](https://www.intel.com/content/www/us/en/support/articles/000005585/network-and-i-o/wireless-networking.html)
  - Dell recommends Roaming Aggressiveness Lowest or Medium-Low (Medium for business networks with multiple APs), Transmit Power Highest, and disabling Throughput Booster. — [Dell KB 000132395](https://www.dell.com/support/kbdoc/en-us/000132395/)
- **Preventing sleep (a).** `SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED)` keeps the system in the working state by resetting the idle timer. Microsoft guidance is to use it only for active operations such as file transfers and clear it when done, since holding it continuously drains battery. — [Microsoft Learn: SetThreadExecutionState](https://learn.microsoft.com/windows/win32/api/winbase/nf-winbase-setthreadexecutionstate); [Microsoft Learn: About power management](https://learn.microsoft.com/en-ie/Windows/Win32/power/about-power-management). A user report says calls without ES_CONTINUOUS don't hold on Windows 11. — [Microsoft Q&A](https://learn.microsoft.com/en-us/answers/questions/999348/setthreadexecutionstate-without-es-continuous-does). A secondary source says no supported mechanism exempts a Win32 app from Modern Standby, which begins when the user closes the lid or presses power. — [ittrip guide](https://en.ittrip.xyz/?p=44998)
- **EcoQoS opt-out (a, no admin; Windows 8+ API, EcoQoS level in Windows 11).**
  - Call `SetProcessInformation(GetCurrentProcess(), ProcessPowerThrottling, ...)` with `ControlMask = PROCESS_POWER_THROTTLING_EXECUTION_SPEED` and `StateMask = 0` to force HighQoS (throttling off).
  - Without an explicit choice, "the system will use its own heuristics" to infer QoS. Windows 11 may also ignore timer-resolution requests of occluded or minimized processes.
  - The call needs only PROCESS_SET_INFORMATION on your own process.

  — [Microsoft Learn: SetProcessInformation](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-setprocessinformation)
- **Bonding Wi-Fi with Ethernet or cellular (Speedify/Connectify).** Speedify splits traffic per-packet across links via a cloud "Speed Server" relay. Speedify contrasts this with load balancers that split "at a per-socket level." — [Speedify: Channel bonding explained](https://speedify.com/?p=12482); [How Speedify works](https://speedify.com/how-it-works/). PCWorld's independent test found bonding "did not help download speeds at all" (uploads improved) and even reduced download speeds. — [PCWorld review](https://www.pcworld.com/article/3256210/security/speedify-vpn-review.html). Windows NIC teaming only joins links to the same switch or router, so it can't combine two ISPs (vendor-sourced claim). — [Speedify Windows guide](https://speedify.com/blog/combining-internet-connections/windows-11-channel-bonding-guide/)

### Inferences
- **(a) No admin:**
  - Show a Wi-Fi panel with band (from center frequency: 2.4, 5 or 6 GHz), PHY (Wi-Fi 4/5/6/6E/7 from `dot11PhyType`), RSSI in dBm, link quality, Rx rate and MLO status.
  - Compare download throughput against about 0.6 to 0.7 x Rx rate. If close, tell the user "Wi-Fi is the bottleneck, not the server." Otherwise suggest it's the ISP or server.
  - Warn on 2.4 GHz, RSSI below about -67 dBm (a common rule-of-thumb threshold, not sourced above), battery saver, or metered connection.
  - Hold ES_CONTINUOUS | ES_SYSTEM_REQUIRED only while downloads are active.
  - Opt out of EcoQoS for the network and IO threads.
  - Use the realtime connection quality opcode to avoid the 24H2 location-consent prompt.
- **(b) Admin or system:** adapter power plan, roaming aggressiveness, transmit power, MIMO power save (Device Manager or registry, driver-specific, often hidden), and Windows power plan changes. An app may *link* the user to these settings with explanations rather than change them.
- **Multi-interface aggregation (a, technically possible).** On Windows, binding each TCP socket to a specific local interface IP before connect (`bind()` to the Wi-Fi adapter's address vs. the Ethernet adapter's address) can route different range segments over different links, as a per-socket load balancer. Whether traffic actually leaves via the bound interface depends on routing and the weak/strong host model. It needs testing (no source verified this behavior). Gains are only real when both links have independent upstream bandwidth (for example Wi-Fi to ISP A plus a phone tether). If Wi-Fi and Ethernet go to the same router and ISP, the WAN is the bottleneck and bonding adds nothing.
- **(c) Myths:**
  - An app cannot "boost Wi-Fi signal."
  - "Wi-Fi booster" apps that only tweak priorities don't change radio rates.
  - More connections do not fix poor RSSI. They compete for the same airtime.

### Gaps
- No source confirmed whether Windows routes traffic out of a non-default interface when a socket is bound to that interface's IP (strong vs. weak host model on Windows 10/11 client SKUs). Testing is required.
- No authoritative, current source on detecting "metered connection" was retrieved. `Windows.Networking.Connectivity` `ConnectionCost` is the known API but was not fetched here.
- No source on Windows' "Delivery Optimization" or background updates competing for bandwidth.
- No measured data on Windows' network power throttling of background or minimized Win32 apps affecting download speed. The EcoQoS doc concerns CPU, not network.

---

## 6. CPU and disk bottlenecks at high speeds (1 to 10 Gbps) and antivirus

### Takeaway
At multi-gigabit rates the limits shift to CPU (TLS decryption, user-space packet processing, especially QUIC), memory copies, disk write patterns and real-time antivirus scanning. TCP with kernel offloads (RSS/RSC) is the cheapest path on Windows. Writing many small random chunks, or making Defender rescan partial files, can bottleneck before the network does.

### Cited Findings
- QUIC implementations on 10 Gbit/s links stayed below TCP throughput and used significantly more CPU. — [IFIP Networking 2025](https://networking.ifip.org/2025/images/Net25_papers/1571125566.pdf)
- Receive-side UDP processing in the kernel is a major cost for QUIC. — [arXiv 2310.09423](https://arxiv.org/pdf/2310.09423)
- RSS and RSC (receive segment coalescing) are on by default in Windows per `netsh int tcp show global` output. — [Microsoft Learn archive](https://learn.microsoft.com/en-us/archive/blogs/netgeeks/a-word-about-autotuninglevel-tcp-receive-auto-tuning-level-explained)
- **aria2 disk handling.** A 16 MiB default disk cache reduces disk I/O. `falloc` preallocation is near-instant on NTFS, while `trunc` does not prevent fragmentation. mmap is optional. — [aria2c manual](https://aria2.github.io/manual/en/html/aria2c.html)
- **Defender.** Dev Drive "performance mode" defers Defender scanning until after file operations complete, but requires a trusted Dev Drive with real-time protection on. Microsoft's 30% figure is for build times, not downloads. Folder exclusions apply only to real-time scanning and reduce protection. — [Microsoft Learn: Defender performance mode](https://learn.microsoft.com/en-us/defender-endpoint/microsoft-defender-endpoint-antivirus-performance-mode)

### Inferences
- **(a) No admin:**
  - Preallocate the file once using SetFileValidData (needs privilege, so it's (b)) or SetEndOfFile/extend (no admin) to avoid fragmentation.
  - Use large aligned writes (1 to 4 MiB) via a write-behind buffer per segment, with overlapped I/O.
  - Write to a temporary file and rename on completion so AV scans the finished file once. This is a common pattern, not sourced.
  - Use OS TLS (SChannel) or a well-optimized TLS library with AES-NI.
  - Avoid per-byte progress callbacks.
- **(b) Admin or system:** Defender exclusions and Dev Drive setup are user or admin choices. Never auto-add AV exclusions: it's a security risk and a red flag for AV vendors.
- **(c) Myths:** "Disable antivirus to download faster" helps only when disk-bound at very high rates. It's not a general speed fix.

### Gaps
- No benchmark found quantifying Defender real-time scanning overhead on large sequential downloads, or TLS CPU cost per Gbps on typical consumer CPUs under Windows.

---

## 7. Measuring and displaying speed accurately, and built-in diagnostics

### Takeaway
I found no authoritative source specific to download-manager speed display. Standard practice is an exponentially weighted moving average (EWMA) over byte counters sampled at a fixed interval, with ETA computed from the smoothed rate. Built-in diagnostics are best framed as localizing the bottleneck (Wi-Fi link vs. ISP vs. server) using the WLAN API data above and multi-connection probes.

### Cited Findings
- The WLAN realtime quality API exposes Rx/Tx rate and link quality suitable for live display and for a "link-speed sufficient?" check. Microsoft's sample code does exactly such a threshold comparison. — [Microsoft Learn: WLAN_REALTIME_CONNECTION_QUALITY](https://learn.microsoft.com/en-us/windows/win32/api/wlanapi/ns-wlanapi-wlan_realtime_connection_quality)
- Cisco's 0.65 to 0.7 x PHY-rate factor gives the expected-throughput ceiling to compare against. — [Cisco](https://www.cisco.com/c/en/us/support/docs/wireless-mobility/wireless-lan-wlan/212892-802-11ac-wireless-throughput-testing-and.html)
- Wired 1 Gbps Ethernet typically tops out around 940 to 950 Mbps of TCP goodput, about 5% protocol overhead (secondary blog source). — [McCann Tech](https://evanmccann.net/blog/2021/6/understanding-6-ghz-wifi-speed)

### Inferences
- **Display.**
  - Sample total bytes every 250 to 500 ms and compute instantaneous rate = Δbytes/Δt.
  - Smooth with an EWMA (for example α of about 0.2 to 0.3 per 500 ms sample, about a 2 to 3 s time constant). Show the smoothed value, and use a longer window (about 10 to 20 s) for ETA to stop it jumping.
  - Display in both MB/s and Mbps. Users compare against ISP Mbps plans, and confusing the two is the most common "slow download" complaint.
- **Diagnostics wizard.**
  1. Wi-Fi link check: band, RSSI, PHY rate, and expected ceiling.
  2. Single-connection vs. 8-connection throughput test against a neutral large-file endpoint. A large gain points to per-connection limits or high RTT; no gain means the bottleneck is local or the ISP.
  3. Compare against the Wi-Fi ceiling.
  4. Check power state (battery saver, EcoQoS) and whether autotuning is non-default (read-only `netsh`/`Get-NetTCPSetting`, no admin needed to read).
  5. Disk write speed test to the target folder.

### Gaps
- No primary source found on IDM's, FDM's or aria2's speed-smoothing algorithms.
- The ToS of public speed-test endpoints (for example Cloudflare's speed.cloudflare.com, Ookla) for embedding in third-party apps was not researched. Use your own test files or ones explicitly licensed for this use.
- Whether `Get-NetTCPSetting` or the read side of `netsh int tcp show global` works without elevation was not verified from a source.
