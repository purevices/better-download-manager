# Browser extension privacy

Better Download Manager connects the browser to the Windows app on this PC. It has no analytics service or BDM account. The desktop app contacts the download hosts you choose. A URL can contain a private access token. Treat the profile, download history and Windows file metadata as sensitive.

## Capture controls

- Turn off **Auto-capture** to choose downloads manually. Alt-click bypasses capture once for direct links. Automatic capture skips private downloads. File patterns, minimum size and site or address exclusions are stored in browser-local storage.
- **Forward cookies and Referer** sends matching cookies for the target URL and an applicable referrer to the local connector. Turn it off to omit both. Signed-in downloads may then fail. The desktop protects saved request headers and cookie data with Windows DPAPI. This protection does not cover the entire SQLite database.
- Form downloads detected as POST stay in the browser. The extension briefly remembers response URLs and methods to identify them. Optional progress tracking sends only an opaque ID, filename, byte counts and state to the desktop. BDM does not read the submitted form body.
- **Files on this page** runs when you press Find. It checks links, images, player elements or resource names in the current page. You choose which results to send. The browser may restrict access on some pages.

## Permissions

| Permission | Purpose |
|---|---|
| Downloads | Inspect transfers, pause eligible captures and return failed handoffs to the browser when fallback is enabled. |
| HTTP and HTTPS site access, cookies | Match download sources and supply target-specific session data when enabled. |
| Web requests | Recognize form responses without requesting their bodies. |
| Tabs, active tab, scripting | Identify the current site, reopen an expired download page and run a scan requested from the popup. |
| Context menus | Send a link from a page to the desktop app. |
| Native messaging | Communicate with the local Windows app. |
| Storage, alarms, notifications | Save preferences, refresh status and report capture outcomes. |

To disconnect, remove the connector through the desktop setup sheet and uninstall the extension from your browser. Remove individual entries from the desktop queue to remove their history. Deleting files from disk is a separate action.
