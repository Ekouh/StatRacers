"""The footer, Credits, the check for updates, bug reports and the tutorial. GitHub is always a stand-in on this PC."""
import json, os, re, threading, time, unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, unquote, urlsplit
import filewindow
from driver import ROOT, App, find_program
from profiles import FULL, folder, write

VERSION = re.search(r'^version = "([\d.]+)"', (ROOT / "Cargo.toml").read_text(encoding="utf-8"), re.M)[1]
SIZE = (1366, 688)
SIZES = (2560, 1360), (1920, 1010), (1366, 688), (860, 600)
HOME = "https://github.com/Ekouh/StatRacers"


def release(tag, name="", notes="", **more):
    return {"tag_name": tag, "name": name, "body": notes, "published_at": "2027-01-10T18:00:00Z", "draft": False, "prerelease": False, "html_url": "https://evil.example/", **more}


class GitHub:
    """Answers like GitHub with `status`, `answer` and `headers`, after `wait` seconds. `pages` are the addresses a browser would have opened.
    `files` are programs by their tag. A download sends `pace` pieces of a twentieth each second, or all at once, and ends early after
    as many bytes as `cut` says for it."""
    def __enter__(self):
        if b"STATRACERS_STANDIN" not in find_program().read_bytes():
            raise unittest.SkipTest("only a test build knows the stand-in: cargo build, then set STATRACERS_EXE")
        self.status, self.answer, self.headers, self.wait = 200, [], {}, 0
        self.asked, self.pages = [], []
        self.files, self.pace, self.cut, self.loads = {}, 0, [], []
        me = self

        class Handler(BaseHTTPRequestHandler):
            def do_GET(self):
                status, data, headers = 200, b"{}", {}
                if self.path.startswith("/browser?"):
                    me.pages.append(unquote(self.path.split("page=", 1)[1]))
                elif self.path.startswith("/github/"):
                    me.asked.append((self.path, dict(self.headers)))
                    time.sleep(me.wait)
                    status, headers = me.status, me.headers
                    data = me.answer if isinstance(me.answer, bytes) else json.dumps(me.answer).encode()
                elif self.path.startswith("/files/Ekouh/"):
                    # like GitHub: first to the place where the files are
                    status, headers = 302, {"Location": "/files/store" + self.path.removeprefix("/files")}
                elif self.path.startswith("/files/store/"):
                    return self.load(self.path.split("/download/", 1)[1].split("/")[0])
                elif self.path.startswith("/steam/"):
                    data = json.dumps({"response": {"success": 1, "steamid": "76561190000000001", "players": [{"personaname": "Secret Zoë"}]}}).encode()
                else:
                    status = 404
                try:
                    self.send_response(status)
                    for k, v in {"Content-Type": "application/json", "Content-Length": str(len(data)), **headers}.items():
                        self.send_header(k, v)
                    self.end_headers()
                    self.wfile.write(data)
                except OSError:
                    pass  # the program was closed meanwhile

            def load(self, tag):
                me.loads.append(tag)
                data = me.files.get(tag)
                end = me.cut.pop(0) if me.cut else None
                try:
                    self.send_response(200 if data else 404)
                    self.send_header("Content-Length", str(len(data or b"")))
                    self.end_headers()
                    step = len(data or b"") // 20 + 1
                    for at in range(0, len((data or b"")[:end]), step):
                        self.wfile.write(data[:end][at:at + step])
                        if me.pace:
                            time.sleep(1 / me.pace)
                except OSError:
                    pass
                self.close_connection = True

            def log_message(self, *_):
                pass

        self.server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.server.daemon_threads = True
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        os.environ["STATRACERS_STANDIN"] = f"http://127.0.0.1:{self.server.server_port}"
        return self

    def __exit__(self, *_):
        os.environ.pop("STATRACERS_STANDIN", None)
        self.server.shutdown()
        self.server.server_close()

    def page(self, a, n=1):
        """The address of the last page, once `n` were opened."""
        end = time.time() + 5
        while len(self.pages) < n and time.time() < end:
            time.sleep(0.05)
        assert len(self.pages) == n, self.pages
        return self.pages[-1]


def program(a):
    return json.loads(a.settings("program.json"))


def style(a, target, what):
    return a.js(f"getComputedStyle(document.querySelector({json.dumps(target)})).{what}")


