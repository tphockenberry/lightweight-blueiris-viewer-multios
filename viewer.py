"""Native Blue Iris camera wall. No local web server or browser."""
import hashlib
import json
import math
import os
import queue
import re
import ssl
import threading
import time
from collections import deque
from pathlib import Path
from urllib.error import HTTPError
from urllib.parse import quote, urlencode, urlsplit, urlunsplit, urljoin
from urllib.request import Request, build_opener, HTTPRedirectHandler, HTTPSHandler, ProxyHandler

VERSION = "0.0.4"
MAX_FRAME = 8 * 1024 * 1024
MAX_JSON = 1024 * 1024
MAX_PIXELS = 32_000_000

def server_url(value):
    u = urlsplit(value.strip())
    if u.scheme not in ("http", "https") or not u.hostname or u.username is not None or u.password is not None or u.query or u.fragment:
        raise ValueError("Enter an HTTP(S) Blue Iris URL without credentials, query or fragment.")
    _ = u.port
    return urlunsplit((u.scheme, u.netloc, u.path.rstrip("/") + "/", "", ""))

def integer(value, low, high, default):
    try:
        return max(low, min(high, int(value)))
    except (ValueError, TypeError, OverflowError):
        return default

def check_jpeg(data):
    if not (4 <= len(data) <= MAX_FRAME and data[:2] == b"\xff\xd8" and data[-2:] == b"\xff\xd9"):
        raise ValueError("Incomplete JPEG.")
    return data

def read_bounded(response, limit):
    data = response.read(limit + 1)
    if len(data) > limit:
        raise ValueError("Response exceeds size limit.")
    return data

def cameras_from(data):
    if not isinstance(data, list):
        raise ValueError("Invalid camera list.")
    data = [c for c in data if isinstance(c, dict)]
    group = next((c for c in data if isinstance(c.get("group"), list)), {})
    defs = {c["optionValue"]: c for c in data if isinstance(c.get("optionValue"), str) and not isinstance(c.get("group"), list)}
    ids = group.get("group", list(defs))
    gw, gh = group.get("width", 0), group.get("height", 0)
    valid = isinstance(gw, (int, float)) and isinstance(gh, (int, float)) and gw > 0 and gh > 0
    rects = group.get("rects") or []
    result = []
    seen = set()
    for index, ident in enumerate(ids):
        if not isinstance(ident, str) or not ident or len(ident) > 256 or ident in seen:
            continue
        seen.add(ident)
        d = defs.get(ident, {})
        r = rects[index] if isinstance(rects, list) and index < len(rects) else None
        rect = None
        if valid and isinstance(r, list) and len(r) == 4 and all(isinstance(x, (int, float)) and math.isfinite(x) for x in r):
            x1, y1, x2, y2 = r
            if 0 <= x1 < x2 <= gw and 0 <= y1 < y2 <= gh:
                rect = (x1/gw, y1/gh, (x2-x1)/gw, (y2-y1)/gh)
        result.append({"id": ident, "name": str(d.get("optionDisplay") or d.get("display") or ident),
                       "width": integer(d.get("width"), 1, 16384, 1920),
                       "height": integer(d.get("height"), 1, 16384, 1080), "rect": rect})
        if len(result) == 64:
            break
    return result, gw/gh if valid else 16/9

class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None

