"""Drives the real StatRacers program for tests: starts it with its own empty settings folder and talks to its
web view through the debugging port that WebView2 opens on request. Only Python's standard library is needed."""
import atexit, base64, json, os, shutil, socket, struct, subprocess, tempfile, time, urllib.request
from pathlib import Path

import filewindow

ROOT = Path(__file__).resolve().parents[2]


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def read_profile(path):
    out = {}
    for line in Path(path).read_text(encoding="utf-8").splitlines():
        name, _, value = line.partition("=")
        if name in ("Trait", "Career"):
            out.setdefault(name, []).append(value)
        elif name:
            out[name] = value
    return out


# without a stand-in of its own, a test build finds nobody instead of the real services (a released program does not know this)
NOBODY = "http://127.0.0.1:9"


def settled(roaming, tutorial=False, updates=False):
    """Notes in the settings of StatRacers that its tutorial was seen and that it may not ask GitHub, unless a test wants that."""
    f = Path(roaming) / "StatRacers" / "program.json"
    if not (tutorial and updates) and not f.exists():
        f.parent.mkdir(parents=True, exist_ok=True)
        f.write_text(json.dumps({"updates": updates} | ({} if tutorial else {"since": "", "tutorial": "999.0.0", "offered": True})))


def find_program():
    """STATRACERS_EXE, or the newest build."""
    if os.environ.get("STATRACERS_EXE"):
        return Path(os.environ["STATRACERS_EXE"])
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
    return max((p for p in (target / "release/StatRacers.exe", target / "debug/StatRacers.exe") if p.exists()), key=lambda p: p.stat().st_mtime)


