"""Colours, glow, background, lettering, and what is remembered of them."""
import time, unittest
from driver import App, read_profile
from profiles import write
from test_editing import OneApp


class Look(OneApp):
    def test_colour_boxes(self):
        for typed, kept in (("#112233", "#112233"), ("aabbcc", "#AABBCC"), ("#F80", "#FF8800")):
            self.a.fill("Primary", typed)
            self.a.key("Enter")
            self.assertEqual(self.a.kept()["Primary Colour"], kept)

    def test_an_unfinished_colour_is_refused_and_the_old_one_stays(self):
        self.a.fill("Secondary", "#12")
        self.a.key("Enter")
        self.a.message("Use 6 letters or numbers")
        self.assertEqual(self.a.js(f"document.querySelector(`{self.a.field('Secondary')}`).value"), "#2D261C")
        self.assertEqual(self.a.kept()["Secondary Colour"], "#2D261C")

    def test_colour_picker(self):
        self.a.click(".swatch[aria-label='Primary color']")
        time.sleep(0.4)
        r = self.a.js("(()=>{const r=document.querySelector('.field2d').getBoundingClientRect();return [r.x,r.y,r.width,r.height]})()")
        h = self.a.js("(()=>{const r=document.querySelector('.hues').getBoundingClientRect();return [r.x,r.y,r.width,r.height]})()")
        self.a.click((h[0] + 1, h[1] + 5))
        self.a.drag((r[0] + 20, r[1] + 20), (r[0] + r[2] - 1, r[1] + 1))
        self.a.key("Escape")
        self.assertIsNone(self.a.js("document.querySelector('.flyout:not([hidden])')"))
        c = self.a.kept()["Primary Colour"]
        self.assertTrue(int(c[1:3], 16) > 250 and int(c[3:5], 16) < 8 and int(c[5:], 16) < 8, c)
        self.a.key("z", ctrl=True)
        self.a.key("z", ctrl=True)
        self.assertEqual(self.a.kept()["Primary Colour"], "#17CC7A")

    def test_a_click_beside_the_open_picker_is_not_lost(self):
        self.a.click("text=Primary color")
        self.a.until("!!document.querySelector('.flyout').checkVisibility()")
        self.a.click("text=Glow color same as primary")
        self.assertEqual(self.a.kept()["Glow Colour"], "")
        self.assertFalse(self.a.js("document.querySelector('.flyout').checkVisibility()"))

    def test_the_glow_can_follow_the_primary_colour(self):
        self.a.click("text=Glow color same as primary")
        self.assertEqual(self.a.kept()["Glow Colour"], "")
        self.a.fill("Primary", "#112233")
        self.a.key("Enter")
        self.assertEqual(self.a.js(f"document.querySelector(`{self.a.field('Glow')}`).value"), "#112233")

    def test_glow_off_on_and_strength(self):
        self.a.section("Glow")
        self.a.click(".switch:has(small)")
        self.assertEqual(self.a.kept()["Glow"], "0")
        self.a.click(".switch:has(small)")
        self.assertEqual(self.a.kept()["Glow"], "44")
        self.a.click("[aria-label='Glow strength, as a number']")
        self.a.type("100")
        self.a.key("Enter")
        self.assertEqual(self.a.kept()["Glow"], "100")

    def test_resetting_is_in_reach_in_a_small_window(self):
        self.a.size(1366, 688)
        self.a.click("[aria-label=Settings] [role=radio]:nth-of-type(2)")
        self.a.js("document.querySelector('.panel[aria-label=Design]').scrollTop=9999;1")
        self.assertTrue(self.a.js("[...document.querySelectorAll('button')].find(b=>b.textContent==='Reset look').checkVisibility({visibilityProperty:true})"))
        self.a.size(*self.size)

    def test_every_background(self):
        self.a.section("Background")
        names = self.a.js("[...document.querySelectorAll('.back-tile')].map(e=>e.innerText.trim())")
        self.assertEqual(names, ["Plain", "Stripes", "Carbon", "Dots", "Chevron", "Grid", "Checker", "Hexagon", "Pinstripe", "Speed"])
        for i, n in enumerate(names):
            self.a.click(f".back-tile:nth-child({i + 1})")
            self.assertEqual(self.a.kept()["Background"], "" if n == "Plain" else n)

    def test_italic_and_reset(self):
        self.a.section("Lettering")
        self.a.click("[aria-label=Lettering] .switch")
        self.assertEqual(self.a.kept()["Italic Font"], "On")
        self.a.click("text=Reset look")
        self.a.message("Back to the default look")
        self.a.click(".message .button:not(.icon)")
        self.assertEqual(self.a.kept()["Primary Colour"], "#17CC7A")
        self.a.click("text=Reset look")
        now = self.a.kept()
        self.assertEqual([now[k] for k in ("Primary Colour", "Secondary Colour", "Glow Colour", "Glow", "Background", "Italic Font")], ["#FF7B00", "#31393A", "", "50", "Stripes", "Off"])
        self.assertEqual(now["Driver Name"], "Lily Yoshimi")