def neutral(colour):
    """Grey: red, green and blue are about the same."""
    r, g, b = (float(x) for x in re.findall(r"[\d.]+", colour)[:3])
    return max(r, g, b) - min(r, g, b) < 12


def fits(case, a, box, w, h):
    """The window `box` is inside the program's window, and nothing in it is cut off or lies outside."""
    out = a.js(f"""(()=>{{const d=document.querySelector({json.dumps(box)}),b=d.getBoundingClientRect(),bad=[];
        if(b.left<0||b.top<0||b.right>innerWidth||b.bottom>innerHeight)bad.push('window');
        for(const e of d.querySelectorAll('h2,h3,p,li,b,span,small,button,label'))if(e.checkVisibility()&&!e.closest('.unseen')&&getComputedStyle(e).display!=='inline'){{
          const r=e.getBoundingClientRect(),s=e.closest('.credits,.notes,.report-body');
          if(r.left<b.left-1||r.right>b.right+1||(!s&&(r.top<b.top-1||r.bottom>b.bottom+1))||e.scrollWidth>e.clientWidth+1)bad.push(e.className+' '+e.innerText.slice(0,40))}}
        return bad}})()""")
    case.assertEqual(out, [], f"{box} at {w} x {h}")


class Footer(unittest.TestCase):
    def test_colors_words_and_places(self):
        with App(size=SIZE) as a:
            self.assertEqual([a.text(".credits-link"), a.text(".running"), a.text(".foot > span"), a.text(".help-link")], ["Credits", f"v{VERSION}", "Created by Ekouh & Lily Yoshimi", "Help"])
            self.assertEqual(a.text(".foot").count(VERSION), 1)
            self.assertFalse(neutral(style(a, ".credits-link", "color")))
            for quiet in (".running", ".foot > span", ".help-link"):
                self.assertTrue(neutral(style(a, quiet, "color")), quiet)
            before = style(a, ".running", "color")
            a.hover(".running")
            a.until("getComputedStyle(document.querySelector('.running')).color === getComputedStyle(document.querySelector('.credits-link')).color")
            self.assertNotEqual(style(a, ".running", "textShadow"), "none")
            a.hover((400, 300))
            a.until(f"getComputedStyle(document.querySelector('.running')).color === {json.dumps(before)}")
            a.until("getComputedStyle(document.querySelector('.running')).textShadow === 'none'")
            for w, h in SIZES:
                a.size(w, h)
                x = [a.look(s) for s in (".credits-link", ".running", ".foot > span", ".help-link")]
                self.assertTrue(all(l[0] + l[2] <= r[0] + 1 for l, r in zip(x, x[1:])), f"overlap at {w}: {x}")
                self.assertTrue(x[0][0] >= 0 and x[3][0] + x[3][2] <= w and all(b[1] + b[3] <= h + 1 for b in x), x)
                self.assertAlmostEqual(x[2][0] + x[2][2] / 2, w / 2, delta=2)

    def test_the_glow_does_not_stay_after_a_click(self):
        with App(size=SIZE) as a:
            quiet = style(a, ".running", "color")
            a.click(".running")
            a.until("!!document.querySelector('.report')")
            a.hover((5, 5))
            a.key("Escape")
            a.until("!document.querySelector('.report')")
            a.until(f"getComputedStyle(document.querySelector('.running')).color === {json.dumps(quiet)}")
            # with the keyboard it shows where the keyboard is
            a.js("document.querySelector('.credits-link').focus()")
            a.key("Tab")
            a.until(f"document.activeElement.className === 'running' && getComputedStyle(document.activeElement).color !== {json.dumps(quiet)}")
            a.key("Enter")
            a.until("!!document.querySelector('.report')")

    def test_help_menu(self):
        with App(size=(860, 600)) as a:
            a.click("text=Help")
            self.assertEqual(a.js("[...document.querySelectorAll('.menu .item')].map(e=>e.innerText.trim())"), ["Show the tutorial", "Check for updates", "Report a bug"])
            x, y, w, h = a.look(".menu")
            self.assertTrue(x >= 0 and x + w <= 860 and y + h <= 600)
            a.key("ArrowUp")
            a.key("Enter")
            a.until("!!document.querySelector('.report') && !document.querySelector('.menu:popover-open')")
            a.key("Escape")
            a.click("text=Help")
            a.key("Escape")
            a.until("!document.querySelector('.menu:popover-open')")
            a.click("text=Help")
            a.click((300, 300))
            a.until("!document.querySelector('.menu:popover-open')")
            self.assertEqual(a.errors, [])


