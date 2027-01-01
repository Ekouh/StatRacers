"""New, Open, Save, closing with unsaved changes, pictures and dropped files; with the real Windows file windows."""
import os, shutil, subprocess, time, unittest
from pathlib import Path
import filewindow
from driver import App, read_profile
from profiles import FULL, HELMET, MARK, folder, photo, write

SIZE = (1366, 688)


def ended(app, seconds=8):
    try:
        return app.process.wait(seconds) == 0
    except subprocess.TimeoutExpired:
        return False


class Saving(unittest.TestCase):
    def setUp(self):
        self.folder = folder("with spaces ä")

    def tearDown(self):
        shutil.rmtree(self.folder, ignore_errors=True)

    def test_first_save_asks_and_suggests_the_driver(self):
        with App(size=SIZE) as a:
            a.fill("Name", "Max: Power")
            a.key("s", ctrl=True)
            self.assertEqual(filewindow.suggested(a.process.pid).removesuffix(".txt"), "Max  Power")
            a.answer()
            time.sleep(0.3)
            self.assertEqual(a.text(".state"), "Not saved")
            a.key("s", ctrl=True)
            a.answer(self.folder / "吉見 driver")
            a.message("Saved 吉見 driver.txt")
            self.assertEqual(read_profile(self.folder / "吉見 driver.txt")["Driver Name"], "Max: Power")
            self.assertEqual(a.text(".state"), "Saved")

    def test_save_as_leaves_the_first_file_alone(self):
        f = write()
        with App(f, size=SIZE) as a:
            a.fill("Name", "Other")
            a.key("s", ctrl=True, shift=True)
            a.answer(self.folder / "other.txt")
            a.message("Saved other.txt")
            self.assertEqual((read_profile(f)["Driver Name"], read_profile(self.folder / "other.txt")["Driver Name"]), ("Lily Yoshimi", "Other"))

    def test_a_file_changed_elsewhere_is_not_replaced_silently(self):
        f = write()
        with App(f, size=SIZE) as a:
            a.fill("Team", "Mine")
            theirs = f.read_text(encoding="utf-8") + "# note\n"
            f.write_text(theirs, encoding="utf-8")
            a.key("s", ctrl=True)
            a.until("document.querySelector('dialog h2')?.textContent==='Lily.txt was changed by another program'")
            a.click("text=Cancel")
            self.assertEqual(f.read_text(encoding="utf-8"), theirs)
            a.key("s", ctrl=True)
            a.click("text=Replace it")
            a.message("Saved Lily.txt")
            self.assertEqual(read_profile(f)["Team"], "Mine")

    def test_a_failed_save_says_so_and_keeps_both(self):
        f = write()
        with App(f, size=SIZE) as a:
            a.fill("Name", "Other")
            os.chmod(f, 0o444)
            a.key("s", ctrl=True)
            a.message("was not saved")
            a.until("document.querySelector('.state').innerText==='Changes not saved'")
            os.chmod(f, 0o666)
            self.assertEqual(read_profile(f)["Driver Name"], "Lily Yoshimi")
            self.assertEqual([p.name for p in f.parent.iterdir()], [f.name])

    def test_an_older_card_keeps_its_numbers_and_says_what_came_along(self):
        old = write(FULL.replace("Drifting=6", "Fitness=14"), "Old.txt")
        before = read_profile(old)
        with App() as a:
            a.key("o", ctrl=True); a.answer(old)
            a.message("Opened Old.txt. It has the statistics from before 2.2.5.")
            self.assertEqual(a.text(".state"), "Saved")
            a.key("s", ctrl=True, shift=True); a.answer(old.with_name("New.txt")); a.message("Saved New.txt")
            now = read_profile(old.with_name("New.txt"))
            # five times as much where the statistic is still the same, nothing where it is new, and the old lines as they were
            for name in ("Consistency", "Overtaking", "Adaptability"):
                self.assertEqual((now[name], now[name + " Rating"]), (before[name], str(int(before[name]) * 5)))
            self.assertEqual((now["Fitness"], now["Pace Rating"]), ("14", ""))
            a.key("o", ctrl=True); a.answer(old.with_name("New.txt")); a.message("Opened New.txt.")
            self.assertNotIn("before 2.2.5", a.text(".message"))
            self.assertEqual(a.errors, [])

    def test_open_with_the_file_window(self):
        f = write()
        with App(size=SIZE) as a:
            a.click("text=Open")
            a.answer(f)
            a.message("Opened Lily.txt")
            self.assertEqual(a.text(".driver-name"), "Lily Yoshimi")

    def test_a_file_that_is_no_profile(self):
        f = self.folder / "list.txt"
        f.write_text("milk\neggs\n")
        with App(write(), size=SIZE) as a:
            a.click("text=Open")
            a.answer(f)
            a.message("list.txt could not be opened: it is not a StatRacers profile")
            self.assertEqual(a.text(".driver-name"), "Lily Yoshimi")

    def test_problems_in_a_profile_are_listed(self):
        f = write(Morale="lots", Portrait="C:\\nowhere\\me.png")
        with App(size=SIZE) as a:
            a.click("text=Open")
            a.answer(f)
            a.until("!!document.querySelector('dialog')")
            text = a.text("dialog")
            self.assertIn("not everything could be used", text)
            self.assertIn("Morale", text)
            self.assertIn("C:\\nowhere\\me.png", text)
            a.click("text=OK")
            self.assertEqual(a.text(".driver-name"), "Lily Yoshimi")


