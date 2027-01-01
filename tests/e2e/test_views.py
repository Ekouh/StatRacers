"""Both cards, turning in 3D, export, window sizes, and settings that live outside the interface."""
import json, re, struct, time, unittest, zlib
from pathlib import Path
import filewindow
from driver import App, find_program
from profiles import folder, write


def png(path):
    """(width, height, dots per metre, rows of RGBA or RGB bytes, bytes per dot) of an exported picture."""
    b, at, data, size, dots = Path(path).read_bytes(), 8, b"", None, 0
    while at < len(b):
        n, kind = struct.unpack(">I4s", b[at:at + 8])
        body = b[at + 8:at + 8 + n]
        assert zlib.crc32(kind + body) == struct.unpack(">I", b[at + 8 + n:at + 12 + n])[0], "damaged file"
        if kind == b"IHDR":
            size = struct.unpack(">IIBB", body[:10])
        elif kind == b"IDAT":
            data += body
        elif kind == b"pHYs":
            dots = struct.unpack(">I", body[:4])[0]
        at += 12 + n
    assert kind == b"IEND"
    return size[0], size[1], dots, zlib.decompress(data), {2: 3, 6: 4}[size[3]]


def different(a, b):
    """How many bytes of two equally long pieces differ."""
    assert len(a) == len(b)
    return len(a) - (int.from_bytes(a, "big") ^ int.from_bytes(b, "big")).to_bytes(len(a), "big").count(0)


def pose(a):
    a.until("!document.querySelector('.stage.changing') && !document.getAnimations().length", 5)
    return a.text(".summary b") or a.js("document.querySelector('.summary b').textContent")