class Credits(unittest.TestCase):
    def test_what_stands_there_and_where_it_leads(self):
        with GitHub() as g, App(size=SIZE) as a:
            a.click("text=Credits")
            self.assertEqual(a.text(".made"), "Created by Ekouh & Lily Yoshimi")
            self.assertTrue(neutral(style(a, ".made", "color")) and neutral(style(a, ".made b", "color")))
            shown = a.text(".credits")
            for words in ("The trait names follow Motorsport Manager. Their texts were written for StatRacers.", f"StatRacers {VERSION}", "Lorc", "GitHub is asked for new versions"):
                self.assertIn(words, shown)
            a.click("text=github.com/Ekouh/StatRacers")
            self.assertEqual(g.page(a), HOME)
            a.click("text=Support on Ko-fi")
            self.assertEqual(g.page(a, 2), "https://ko-fi.com/ekouh")
            g.answer = [release("2.0", "v2.0.1")]
            a.click("text=Check for updates")
            a.until("document.querySelector('.credits .said').innerText === 'You have the newest version.'")
            g.answer = [release("v99.1", "Big one")]
            a.click("text=Check for updates")
            a.until("document.querySelector('.credits .said').innerText === 'Version 99.1.0 is available.'")
            a.click("text=Show")
            a.until("document.querySelector('.update h2').innerText === 'StatRacers 99.1.0 is available'")
            a.key("Escape")
            for w, h in SIZES:
                a.size(w, h)
                fits(self, a, "dialog.question", w, h)
            self.assertEqual(a.errors, [])


def by_hand(a):
    a.click("text=Help")
    a.click(".item:nth-child(2)")


def said(a, title):
    a.until(f"document.querySelector('.update h2')?.innerText === {json.dumps(title)}")
    return a.text(".update")


class Updates(unittest.TestCase):
    """What GitHub can say, and what the person reads."""

    def test_every_answer_by_hand(self):
        with GitHub() as g, App(size=SIZE) as a:
            newest = "StatRacers is up to date"
            for answer in ([release("2.0", "v2.0.1")], [release("v" + VERSION, VERSION)], [], [release("99.0", "99.0", prerelease=True), release("98.0", "", draft=True), release("v97.0-beta", "97.0 beta")]):
                g.answer = answer
                by_hand(a)
                said(a, newest)
                a.key("Escape")
            major, minor, patch = map(int, VERSION.split("."))
            # the tag is older than the name, the number has two digits, and the notes try to be a page
            g.answer = [release("2.0", f"v{major}.{minor}.{patch + 10}", "## New\n- **Fast** <img src=x onerror=alert(1)>\n" + "\n".join(f"- Line {i}" for i in range(80)))]
            by_hand(a)
            text = said(a, f"StatRacers {major}.{minor}.{patch + 10} is available")
            for words in ("Released on 10 Jan 2027", f"You have {VERSION}", "• Fast <img src=x onerror=alert(1)>", "How to update", "download StatRacers.exe", "Close StatRacers", "Your cards and settings stay"):
                self.assertIn(words, text)
            self.assertFalse(a.js("!!document.querySelector('.notes img')"))
            self.assertTrue(a.js("(()=>{const n=document.querySelector('.notes');return n.scrollHeight>n.clientHeight+20})()"))
            for w, h in SIZES:
                a.size(w, h)
                fits(self, a, ".update", w, h)
            a.size(*SIZE)
            # without a file that can be checked there is only the page, and the sign leads to this window too
            self.assertFalse(a.js("[...document.querySelectorAll('.update .button')].some(b=>b.checkVisibility()&&b.innerText.includes('Quick'))"))
            a.key("Escape")
            a.click(".ready")
            said(a, f"StatRacers {major}.{minor}.{patch + 10} is available")
            a.click(".update .primary:not([hidden])")
            # never the address that came with the answer
            self.assertEqual(g.page(a), f"{HOME}/releases/tag/2.0")
            a.key("Escape")
            bad = "Could not check for updates"
            reset = int(time.time()) + 1800
            for status, answer, headers, words in (
                (403, {}, {"X-RateLimit-Remaining": "0", "X-RateLimit-Reset": str(reset)}, "Try again after " + time.strftime("%I:%M %p", time.localtime(reset)).lstrip("0")),
                (429, {}, {}, "Try again in an hour"), (500, b"oops", {}, "a problem of its own"), (200, b"<html>Hotel login</html>", {}, "does not understand"), (200, {"message": "?"}, {}, "does not understand"), (301, b"", {"Location": "https://evil.example"}, "301"), (200, [release("latest", "Now even better")], {}, "no version number")):
                g.status, g.answer, g.headers = status, answer, headers
                by_hand(a)
                self.assertIn(words, said(a, bad))
                self.assertTrue(a.js("document.querySelector('.update .button').checkVisibility()"))
                a.key("Escape")
            g.server.shutdown(); g.server.server_close()
            by_hand(a)
            self.assertIn("GitHub", said(a, bad))
            # nothing about the person or the card travels along
            for path, headers in g.asked:
                self.assertEqual(path, "/github/repos/Ekouh/StatRacers/releases?per_page=30")
                self.assertEqual(headers["User-Agent"], f"StatRacers/{VERSION}")
                self.assertLessEqual({k.lower() for k in headers}, {"host", "user-agent", "accept", "accept-encoding", "connection", "cache-control", "pragma"})
            self.assertEqual(a.errors, [])