class OtherComputers(unittest.TestCase):
    """A picture on another computer. The address belongs to a range reserved for documentation, so nobody is contacted."""
    AWAY = "\\\\203.0.113.7\\share\\me.png"

    def question(self, a, title):
        a.until(f"document.querySelector('dialog h2')?.textContent==={title!r}")

    def test_starting_with_such_a_profile(self):
        with App(write(Portrait=self.AWAY), size=SIZE) as a:
            filewindow.main_window(a.process.pid)
            self.assertLess(a.started_in, 8)
            self.question(a, "Load a picture from another computer?")
            self.assertIn("203.0.113.7", a.text("dialog"))
            began = time.time()
            a.click("text=Leave it out")
            self.question(a, "Opened, but not everything could be used")
            # looking for that computer would take about twenty seconds
            self.assertLess(time.time() - began, 5)
            self.assertIn("on another computer", a.text("dialog"))
            a.click("text=OK")
            self.assertEqual(a.text(".driver-name"), "Lily Yoshimi")
            self.assertEqual(a.kept()["Portrait"], self.AWAY)

    def test_two_computers_are_both_named_and_told_once(self):
        with App(size=SIZE) as a:
            f = write(Portrait="\\\\one.invalid\\s\\me.png", Team_Logo="\\\\two.invalid\\s\\logo.png")
            a.js(f"window.statracers({{type:'drop',paths:[{str(f)!r}],x:1,y:1}});1")
            self.question(a, "Load pictures from other computers?")
            self.assertIn("“one.invalid” and “two.invalid”", a.text("dialog"))
            a.click("text=Leave them out")
            a.click("text=OK")
            a.js(f"window.statracers({{type:'drop',paths:[{str(HELMET)!r}],x:300,y:400}});1")
            a.until("document.querySelector('.info [data-part=portrait]').getAttribute('aria-label')==='Portrait, chosen'")
            time.sleep(0.5)
            # the missing logo was in the list already
            self.assertFalse(a.js("document.querySelector('.message.bad')?.checkVisibility() ?? false"))

    def test_a_slow_opening_can_be_cancelled(self):
        with App(size=SIZE) as a:
            a.fill("Name", "Kept")
            a.js(f"window.statracers({{type:'drop',paths:[{str(write(Portrait=self.AWAY))!r}],x:1,y:1}});1")
            a.click("text=Open without saving")
            a.click("text=Load picture")
            self.question(a, "Opening Lily.txt…")
            a.click("text=Cancel")
            a.until("!document.querySelector('dialog')")
            self.assertEqual(a.text(".driver-name"), "Kept")
            self.assertEqual(a.text(".state"), "Not saved")