class Client:
    def __init__(self, url, username="", password="", ca_file=""):
        self.base = server_url(url)
        self.username, self.password = username, password
        self.session = ""
        self.lock = threading.Lock()
        context = ssl.create_default_context(cafile=ca_file or None)
        self.opener = build_opener(ProxyHandler({}), NoRedirect(), HTTPSHandler(context=context))
        self.closed = threading.Event()

    def close(self):
        self.closed.set()
        self.password = ""
        self.session = ""

    def request(self, path, body=None):
        if self.closed.is_set():
            raise RuntimeError("Disconnected.")
        headers = {"User-Agent": "Lightweight-BlueIris-Viewer/" + VERSION}
        session = self.session
        if session:
            headers["Cookie"] = "session=" + session
        if body is not None:
            headers["Content-Type"] = "application/json"
        req = Request(urljoin(self.base, path), data=json.dumps(body).encode() if body is not None else None, headers=headers)
        return self.opener.open(req, timeout=15)

    def json(self, body):
        with self.request("json", body) as response:
            return json.loads(read_bounded(response, MAX_JSON))

    def login(self, expired=None):
        with self.lock:
            if self.closed.is_set():
                raise RuntimeError("Disconnected.")
            if expired is not None and self.session and self.session != expired:
                return
            self.session = ""
            challenge = self.json({"cmd": "login"}).get("session")
            if not isinstance(challenge, str) or not re.fullmatch(r"[A-Za-z0-9_-]{1,256}", challenge):
                raise ValueError("Invalid login challenge.")
            digest = hashlib.md5((self.username + ":" + challenge + ":" + self.password).encode(), usedforsecurity=False).hexdigest()
            answer = self.json({"cmd": "login", "session": challenge, "response": digest})
            if answer.get("result") != "success":
                raise ValueError("Blue Iris login failed.")
            session = answer.get("session") or challenge
            if not isinstance(session, str) or not re.fullmatch(r"[A-Za-z0-9_-]{1,256}", session):
                raise ValueError("Invalid session.")
            if self.closed.is_set():
                raise RuntimeError("Disconnected.")
            self.session = session

    def cameras(self):
        result = None
        try:
            result = self.json({"cmd": "camlist", "session": self.session})
        except HTTPError as error:
            code = error.code
            error.close()
            if code not in (301, 302, 303, 307, 308, 401, 403):
                raise
        if not result or result.get("result") != "success":
            self.login()
            result = self.json({"cmd": "camlist", "session": self.session})
        if result.get("result") != "success":
            raise ValueError("Camera access denied.")
        return cameras_from(result.get("data"))

    def image(self, ident, width, quality):
        query = {}
        if width:
            query["w"] = width
        if quality:
            query["q"] = quality
        with self.request("image/" + quote(ident, safe="") + "?" + urlencode(query)) as response:
            return check_jpeg(read_bounded(response, MAX_FRAME))

def mjpeg_frames(response, stop):
    """Parse Blue Iris multipart JPEG with Content-Length and bounded headers."""
    while not stop.is_set():
        headers = {}
        total = 0
        while True:
            line = response.readline(16385)
            total += len(line)
            if not line:
                raise EOFError("Stream ended.")
            if total > 16384:
                raise ValueError("MJPEG header too large.")
            if line in (b"\r\n", b"\n"):
                if headers:
                    break
                continue
            if b":" in line:
                key, value = line.split(b":", 1)
                headers[key.strip().lower()] = value.strip()
        length = int(headers.get(b"content-length", b"0"))
        if not 4 <= length <= MAX_FRAME:
            raise ValueError("Unsupported MJPEG part length.")
        frame = response.read(length)
        if len(frame) != length:
            raise EOFError("Incomplete MJPEG part.")
        yield check_jpeg(frame)

class History:
    def __init__(self, limit, duration):
        self.limit, self.duration = limit, duration
        self.items = deque()
        self.size = 0

    def prune(self, now):
        while self.items and (self.size > self.limit or self.items[0][1] < now - self.duration):
            self.size -= len(self.items.popleft()[2])

    def add(self, ident, stamp, data):
        if self.duration > 0 and len(data) <= self.limit:
            self.items.append((ident, stamp, data))
            self.size += len(data)
        self.prune(stamp)

    def at(self, ident, stamp):
        for camera, t, data in reversed(self.items):
            if camera == ident and t <= stamp:
                return t, data
        return None

    @property
    def oldest(self):
        return self.items[0][1] if self.items else None