class Views(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.a = App(write(), size=(1920, 1000))

    @classmethod
    def tearDownClass(cls):
        cls.a.close()

    def setUp(self):
        self.a.js("document.activeElement.blur()")
        if self.a.js("document.querySelector('canvas.solid').checkVisibility()"):
            self.a.key("3", ctrl=True)
            time.sleep(0.5)
        self.a.key("1", ctrl=True)
        time.sleep(0.6)

    def test_buttons(self):
        a = self.a
        self.assertEqual(pose(a), "Info Card")
        self.assertTrue(a.js("[...document.querySelectorAll('.views.left button')].every(b=>b.disabled)"))
        a.click("text=Trading Card")
        side = pose(a)
        a.click("text=Flip Sides")
        time.sleep(0.5)
        self.assertNotEqual(pose(a), side)
        a.click("text=3D")
        time.sleep(0.6)
        self.assertEqual(pose(a), "Trading Card 3D")
        a.click("text=2D")
        time.sleep(0.5)
        self.assertNotEqual(pose(a), side)

    def test_quick_changes_end_on_the_last_choice(self):
        for k in "21212":
            self.a.key(k, ctrl=True)
        time.sleep(3)
        self.assertIn("Trading Card", pose(self.a))
        self.assertTrue(self.a.js("document.querySelector('.front').checkVisibility()") if self.a.js("!!document.querySelector('.front')") else True)

    def test_dragging_to_the_back_stays_there(self):
        a = self.a
        a.click("text=Trading Card")
        pose(a)
        if "Back" in pose(a):
            a.click("text=Flip Sides")
            time.sleep(0.5)
        a.click("text=3D")
        time.sleep(0.6)
        x, y = a.spot("canvas.solid")
        a.drag((x, y), (x + 300, y), steps=12)
        time.sleep(0.2)
        a.click("text=2D")
        time.sleep(0.6)
        self.assertEqual(pose(a), "Trading Card Back")
        a.click("text=Flip Sides")
        time.sleep(0.5)
        self.assertEqual(pose(a), "Trading Card Front")

    def test_a_change_on_the_other_side_says_so(self):
        a = self.a
        a.click("text=Trading Card")
        if "Back" in pose(a):
            a.click("text=Flip Sides")
            time.sleep(0.5)
        a.section("Statistics")
        a.click(".panel [aria-label='Consistency down']")
        a.message("This is on the back.")
        a.click(".message .button:not(.icon)")
        time.sleep(0.5)
        self.assertEqual(pose(a), "Trading Card Back")
        a.click("text=Flip Sides")

    def test_parts_of_the_trading_card_lead_to_the_panel(self):
        a = self.a
        a.click("text=Trading Card")
        if "Back" in pose(a):
            a.click("text=Flip Sides")
            time.sleep(0.5)
        # also when its section is closed
        a.section("Career history")
        a.js("(()=>{const h=document.querySelector('.section[aria-label=\"Driver details\"] .head');if(h.getAttribute('aria-expanded')==='true')h.click()})()")
        a.click(".trading:not([hidden]) [data-part=team]")
        self.assertEqual(a.js("document.activeElement.closest('.field').querySelector('.label').textContent"), "Team")


def shoot(a, path):
    a.key("e", ctrl=True)
    a.answer(path)
    a.message("Saved " + Path(path).stem, 20)


def pdf(path):
    """Pages as (width, height, [(side, matrix)]) in points, and the pictures by name, read without the program's own code."""
    b = Path(path).read_bytes()
    assert b.startswith(b"%PDF-1.7") and b.rstrip().endswith(b"%%EOF")
    table = int(b.rsplit(b"startxref", 1)[1].split()[0])
    rows = b[table:].split(b"\n")
    objects = {}
    for n, row in enumerate(rows[2:2 + int(rows[1].split()[1])]):
        if row.endswith(b"n "):
            at = int(row[:10])
            assert b[at:].startswith(b"%d 0 obj" % n), "the table of contents is wrong"
            objects[n] = b[at:b.index(b"\nendobj", at)]
    pages, pictures = [], {}
    kids = next(o for o in objects.values() if b"/Type /Pages" in o)
    for n in re.findall(rb"(\d+) 0 R", kids[kids.index(b"/Kids"):]):
        o = objects[int(n)]
        x0, y0, x1, y1 = map(float, re.search(rb"/MediaBox \[([^]]*)", o)[1].split())
        for name, at in re.findall(rb"/(Front|Back) (\d+) 0 R", o):
            p = objects[int(at)]
            w, h = (int(re.search(rb"/%s (\d+)" % k, p)[1]) for k in (b"Width", b"Height"))
            pictures[name.decode()] = (w, h, zlib.decompress(p[p.index(b"stream\n") + 7:p.rindex(b"\nendstream")]))
        drawn = objects[int(re.search(rb"/Contents (\d+)", o)[1])]
        pages.append((x1 - x0, y1 - y0, [(side.decode(), tuple(map(float, m.split()))) for m, side in re.findall(rb"q ([-\d. ]+) cm /(Front|Back) Do", drawn)]))
    return pages, pictures


class Export(unittest.TestCase):
    def test_every_view_at_its_fixed_size(self):
        to = folder("出 ")
        with App(write(), size=(860, 600)) as a:
            shoot(a, to / "info")
            a.key("2", ctrl=True)
            time.sleep(0.8)
            shoot(a, to / "front.png")
            a.click("text=Flip Sides")
            time.sleep(0.8)
            shoot(a, to / "back.png")
            a.click("text=Export both sides")
            a.answer(to / "flat.pdf")
            a.message("Saved flat.pdf", 20)
            a.key("3", ctrl=True)
            time.sleep(0.8)
            shoot(a, to / "solid.png")
            a.click("text=Export both sides")
            a.answer(to / "solid")
            a.message("Saved solid.pdf", 20)
            self.assertEqual(a.errors, [])
        for name, size in (("info", (2448, 3360)), ("front", (1500, 2100)), ("back", (1500, 2100)), ("solid", (1800, 2400))):
            w, h, dots, _, _ = png(to / f"{name}.png")
            self.assertEqual((w, h, dots), (*size, 23622), name)
        # around the turned card the picture is see-through; the flat ones have no gaps
        self.assertEqual(png(to / "solid.png")[4], 4)
        front, back = [png(to / f"{n}.png")[3] for n in ("front", "back")]
        self.assertGreater(different(front, back), 5000)
        for name in ("flat", "solid"):
            pages, pictures = pdf(to / f"{name}.pdf")
            # front, then back; both exactly 2.5 x 3.5 inches, filled from edge to edge and upright, 600 dots to the inch
            self.assertEqual(pages, [(180, 252, [("Front", (180, 0, 0, 252, 0, 0))]), (180, 252, [("Back", (180, 0, 0, 252, 0, 0))])], name)
            for side, truth in (("Front", front), ("Back", back)):
                w, h, rows = pictures[side]
                self.assertEqual((w, h), (1500, 2100))
                self.assertLess(different(rows, truth), 50, f"{side} in {name}.pdf is not the flat card")
        self.assertEqual([f.name for f in to.iterdir() if f.suffix == ".pdf" or "both" in f.name].__len__(), 2)


class Printing(unittest.TestCase):
    def test_options_are_kept_and_used(self):
        to = folder()
        with App(write(), size=(1366, 688)) as a:
            a.key("2", ctrl=True)
            time.sleep(0.6)
            a.click("text=Print options")
            for t in ("A4", "Short edge"):
                a.click(f"text={t}")
            for i in range(2):
                a.js(f"document.querySelectorAll('.page [role=switch]')[{i}].click()")
            time.sleep(0.4)
            a.click(".sheet-foot .primary")
            a.answer(to / "two.pdf")
            a.message("Saved two.pdf", 20)
            a.click("text=Both on one")
            time.sleep(0.2)
            a.click(".sheet-foot .primary")
            a.answer(to / "one.pdf")
            a.message("Saved one.pdf", 20)
            home = a.home
            self.assertEqual(a.errors, [])
            kept = json.loads(a.settings("print.json") or "{}")
        self.assertEqual((kept.get("paper"), kept.get("together"), kept.get("bleed"), kept.get("marks"), kept.get("flip")), ("a4", True, True, True, "short"))
        pages, pictures = pdf(to / "two.pdf")
        self.assertEqual([p[:2] for p in pages], [(595.276, 841.89)] * 2)
        # with bleed 2.75 x 3.75 inches; the back stands on its head, because the paper is turned over its short edge
        self.assertEqual([[(s, m[0], m[3]) for s, m in p[2]] for p in pages], [[("Front", 198, 270)], [("Back", -198, -270)]])
        self.assertEqual(pictures["Front"][:2], (1650, 2250))
        pages, _ = pdf(to / "one.pdf")
        self.assertEqual([[s for s, _ in p[2]] for p in pages], [["Front", "Back"]])


class ExportContents(unittest.TestCase):
    def test_hints_and_open_boxes_are_not_exported(self):
        to = folder()
        with App(size=(1920, 1000)) as a:
            shoot(a, to / "one.png")
            a.click(".info [data-part=name]")
            a.type("Zed")
            shoot(a, to / "two.png")
            self.assertIsNone(a.js("document.querySelector('.oncard')"))
            a.key("z", ctrl=True)
            shoot(a, to / "three.png")
        one, two, three = [png(to / f"{n}.png")[3] for n in ("one", "two", "three")]
        self.assertGreater(different(one, two), 5000)
        # the graphics card may round a single dot differently
        self.assertLess(different(one, three), 50)

    def test_a_moved_glow_is_exported_everywhere_and_its_handle_nowhere(self):
        to, shown = folder(), {}
        with App(write(), size=(1920, 1000)) as a:
            def every(name):
                """The Info Card as PNG, and both sides of the Trading Card as they are printed."""
                a.key("1", ctrl=True)
                shoot(a, to / f"{name}.png")
                a.key("2", ctrl=True)
                a.click("text=Export both sides")
                a.answer(to / f"{name}.pdf")
                a.message(f"Saved {name}.pdf", 20)
                shown[name] = {"Info": png(to / f"{name}.png")[3], **{side: rows for side, (_, _, rows) in pdf(to / f"{name}.pdf")[1].items()}}
            every("before")
            a.key("1", ctrl=True)
            a.section("Glow")
            a.click("text=Move glow")
            x, y, w, h = a.look(".lighting")
            a.drag((x + w * .2, y + h * .36), (x + w * .8, y + h * .9))
            every("moving")
            # the handle is still on the screen
            self.assertTrue(a.js("document.querySelector('.light-handle').checkVisibility()"))
            a.key("Escape")
            a.until("!document.querySelector('.lighting')")
            every("after")
            self.assertEqual(a.errors, [])
        for card in ("Info", "Front", "Back"):
            self.assertGreater(different(shown["before"][card], shown["after"][card]), 20000, card)
            self.assertLess(different(shown["moving"][card], shown["after"][card]), 100, card)


class ExportRefused(unittest.TestCase):
    def test_cancelled_and_failed(self):
        with App(write(), size=(1366, 688)) as a:
            a.fill("Name", "X")
            a.key("Enter")
            a.key("z", ctrl=True)
            a.message("Undone")
            a.click("text=Export PNG")
            a.answer()
            time.sleep(0.4)
            # an older message would read like the answer
            self.assertFalse(a.js("document.querySelector('.message').checkVisibility()"))
            self.assertEqual(pose(a), "Info Card")
            to = folder()
            taken = to / "taken.png"
            taken.write_bytes(b"old")
            taken.chmod(0o444)
            self.addCleanup(taken.chmod, 0o644)  # or the folder could not be deleted afterwards
            a.click("text=Export PNG")
            window = a.answer(taken)
            # Windows itself refuses the read-only file, or asks to replace it
            time.sleep(0.8)
            for _ in range(4):
                if not (filewindow.user.IsWindow(window) and filewindow.user.IsWindowVisible(window)):
                    break
                a.answer()
                time.sleep(0.3)
            self.assertEqual(taken.read_bytes(), b"old")


class Sizes:
    """At every window size everything is on screen and nothing overlaps."""
    sizes = ()

    def check(self, w, h, scale):
        with App(write(), size=(w, h, scale)) as a:
            for open_page in (None, "[data-part=trait-1]", None):
                if open_page:
                    a.click(f".info {open_page}")
                else:
                    a.key("Escape")
                time.sleep(0.4)
                boxes = a.js("""[...document.body.children].filter(e=>e.checkVisibility()&&!e.inert&&!e.matches('.dropzone')).map(e=>{const r=e.getBoundingClientRect();return [e.className,r.left,r.top,r.right,r.bottom]})""")
                page = any("page" in b[0] for b in boxes)
                for i, (name, l, t, r, b) in enumerate(boxes):
                    self.assertTrue(l >= -.5 and t >= -.5 and r <= w + .5 and b <= h + .5, f"{name} leaves the {w} x {h} window: {l, t, r, b}")
                    for other, l2, t2, r2, b2 in boxes[i + 1:]:
                        if page and ("page" in other or "page" in name):
                            continue
                        self.assertFalse(l < r2 - 1 and l2 < r - 1 and t < b2 - 1 and t2 < b - 1, f"{name} overlaps {other} at {w} x {h}")
                wide = a.js("[...document.querySelectorAll('.bar *, .foot *, .finish *, .views *, .tabs *, .stats *, .glow-place *, .traits-foot *')].filter(e=>e.checkVisibility()&&e.scrollWidth>e.clientWidth+1&&getComputedStyle(e).display!=='inline'&&!e.matches('.driver-name,svg,svg *')).map(e=>e.className+' '+e.innerText)")
                self.assertEqual(wide, [], f"cut off at {w} x {h}")
                views = a.js("(()=>{const c=document.querySelector('.card').getBoundingClientRect();return [...document.querySelectorAll('.views')].every(v=>{const r=v.getBoundingClientRect();return r.right<=c.left+1||r.left>=c.right-1||r.top>=c.bottom-1})})()")
                self.assertTrue(views, f"the buttons cover the card at {w} x {h}")

    def test_sizes(self):
        for w, h, scale in self.sizes:
            with self.subTest(w=w, h=h):
                self.check(w, h, scale)


class SmallSizes(Sizes, unittest.TestCase):
    sizes = (860, 600, 1), (1024, 700, 1), (1280, 680, 1.5), (1366, 688, 1)


class MiddleSizes(Sizes, unittest.TestCase):
    sizes = (1536, 780, 1.25), (1707, 900, 1.5), (1920, 1010, 1)


class LargeSizes(Sizes, unittest.TestCase):
    sizes = (2560, 1360, 1), (3440, 1360, 1), (3840, 2080, 1)


class ProgramWindow(unittest.TestCase):
    def test_title_and_place(self):
        a = App(write())
        try:
            h = filewindow.main_window(a.process.pid)
            title = filewindow.ctypes.create_unicode_buffer(100)
            filewindow.user.GetWindowTextW(h, title, 100)
            self.assertEqual(title.value, "StatRacers")
            filewindow.user.SetWindowPos(h, None, 90, 70, 1200, 800, 0x14)
            time.sleep(0.3)
            filewindow.ask_to_close(a.process.pid)
            a.process.wait(8)
            self.assertIn("X=", a.settings("window.txt"))
            b = App(home=a.home)
            r = filewindow.w.RECT()
            filewindow.user.GetWindowRect(filewindow.main_window(b.process.pid), filewindow.ctypes.byref(r))
            self.assertEqual((r.left, r.top, r.right - r.left, r.bottom - r.top), (90, 70, 1200, 800))
            b.close()
        finally:
            a.close()

    def test_it_can_be_closed_when_the_interface_hangs(self):
        a = App(write())
        try:
            a.js("window.fetch = () => new Promise(() => {}); 1")
            a.fill("Name", "X")
            filewindow.ask_to_close(a.process.pid)
            time.sleep(2.3)
            self.assertIsNone(a.process.poll())
            filewindow.ask_to_close(a.process.pid)
            filewindow.press(filewindow.dialog(a.process.pid), 6)  # Yes
            a.process.wait(8)
        finally:
            a.close()

    def test_a_card_can_be_saved_when_the_interface_hangs(self):
        f = write()
        a = App(f)
        try:
            a.fill("Name", "Rescued")
            a.key("Enter")
            time.sleep(0.8)
            a.js("window.fetch = () => new Promise(() => {}); 1")
            filewindow.ask_to_close(a.process.pid)
            time.sleep(2.3)
            filewindow.ask_to_close(a.process.pid)
            h = filewindow.dialog(a.process.pid)
            filewindow.ask_to_close(a.process.pid)
            filewindow.press(h, 2)  # Cancel
            time.sleep(0.5)
            self.assertIsNone(a.process.poll())
            filewindow.ask_to_close(a.process.pid)
            filewindow.press(filewindow.dialog(a.process.pid), 6)  # Yes
            a.process.wait(8)
            self.assertIn("Driver Name=Rescued", f.read_text(encoding="utf-8"))
        finally:
            a.close()

    def test_after_a_crash_of_the_graphics_nothing_is_missing(self):
        to = folder()
        with App(write(), size=(1366, 688)) as a:
            a.fill("Team", "Changed")
            a.key("Enter")
            shoot(a, to / "before.png")
            a.js("window.mark = 1")
            a.crash_graphics()
            a.message("Your card is still here", 15)
            self.assertIsNone(a.js("window.mark"))
            shoot(a, to / "after.png")
            a.key("2", ctrl=True)
            time.sleep(0.8)
            self.assertEqual(pose(a), "Trading Card Front")
        before, after = [png(to / f"{n}.png")[3] for n in ("before", "after")]
        self.assertLess(different(before, after), 50)

    def test_the_card_survives_a_crash_of_the_page(self):
        with App(size=(1366, 688)) as a:
            a.fill("Name", "Survivor")
            a.key("Enter")
            time.sleep(0.8)
            a.crash()
            a.until("!!document.querySelector('[data-ready]')", 15)
            a.message("Your card is still here")
            self.assertEqual((a.text(".driver-name"), a.text(".state")), ("Survivor", "Not saved"))
            a.fill("Team", "Still working")

    def test_the_keyboard_reaches_every_region(self):
        with App(write(), size=(860, 600)) as a:
            reached = []
            for _ in range(5):
                a.key("F6")
                reached.append(a.js("document.activeElement.closest('.bar,.stage,.tabs,.panel,.finish').className.split(' ')[0]"))
            self.assertEqual(sorted(set(reached)), ["bar", "finish", "panel", "stage"])
            while "stage" != reached[-1]:
                a.key("F6")
                reached.append(a.js("document.activeElement.closest('.bar,.stage,.panel,.finish').className.split(' ')[0]"))
            self.assertEqual(a.js("document.activeElement.dataset.part"), "number")
            a.key("ArrowDown")
            self.assertEqual(a.js("document.activeElement.dataset.part"), "name")
            for _ in range(60):
                a.key("Tab")
            self.assertEqual(a.js("document.scrollingElement.scrollTop + document.body.scrollTop"), 0)

    @unittest.skipIf("debug" in find_program().parts, "a debug build keeps the browser's keys on purpose")
    def test_browser_keys_do_nothing(self):
        with App(write(), size=(1366, 688)) as a:
            a.js("window.seen = []; addEventListener('keydown', (e) => seen.push([e.key, e.defaultPrevented]))")
            if not a.js("document.hasFocus()"):
                self.skipTest("the window did not get the keyboard")
            filewindow.press_f5(a.process.pid)
            time.sleep(1.5)
            self.assertEqual(a.js("window.seen"), [["F5", True]])
            for k in "pru":
                a.key(k, ctrl=True)
            self.assertEqual(a.js("seen.filter(([k, refused]) => k.length === 1 && refused).length"), 3)


if __name__ == "__main__":
    unittest.main()