class EveryStart(unittest.TestCase):
    """The look at the start of the program, and how it tells about a new version."""

    def test_every_start_asks_and_tells(self):
        ready = "document.querySelector('.ready').checkVisibility() && document.querySelector('.ready').innerText.trim()"
        quiet = "!document.querySelector('.message').checkVisibility() && !document.querySelector('dialog')"
        with GitHub() as g:
            # Lily's case: one start with nothing new, the release, and another start a moment later
            g.answer = [release("v" + VERSION)]
            a = App(size=SIZE, updates=True)
            try:
                time.sleep(1.5)
                self.assertEqual((len(g.asked), a.js(ready), a.js(quiet)), (1, False, True))
            finally:
                a.close(clean=False)
            g.answer = [release("v99.0.0", "")]
            with App(home=a.home, size=SIZE) as b:
                # the first time the window opens by itself
                said(b, "StatRacers 99.0.0 is available")
                self.assertEqual((len(g.asked), b.js(ready)), (2, "Version 99.0.0 - Update Ready"))
                b.until("fetch('/api/start',{method:'POST',body:'{}'}).then(r=>r.json()).then(r=>r.program.found.version === '99.0.0')")
                self.assertEqual((program(b)["told"], program(b)["updates"]), ("99.0.0", True))
                b.key("Escape")
                time.sleep(1)
                # once in a start, however long it runs
                self.assertEqual((len(g.asked), b.js(quiet)), (2, True))
                kept = program(b)
            f = a.home / "Roaming/StatRacers/program.json"
            f.write_text(json.dumps(kept | {"future": [1]}))
            with App(home=a.home, size=SIZE) as c:
                # after that a line says it at each start, and the window comes with a click
                c.message("StatRacers 99.0.0 is available.")
                self.assertFalse(c.js("!!document.querySelector('dialog')"))
                c.click(".message .button:not(.icon)")
                said(c, "StatRacers 99.0.0 is available")
                self.assertEqual((len(g.asked), program(c)["future"]), (3, [1]))
                c.key("Escape")
                # switched off, it never asks by itself
                c.click("text=Credits")
                c.click(".credits .switch")
                c.until("document.querySelector('.credits .switch').ariaChecked === 'false'")
                time.sleep(0.3)
                self.assertFalse(program(c)["updates"])
            with App(home=a.home, size=SIZE) as d:
                time.sleep(1.5)
                # what it knows already it still shows
                self.assertEqual((len(g.asked), d.js(ready), d.js(quiet)), (3, "Version 99.0.0 - Update Ready", True))
            # the version came in another way: nothing is ready any more
            f.write_text(json.dumps(kept | {"found": {"version": VERSION}}))
            g.answer = [release("v" + VERSION)]
            with App(home=a.home, size=SIZE) as e:
                e.own = True
                time.sleep(1.5)
                self.assertEqual((e.js(ready), e.js(quiet), e.errors), (False, True, []))

    def test_the_window_does_not_wait_for_a_slow_answer(self):
        with GitHub() as g:
            g.wait, g.answer = 6, [release("v99.0.0", "")]
            with App(size=SIZE, updates=True) as a:
                a.fill("Name", "Quick")
                self.assertEqual((a.text(".driver-name"), len(g.asked)), ("Quick", 1))
                self.assertFalse(a.js("document.querySelector('.message').checkVisibility()"))
                # asking by hand meanwhile joins the question that is on its way
                by_hand(a)
                said(a, "Checking for updates")
                a.until("document.querySelector('.update h2').innerText.includes('99.0.0')", 12)
                self.assertEqual(len(g.asked), 1)
            # and the program can be closed while it waits
            began = time.time()
            with App(size=SIZE, updates=True) as a:
                a.until("1")
            self.assertLess(time.time() - began, 20)

    def test_a_failed_look_at_the_start_says_nothing_and_comes_again(self):
        with GitHub() as g:
            g.status, g.answer = 500, [release("v99.0.0", "")]
            with App(size=SIZE, updates=True) as a:
                time.sleep(1.5)
                self.assertEqual(len(g.asked), 1)
                self.assertFalse(a.js("document.querySelector('.message').checkVisibility() || !!document.querySelector('dialog') || document.querySelector('.ready').checkVisibility()"))
                # the PC is online a little later
                g.status = 200
                a.click(a.field("Name"))
                a.until("document.querySelector('.ready').checkVisibility()", 15)
                # whoever is typing gets a line instead of a window
                a.message("StatRacers 99.0.0 is available.")
                self.assertEqual((len(g.asked), a.js("!!document.querySelector('dialog')"), a.js("document.activeElement.matches('input')"), a.errors), (2, False, True, []))


