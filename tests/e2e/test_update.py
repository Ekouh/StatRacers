"""StatRacers updates itself: a newer one is loaded from a stand-in for GitHub, takes the place of the old one and opens the same driver.
The newer one is this build with another version written into it. Needs a test build (`cargo build`)."""
import ctypes, hashlib, json, os, shutil, struct, tempfile, time, unittest
from pathlib import Path
from driver import App, find_program
from profiles import FULL, write
from test_system import SIZE, VERSION, GitHub, fits, release, SIZES
from test_updater import kernel, wait, windows_from

NEXT = "9" + VERSION[1:]


def changed(version):
    """This build, saying that it is another version."""
    data = find_program().read_bytes()
    for code in ("utf-8", "utf-16-le"):
        data = data.replace(VERSION.encode(code), version.encode(code))
    return data


def entry(data):
    """Where in the file the program begins to run."""
    pe = struct.unpack_from("<I", data, 60)[0]
    parts, size, start = struct.unpack_from("<H", data, pe + 6)[0], struct.unpack_from("<H", data, pe + 20)[0], struct.unpack_from("<I", data, pe + 40)[0]
    for i in range(parts):
        length, at, _, raw = struct.unpack_from("<IIII", data, pe + 24 + size + 40 * i + 8)
        if at <= start < at + length:
            return raw + start - at
    raise ValueError


class Process:
    """A program that was not started by this test itself."""
    def __init__(self, pid):
        self.pid, self.h = pid, ctypes.c_void_p(kernel.OpenProcess(0x100001, False, pid))

    def poll(self):
        return None if kernel.WaitForSingleObject(self.h, 0) else 0

    def wait(self, seconds):
        wait(lambda: self.poll() == 0, seconds)

    def kill(self):
        kernel.TerminateProcess(self.h, 1)


class SelfUpdate(unittest.TestCase):
    """What all of them need. Each test has a class of its own, so that they can run side by side."""
    def setUp(self):
        self.folder = Path(tempfile.mkdtemp(prefix="statracers-self-")).resolve()
        self.program = self.folder / "StatRacers.exe"
        shutil.copy(find_program(), self.program)
        self.old = self.program.read_bytes()
        self.apps = []
        self.g = GitHub()
        self.g.__enter__()
        self.addCleanup(self.g.__exit__)

    def tearDown(self):
        for a in self.apps:
            if a.process.poll() is None:
                a.close(clean=False)
        for a in self.apps:
            if a.process.poll() is None:
                a.process.kill()
        for a in [a for a in self.apps if a.own]:
            shutil.rmtree(a.home, ignore_errors=True)
        for _ in range(50):
            shutil.rmtree(self.folder, ignore_errors=True)
            if not self.folder.exists():
                break
            time.sleep(0.1)

    def offer(self, data, says=None, **more):
        """Puts a program on GitHub. `says` is what it should contain, when something else is there."""
        said = says or data
        self.g.files["v" + NEXT] = data
        self.g.answer = [release("v" + NEXT, NEXT, "- Better", assets=[{"name": "StatRacers.exe", "state": "uploaded", "size": len(said), "digest": "sha256:" + hashlib.sha256(said).hexdigest()} | more])]

    def start(self, *args, **more):
        self.apps.append(App(*args, size=SIZE, program=self.program, **({} if "home" in more else {"updates": True}), **more))
        return self.apps[-1]

    def ready(self, a):
        """The window about the new version was there and is closed again."""
        a.until("!!document.querySelector('dialog.update[open]')")
        a.key("Escape")
        a.until("!document.querySelector('dialog')")
        self.assertEqual(a.text(".ready"), f"Version {NEXT} - Update Ready")

    def arrived(self, a):
        """The new program that came up in place of `a`, which closes by itself."""
        pid = wait(lambda: next((p for _, p in windows_from(self.folder) if p not in {x.process.pid for x in self.apps}), None), 30)
        b = a.follower(Process(pid))
        self.apps.append(b)
        self.assertEqual(b.text(".running"), "v" + NEXT)
        a.process.wait(15)
        return b

    def files(self):
        return sorted(f.name for f in self.folder.iterdir())

    def untouched(self):
        self.assertEqual((self.files(), self.program.read_bytes() == self.old), (["StatRacers.exe"], True))

    def note(self, a):
        return json.loads((a.home / "Roaming/StatRacers/program.json").read_text(encoding="utf-8"))


