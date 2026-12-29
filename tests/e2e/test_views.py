"""Both cards, turning in 3D, export, window sizes, and settings that live outside the interface."""
import struct, time, unittest, zlib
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
        a.click(".panel [aria-label='Braking down']")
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
        a.click(".trading:not([hidden]) [data-part=team]")
        self.assertEqual(a.js("document.activeElement.closest('.field').querySelector('.label').textContent"), "Team")


def shoot(a, path):
    a.key("e", ctrl=True)
    a.answer(path)
    a.message("Saved " + Path(path).stem, 20)


class Export(unittest.TestCase):
    def test_every_view_at_its_fixed_size(self):
        to = folder("出 ")
        with App(write(), size=(860, 600)) as a:
            shoot(a, to / "info")
            a.key("2", ctrl=True)
            time.sleep(0.8)
            shoot(a, to / "front.png")
            a.click("text=Export both sides")
            a.answer(to / "both.png")
            a.message("Saved both-front.png and both-back.png", 20)
            a.key("3", ctrl=True)
            time.sleep(0.8)
            shoot(a, to / "solid.png")
            self.assertEqual(a.errors, [])
        for name, size in (("info", (2448, 3360)), ("front", (1500, 2100)), ("both-front", (1500, 2100)), ("both-back", (1500, 2100)), ("solid", (1800, 2400))):
            w, h, dots, _, _ = png(to / f"{name}.png")
            self.assertEqual((w, h, dots), (*size, 23622), name)
        front, both, back = [png(to / f"{n}.png")[3] for n in ("front", "both-front", "both-back")]
        self.assertLess(different(front, both), 50)
        self.assertGreater(different(front, back), 5000)
        # around the turned card the picture is see-through; the flat ones have no gaps
        self.assertEqual(png(to / "solid.png")[4], 4)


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
                wide = a.js("[...document.querySelectorAll('.bar *, .foot *, .finish *, .views *, .tabs *')].filter(e=>e.checkVisibility()&&e.scrollWidth>e.clientWidth+1&&getComputedStyle(e).display!=='inline'&&!e.matches('.driver-name,svg,svg *')).map(e=>e.className+' '+e.innerText)")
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