class Tutorial(unittest.TestCase):
    TITLES = ["Link your accounts", "Add your games", "Bring in your results", "The nine driver statistics", "Give your driver character", "Make the card yours"]
    OPEN = "!!document.querySelector('.guide')"

    def title(self, a):
        return a.text(".guide h2")

    def test_first_start_all_steps_and_never_again(self):
        a = App(size=SIZE, tutorial=True)
        try:
            a.until(self.OPEN)
            self.assertEqual(self.title(a), "Welcome to StatRacers")
            for t in self.TITLES:
                a.click(".guide .primary")
                self.assertEqual(self.title(a), t)
            self.assertEqual(a.text(".guide .primary"), "Done")
            self.assertFalse(a.js("document.querySelector('.guide .quiet').checkVisibility({visibilityProperty:true})"))
            a.click(".guide .primary")
            a.until("!document.querySelector('.guide')")
            self.assertEqual(program(a)["tutorial"], VERSION)
            self.assertEqual(a.errors, [])
        finally:
            a.close(clean=False)
        with App(home=a.home, size=SIZE) as b:
            b.own = True
            time.sleep(1.2)
            self.assertFalse(b.js(self.OPEN))
            b.click("text=Help")
            b.click("text=Show the tutorial")
            b.until(self.OPEN)
            self.assertEqual(self.title(b), "Welcome to StatRacers")

    def test_after_an_update_it_says_what_is_new(self):
        self.updated({"look.txt": "Primary Colour=#112233\n"}, {"program.json": json.dumps({"since": "2.0.1", "tutorial": "2.0.1", "updates": False})})

    def test_a_damaged_file_means_defaults(self):
        # and with them the look for updates is on, so this needs somebody else to answer
        with GitHub():
            self.updated({"window.txt": "", "program.json": "{ damaged"})

    def updated(self, *before):
        for left in before:
            home = folder("updated")
            (home / "Roaming/StatRacers").mkdir(parents=True)
            for name, text in left.items():
                (home / "Roaming/StatRacers" / name).write_text(text)
            with App(home=home, size=SIZE, tutorial=True) as a:
                a.until(self.OPEN)
                self.assertEqual(self.title(a), f"What is new in {VERSION}")
                a.click("text=Skip")
                a.until("!document.querySelector('.guide')")
                self.assertEqual(program(a)["tutorial"], VERSION)
            with App(home=home, size=SIZE) as a:
                time.sleep(1)
                self.assertFalse(a.js(self.OPEN))

    def test_keyboard_and_sizes(self):
        with App(size=(860, 600), tutorial=True) as a:
            a.until(self.OPEN)
            inside = "document.querySelector('.guide').contains(document.activeElement)"
            places = set()
            for i in range(7):
                for w, h in SIZES:
                    a.size(w, h)
                    time.sleep(0.25)
                    fits(self, a, ".guide", w, h)
                    if (w, h) == (860, 600):
                        places.add(tuple(a.look(".guide .primary")[:2]))
                for _ in range(4):
                    a.key("Tab")
                    self.assertTrue(a.js(inside))
                a.key("ArrowRight")
            # the button to go on never moves
            self.assertEqual(len(places), 1)
            self.assertEqual(self.title(a), self.TITLES[-1])
            a.key("ArrowLeft")
            self.assertEqual(self.title(a), self.TITLES[-2])
            a.key("Tab", shift=True)
            self.assertTrue(a.js(inside))
            a.key("Escape")
            a.until("!document.querySelector('.guide')")
            a.fill("Name", "Works")
            self.assertEqual(a.text(".driver-name"), "Works")

    def test_never_over_a_question(self):
        with App(write(Morale="lots"), size=SIZE, tutorial=True) as a:
            a.until("!!document.querySelector('dialog')")
            time.sleep(1)
            self.assertFalse(a.js(self.OPEN))
            a.click("text=OK")
            time.sleep(0.5)
            self.assertFalse(a.js(self.OPEN))
            self.assertNotIn("tutorial", program(a))
            home = a.home
            a.own = False
        # it comes at the next start instead, still as a welcome
        with App(write(), home=home, size=SIZE, tutorial=True) as a:
            a.own = True
            a.until(self.OPEN)
            self.assertEqual(self.title(a), "Welcome to StatRacers")

    def test_dropping_and_closing_go_on(self):
        a = App(size=SIZE, tutorial=True)
        try:
            a.until(self.OPEN)
            f = write()
            a.js("window.statracers({type:'drag',on:true});1")
            self.assertFalse(a.js("document.querySelector('.guide').checkVisibility({visibilityProperty:true})"))
            a.js(f"window.statracers({{type:'drop',paths:[{str(f)!r}],x:5,y:5}});1")
            a.message("Opened Lily.txt")
            a.until("!document.querySelector('.guide')")
            a.click("text=Help")
            a.click("text=Show the tutorial")
            a.until(self.OPEN)
            filewindow.ask_to_close(a.process.pid)
            self.assertEqual(a.process.wait(8), 0)
        finally:
            a.close()

    def test_the_look_for_updates_comes_after_it(self):
        with GitHub() as g:
            g.answer = [release("v99.0.0", "")]
            with App(size=SIZE, tutorial=True, updates=True) as a:
                a.until(self.OPEN)
                time.sleep(1)
                self.assertEqual(g.asked, [])
                a.key("Escape")
                a.until("document.querySelector('.update h2')?.innerText === 'StatRacers 99.0.0 is available'")