class GlowPlace(OneApp):
    AT = "(()=>{const h=document.querySelector('.light-handle');return h&&[parseFloat(h.style.left),parseFloat(h.style.top)]})()"
    # how strong the green light is at a place of the card, given as shares of its width and height
    LIGHT = "(()=>{const c=document.querySelector('canvas.flat'),d=c.getContext('2d').getImageData(Math.round(%f*c.width),Math.round(%f*c.height),1,1).data;return d[1]-d[0]})()"

    def place(self):
        now = self.a.kept()
        return now.get("Glow X"), now.get("Glow Y")

    def start(self):
        self.a.section("Glow")
        self.a.click("text=Move glow")
        self.a.until("!!document.querySelector('.lighting')")
        return self.a.look(".lighting")

    def test_an_unmoved_glow_stands_where_it_always_did(self):
        self.start()
        self.assertEqual(self.a.js(self.AT), [20, 36])
        self.a.key("Enter")
        # moving nothing changes nothing, and writes nothing
        self.assertEqual((self.place(), self.a.text(".state")), ((None, None), "Saved"))

    def test_drag_keys_limits_and_undo(self):
        a = self.a
        x, y, w, h = self.start()
        a.drag((x + w * .2, y + h * .36), (x + w * .6, y + h * .8), steps=30)
        self.assertEqual(self.place(), ("0.6", "0.8"))
        # beside the handle the light jumps to the mouse; past the edge it stays on the card
        a.drag((x + w * .3, y + h * .3), (x - 60, y + h + 40))
        self.assertEqual(self.place(), ("0", "1"))
        # one step back for each drag
        a.key("z", ctrl=True)
        self.assertEqual(self.place(), ("0.6", "0.8"))
        a.key("z", ctrl=True)
        self.assertEqual(self.place(), (None, None))
        # the arrow keys, with Shift faster
        self.assertTrue(a.js("document.activeElement.matches('.lighting')"))
        a.key("ArrowRight")
        a.key("ArrowDown", shift=True)
        self.assertEqual(self.place(), ("0.21", "0.41"))
        for _ in range(7):
            a.key("ArrowLeft", shift=True)
        self.assertEqual(self.place()[0], "0")
        a.key("Escape")
        a.until("!document.querySelector('.lighting')")
        self.assertTrue(a.js("[...document.querySelectorAll('button')].some(b=>b.textContent==='Move glow')"))

    def test_sliders_and_reset(self):
        a = self.a
        self.start()
        for name, text in (("left / right", "75"), ("up / down", "10")):
            a.click(f"[aria-label='Glow, {name}, as a number']")
            a.key("a", ctrl=True)
            a.type(text)
            a.key("Enter")
        self.assertEqual((self.place(), a.js(self.AT)), (("0.75", "0.1"), [75, 10]))
        a.click("text=Done")
        a.until("!document.querySelector('.lighting')")
        a.click("text=Reset position of the glow")
        self.assertEqual(self.place(), (None, None))
        self.assertTrue(a.js("[...document.querySelectorAll('button')].find(b=>b.textContent==='Reset position').disabled"))
        a.key("z", ctrl=True)
        self.assertEqual(self.place(), ("0.75", "0.1"))
        # Reset look takes the light back as well
        a.click("text=Reset look")
        self.assertEqual(self.place(), (None, None))

    def test_the_handle_is_in_nobodys_way(self):
        a = self.a
        # every control of the card is back when the moving has ended, by a click beside the card too
        x, y, w, h = self.start()
        self.assertFalse(a.js("[...document.querySelectorAll('.info .spot')].some(e=>e.checkVisibility({visibilityProperty:true}))"))
        a.click((x + w + 30, y + 60))
        a.until("!document.querySelector('.lighting')")
        a.click(".info [data-part=name]")
        a.until("!!document.querySelector('.oncard')")
        a.key("Escape")
        # a page takes its place, and without a glow there is nothing to move
        self.start()
        a.key("Escape")
        a.click(".info [data-part=nationality]")
        a.until("!!document.querySelector('.page')")
        self.assertFalse(a.js("!!document.querySelector('.lighting')"))
        a.key("Escape")
        self.start()
        a.click("[aria-label=Glow] .switch")
        a.until("!document.querySelector('.lighting')")
        self.assertTrue(a.js("[...document.querySelectorAll('button')].find(b=>b.textContent==='Move glow').disabled"))

    def test_from_the_turned_card_and_back(self):
        a = self.a
        a.key("2", ctrl=True)
        a.key("3", ctrl=True)
        a.until("document.querySelector('canvas.solid').checkVisibility()")
        try:
            x, y, w, h = self.start()
            a.until("!document.querySelector('canvas.solid').checkVisibility()")
            x, y, w, h = a.look(".lighting")
            a.drag((x + w * .2, y + h * .36), (x + w * .5, y + h * .5))
            a.key("Enter")
            a.until("document.querySelector('canvas.solid').checkVisibility()")
            self.assertEqual(self.place(), ("0.5", "0.5"))
        finally:
            a.key("3", ctrl=True)
            a.key("1", ctrl=True)

    def test_it_is_saved_and_moves_the_light(self):
        a, near, far = self.a, self.LIGHT % (.2, .36), self.LIGHT % (.35, .96)
        # the card of the test before may still be on the screen for a moment
        time.sleep(0.5)
        before = a.js(f"[{near},{far}]")
        x, y, w, h = self.start()
        a.drag((x + w * .2, y + h * .36), (x + w * .35, y + h * .96))
        a.key("Enter")
        self.assertEqual(self.place(), ("0.35", "0.96"))
        a.until(f"{near}<{before[0]}-15&&{far}>{before[1]}+15")
        a.js(f"window.statracers({{type:'drop',paths:[{str(self.file)!r}],x:1,y:1}})")
        time.sleep(0.6)
        self.start()
        self.assertEqual(a.js(self.AT), [35, 96])
        a.key("Enter")