class Socket:
    """The small part of WebSocket that the debugging protocol uses."""

    def __init__(self, url):
        host, path = url.removeprefix("ws://").split("/", 1)
        name, port = host.split(":")
        self.s = socket.create_connection((name, int(port)), 30)
        key = base64.b64encode(os.urandom(16)).decode()
        self.s.sendall(f"GET /{path} HTTP/1.1\r\nHost: {host}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n".encode())
        self.buf = b""
        while b"\r\n\r\n" not in self.buf:
            self.buf += self.s.recv(4096)
        head, self.buf = self.buf.split(b"\r\n\r\n", 1)
        assert b" 101 " in head.split(b"\r\n")[0], head

    def take(self, n):
        while len(self.buf) < n:
            got = self.s.recv(1 << 20)
            if not got:
                raise ConnectionError("the program closed the connection")
            self.buf += got
        out, self.buf = self.buf[:n], self.buf[n:]
        return out

    def send(self, text):
        data, mask = text.encode(), os.urandom(4)
        n = len(data)
        size = bytes([0x80 | n]) if n < 126 else bytes([0x80 | 126]) + struct.pack(">H", n) if n < 65536 else bytes([0x80 | 127]) + struct.pack(">Q", n)
        long_mask = (mask * (n // 4 + 1))[:n]
        self.s.sendall(b"\x81" + size + mask + (int.from_bytes(data, "big") ^ int.from_bytes(long_mask, "big")).to_bytes(n, "big"))

    def receive(self):
        out = b""
        while True:
            a, b = self.take(2)
            n = b & 127
            if n == 126:
                n = struct.unpack(">H", self.take(2))[0]
            elif n == 127:
                n = struct.unpack(">Q", self.take(8))[0]
            data = self.take(n)
            if a & 15 in (0, 1, 2):
                out += data
                if a & 128:
                    return out.decode()


class App:
    KEYS = {"Enter": (13, "\r"), "Escape": (27, None), "Tab": (9, None), "Backspace": (8, None), "Delete": (46, None), "ArrowLeft": (37, None), "ArrowUp": (38, None),
            "ArrowRight": (39, None), "ArrowDown": (40, None), "Home": (36, None), "End": (35, None), " ": (32, " "), "PageUp": (33, None), "PageDown": (34, None), "F6": (117, None)}

    def __init__(self, *args, home=None, size=None, wait="!!document.querySelector('[data-ready]')", tutorial=False, updates=False, program=None, beside=()):
        """`program`: another one than the newest build. `beside`: open programs that share `home`, and with it the web view. `tutorial` and `updates`: whether the program may show its tutorial and look for a new version, as it does for a real person."""
        self.own = home is None
        self.home = Path(home or tempfile.mkdtemp(prefix="statracers-"))
        if self.own:
            # the web view may hold its folder a little longer than the program runs
            atexit.register(shutil.rmtree, self.home, ignore_errors=True)
        for d in ("Roaming", "Local"):
            (self.home / d).mkdir(parents=True, exist_ok=True)
        settled(self.home / "Roaming", tutorial, updates)
        port = self.port = beside[0].port if beside else free_port()
        env = dict(os.environ, APPDATA=str(self.home / "Roaming"), LOCALAPPDATA=str(self.home / "Local"),
                   WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=f"--remote-debugging-port={port} --remote-allow-origins=*")
        self.began = time.time()
        env.setdefault("STATRACERS_STANDIN", NOBODY)
        self.process = subprocess.Popen([str(program or find_program()), *map(str, args)], env=env)
        self.id, self.events, self.errors = 0, [], []
        try:
            self._connect(port, size, wait, {a.page for a in beside})
        except BaseException:
            # a start that failed must not leave a program behind
            self.process.kill()
            raise

    def follower(self, process, seconds=30):
        """The StatRacers that this one has started in its place, as a program of its own. `process` has `pid`, `poll`, `kill` and `wait`."""
        b = App.__new__(App)
        b.own, b.home, b.port, b.process, b.began = False, self.home, self.port, process, time.time() + seconds - 30
        b.id, b.events, b.errors = 0, [], []
        b._connect(self.port, None, "!!document.querySelector('[data-ready]')", {self.page})
        return b

    def _connect(self, port, size, wait, others):
        page = None
        while not page:
            if time.time() - self.began > 30:
                raise TimeoutError("the program did not open its page")
            try:
                pages = json.load(urllib.request.urlopen(f"http://127.0.0.1:{port}/json", timeout=2))
                page = next((p for p in pages if p["type"] == "page" and "statracers" in p["url"] and p["id"] not in others), None)
            except OSError:
                pass
            time.sleep(0.05)
        self.page = page["id"]
        self.socket = Socket(page["webSocketDebuggerUrl"])
        for domain in ("Runtime", "Page", "Log"):
            self.call(domain + ".enable")
        # several programs run at once; another one that comes to the front must not take the cursor out of a box
        self.call("Emulation.setFocusEmulationEnabled", enabled=True)
        # the page may still be on its way when the connection stands
        self.until("document.readyState === 'complete' && location.host.startsWith('statracers')", 20)
        if wait:
            self.until(wait, 20)
            # with many programs starting at once, opening a file can take long enough for the question whether to stop it
            self.until("!document.querySelector('dialog[open]')?.innerText.startsWith('Opening ')", 20)
        if size:
            self.size(*size)
        self.started_in = time.time() - self.began

    def call(self, method, **params):
        self.id += 1
        self.socket.send(json.dumps({"id": self.id, "method": method, "params": params}))
        while True:
            m = json.loads(self.socket.receive())
            if m.get("id") == self.id:
                if "error" in m:
                    raise RuntimeError(f"{method}: {m['error']['message']}")
                return m["result"]
            self.note(m)

    def crash(self):
        """Ends the process that draws the page, and waits until there is a new one."""
        self.id += 1
        self.socket.send(json.dumps({"id": self.id, "method": "Page.crash", "params": {}}))
        end = time.time() + 15
        while time.time() < end:
            time.sleep(0.2)
            try:
                return self.js("1")
            except RuntimeError as e:
                if "crashed" not in str(e):
                    raise
        raise TimeoutError("the page did not come back")

    def crash_graphics(self):
        """Ends the process that works with the graphics card."""
        s = Socket(json.load(urllib.request.urlopen(f"http://127.0.0.1:{self.port}/json/version", timeout=2))["webSocketDebuggerUrl"])
        s.send(json.dumps({"id": 1, "method": "Browser.crashGpuProcess"}))
        time.sleep(0.5)
        s.s.close()

    def note(self, m):
        p = m.get("params", {})
        if m.get("method") == "Runtime.exceptionThrown":
            d = p["exceptionDetails"]
            self.errors.append(d.get("exception", {}).get("description") or d["text"])
        elif m.get("method") == "Runtime.consoleAPICalled" and p["type"] in ("error", "warning"):
            self.errors.append(" ".join(str(a.get("value", a.get("description"))) for a in p["args"]))
        elif m.get("method") == "Log.entryAdded" and p["entry"]["level"] == "error":
            self.errors.append(p["entry"]["text"] + " " + p["entry"].get("url", ""))

    def js(self, code):
        """Value of an expression; promises are awaited."""
        r = self.call("Runtime.evaluate", expression=code, awaitPromise=True, returnByValue=True, userGesture=True)
        if "exceptionDetails" in r:
            raise RuntimeError(r["exceptionDetails"].get("exception", {}).get("description", r["exceptionDetails"]["text"]) + "\nin: " + code[:200])
        return r["result"].get("value")

    def until(self, code, seconds=6):
        end = time.time() + seconds
        while time.time() < end:
            value = self.js(code)
            if value:
                return value
            time.sleep(0.03)
        raise TimeoutError(f"never became true: {code}\nerrors: {self.errors}")

    def spot(self, target):
        """Middle of an element (CSS selector, or `text=Label`), scrolled into view. Waits until it can be seen and stands still."""
        seen = "e.checkVisibility({visibilityProperty:true})&&!e.closest('[inert]')"
        find = f"[...document.querySelectorAll('button,[role],label,summary,a')].find(e=>{seen}&&(e.getAttribute('aria-label')??e.textContent).trim()==={json.dumps(target[5:])})" if target.startswith("text=") else f"[...document.querySelectorAll({json.dumps(target)})].find(e=>{seen})"
        # on a busy PC a sliding section stands still between two pictures; a click then lands on the row beside it
        moving = "document.getAnimations().some(a=>a.playState==='running'&&a.effect.getComputedTiming().iterations!==Infinity)"
        code = f"(()=>{{const e={find};if(!e||{moving})return null;e.scrollIntoView({{block:'nearest',behavior:'instant'}});const r=e.getBoundingClientRect();return [r.x+r.width/2,r.y+r.height/2]}})()"
        before, end = None, time.time() + 6
        while time.time() < end:
            now = self.js(code)
            if now and now == before:
                return now
            before = now
            time.sleep(0.04)
        raise TimeoutError(f"cannot be clicked: {target}")

    def mouse(self, kind, x, y, **more):
        self.call("Input.dispatchMouseEvent", type=kind, x=x, y=y, **more)

    def click(self, target, times=1, dx=0, dy=0):
        x, y = target if isinstance(target, (tuple, list)) else self.spot(target)
        x, y = x + dx, y + dy
        self.mouse("mouseMoved", x, y)
        for n in range(1, times + 1):
            self.mouse("mousePressed", x, y, button="left", clickCount=n, buttons=1)
            self.mouse("mouseReleased", x, y, button="left", clickCount=n)

    def twice(self, target):
        """Removes or clears something: the second click counts only after a short moment."""
        at = self.spot(target)
        self.click(at)
        time.sleep(0.55)
        # the red X must be where the bin was, or a person could not hit it either
        if not self.js(f"!!document.elementFromPoint({at[0]}, {at[1]})?.closest('.armed')"):
            raise AssertionError(f"nothing waits for a second click at {target}")
        self.click(at)

    def look(self, target):
        """Where an element is on the screen: x, y, width, height."""
        return self.js(f"(()=>{{const r=document.querySelector({json.dumps(target)}).getBoundingClientRect();return [r.x,r.y,r.width,r.height]}})()")

    def hover(self, target):
        self.mouse("mouseMoved", *(target if isinstance(target, (tuple, list)) else self.spot(target)))

    def drag(self, start, end, steps=8):
        self.mouse("mouseMoved", *start)
        self.mouse("mousePressed", *start, button="left", clickCount=1, buttons=1)
        for i in range(1, steps + 1):
            self.mouse("mouseMoved", start[0] + (end[0] - start[0]) * i / steps, start[1] + (end[1] - start[1]) * i / steps, button="left", buttons=1)
        self.mouse("mouseReleased", *end, button="left", clickCount=1)

    def wheel(self, target, dy):
        x, y = target if isinstance(target, (tuple, list)) else self.spot(target)
        self.mouse("mouseWheel", x, y, deltaX=0, deltaY=dy)

    def type(self, text):
        """Types like a keyboard, one character at a time."""
        for c in text:
            self.call("Input.dispatchKeyEvent", type="keyDown", text=c, unmodifiedText=c, key=c)
            self.call("Input.dispatchKeyEvent", type="keyUp", key=c)

    def paste(self, text):
        self.call("Input.insertText", text=text)

    def key(self, name, ctrl=False, shift=False):
        code, text = self.KEYS[name] if name in self.KEYS else (ord(name.upper()), name)
        mods = 2 * ctrl + 8 * shift
        p = dict(key=name, code=name if len(name) > 1 else "Key" + name.upper(), windowsVirtualKeyCode=code, modifiers=mods)
        if text and not ctrl:
            p["text"] = text
        self.call("Input.dispatchKeyEvent", type="keyDown" if "text" in p else "rawKeyDown", **p)
        p.pop("text", None)
        self.call("Input.dispatchKeyEvent", type="keyUp", **p)

    def hold(self, name, seconds):
        """A key that is held down: Windows repeats it after half a second, about thirty times a second."""
        code, text = self.KEYS[name]
        p = dict(type="keyDown", key=name, code=name, windowsVirtualKeyCode=code, text=text)
        self.call("Input.dispatchKeyEvent", **p)
        time.sleep(0.5)
        end = time.time() + seconds - 0.5
        while time.time() < end:
            self.call("Input.dispatchKeyEvent", **p, autoRepeat=True)
            time.sleep(0.033)
        self.call("Input.dispatchKeyEvent", type="keyUp", key=name, code=name, windowsVirtualKeyCode=code)

    def size(self, w, h, scale=1):
        self.call("Emulation.setDeviceMetricsOverride", width=w, height=h, deviceScaleFactor=scale, mobile=False)
        # a window behind others is drawn only once a second; the new layout must be there before anything is clicked
        self.js("new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => done(1))))")

    def shot(self, path):
        data = self.call("Page.captureScreenshot", format="png")["data"]
        Path(path).parent.mkdir(parents=True, exist_ok=True)
        Path(path).write_bytes(base64.b64decode(data))

    def settings(self, name):
        f = self.home / "Roaming/StatRacers" / name
        return f.read_text(encoding="utf-8") if f.exists() else None

    # ---- what a test looks at

    def text(self, target):
        return self.js(f"document.querySelector({json.dumps(target)})?.innerText?.trim()")

    def message(self, part, seconds=8):
        """Waits for the message line under the card to say something."""
        self.until(f"document.querySelector('.message:not([hidden])')?.innerText.includes({json.dumps(part)})", seconds)

    def field(self, label):
        """A text box in the panels, by its label; opens its section when needed."""
        self.js(f"(()=>{{const f=[...document.querySelectorAll('.panel .field')].find(f=>f.querySelector('.label')?.textContent==={json.dumps(label)}),s=f.closest('.section');if(!s.classList.contains('open'))s.querySelector('.head').click()}})()")
        return f".panel [data-test-field='{label}'] :is(input,textarea)" if self.js(f"(()=>{{const f=[...document.querySelectorAll('.panel .field')].find(f=>f.querySelector('.label')?.textContent==={json.dumps(label)});f.dataset.testField={json.dumps(label)};return true}})()") else None

    def fill(self, label, text):
        """Replaces what is in a box by typing."""
        self.click(self.field(label))
        self.key("a", ctrl=True)
        self.key("Delete")
        self.type(text)

    def section(self, title):
        """Opens a section of a panel."""
        self.js(f"(()=>{{const s=document.querySelector('.section[aria-label={json.dumps(title)}]');if(!s.classList.contains('open'))s.querySelector('.head').click()}})()")
        time.sleep(0.25)

    def kept(self):
        """Saves with Ctrl+S to the open file and returns its lines as {name: value}; repeated names give a list."""
        self.js("document.querySelector('.message').hidden = true")
        self.key("s", ctrl=True)
        self.message("Saved ")
        return read_profile(self.js("document.querySelector('.state').title"))

    def answer(self, path=None):
        """Chooses `path` in the open file window, or cancels it."""
        return filewindow.choose(self.process.pid, path) if path else filewindow.cancel(self.process.pid)

    def close(self, clean=True):
        """Asks the program to end like its own Close request does; the settings folder goes too if we made it."""
        try:
            self.js("fetch('/api/window',{method:'POST',body:JSON.stringify({action:'close'})}).then(()=>1)")
        except (RuntimeError, OSError):
            pass
        self.socket.s.close()
        try:
            self.process.wait(8)
        except subprocess.TimeoutExpired:
            self.process.kill()
        if clean and self.own:
            for _ in range(20):
                shutil.rmtree(self.home, ignore_errors=True)
                if not self.home.exists():
                    break
                time.sleep(0.1)

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.close()