class Engine:
    def __init__(self, config, password):
        self.config = config.copy()
        self.client = Client(config["url"], config["username"], password, config.get("ca_file", ""))
        self.stop_event = threading.Event()
        self.lock = threading.RLock()
        self.cameras, self.aspect = [], 16/9
        self.hidden = set(config.get("hidden", []))
        self.focus = ""
        self.widths = {}
        self.latest, self.errors = {}, {}
        self.history = History(config["memory"] * 1048576, config["minutes"] * 60 if config["replay"] else 0)
        self.frames = self.bytes = 0

    def start(self):
        self.cameras, self.aspect = self.client.cameras()
        if not self.cameras:
            raise ValueError("No accessible cameras.")
        if not self.stop_event.is_set():
            for camera in self.cameras:
                threading.Thread(target=self.loop, args=(camera["id"],), daemon=True).start()

    def stop(self):
        self.stop_event.set()
        self.client.close()
        with self.lock:
            self.latest.clear()
            self.history = History(0, 0)

    def view(self, hidden, focus, widths):
        with self.lock:
            self.hidden, self.focus, self.widths = set(hidden), focus, dict(widths)

    def settings(self, ident):
        with self.lock:
            return ident in self.hidden, self.widths.get(ident, 0), self.config["interval"]/1000 + (1 if self.focus and self.focus != ident else 0)

    def save(self, ident, data):
        with self.lock:
            if self.stop_event.is_set() or ident in self.hidden:
                return
            stamp = time.monotonic()
            self.latest[ident] = stamp, data
            self.history.add(ident, stamp, data)
            self.errors.pop(ident, None)
            self.frames += 1
            self.bytes += len(data)

    def loop(self, ident):
        failures = 0
        while not self.stop_event.is_set():
            hidden, width, delay = self.settings(ident)
            if hidden:
                self.stop_event.wait(.25)
                continue
            session = self.client.session
            try:
                if self.config["mode"] == "mjpeg":
                    with self.client.request("mjpg/" + quote(ident, safe="") + "/video.mjpg") as response:
                        last = 0
                        until = time.monotonic() + 300
                        for data in mjpeg_frames(response, self.stop_event):
                            hidden, _, delay = self.settings(ident)
                            now = time.monotonic()
                            if hidden or now >= until or self.stop_event.is_set():
                                break
                            if now - last >= delay:
                                self.save(ident, data)
                                last = now
                                failures = 0
                else:
                    self.save(ident, self.client.image(ident, width, self.config["quality"]))
                failures = 0
            except Exception as error:
                if self.stop_event.is_set():
                    break
                auth = isinstance(error, HTTPError) and error.code in (301, 302, 303, 307, 308, 401, 403)
                if isinstance(error, HTTPError):
                    error.close()
                with self.lock:
                    self.errors[ident] = "Session expired; retrying" if auth else "Feed unavailable; retrying"
                if auth:
                    try:
                        self.client.login(session)
                    except Exception:
                        with self.lock:
                            self.errors[ident] = "Login failed; retrying"
                failures += 1
                delay = min(30, .5 * 2 ** min(failures, 6))
            self.stop_event.wait(delay)

    def frame(self, ident, target):
        with self.lock:
            return self.latest.get(ident) if target is None else self.history.at(ident, target)

    def status(self):
        with self.lock:
            self.history.prune(time.monotonic())
            return self.history.oldest, self.history.size, self.frames, self.bytes, dict(self.errors)

DEFAULTS = {"url": "", "username": "", "ca_file": "", "title": "Lightweight Blue Iris Viewer",
            "remember_credentials": True, "mode": "jpeg", "interval": 450, "quality": 0, "replay": False, "memory": 128,
            "minutes": 5, "columns": 0, "rows": 0, "fit": "grid", "resolution": "auto",
            "stall": 5, "day_filter": 0, "night_filter": 100, "night": False, "night_start": "20:00",
            "night_end": "06:00", "brightness": 50, "heartbeat": True, "hidden": [], "geometry": "1000x700"}

def config_path():
    if os.name == "nt":
        base = Path(os.environ.get("APPDATA", Path.home()))
    elif __import__("sys").platform == "darwin":
        base = Path.home() / "Library" / "Application Support"
    else:
        base = Path(os.environ.get("XDG_CONFIG_HOME", Path.home() / ".config"))
    return base / "lightweight-blueiris-viewer" / "settings.json"

def load_config():
    c = DEFAULTS.copy()
    try:
        data = json.loads(config_path().read_text(encoding="utf-8"))
        c.update({k: v for k, v in data.items() if k in c and isinstance(v, type(c[k]))})
    except (OSError, ValueError, AttributeError):
        pass
    return c

def save_config(config):
    path = config_path()
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(".tmp")
    tmp.write_text(json.dumps({k: config[k] for k in DEFAULTS}, indent=2), encoding="utf-8")
    tmp.replace(path)

# Only use an OS credential store; never fall back to plaintext.
CREDENTIAL_SERVICE = "Lightweight Blue Iris Viewer"
CREDENTIAL_ACCOUNT = "saved-connection"

def credential_backend():
    import sys
    if sys.platform == "win32":
        from keyring.backends.Windows import WinVaultKeyring
        return WinVaultKeyring()
    if sys.platform == "darwin":
        from keyring.backends.macOS import Keyring
        return Keyring()
    if sys.platform.startswith("linux"):
        from keyring.backends.SecretService import Keyring
        return Keyring()
    raise RuntimeError("No supported OS credential store.")

def saved_password(config):
    if not config.get("remember_credentials") or not config.get("url"):
        return None
    raw = credential_backend().get_password(CREDENTIAL_SERVICE, CREDENTIAL_ACCOUNT)
    if raw is None:
        return None
    data = json.loads(raw)
    if not isinstance(data, dict) or data.get("url") != server_url(config["url"]) or data.get("username") != config["username"]:
        return None
    password = data.get("password")
    return password if isinstance(password, str) else None