class Remembered(unittest.TestCase):
    """The look belongs to the person, not to the profile."""

    def look(self, a):
        time.sleep(0.4)
        return dict(line.split("=", 1) for line in a.settings("look.txt").splitlines() if "=" in line and not line.startswith("#"))

    def test_first_launch_then_a_chosen_look_comes_back(self):
        a = App(size=(1920, 1000))
        try:
            self.assertEqual(a.text(".driver-name"), "New driver")
            self.assertEqual(a.js("document.querySelector('.segmented [aria-checked=true]').innerText"), "2D")
            a.fill("Primary", "#00AAFF")
            a.key("Enter")
            a.fill("Name", "Somebody")
            a.key("Enter")
            a.key("2", ctrl=True)
            time.sleep(0.8)
            a.key("3", ctrl=True)
            self.assertEqual(self.look(a)["Primary Colour"], "#00AAFF")
        finally:
            a.close(clean=False)
        with App(home=a.home, size=(1920, 1000)) as b:
            b.own = True
            self.assertEqual(b.text(".driver-name"), "New driver")
            self.assertEqual(b.js(f"document.querySelector(`{b.field('Primary')}`).value"), "#00AAFF")
            self.assertTrue(b.js("document.querySelector('canvas.solid').checkVisibility()"))

    def test_credits_and_licenses(self):
        with App(size=(1366, 688)) as a:
            self.assertEqual(a.text(".foot > span"), "Created by Ekouh & Lily Yoshimi")
            self.assertRegex(a.text(".running"), r"^v\d+\.\d+\.\d+$")
            a.click("text=Credits")
            shown = a.text(".credits")
            for name in ("Ekouh & Lily Yoshimi", "Lorc", "Delapouite", "CC BY 3.0", "Panayiotis Lipiridis", "Sronstudio", "Garage 61", "OpenXBL", "registered trademarks of Valve"):
                self.assertIn(name, shown)
            a.click("text=Licenses")
            a.until("document.querySelector('.licences').textContent.includes('Unicode-3.0')")
            # what this very program is built from is in the list
            for part in ("wry", "tao", "windows", "serde_json", "roxmltree", "flag-icons", "WebView2 loader"):
                self.assertIn(part, a.js("document.querySelector('.licences').textContent"))
            a.click("text=Back to Credits")
            self.assertTrue(a.js("document.querySelector('.credits').checkVisibility()"))
            a.key("Escape")
            a.until("!document.querySelector('.credits')")
            self.assertEqual(a.errors, [])

    def test_an_opened_profile_does_not_change_it(self):
        with App(write(), size=(1920, 1000)) as a:
            a.section("Glow")
            a.click("[aria-label='Glow strength, as a number']")
            a.type("80")
            a.key("Enter")
            a.kept()
            a.key("n", ctrl=True)
            a.message("New card")
            self.assertEqual(a.js(f"document.querySelector(`{a.field('Primary')}`).value"), "#FF7B00")
            self.assertEqual(a.js("document.querySelector(\"[aria-label='Glow strength']\").value"), "80")


if __name__ == "__main__":
    unittest.main()