class Leaving(unittest.TestCase):
    """Nothing typed is ever lost without a question."""

    def test_new_asks_first(self):
        f = write()
        with App(f, size=SIZE) as a:
            a.fill("Name", "Changed")
            a.key("n", ctrl=True)
            a.until("document.querySelector('dialog')?.innerText.includes('Save this driver before starting a new one?')")
            a.click("text=Cancel")
            self.assertEqual(a.text(".driver-name"), "Changed")
            a.key("n", ctrl=True)
            a.click("text=Save and start new")
            a.message("New card")
            self.assertEqual((a.text(".driver-name"), read_profile(f)["Driver Name"]), ("New driver", "Changed"))

    def test_open_asks_first(self):
        f, g = write(), write(name="Second.txt", Driver_Name="Second")
        with App(f, size=SIZE) as a:
            a.fill("Name", "Changed")
            a.key("o", ctrl=True)
            a.click("text=Open without saving")
            a.answer(g)
            a.message("Opened Second.txt")
            self.assertEqual((a.text(".driver-name"), read_profile(f)["Driver Name"]), ("Second", "Lily Yoshimi"))

    def test_unchanged_closes_at_once(self):
        a = App(write(), size=SIZE)
        try:
            a.fill("Name", "X")
            a.fill("Name", "Lily Yoshimi")
            filewindow.ask_to_close(a.process.pid)
            self.assertTrue(ended(a))
        finally:
            a.close()

    def test_close_question(self):
        f = write()
        a = App(f, size=SIZE)
        try:
            a.fill("Name", "Changed")
            filewindow.ask_to_close(a.process.pid)
            a.until("document.querySelector('dialog')?.innerText.includes('Are you sure you want to close StatRacers without saving your driver profile?')")
            filewindow.ask_to_close(a.process.pid)
            time.sleep(0.3)
            self.assertEqual(a.js("document.querySelectorAll('dialog').length"), 1)
            a.key("Escape")
            time.sleep(0.3)
            self.assertIsNone(a.process.poll())
            filewindow.ask_to_close(a.process.pid)
            a.click("text=Save Profile & Exit")
            self.assertTrue(ended(a))
            self.assertEqual(read_profile(f)["Driver Name"], "Changed")
        finally:
            a.close()

    def test_a_place_that_is_gone_is_not_a_dead_end(self):
        f, to = write(), folder() / "rescued.txt"
        a = App(f, size=SIZE)
        try:
            a.fill("Name", "Rescued")
            shutil.rmtree(f.parent)
            filewindow.ask_to_close(a.process.pid)
            a.click("text=Save Profile & Exit")
            a.until("document.querySelector('dialog .note')?.innerText.includes('choose another place')")
            a.click("text=Save Profile & Exit")
            a.answer(to)
            self.assertTrue(ended(a))
            self.assertEqual(read_profile(to)["Driver Name"], "Rescued")
        finally:
            a.close()

    def test_exit_without_saving_and_a_cancelled_save(self):
        a = App(size=SIZE)
        try:
            a.fill("Name", "Never saved")
            filewindow.ask_to_close(a.process.pid)
            a.click("text=Save Profile & Exit")
            a.answer()
            a.until("document.querySelector('dialog .note')?.innerText.includes('has not been saved yet')")
            a.click("text=Exit Without Saving")
            self.assertTrue(ended(a))
        finally:
            a.close()