def remember_password(config, password):
    credential_backend().set_password(CREDENTIAL_SERVICE, CREDENTIAL_ACCOUNT,
        json.dumps({"url": server_url(config["url"]), "username": config["username"], "password": password}))

def forget_password():
    backend = credential_backend()
    if backend.get_password(CREDENTIAL_SERVICE, CREDENTIAL_ACCOUNT) is not None:
        backend.delete_password(CREDENTIAL_SERVICE, CREDENTIAL_ACCOUNT)

def dark_titlebar(window):
    # Keep native window management; opt into dark decorations on Windows 11.
    if os.name != "nt":
        return
    try:
        import ctypes
        from ctypes import wintypes
        window.update_idletasks()
        ancestor = ctypes.windll.user32.GetAncestor
        ancestor.argtypes = (wintypes.HWND, wintypes.UINT)
        ancestor.restype = wintypes.HWND
        hwnd = ancestor(window.winfo_id(), 2)
        if not hwnd:
            return
        dwm = ctypes.windll.dwmapi.DwmSetWindowAttribute
        dwm.argtypes = (wintypes.HWND, wintypes.DWORD, ctypes.c_void_p, wintypes.DWORD)
        dwm.restype = ctypes.c_long
        enabled = ctypes.c_int(1)
        if dwm(hwnd, 20, ctypes.byref(enabled), ctypes.sizeof(enabled)) != 0:
            dwm(hwnd, 19, ctypes.byref(enabled), ctypes.sizeof(enabled))
        for attr, rgb in ((34, 0x383838), (35, 0x202020), (36, 0xededed)):
            color = wintypes.DWORD(rgb)
            dwm(hwnd, attr, ctypes.byref(color), ctypes.sizeof(color))
    except (OSError, AttributeError, RuntimeError):
        pass

def dark_theme(root, ttk):
    bg, panel, field, text, border = "#151515", "#222222", "#101010", "#ededed", "#3d3d3d"
    root.configure(bg=bg)
    root.option_add("*TCombobox*Listbox.background", field)
    root.option_add("*TCombobox*Listbox.foreground", text)
    root.option_add("*TCombobox*Listbox.selectBackground", "#4a4a4a")
    root.option_add("*TCombobox*Listbox.selectForeground", text)
    style = ttk.Style(root)
    style.theme_use("clam")
    style.configure(".", background=panel, foreground=text, fieldbackground=field,
                    bordercolor=border, lightcolor=border, darkcolor=border,
                    troughcolor=field, selectbackground="#484848", selectforeground=text)
    style.configure("TButton", padding=(9, 6), background="#303030")
    style.map("TButton", background=[("pressed", "#171717"), ("active", "#424242")],
              foreground=[("disabled", "#858585")])
    style.configure("TEntry", insertcolor=text, padding=5)
    style.configure("TCombobox", padding=4, arrowcolor=text)
    style.map("TCombobox", fieldbackground=[("readonly", field)], foreground=[("readonly", text)],
              selectbackground=[("readonly", field)], selectforeground=[("readonly", text)])
    style.configure("TNotebook", background=bg, borderwidth=1)
    style.configure("TNotebook.Tab", background="#292929", padding=(12, 7))
    style.map("TNotebook.Tab", background=[("selected", "#3b3b3b"), ("active", "#333333")])
    style.configure("TCheckbutton", indicatorcolor=field)
    style.map("TCheckbutton", background=[("active", panel)], indicatorcolor=[("selected", "#737373")])
    style.configure("Horizontal.TScale", background="#303030", troughcolor=field)
    style.configure("Vertical.TScrollbar", background="#303030", arrowcolor=text)
    root.after_idle(lambda: dark_titlebar(root))

def is_night(now, start, end):
    if start == end:
        return False
    return start <= now < end if start < end else now >= start or now < end

def image_for_display(data, size, fill, red, brightness):
    from PIL import Image, ImageOps, ImageEnhance
    import io
    with Image.open(io.BytesIO(data)) as img:
        if img.width * img.height > MAX_PIXELS:
            raise ValueError("Image exceeds pixel limit.")
        img.draft("RGB", size)
        img = img.convert("RGB")
    if fill:
        img = img.resize(size, Image.Resampling.BILINEAR)
    else:
        img.thumbnail(size, Image.Resampling.BILINEAR)
    if red:
        r, g, b = img.split()
        factor = 1 - red / 100
        lut = [int(x * factor) for x in range(256)]
        img = Image.merge("RGB", (r, g.point(lut), b.point(lut)))
    if brightness != 100:
        img = ImageEnhance.Brightness(img).enhance(brightness / 100)
    return img

