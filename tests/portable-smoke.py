"""Windows-only smoke test. Use a fresh portable profile, pipe and loopback origin."""
import ctypes
from ctypes import wintypes
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import shutil
import sqlite3
import struct
import subprocess
import sys
import tempfile
import threading
import time
import uuid


PAYLOAD = bytes(range(256)) * 4096 + b"BDM"
EXTENSION_ID = "obiabnhgpjjgdpiihpedpiedoockglmi"
user32 = ctypes.WinDLL("user32", use_last_error=True)
callback_type = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
user32.PostMessageW.argtypes = (wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM)
user32.IsWindowVisible.argtypes = (wintypes.HWND,)
user32.GetWindowThreadProcessId.argtypes = (wintypes.HWND, ctypes.POINTER(wintypes.DWORD))
user32.GetWindowTextW.argtypes = (wintypes.HWND, wintypes.LPWSTR, ctypes.c_int)


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(200)
        self.send_header("Content-Length", str(len(PAYLOAD)))
        self.send_header("Content-Type", "application/octet-stream")
        self.end_headers()
        self.wfile.write(PAYLOAD)


def find_window(pid):
    windows = []

    @callback_type
    def visit(hwnd, _):
        owner = wintypes.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value == pid:
            title = ctypes.create_unicode_buffer(256)
            user32.GetWindowTextW(hwnd, title, len(title))
            if title.value == "Better Download Manager":
                windows.append(hwnd)
        return True

    user32.EnumWindows(visit, 0)
    return windows[0] if windows else None


def wait_for(test, label, timeout=20):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        value = test()
        if value:
            return value
        time.sleep(0.1)
    raise TimeoutError(label)


def get_state(exe, env):
    body = json.dumps({"id": 1, "op": "get_state", "extensionId": EXTENSION_ID}).encode()
    frame = struct.pack("<I", len(body)) + body
    result = subprocess.run(
        [exe, f"chrome-extension://{EXTENSION_ID}/", "--parent-window=0"],
        env=env, input=frame, capture_output=True, timeout=8, check=True,
    ).stdout
    assert struct.unpack("<I", result[:4])[0] == len(result) - 4
    response = json.loads(result[4:])
    assert response["ok"], response.get("error")
    return response["data"]


def run(source):
    assert "-portable-" in source.name and source.suffix == ".exe"
    root = Path(tempfile.mkdtemp(prefix="portable-test-", dir=Path("src-tauri/target").resolve()))
    print("Disposable test profile", root, flush=True)
    exe = Path(shutil.copyfile(source, root / source.name))
    data = root / "data"
    data.mkdir()
    files = root / "test files"
    files.mkdir()
    with sqlite3.connect(data / "downloads.sqlite3") as db:
        db.execute("CREATE TABLE settings(id INTEGER PRIMARY KEY CHECK(id = 1), data TEXT NOT NULL)")
        settings = dict(downloadDir=str(files), notifications=False, preventSleep=False,
                        closeToTray=False, monitorClipboard=False, checkUpdates=False)
        db.execute("INSERT INTO settings VALUES (1, ?)", (json.dumps(settings),))
    db.close()
    env = dict(os.environ, BDM_PIPE_NAME=r"\\.\pipe\bdm-smoke-" + uuid.uuid4().hex)
    with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        proc = subprocess.Popen([exe, "--minimized"], env=env)
        try:
            hwnd = wait_for(lambda: find_window(proc.pid), "window missing")
            wait_for(lambda: get_state(exe, env).get("appRunning"), "host not running")
            wait_for(lambda: (data / "WebView2").is_dir(), "portable WebView2 data missing")
            assert not user32.IsWindowVisible(hwnd), "minimized startup exposed the window"
            state = get_state(exe, env)
            assert not state["downloads"]
            print("Minimized launch, isolated WebView2 and native host passed", state["version"], flush=True)
            address = f"http://127.0.0.1:{server.server_port}/probe.bin?secret=redacted"
            subprocess.run([exe, address], env=env, timeout=12, check=True)
            wait_for(lambda: user32.IsWindowVisible(hwnd), "second launch did not reveal first")
            file = files / "probe.bin"
            wait_for(file.is_file, "target did not finish")
            assert file.read_bytes() == PAYLOAD
            state = get_state(exe, env)
            assert len(state["downloads"]) == 1 and "redacted" not in json.dumps(state)
            assert state["downloads"][0]["status"] == "completed"
            assert proc.poll() is None
            print("Single-instance URL handoff, file bytes and popup privacy passed", flush=True)
            assert user32.PostMessageW(hwnd, 0x0010, 0, 0)
            assert proc.wait(timeout=15) == 0
            assert not get_state(exe, env)["appRunning"]
            print("Window close with tray disabled and clean shutdown passed")
        finally:
            if proc.poll() is None:
                proc.terminate()
                proc.wait(timeout=10)
            server.shutdown()


if __name__ == "__main__":
    run(Path(sys.argv[1]).resolve(strict=True))
