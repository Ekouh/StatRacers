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