class OneClick(SelfUpdate):
    def test_one_click_on_the_sign(self):
        new = changed(NEXT)
        self.offer(new)
        self.g.pace = 20
        card = write(FULL, "Zoë.txt")
        before = {f: f.read_bytes() for f in card.parent.iterdir()}
        a = self.start(card)
        name = a.text(".driver-name")
        self.ready(a)
        a.js("window.signs=[];new MutationObserver(()=>signs.push(document.querySelector('.ready').innerText.trim())).observe(document.querySelector('.ready'),{childList:true,subtree:true,characterData:true})")
        a.click(".ready")
        a.until("window.signs.some(s=>/Downloading .* - \\d\\d%/.test(s))")
        seen = a.js("[...new Set(signs)]")
        self.assertTrue(all(s.startswith("Downloading " + NEXT) for s in seen), seen)
        # while it works, another click and the window of the update begin nothing new
        self.assertTrue(a.js("document.querySelector('.ready').disabled"))
        a.js("document.querySelector('.ready').click()")
        b = self.arrived(a)
        # the same driver is open, and nobody had to do anything
        self.assertEqual(b.text(".driver-name"), name)
        b.message(f"StatRacers was updated from {VERSION} to {NEXT}.")
        self.assertEqual(self.files(), ["StatRacers.exe", "StatRacers.old.exe"])
        self.assertEqual((self.program.read_bytes() == new, (self.folder / "StatRacers.old.exe").read_bytes() == self.old), (True, True))
        self.assertEqual({f: f.read_bytes() for f in card.parent.iterdir()}, before)
        self.assertEqual((self.g.loads, a.process.poll()), (["v" + NEXT], 0))
        # it asks GitHub too, finds itself, and has nothing to offer
        wait(lambda: len(self.g.asked) == 2)
        time.sleep(0.5)
        self.assertFalse(b.js("document.querySelector('.ready').checkVisibility()"))
        self.assertEqual((self.note(b).get("updating"), self.note(b).get("found"), b.errors), (None, None, []))


class QuickUpdate(SelfUpdate):
    def test_quick_update_asks_about_an_unsaved_card(self):
        self.offer(changed(NEXT))
        self.g.pace = 8
        a = self.start()
        a.until("!!document.querySelector('dialog.update[open]')")
        a.click("text=Quick Update")
        a.until("/Downloading: [\\d.]+ of [\\d.]+ MB/.test(document.querySelector('.update').innerText)")
        self.assertTrue(a.js("document.querySelector('.update .bar-of').checkVisibility() && !document.querySelector('.update .primary').checkVisibility()"))
        for w, h in SIZES:
            a.size(w, h)
            fits(self, a, ".update", w, h)
        a.size(*SIZE)
        # the page may have to start again in the middle; the download goes on, and the card can be worked on meanwhile
        a.crash()
        a.until("document.querySelector('.ready')?.innerText.includes('Downloading')", 10)
        a.fill("Name", "Nova Reyes")
        a.until("document.querySelector('dialog')?.innerText.includes('before StatRacers restarts')", 15)
        self.assertEqual(self.files(), ["StatRacers.exe", "StatRacers.old.exe"])
        a.click("text=Cancel")
        a.message(f"StatRacers {NEXT} is installed. It starts after a restart.")
        self.assertEqual((a.text(".ready"), a.text(".driver-name")), ("Restart to finish the update", "Nova Reyes"))
        # the window of the update says the same
        a.click("text=Help")
        a.click(".item:nth-child(2)")
        a.until(f"document.querySelector('.update h2')?.innerText === 'StatRacers {NEXT} is installed'")
        a.click(".update .primary")
        a.until("[...document.querySelectorAll('dialog')].some(d=>d.innerText.includes('before StatRacers restarts'))")
        a.click("text=Restart without saving")
        b = self.arrived(a)
        self.assertEqual((self.g.loads, b.errors), (["v" + NEXT], []))


class ClosedInstead(SelfUpdate):
    def test_closed_instead_of_restarted(self):
        """Who closes the program after the installation finds the new one at the next start."""
        self.offer(changed(NEXT))
        a = self.start()
        self.ready(a)
        a.fill("Name", "Nova Reyes")
        a.click(".ready")
        a.until("document.querySelector('dialog')?.innerText.includes('before StatRacers restarts')", 15)
        a.click("text=Cancel")
        a.close(clean=False)
        b = self.start(home=a.home)
        self.assertEqual((b.text(".running"), self.files()), ("v" + NEXT, ["StatRacers.exe", "StatRacers.old.exe"]))
        b.message("StatRacers was updated from")