class Pictures(unittest.TestCase):
    def test_choose_place_and_remove(self):
        f = write(Portrait="", Team_Logo="")
        with App(f, size=(1920, 1000)) as a:
            a.click(".info [data-part=portrait]")
            a.answer(HELMET)
            a.until("document.querySelector('.info [data-part=portrait]').getAttribute('aria-label')==='Portrait, chosen'")
            a.click(".info [data-part=logo]")
            a.answer(MARK)
            a.until("document.querySelector('.info [data-part=logo]').getAttribute('aria-label')==='Team logo, chosen'")
            a.click(".info [data-part=portrait]")
            x, y = a.spot(".placing")
            a.drag((x, y), (x + 40, y + 20))
            for _ in range(3):
                a.wheel((x, y), -100)
            time.sleep(0.2)
            now = a.kept()
            self.assertEqual((now["Portrait"], now["Team Logo"]), (str(HELMET), str(MARK)))
            self.assertGreater(float(now["Move X"]), 40)
            self.assertAlmostEqual(float(now["Zoom"]), 1.33, delta=0.02)
            a.click("text=Reset position")
            a.click("text=Done")
            now = a.kept()
            self.assertEqual([float(now[k]) for k in ("Zoom", "Move X", "Move Y")], [1, 0, 0])
            a.click(".info [data-part=logo]")
            a.click("[aria-label='Zoom of the logo, as a number']")
            a.type("999")
            a.key("Enter")
            self.assertEqual(float(a.kept()["Logo Zoom"]), 3)
            a.click("text=Remove picture")
            a.message("Removed the team logo")
            self.assertEqual(a.kept()["Team Logo"], "")

    def test_the_frame_follows_the_picture(self):
        with App(write(), size=(1920, 1000)) as a:
            a.click(".info [data-part=portrait]")
            a.click("text=Trading Card")
            a.until("!document.querySelector('.stage.changing')")
            time.sleep(0.1)
            card, frame = a.look(".card"), a.look(".placing")
            self.assertAlmostEqual(frame[2] / card[2], 714 / 750, delta=0.01)
            self.assertAlmostEqual(frame[0] - card[0], 18 * card[2] / 750, delta=2)
            # the back does not show the portrait, so there is nothing to place
            a.click("text=Flip Sides")
            a.until("!document.querySelector('.placing') && !document.querySelector('.page')")
            a.click("text=Flip Sides")
            time.sleep(0.6)
            a.click(".trading:not([hidden]) [data-part=portrait]")
            a.click("text=Info Card")
            time.sleep(0.8)
            card, frame = a.look(".card"), a.look(".placing")
            self.assertAlmostEqual(frame[2] / card[2], 505 / 1224, delta=0.01)
            a.click("text=Trading Card")
            time.sleep(0.8)
            a.click("text=3D")
            a.until("!document.querySelector('.placing') && !document.querySelector('.page')")

    def test_every_part_of_a_photo_can_be_brought_into_view(self):
        far = lambda axis: a.js(f"Number(document.querySelector('[aria-label=\"{axis} of the portrait\"]').max)")
        with App(write(Portrait=str(photo(1600, 900))), size=SIZE) as a:
            a.click(".info [data-part=portrait]")
            self.assertEqual((far("Left / right"), far("Up / down")), (500, 500))
            for axis, value in (("Zoom", "300"), ("Left / right", "1500")):
                a.click(f"[aria-label='{axis} of the portrait, as a number']")
                a.key("a", ctrl=True)
                a.type(value)
                a.key("Enter")
            self.assertEqual(float(a.kept()["Move X"]), 1500)
            x, y = a.spot(".placing")
            a.drag((x, y), (x + 60, y))
            self.assertGreater(float(a.kept()["Move X"]), 1600)
            # zoomed out again it is not left outside the card
            a.click("[aria-label='Zoom of the portrait, as a number']")
            a.key("a", ctrl=True)
            a.type("100")
            a.key("Enter")
            self.assertEqual(float(a.kept()["Move X"]), 500)

    def test_a_picture_that_cannot_be_read(self):
        bad = folder() / "broken.png"
        bad.write_bytes(b"\x89PNG\r\n\x1a\nnot really")
        with App(write(Portrait=str(HELMET)), size=SIZE) as a:
            a.js("window.statracers({type:'drop',paths:['C:/some.zip'],x:300,y:400})")
            a.message("The portrait was not changed: StatRacers can use PNG, JPG and WebP pictures.")
            a.js(f"window.statracers({{type:'drop',paths:[{str(bad)!r}],x:300,y:400}})")
            a.message("The portrait was not changed: the file is damaged")
            self.assertEqual(Path(a.kept()["Portrait"]), HELMET)
            self.assertEqual(a.js("document.querySelector('.info [data-part=portrait]').getAttribute('aria-label')"), "Portrait, chosen")
            a.js("window.statracers({type:'drop',paths:['C:/some.zip'],x:300,y:400})")
            a.message("The portrait was not changed: StatRacers can")
            self.assertEqual(a.js("document.querySelector('.message .button:not(.icon)').innerText"), "Choose another")
            for w, h in ((860, 600), (1366, 688), (1920, 1010), (2560, 1360)):
                a.size(w, h)
                time.sleep(0.3)
                out = a.js("[...document.querySelectorAll('.message, .message *, .finish .button')].filter(e=>e.checkVisibility()).map(e=>e.getBoundingClientRect()).filter(r=>r.top<0||r.left<0||r.right>innerWidth||r.bottom>innerHeight-20).length")
                self.assertEqual(out, 0, f"the message does not fit at {w} x {h}")
            # the browser notes every refused request; that is the program's normal answer here
            self.assertEqual([e for e in a.errors if "/api/picture" not in e], [])

    def test_dropped_files(self):
        f, g = write(Portrait="", Team_Logo=""), write(name="Second.txt", Driver_Name="Second")
        with App(f, size=SIZE) as a:
            drop = lambda path, x, y: a.js(f"window.statracers({{type:'drop',paths:[{str(path)!r}],x:{x},y:{y}}})")
            drop(HELMET, 300, 400)
            a.until("document.querySelector('.info [data-part=portrait]').getAttribute('aria-label')==='Portrait, chosen'")
            drop(MARK, *a.spot(".info [data-part=logo]"))
            a.until("document.querySelector('.info [data-part=logo]').getAttribute('aria-label')==='Team logo, chosen'")
            a.kept()
            drop(g, 5, 5)
            a.message("Opened Second.txt")


if __name__ == "__main__":
    unittest.main()