def main():
    import tkinter as tk
    from tkinter import ttk, messagebox
    from PIL import ImageTk
    root = tk.Tk()
    dark_theme(root, ttk)
    config = load_config()
    root.title(config["title"] + " " + VERSION)
    try:
        root.geometry(config["geometry"])
    except tk.TclError:
        root.geometry("1000x700")
    engine = None
    pending = None
    pending_remember = False
    results = queue.Queue()
    hidden = set(config["hidden"])
    focused = ""
    delay = 0.0
    paused = None
    tiles = {}
    fullscreen = False
    borderless = False
    closing = False
    message = tk.StringVar(value="Open Settings to connect.")
    stats = tk.StringVar(value="")
    position = tk.StringVar(value="LIVE")
    seek = tk.DoubleVar(value=0)
    heartbeat = tk.StringVar(value="")
    toolbar = ttk.Frame(root, padding=6)
    toolbar.pack(fill="x")
    wall = tk.Frame(root, bg="#111111")
    wall.pack(expand=True, fill="both")
    bottom = ttk.Frame(root, padding=6)
    bottom.pack(fill="x")
    ttk.Label(bottom, textvariable=position, width=14).pack(side="left")
    slider = ttk.Scale(bottom, from_=0, to=1, variable=seek)
    slider.pack(side="left", fill="x", expand=True)
    ttk.Label(bottom, textvariable=stats).pack(side="right")
    ttk.Label(toolbar, textvariable=heartbeat, width=3).pack(side="right")
    ttk.Label(toolbar, textvariable=message).pack(side="left", fill="x", expand=True)

    def persist():
        config["hidden"] = sorted(hidden)
        if not fullscreen and not borderless:
            config["geometry"] = root.geometry()
        try:
            save_config(config)
        except OSError:
            message.set("Could not save settings.")

    def live():
        nonlocal delay, paused
        delay, paused = 0, None
        seek.set(0)

    def seek_changed(value):
        nonlocal delay, paused
        delay, paused = float(value), None
    slider.configure(command=seek_changed, state="disabled")

    def pause():
        nonlocal paused, delay
        if engine and engine.status()[0] is not None:
            if paused is None:
                paused = time.monotonic() - delay
            else:
                delay = max(0, time.monotonic() - paused)
                paused = None

    def step(amount):
        nonlocal delay, paused
        if engine:
            oldest = engine.status()[0]
            if oldest is not None:
                delay = max(0, min(time.monotonic() - oldest, (time.monotonic() - paused if paused is not None else delay) + amount))
                paused = None
                seek.set(delay)

    def toggle_full(event=None):
        nonlocal fullscreen
        fullscreen = not fullscreen
        root.attributes("-fullscreen", fullscreen)

    def toggle_border():
        nonlocal borderless
        if fullscreen:
            toggle_full()
        if not borderless:
            persist()
        borderless = not borderless
        root.overrideredirect(borderless)
        if not borderless:
            root.after_idle(lambda: dark_titlebar(root))

    def layout():
        if not tiles:
            return
        visible = [(ident, t) for ident, t in tiles.items() if ident not in hidden and (not focused or focused == ident)]
        for t in tiles.values():
            t["frame"].place_forget()
        w, h = max(1, wall.winfo_width()), max(1, wall.winfo_height())
        use_server = config["fit"] == "server" and not focused and all(t["camera"]["rect"] for _, t in visible)
        cols = max(1, config["columns"] or math.ceil(math.sqrt(len(visible))))
        rows = max(1, config["rows"], math.ceil(len(visible) / cols))
        widths = {}
        for index, (ident, tile) in enumerate(visible):
            camera = tile["camera"]
            if focused:
                x, y, tw, th = 0, 0, w, h
            elif use_server:
                sw = min(w, h * engine.aspect)
                sh = sw / engine.aspect
                rx, ry, rw, rh = camera["rect"]
                x, y, tw, th = (w-sw)/2+rx*sw, (h-sh)/2+ry*sh, rw*sw, rh*sh
            else:
                x, y, tw, th = (index%cols)*w/cols, (index//cols)*h/rows, w/cols, h/rows
            gap = 2 if not focused else 0
            tile["frame"].place(x=int(x)+gap, y=int(y)+gap, width=max(1,int(tw)-2*gap), height=max(1,int(th)-2*gap))
            mode = config["resolution"]
            widths[ident] = 0 if mode == "native" else min(camera["width"], 1920, max(64, int(w if mode == "wall" else tw)))
        if engine:
            engine.view(hidden, focused, widths)

    def focus(ident):
        nonlocal focused
        focused = "" if focused == ident else ident
        layout()

    def rebuild():
        for tile in tiles.values():
            tile["frame"].destroy()
        tiles.clear()
        if engine:
            for camera in engine.cameras:
                ident = camera["id"]
                f = tk.Frame(wall, bg="#101010", highlightbackground="#393939", highlightthickness=1)
                header = tk.Frame(f, bg="#242424")
                header.pack(fill="x")
                health = tk.Label(header, text="Waiting for frame", anchor="e", fg="#b5b5b5", bg="#242424", padx=7, pady=4)
                health.pack(side="right")
                name = tk.Label(header, text=camera["name"], anchor="w", fg="#ededed", bg="#242424", padx=7, pady=4)
                name.pack(side="left", fill="x", expand=True)
                picture = tk.Label(f, bg="black", bd=0)
                picture.pack(expand=True, fill="both")
                for widget in (f, header, name, picture, health):
                    widget.bind("<Button-1>", lambda e, i=ident: focus(i))
                tiles[ident] = {"frame": f, "picture": picture, "health": health, "camera": camera,
                                "photo": None, "stamp": None}
        layout()

    def disconnect():
        nonlocal engine, pending, focused
        if pending:
            pending.stop()
            pending = None
        if engine:
            engine.stop()
            engine = None
        focused = ""
        live()
        rebuild()
        stats.set("")
        slider.configure(state="disabled")
        message.set("Disconnected. Replay and active session cleared.")

    def connect(candidate, password, store=False):
        nonlocal pending, pending_remember
        disconnect()
        try:
            new = Engine(candidate, password)
        except Exception as error:
            messagebox.showerror("Connection error", str(error), parent=root)
            return
        pending = new
        pending_remember = store
        message.set("Connecting to Blue Iris...")
        def worker():
            try:
                new.start()
                results.put((new, None))
            except Exception as error:
                new.stop()
                results.put((new, str(error)))
        threading.Thread(target=worker, daemon=True).start()

    def settings():
        nonlocal hidden
        dialog = tk.Toplevel(root)
        dialog.configure(bg="#151515")
        dialog.title("Viewer settings")
        dark_titlebar(dialog)
        dialog.transient(root)
        dialog.grab_set()
        dialog.columnconfigure(0, weight=1)
        tabs = ttk.Notebook(dialog)
        tabs.grid(row=0, column=0, sticky="nsew", padx=8, pady=8)
        variables = {}
        checks = {}
        def tab(title):
            f = ttk.Frame(tabs, padding=10)
            tabs.add(f, text=title)
            f.columnconfigure(1, weight=1)
            return f
        def field(f, row, key, label, options=None, password=False):
            ttk.Label(f, text=label).grid(row=row, column=0, sticky="w", padx=4, pady=3)
            v = tk.StringVar(value="" if password else str(config[key]))
            variables[key] = v
            if options:
                widget = ttk.Combobox(f, textvariable=v, values=options, state="readonly", width=25)
            else:
                widget = ttk.Entry(f, textvariable=v, width=35, show="*" if password else "")
            widget.grid(row=row, column=1, sticky="ew", padx=4, pady=3)
        def check(f, row, key, label):
            v = tk.BooleanVar(value=config[key])
            variables[key] = v
            ttk.Checkbutton(f, text=label, variable=v).grid(row=row, column=0, columnspan=2, sticky="w")
        a = tab("Connection")
        field(a,0,"url","Blue Iris web URL")
        field(a,1,"username","Username")
        field(a,2,"password","Password",password=True)
        field(a,3,"ca_file","Optional CA PEM file")
        field(a,4,"mode","Transport",("jpeg","mjpeg"))
        field(a,5,"interval","Capture interval (ms)")
        field(a,6,"quality","JPEG quality (0 = server)")
        check(a,7,"remember_credentials","Remember credentials and connect at startup")
        ttk.Label(a,text="Leave password blank to reuse a saved password for this server/account.", wraplength=340).grid(row=8,column=0,columnspan=2,sticky="w",pady=5)
        b = tab("Display")
        field(b,0,"title","Window title")
        field(b,1,"columns","Columns (0 = auto)")
        field(b,2,"rows","Rows (0 = auto)")
        field(b,3,"fit","Layout",("grid","server","fill"))
        field(b,4,"resolution","Resolution",("auto","native","wall"))
        field(b,5,"stall","Stalled feed seconds")
        check(b,6,"heartbeat","Show heartbeat")
        c = tab("Replay / Night")
        check(c,0,"replay","Enable RAM replay (reconnect)")
        field(c,1,"memory","Replay budget (MiB)")
        field(c,2,"minutes","Replay duration (minutes)")
        check(c,3,"night","Scheduled night mode")
        field(c,4,"night_start","Night start (HH:MM)")
        field(c,5,"night_end","Night end (HH:MM)")
        field(c,6,"day_filter","Day red filter (0–100)")
        field(c,7,"night_filter","Night red filter (0–100)")
        field(c,8,"brightness","Night brightness (%)")
        d = tab("Cameras")
        if engine:
            canvas = tk.Canvas(d, width=360, height=240, bg="#222222", highlightthickness=0)
            scroll = ttk.Scrollbar(d, orient="vertical", command=canvas.yview)
            canvas.configure(yscrollcommand=scroll.set)
            canvas.pack(side="left", fill="both", expand=True)
            scroll.pack(side="right", fill="y")
            inner = ttk.Frame(canvas)
            canvas.create_window((0,0), window=inner, anchor="nw")
            inner.bind("<Configure>", lambda e: canvas.configure(scrollregion=canvas.bbox("all")))
            for camera in engine.cameras:
                ident = camera["id"]
                v = tk.BooleanVar(value=ident not in hidden)
                checks[ident] = v
                ttk.Checkbutton(inner, text=camera["name"], variable=v).pack(anchor="w")
        else:
            ttk.Label(d, text="Connect to a server first.").pack()
        limits = {"interval":(50,60000), "quality":(0,100), "columns":(0,64), "rows":(0,64),
                  "stall":(1,600), "memory":(16,512), "minutes":(1,60), "day_filter":(0,100),
                  "night_filter":(0,100), "brightness":(0,100)}
        def apply(reconnect):
            nonlocal hidden, focused
            candidate = config.copy()
            try:
                for key, var in variables.items():
                    if key == "password":
                        continue
                    v = var.get()
                    if key in limits:
                        v = int(v)
                        lo, hi = limits[key]
                        if not lo <= v <= hi:
                            raise ValueError(key + " must be between " + str(lo) + " and " + str(hi))
                    candidate[key] = v
                for key in ("night_start","night_end"):
                    if not re.fullmatch(r"(?:[01]\d|2[0-3]):[0-5]\d",candidate[key]):
                        raise ValueError("Night schedule must use HH:MM.")
                if reconnect:
                    candidate["url"] = server_url(candidate["url"])
                elif any(candidate[k] != config[k] for k in ("url","username","ca_file","mode","interval","quality","replay","memory","minutes","remember_credentials")):
                    raise ValueError("Use Connect / Reconnect to apply connection or capture changes.")
            except ValueError as error:
                messagebox.showerror("Invalid settings",str(error),parent=dialog)
                return
            password = variables["password"].get()
            if reconnect:
                if candidate["remember_credentials"] and not password:
                    try:
                        stored = saved_password(candidate)
                        if stored is not None:
                            password = stored
                    except Exception:
                        if not messagebox.askyesno("Credential store unavailable",
                                "Saved credentials could not be read. Try connecting with an empty password?", parent=dialog):
                            return
                elif not candidate["remember_credentials"]:
                    try:
                        forget_password()
                    except Exception:
                        messagebox.showwarning("Credential store unavailable",
                            "Automatic login will be disabled, but the old credential could not be removed. Remove it manually from your OS credential store.", parent=dialog)
            for ident,v in checks.items():
                if v.get():
                    hidden.discard(ident)
                else:
                    hidden.add(ident)
            candidate["hidden"] = sorted(hidden)
            variables["password"].set("")
            config.update(candidate)
            focused = ""
            root.title(config["title"] + " " + VERSION)
            persist()
            dialog.destroy()
            if reconnect:
                connect(candidate,password,store=candidate["remember_credentials"])
            else:
                layout()
        buttons = ttk.Frame(dialog, padding=8)
        buttons.grid(row=1,column=0,sticky="ew")
        ttk.Button(buttons,text="Connect / Reconnect",command=lambda:apply(True)).pack(side="left")
        ttk.Button(buttons,text="Save display",command=lambda:apply(False)).pack(side="left",padx=4)
        ttk.Button(buttons,text="Cancel",command=dialog.destroy).pack(side="right")
        dialog.protocol("WM_DELETE_WINDOW",dialog.destroy)

    for label, command in (("Settings",settings),("Disconnect",disconnect),("Full screen",toggle_full),
                           ("Borderless",toggle_border),("Live",live),("Pause / Resume",pause)):
        ttk.Button(toolbar,text=label,command=command).pack(side="right",padx=2)

    def escape(event=None):
        nonlocal focused
        if focused:
            focused = ""
            layout()
        elif fullscreen:
            toggle_full()
        elif borderless:
            toggle_border()
    for key, callback in (("<o>",settings),("<f>",toggle_full),("<l>",live),("<space>",pause),
                          ("<Left>",lambda:step(1)),("<Right>",lambda:step(-1)),("<Escape>",escape)):
        root.bind(key,lambda e, fn=callback: fn() if e.widget == root or e.widget.winfo_toplevel() == root else None)
    wall.bind("<Configure>",lambda e:layout())

    def tick():
        nonlocal engine,pending,pending_remember
        if closing:
            return
        try:
            while True:
                new,error = results.get_nowait()
                if new is not pending:
                    new.stop()
                    continue
                pending = None
                if error:
                    message.set("Connection failed.")
                    messagebox.showerror("Connection error",error,parent=root)
                else:
                    engine = new
                    rebuild()
                    message.set("Connected · " + config["mode"].upper())
                    if pending_remember:
                        try:
                            remember_password(new.config, new.client.password)
                        except Exception:
                            message.set("Connected · password could not be saved")
                            messagebox.showwarning("Credential store unavailable",
                                "Connected successfully, but the password could not be saved securely. Automatic login may not be available. No plaintext password was saved.", parent=root)
                    pending_remember = False
        except queue.Empty:
            pass
        now = time.monotonic()
        heartbeat.set(("●" if int(now)%2 else "○") if config["heartbeat"] else "")
        if engine:
            oldest, used, frames, total, errors = engine.status()
            available = max(0,now-oldest) if oldest is not None else 0
            slider.configure(to=max(0.1,available),state="normal" if available else "disabled")
            target = paused if paused is not None else now-delay if delay > 0 else None
            position.set("PAUSED" if paused is not None else "LIVE" if target is None else ("-%.1fs" % delay))
            stats.set("%d cameras · %.1f MiB replay · %d frames" % (len(tiles),used/1048576,frames))
            night = config["night"] and is_night(time.strftime("%H:%M"),config["night_start"],config["night_end"])
            red = config["night_filter"] if night else config["day_filter"]
            bright = config["brightness"] if night else 100
            for ident,tile in tiles.items():
                if ident in hidden or (focused and ident != focused):
                    continue
                frame = engine.frame(ident,target)
                if frame is None:
                    tile["picture"].configure(image="")
                    tile["photo"] = tile["stamp"] = None
                    tile["health"].configure(text="No retained frame" if target is not None else errors.get(ident,"Waiting for frame"), fg="#c9a16c")
                    continue
                stamp,data = frame
                picture = tile["picture"]
                w,h = picture.winfo_width(),picture.winfo_height()
                if w < 2 or h < 2:
                    continue
                scale = min(1,1920/w,1080/h)
                size = max(1,int(w*scale)),max(1,int(h*scale))
                signature = (stamp,size,red,bright,config["fit"])
                if signature != tile["stamp"]:
                    try:
                        image = image_for_display(data,size,config["fit"]=="fill",red,bright)
                        tile["photo"] = ImageTk.PhotoImage(image)
                        picture.configure(image=tile["photo"])
                        tile["stamp"] = signature
                    except Exception:
                        picture.configure(image="")
                        tile["photo"] = None
                        tile["health"].configure(text="Invalid or oversized image", fg="#ed9292")
                        continue
                status = "REPLAY" if target is not None else errors.get(ident,"Stalled" if now-stamp > config["stall"] else "LIVE")
                tile["health"].configure(text=status, fg="#9dd6aa" if status == "LIVE" else "#b8cce6" if status == "REPLAY" else "#e2b47c")
        root.after(100,tick)
    def close():
        nonlocal closing
        closing = True
        persist()
        disconnect()
        root.destroy()
    def startup():
        if config.get("url") and config.get("remember_credentials"):
            try:
                password = saved_password(config)
                if password is not None:
                    connect(config.copy(), password)
                    return
            except Exception:
                message.set("Saved credentials unavailable. Open Settings to connect.")
        settings()

    root.protocol("WM_DELETE_WINDOW",close)
    root.after(100,tick)
    root.after(200,startup)
    root.mainloop()

if __name__ == "__main__":
    main()