class WhatGoesWrong(SelfUpdate):
    def test_what_goes_wrong_changes_nothing(self):
        new = changed(NEXT)
        damaged = bytearray(new)
        damaged[len(new) // 2] ^= 1
        a = self.start()
        time.sleep(0.5)

        def fails(words):
            a.js("document.querySelector('.message').hidden = true")
            a.click("text=Help")
            a.click(".item:nth-child(2)")
            a.click("text=" + a.until("[...document.querySelectorAll('.update .primary')].find(b=>b.checkVisibility())?.innerText.trim()"))
            a.until(f"document.querySelector('.update p.bad')?.innerText.includes({json.dumps(words)})", 15)
            self.assertIn("Nothing was", a.text(".update p.bad"))
            self.assertEqual(a.text(".update h2"), "The update did not work")
            self.untouched()
            self.assertTrue(a.js("[...document.querySelectorAll('.update .button')].filter(b=>b.checkVisibility()).map(b=>b.innerText.trim()).join() === 'Try again,Open the release page,Close'"))
            a.key("Escape")

        def check():
            a.click("text=Help")
            a.click(".item:nth-child(2)")
            a.until("!!document.querySelector('.update')")

        self.offer(bytes(damaged), new)
        check()
        a.until("document.querySelector('.ready').checkVisibility()")
        a.key("Escape")
        fails("damaged")
        # cut off twice, and the file is gone
        self.g.files["v" + NEXT], self.g.cut = new, [len(new) // 3, len(new) // 2]
        before = len(self.g.loads)
        fails("interrupted")
        self.assertEqual(len(self.g.loads), before + 2)
        self.g.files.clear()
        fails("does not have the file")
        # no right to write in the folder: there is something that cannot be replaced
        self.g.files["v" + NEXT] = new
        (self.folder / "StatRacers.new.exe").mkdir()
        a.js("document.querySelector('.ready').click()")
        a.message("does not let StatRacers change files in its own folder", 15)
        (self.folder / "StatRacers.new.exe").rmdir()
        self.untouched()
        # the sign is still there; cut off once it goes on by itself
        self.g.cut = [1000]
        self.assertEqual(a.text(".ready"), f"Version {NEXT} - Update Ready")
        a.click(".ready")
        b = self.arrived(a)
        self.assertEqual((a.errors, b.errors), ([], []))


class DoesNotComeUp(SelfUpdate):
    def test_a_new_version_that_does_not_come_up(self):
        new = changed(NEXT)
        at = entry(new)
        # Windows cannot start the one; the other ends at once without a window
        for data in (new[:200] + bytes(400) + new[600:], new[:at] + b"\x31\xc0\xc3" + new[at + 3:]):
            self.offer(data)
            a = self.start()
            self.ready(a)
            a.click(".ready")
            a.until("document.querySelector('.update h2')?.innerText === 'The update did not work'", 30)
            self.assertIn(f"StatRacers {NEXT} did not start on this PC, so {VERSION} is back in its place.", a.text(".update"))
            self.untouched()
            self.assertIsNone(self.note(a).get("updating"))
            # the person goes on as before
            a.key("Escape")
            a.fill("Name", "Nova")
            self.assertEqual((a.text(".driver-name"), a.text(".running")), ("Nova", "v" + VERSION))
            a.close()


class TwoWindows(SelfUpdate):
    def test_two_windows_and_a_program_that_was_stopped(self):
        self.offer(changed(NEXT))
        self.g.pace = 5
        a = self.start()
        self.ready(a)
        b = self.start(home=a.home, beside=[a])
        a.click(".ready")
        wait(lambda: self.g.loads)
        b.until("document.querySelector('.ready').checkVisibility()")
        b.click(".ready")
        b.message("Another StatRacers window is already loading this update.", 15)
        # the first one is stopped in the middle
        a.process.kill()
        a.process.wait(10)
        self.assertEqual(self.files(), ["StatRacers.exe", "StatRacers.new.exe"])
        self.assertEqual(self.program.read_bytes(), self.old)
        c = self.start(home=a.home, beside=[a, b])
        self.untouched()
        self.g.pace = 0
        c.until("document.querySelector('.ready').checkVisibility()")
        c.click(".ready")
        d = self.arrived(c)
        # the other window of the old version has nothing left to load
        loads = len(self.g.loads)
        b.click(".ready")
        pid = wait(lambda: next((p for _, p in windows_from(self.folder) if p not in {x.process.pid for x in self.apps}), None), 30)
        self.apps.append(App.__new__(App))
        e = self.apps[-1]
        e.own, e.process, e.close = False, Process(pid), lambda **_: e.process.kill()
        b.process.wait(15)
        self.assertEqual((len(self.g.loads), self.files()), (loads, ["StatRacers.exe", "StatRacers.old.exe"]))
        self.assertEqual(d.errors, [])


class OtherWebView(SelfUpdate):
    def test_a_version_that_starts_its_web_view_in_another_way(self):
        """WebView2 refuses that in the same folder. Another port for the tests is such another way, and the first one is still open."""
        a = self.start()
        b = self.start(home=a.home)
        self.assertNotEqual(a.port, b.port)
        b.fill("Name", "Nova")
        self.assertEqual((b.text(".driver-name"), a.text(".running"), a.errors, b.errors), ("Nova", "v" + VERSION, [], []))


if __name__ == "__main__":
    unittest.main()