class Reports(unittest.TestCase):
    SECRET = ("Lily", "Yoshimi", "Grip Runners", "REQUIEM", "talented", "Keep pushing", "helmet", "Users", "Secret", "Zoë", "zoegamer", "wrong-key", "76561190000000001", "My Own Racer", "C:\\", "C:/")

    def full(self, g):
        """A program with a card full of names and paths, a connected account, and faults that repeat them."""
        f = write()
        f.with_name("Lily.games.json").write_text(json.dumps({"version": 1, "alias": "zoegamer", "games": [{"key": "a", "name": "My Own Racer", "platform": "PC", "entries": []}, {"key": "b", "game": "iracing", "platform": "PC", "entries": []}]}))
        a = App(f, size=SIZE)
        a.js("fetch('/api/service-connect',{method:'POST',body:JSON.stringify({id:'steam',key:'0123456789ABCDEF0123456789ABCDEF',extra:'zoegamer'})}).then(r=>r.json())")
        a.js("""(()=>{console.error(new Error('Lily.txt could not be opened: C:\\\\Users\\\\Secret Name\\\\My Cards\\\\Lily.txt is not there'));
            console.error('The team Grip Runners of ZOEGAMER failed at reading \\'team\\''); console.error('Unexpected token, "Driver Name=Lily Yosh" is not valid');
            console.error('picture C:/Users/Secret/helmet.png'); console.error('same again'); console.error('same again');
            Promise.reject(new TypeError('Cannot read properties of null (reading \\'Yoshimi\\')'));return 1})()""")
        return a

    def test_nothing_personal_and_nothing_without_a_yes(self):
        with GitHub() as g:
            a = self.full(g)
            try:
                a.click(".running")
                self.assertFalse(a.js("document.querySelector('.report-more').checkVisibility()"))
                a.click("text=Open on GitHub")
                self.assertIn("what happened first", a.text(".report-said"))
                a.type("It stops & starts")
                a.click("text=Open on GitHub")
                q = parse_qs(urlsplit(g.page(a)).query)
                self.assertTrue(g.pages[0].startswith(HOME + "/issues/new?title="))
                self.assertEqual(q["title"], ["It stops & starts"])
                self.assertEqual(q["body"], [f"StatRacers {VERSION}\n\n### What happened\nIt stops & starts\n"])
                a.click(".report .switch")
                a.until("document.querySelector('.report-more textarea').value.includes('Last faults')")
                facts = a.js("document.querySelector('.report-more textarea').value")
                for words in (f"StatRacers: {VERSION}", "Windows 1", ", build ", "WebView2: 1", "Window: 1366 x 688, scaling 100%", "On screen: Info Card", "Games: 2, with 0 entries", "Linked accounts: Steam", "same again (2 times)", "TypeError"):
                    self.assertIn(words, facts)
                for secret in (*self.SECRET, os.environ.get("USERNAME", "Secret"), str(a.home)):
                    self.assertNotIn(secret.lower(), facts.lower())
                # what the person deletes is gone, also in the finished text
                a.js("(()=>{const t=document.querySelector('.report-more textarea');t.value='Only this';t.dispatchEvent(new Event('input'))})()")
                a.js("Object.defineProperty(navigator,'clipboard',{value:{writeText:async(t)=>{window.copied=t}}});1")
                a.click("text=Copy report")
                a.until("!!window.copied")
                self.assertEqual(a.js("window.copied"), f"StatRacers {VERSION}\n\n### What happened\nIt stops & starts\n\n### Diagnostic information\n```\nOnly this\n```\n")
                self.assertIn("Copied", a.text(".report-said"))
                self.assertEqual(len(g.pages), 1)
            finally:
                a.js("fetch('/api/service-disconnect',{method:'POST',body:JSON.stringify({id:'steam'})}).then(()=>1)")
                a.close()

    def test_a_long_report_is_copied(self):
        with GitHub() as g, App(size=SIZE) as a:
            a.js("Object.defineProperty(navigator,'clipboard',{value:{writeText:async(t)=>{window.copied=t}}});1")
            a.click(".running")
            long = "The card is empty after a while. " * 90
            a.paste(long)
            a.click("text=Open on GitHub")
            page = g.page(a)
            self.assertLess(len(page), 2000)
            self.assertIn("Ctrl+V", parse_qs(urlsplit(page).query)["body"][0])
            self.assertIn(long.strip(), a.js("window.copied"))
            a.until("document.querySelector('.report-said').innerText.includes('too long for an address, so it was copied')")
            # when Windows refuses, nothing opens and the person is told
            a.js("navigator.clipboard.writeText = async () => { throw 1 }; document.execCommand = () => false; 1")
            a.click("text=Open on GitHub")
            a.until("document.querySelector('.report-said').innerText.includes('Please shorten it')")
            self.assertEqual(len(g.pages), 1)

    def test_a_closed_window_keeps_what_was_typed(self):
        with App(size=SIZE) as a:
            a.click(".running")
            a.type("Half a sent")
            a.key("Enter")
            a.type("ence")
            a.key("Escape")
            a.until("!document.querySelector('.report')")
            a.click("text=Help")
            a.click("text=Report a bug")
            self.assertEqual(a.js("document.querySelector('.report textarea').value"), "Half a sent\nence")
            # the question before the window closes, over the report: after Cancel the typing goes on where it was
            a.key("Escape")
            a.fill("Name", "Changed")
            a.click(".running")
            filewindow.ask_to_close(a.process.pid)
            a.until("document.querySelectorAll('dialog[open]').length === 2")
            a.key("Escape")
            a.until("document.querySelectorAll('dialog[open]').length === 1")
            a.type("!")
            self.assertEqual(a.js("document.querySelector('.report textarea').value"), "Half a sent\nence!")
            a.click(".report .switch")
            for w, h in SIZES:
                a.size(w, h)
                fits(self, a, ".report", w, h)
            self.assertEqual(a.errors, [])


if __name__ == "__main__":
    unittest.main()
