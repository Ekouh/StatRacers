"""Typing, statistics, morale, traits and nationality, on the card and in the panel."""
import json, time, unittest
from driver import App
from profiles import write
from test_games import driver, reading, saved


class OneApp(unittest.TestCase):
    """All tests of a class share one running program; each starts from a freshly opened profile."""
    size = (1920, 1000)
    changes = {}

    @classmethod
    def setUpClass(cls):
        cls.file = write(**cls.changes)
        cls.text = cls.file.read_text(encoding="utf-8")
        cls.a = App(cls.file, size=cls.size)

    @classmethod
    def tearDownClass(cls):
        cls.a.close()

    def setUp(self):
        self.a.js("document.activeElement.blur()")
        self.a.key("Escape")
        self.a.kept()
        self.file.write_text(self.text, encoding="utf-8", newline="\n")
        self.a.js(f"window.statracers({{type:'drop',paths:[{str(self.file)!r}],x:1,y:1}})")
        self.a.message("Opened Lily.txt")
        # it is long for a file from before 2.2.5 and lies over the end of the column
        self.a.click(".message .button.icon")

    def tearDown(self):
        errors, self.a.errors = self.a.errors, []
        self.assertEqual(errors, [])


class Typing(OneApp):
    def on_card(self, part, text, key="Enter", clear=True):
        self.a.click(f".info [data-part={part}]")
        self.a.until("!!document.querySelector('.oncard')")
        if clear:
            self.a.key("a", ctrl=True)
        self.a.type(text)
        if key:
            self.a.key(key)

    def test_every_text_can_be_typed_on_the_card(self):
        self.on_card("name", "Max Power")
        self.on_card("team", "Red Racers", "Escape")
        self.on_card("number", "07")
        self.on_card("age", "31")
        self.on_card("quote", "Flat out.")
        self.on_card("biography", "Fast.")
        now = self.a.kept()
        self.assertEqual([now[k] for k in ("Driver Name", "Team", "Racing Number", "Age", "Quote", "Biography")], ["Max Power", "Red Racers", "07", "31", "Flat out.", "Fast."])

    def test_every_text_can_be_typed_in_the_panel(self):
        for label, text in (("Name", "Max Power"), ("Team", "Red Racers"), ("Number", "07"), ("Age", "31"), ("Quote", "Flat out."), ("Biography", "Fast.")):
            self.a.fill(label, text)
        now = self.a.kept()
        self.assertEqual([now[k] for k in ("Driver Name", "Team", "Racing Number", "Age", "Quote", "Biography")], ["Max Power", "Red Racers", "07", "31", "Flat out.", "Fast."])

    def test_the_car_number_is_the_racing_number(self):
        self.on_card("car", "44")
        self.assertEqual(self.a.kept()["Racing Number"], "44")

    def test_limits_hold_and_say_so(self):
        for label, name, most in (("Name", "Driver Name", 24), ("Team", "Team", 28), ("Number", "Racing Number", 3), ("Age", "Age", 2)):
            self.a.fill(label, "1" * (most + 1))
            self.a.message(f"{most} characters at most")
            self.assertEqual(self.a.kept()[name], "1" * most)
        for label, name, most in (("Biography", "Biography", 300), ("Quote", "Quote", 150)):
            self.a.click(self.a.field(label))
            self.a.key("a", ctrl=True)
            self.a.paste("é" * (most + 20))
            self.a.message(f"{most} characters at most")
            self.assertEqual(self.a.kept()[name], "é" * most)

    def test_letters_do_not_go_into_numbers(self):
        self.on_card("number", "x", None, clear=False)
        self.a.message("Numbers only")
        self.a.paste("12a")
        self.a.key("Enter")
        self.assertEqual(self.a.kept()["Racing Number"], "79")

    def test_pasted_line_breaks_become_spaces(self):
        self.a.click(self.a.field("Name"))
        self.a.key("a", ctrl=True)
        self.a.paste("Max\r\nPower\n")
        self.a.click(".info [data-part=quote]")
        self.a.key("a", ctrl=True)
        self.a.paste("One\nTwo")
        now = self.a.kept()
        self.assertEqual((now["Driver Name"], now["Quote"]), ("Max Power", "One Two"))

    def test_biography_shift_enter_starts_a_line_and_enter_finishes(self):
        self.on_card("biography", "One", None)
        self.a.key("Enter", shift=True)
        self.a.type("Two")
        self.a.key("Enter")
        self.assertIsNone(self.a.js("document.querySelector('.oncard')"))
        self.assertEqual(self.a.kept()["Biography"], "One\\nTwo")

    def test_spaces_survive_typing(self):
        self.a.fill("Name", "a b  c d")
        self.assertEqual(self.a.kept()["Driver Name"], "a b  c d")

    def test_many_short_lines_stay_in_their_box(self):
        most = self.a.js("""(async () => {
          const { Pen } = await import("/js/card/pen.js"), pen = new Pen(document.createElement("canvas").getContext("2d"), false, 0.7), out = [];
          for (const [w, h, max, least] of [[652, 114, 27, 8], [484, 344, 24, 7]]) for (const n of [1, 5, 12, 20, 60, 150]) {
            const [text, size] = pen.settle(Array(n).fill("a").join("\\n"), w, h, 1.38, max, least);
            out.push(pen.lines(text, size, w, 1.38).height / h);
          }
          return Math.max(...out);
        })()""")
        self.assertLessEqual(most, 1)

    def test_other_alphabets(self):
        self.a.click(self.a.field("Name"))
        self.a.key("a", ctrl=True)
        self.a.paste("吉見リリー 이수진")
        self.assertEqual(self.a.kept()["Driver Name"], "吉見リリー 이수진")

    def test_clicking_elsewhere_keeps_the_text(self):
        self.on_card("name", "Max", None)
        self.a.click(".light")
        self.assertIsNone(self.a.js("document.querySelector('.oncard')"))
        self.assertEqual(self.a.kept()["Driver Name"], "Max")

    def test_changing_cards_while_typing_keeps_the_text(self):
        self.on_card("name", "Max", None)
        self.a.key("2", ctrl=True)
        self.a.until("!document.querySelector('.stage.changing') && !document.querySelector('.oncard')")
        self.assertEqual(self.a.kept()["Driver Name"], "Max")
        self.a.key("1", ctrl=True)
        time.sleep(0.7)

    def test_undo_and_redo(self):
        self.a.fill("Name", "Max")
        self.a.key("Enter")
        self.a.section("Statistics")
        self.a.click("text=Consistency up")
        self.a.key("z", ctrl=True)
        self.assertEqual(self.a.kept()["Consistency Rating"], "45")
        self.a.key("z", ctrl=True)
        self.assertEqual(self.a.kept()["Driver Name"], "Lily Yoshimi")
        self.a.key("y", ctrl=True)
        self.a.click("text=Redo")
        now = self.a.kept()
        self.assertEqual((now["Driver Name"], now["Consistency Rating"]), ("Max", "46"))


class Career(OneApp):
    def rows(self):
        return self.a.kept()["Career"]

    def test_table_on_the_card(self):
        self.a.click(".info [data-part=career-1]", dx=-200)
        self.assertEqual(self.a.js("document.activeElement.getAttribute('aria-label')"), "Season 2, Team")
        self.a.type("New Team")
        self.a.key("Tab")
        self.a.type("Cup")
        self.a.click("text=Done")
        self.assertEqual(self.rows()[1], "2025|New Team|Cup|8|178")

    def test_limits_and_forbidden_signs(self):
        self.a.click(".info [data-part=career-2]")
        for col, text in (("Season", "20261"), ("Team", "T" * 19), ("Championship", "C" * 19), ("Position", "P123"), ("Points", "12345")):
            self.a.click(f".table [aria-label='Season 3, {col}']")
            self.a.type(text)
            self.a.message("characters at most")
        self.a.click(".table [aria-label='Season 3, Team']")
        self.a.key("Home")
        self.a.type("|")
        self.a.message("cannot be used here")
        self.assertEqual(self.rows()[2], f"2026|{'T' * 18}|{'C' * 18}|P12|1234")

    def test_pasted_line_breaks_keep_the_table_whole(self):
        self.a.click(".info [data-part=career-0]")
        self.a.click(".table [aria-label='Season 1, Team']")
        self.a.key("a", ctrl=True)
        self.a.paste("A\nB")
        self.a.key("Enter")
        self.assertEqual(self.rows()[:2], ["2024|A B|GT2 America|6|196", "2025|GRIP RUNNERS|F1 Esports|8|178"])

    def test_enter_goes_from_box_to_box_and_then_closes(self):
        self.a.click(".info [data-part=career-2]")
        for text in ("2026", "Third", "Cup", "1", "99"):
            self.a.type(text)
            self.a.key("Enter")
        self.assertIsNone(self.a.js("document.querySelector('.table')"))
        self.assertEqual(self.rows()[2], "2026|Third|Cup|1|99")

    def test_an_empty_season_starts_at_its_beginning(self):
        self.a.click(".info [data-part=career-2]")
        self.assertEqual(self.a.js("document.activeElement.getAttribute('aria-label')"), "Season 3, Season")

    def test_opening_and_closing_changes_nothing(self):
        self.a.click(".info [data-part=career-2]")
        self.a.click("text=Done")
        time.sleep(0.3)
        self.assertIn("saved", self.a.js("document.querySelector('.state').className"))

    def test_a_season_in_the_panel_can_be_filled_and_cleared(self):
        self.a.section("Career history")
        self.a.click(".season:nth-child(3) .field:nth-of-type(2) input")
        self.a.type("Third Team")
        self.a.twice("text=Clear season 1")
        rows = self.rows()
        self.assertEqual((rows[0].replace(" ", ""), rows[2].replace(" ", "")), ("||||", "|ThirdTeam|||"))


class InputMethods(OneApp):
    """Japanese and Chinese are typed through an input method, which hands over finished words."""

    def compose(self, text):
        self.a.key("a", ctrl=True)
        self.a.call("Input.imeSetComposition", text=text, selectionStart=len(text), selectionEnd=len(text))
        self.a.call("Input.insertText", text=text)

    def test_limits_hold_for_composed_text(self):
        self.a.click(self.a.field("Name"))
        self.compose("吉見リリー")
        self.assertEqual(self.a.kept()["Driver Name"], "吉見リリー")
        self.a.click(self.a.field("Number"))
        self.compose("七")
        self.assertEqual(self.a.kept()["Racing Number"], "79")
        # full-width digits are what a Japanese keyboard gives
        self.compose("４２")
        self.assertEqual(self.a.kept()["Racing Number"], "42")


class MoreCareer(OneApp):
    changes = {"Italic_Font": "Off\nCareer=2020 | A | B | 1 | 1\nCareer=2021 | A | B | 1 | 1\nCareer=2022 | A | B | 1 | 1"}

    def test_rows_beyond_the_third_are_kept(self):
        self.a.section("Career history")
        self.a.until("document.querySelector(\"[aria-label='Career history'] .help\").innerText.includes('2 more in this profile')")
        self.a.click(".info [data-part=career-0]")
        self.a.type("2019")
        self.a.click("text=Done")
        self.assertEqual(len(self.a.kept()["Career"]), 5)


def drag_bars(test):
    """Like a person does: the mouse arrives, rests, and only then presses."""
    for name in ("Pace", "Consistency", "Endurance"):
        x, y, w, h = test.a.look(f".info .bar[title^={name}]")
        test.a.hover((x + w * .9, y + h / 2))
        time.sleep(0.2)
        # the bigger pair of buttons covers no part of the bar and is whole itself
        lift, stage = test.a.look(".lift"), test.a.look(".stage")
        if lift[2]:
            test.assertGreaterEqual(lift[0], x + w - 3, name)
            test.assertLessEqual(lift[0] + lift[2], stage[0] + stage[2], name)
        for start, end, level in ((.35, .9, 90), (.8, .5, 50)):
            test.a.hover((x + w * start, y + h / 2))
            time.sleep(0.3)
            test.a.drag((x + w * start, y + h / 2), (x + w * end, y + h / 2))
            # on a small card a hundred steps are finer than the pixels of a bar
            test.assertAlmostEqual(int(test.a.kept()[f"{name} Rating"]), level, delta=2, msg=name)
        test.a.hover((5, 5))


class Numbers(OneApp):
    size = (2560, 1360)

    def test_plus_and_minus_on_the_card_and_in_the_panel(self):
        self.a.click(".info [aria-label='Consistency up']")
        self.a.click(".info [aria-label='Adaptability down']")
        self.a.click(".panel [aria-label='Overtaking up']")
        self.a.click(".panel [aria-label='Adaptability down']")
        now = self.a.kept()
        self.assertEqual([now[f"{k} Rating"] for k in ("Consistency", "Overtaking", "Adaptability")], ["46", "26", "63"])

    def test_statistics_stop_at_both_ends(self):
        for name, text, way in (("Endurance", "99", "up"), ("Overtaking", "1", "down")):
            self.a.click(f"[aria-label='{name}, as a number']")
            self.a.type(text)
            self.a.key("Enter")
            for _ in range(3):
                if self.a.js(f"!document.querySelector(\".info [aria-label='{name} {way}']\").disabled"):
                    self.a.click(f".info [aria-label='{name} {way}']")
        now = self.a.kept()
        self.assertEqual((now["Endurance Rating"], now["Overtaking Rating"]), ("100", "0"))
        # with Shift a click is ten steps, and the end still holds
        at = self.a.spot(".info [aria-label='Overtaking up']")  # before pressing: a button that is held repeats
        self.a.mouse("mousePressed", *at, button="left", clickCount=1, buttons=1, modifiers=8)
        self.a.mouse("mouseReleased", *at, button="left", clickCount=1, modifiers=8)
        self.assertEqual(self.a.kept()["Overtaking Rating"], "10")
        self.a.js("document.querySelector('[data-part=stat-8]').focus()")
        self.a.key("PageUp")
        self.assertEqual(self.a.kept()["Endurance Rating"], "100")
        self.a.key("PageDown")
        self.a.key("-")
        self.assertEqual(self.a.kept()["Endurance Rating"], "89")

    def test_holding_a_button_repeats(self):
        x, y = self.a.spot(".panel [aria-label='Overtaking up']")
        self.a.mouse("mousePressed", x, y, button="left", clickCount=1, buttons=1)
        time.sleep(0.9)
        self.a.mouse("mouseReleased", x, y, button="left", clickCount=1)
        now = int(self.a.kept()["Overtaking Rating"])
        self.assertGreater(now, 28)
        self.a.key("z", ctrl=True)
        self.assertEqual(self.a.kept()["Overtaking Rating"], "25")

    def test_a_rating_can_be_missing_set_and_cleared(self):
        a, box = self.a, "[aria-label='Pace, as a number']"
        shown = lambda: a.js(f"[document.querySelector(\"{box}\").value, document.querySelector(\"{box}\").placeholder, document.querySelector('.stat .slider').value, document.querySelector('[data-part=stat-0]').ariaLabel, document.querySelector(\"[aria-label='Pace down']\").disabled]")
        nothing = ["", "–", "0", "Pace, no rating. Plus and minus change it.", True]
        self.assertEqual((shown(), a.kept()["Pace Rating"]), (nothing, ""))
        # minus has nothing to take away, plus begins at one
        a.js("document.querySelector('[data-part=stat-0]').focus()")
        a.key("-")
        self.assertEqual(a.kept()["Pace Rating"], "")
        a.click(".panel [aria-label='Pace up']")
        self.assertEqual(a.kept()["Pace Rating"], "1")
        # typed, with its word beside it, and cleared by emptying the box
        a.click(box)
        a.type("84")
        a.key("Enter")
        self.assertEqual((a.kept()["Pace Rating"], a.text(".stat .name small")), ("84", "Excellent"))
        a.click(box)
        a.key("Delete")
        a.key("Enter")
        self.assertEqual((a.kept()["Pace Rating"], shown()), ("", nothing))
        a.key("z", ctrl=True)
        self.assertEqual(a.kept()["Pace Rating"], "84")
        # the sign beside a number of one's own clears it with two clicks
        a.hover(".stat")
        a.twice("text=Clear Pace")
        a.message("Cleared Pace")
        self.assertEqual(shown(), nothing)
        a.click(".message .button:not(.icon)")
        self.assertEqual(a.kept()["Pace Rating"], "84")
        # and Delete does on the card
        a.js("document.querySelector('[data-part=stat-0]').focus()")
        a.key("Delete")
        self.assertEqual((a.kept()["Pace Rating"], shown()), ("", nothing))

    def test_dragging_reaches_every_step_without_a_pause(self):
        a = self.a
        x, y, w, h = a.look(".stat .slider")
        a.js("window.seen=new Set;window.slow=0;{let last=0;const go=(t)=>{if(last)window.slow=Math.max(window.slow,t-last);last=t;window.seen.add(document.querySelector('.stat .number').value);window.going=requestAnimationFrame(go)};requestAnimationFrame(go)};1")
        a.drag((x + 10, y + h / 2), (x + w - 10, y + h / 2), steps=100)
        time.sleep(0.1)
        seen, slow = a.js("(cancelAnimationFrame(window.going),[window.seen.size,window.slow])")
        self.assertGreater(seen, 40)
        self.assertLess(slow, 250)
        self.assertGreater(int(a.kept()["Pace Rating"]), 95)
        a.key("z", ctrl=True)
        self.assertEqual(a.kept()["Pace Rating"], "")

    def test_bars_on_the_card_can_be_dragged(self):
        drag_bars(self)

    def test_sliders_and_number_boxes(self):
        self.a.click(".panel input[type=range][aria-label=Morale]")
        self.assertEqual(self.a.kept()["Morale"], "50")
        self.a.click("[aria-label='Morale, as a number']")
        self.a.type("93")
        self.a.key("Enter")
        self.a.click("[aria-label='Pace, as a number']")
        self.a.type("250")
        self.a.key("Enter")
        now = self.a.kept()
        self.assertEqual((now["Morale"], now["Pace Rating"]), ("93", "100"))

    def test_the_morale_ring_can_be_dragged(self):
        r = self.a.js("(()=>{const r=document.querySelector('.info').getBoundingClientRect(),k=r.width/1224;return [r.x+1065*k,r.y+326*k,60*k]})()")
        self.a.drag((r[0], r[1] - r[2]), (r[0] + r[2], r[1]))
        self.assertEqual(self.a.kept()["Morale"], "25")


class NumbersOnSmallCards(OneApp):
    size = (1366, 688)

    def test_bigger_buttons_appear_on_the_row_under_the_mouse(self):
        self.assertFalse(self.a.js("[...document.querySelectorAll('.info .step')].some(e=>e.checkVisibility())"))
        self.a.hover(".info [data-part=stat-4]")
        self.a.click(".lift [aria-label=Up]")
        self.a.click(".lift [aria-label=Up]")
        self.assertEqual(self.a.text(".lift b"), "27")
        self.assertEqual(self.a.kept()["Overtaking Rating"], "27")

    def test_bars_stay_free_for_dragging(self):
        for size in ((1920, 1010), (1000, 620), (860, 600), self.size):
            self.a.size(*size)
            drag_bars(self)

    def test_they_leave_with_the_mouse(self):
        shown = "document.querySelector('.lift').checkVisibility()"
        for away in (".info [data-part=portrait]", ".finish .primary"):
            self.a.hover(".info [data-part=stat-4]")
            self.a.until(shown)
            self.a.hover(away)
            self.a.until(f"!{shown}", 2)


class SetByGames(unittest.TestCase):
    """A statistic that the games set cannot be moved by hand, until it is taken over."""
    NINE = "[...document.querySelectorAll('.section[aria-label=Statistics] .number')].map(b=>b.value)"

    def rated(self, size):
        f = driver(("iracing", "PC", {"wins": reading(100), "races": reading(400), "podiums": reading(210), "incidents": reading(3.1)}))
        a = App(f, size=size)
        a.section("Statistics")
        a.click("text=Follow my games")
        a.until("[...document.querySelectorAll('.stats .follows .number')].filter(b=>b.value).length===2")
        return a

    def test_nothing_moves_a_managed_value(self):
        with self.rated((2560, 1360)) as a:
            before = a.js(self.NINE)
            self.assertTrue(before[3] and before[6])
            still = lambda how: self.assertEqual(a.js(self.NINE), before, how)
            row = ".panel .stat:nth-child(4)"
            self.assertIn("follows", a.js(f"document.querySelector('.stats .follows').className"))
            self.assertEqual(a.js("[...document.querySelectorAll('.stats .follows')].map(r=>[...r.querySelectorAll('.slider,.number,:scope>.button')].every(e=>e.disabled))"), [True, True])
            # in the panel: the slider, the box and both buttons, by mouse and by keyboard
            x, y, w, h = a.look(".follows .slider")
            a.drag((x + w * .7, y + h / 2), (x + w * .1, y + h / 2))
            still("dragging the slider")
            a.message("Racecraft comes from values you typed")
            for part in (".follows .number", ".follows > .button", ".follows > .button:last-of-type"):
                x, y, w, h = a.look(part)
                a.click((x + w / 2, y + h / 2))
                a.type("7")
                a.key("ArrowUp")
                still(part)
                a.js(f"document.querySelector('{part}').focus();1")
                a.type("7")
                a.key("ArrowUp")
                still(f"keys on {part}")
            # on the card: the bar, the places of + and -, and the keys
            x, y, w, h = a.look(".info .bar[title^=Racecraft]")
            a.drag((x + w * .7, y + h / 2), (x + w * .1, y + h / 2))
            still("dragging the bar")
            self.assertFalse(a.js("[...document.querySelectorAll(\".info [aria-label='Racecraft up'],.info [aria-label='Racecraft down']\")].some(e=>e.checkVisibility())"))
            a.js("document.querySelector('[data-part=stat-3]').focus()")
            for key in ("+", "-", "PageUp", "PageDown", "Delete"):
                a.key(key)
                still(f"{key} on the card")
            self.assertIn("From values you typed", a.js("document.querySelector('[data-part=stat-3]').ariaLabel"))
            # the others can be moved as always
            a.click(".info [aria-label='Consistency up']")
            self.assertEqual(a.js(self.NINE)[2], "46")
            self.assertEqual(a.errors, [])

    def test_taking_over_and_giving_back(self):
        with self.rated((2560, 1360)) as a:
            before = a.js(self.NINE)
            nine = lambda: saved(a)["nine"]
            # from the panel; the number stays the one it was
            a.click(".follows .sign")
            a.message("You set Racecraft yourself now")
            self.assertEqual((a.js(self.NINE), nine()["fixed"], nine()["own"][3]), (before, [3], int(before[3])))
            a.click("[aria-label='Racecraft, as a number']")
            a.type("12")
            a.key("Enter")
            self.assertEqual(a.kept()["Racecraft Rating"], "12")
            # back to the games, and one undo returns to the own number
            a.click("text=Let my games set Racecraft")
            a.message("Your games set Racecraft again")
            a.until(f"{self.NINE}[3]==={json.dumps(before[3])}")
            self.assertEqual(a.js(self.NINE), before)
            a.click(".message .button:not(.icon)")
            self.assertEqual((a.js(self.NINE)[3], nine()["fixed"]), ("12", [3]))
            a.click("text=Let my games set Racecraft")
            a.until(f"{self.NINE}[3]==={json.dumps(before[3])}")
            self.assertEqual((a.js(self.NINE), nine()["fixed"]), (before, []))
            # from the card, and from the message that says why nothing moved
            a.click(".info .step.sign")
            a.until("document.querySelectorAll('.stats .follows').length===1")
            self.assertEqual(nine()["fixed"], [3])
            a.key("z", ctrl=True)
            a.until("document.querySelectorAll('.stats .follows').length===2")
            x, y, w, h = a.look(".follows .number")
            a.click((x + w / 2, y + h / 2))
            a.message("Racecraft comes from values you typed")
            a.click(".message .button:not(.icon)")
            a.until("document.querySelectorAll('.stats .follows').length===1")
            self.assertIn("Your games set 1 of 9", a.text(".stats"))
            self.assertEqual(a.errors, [])

    def test_who_only_looked_keeps_the_own_number(self):
        with self.rated((1366, 688)) as a:
            own = lambda: saved(a)["nine"]["own"][3]
            before = own()
            a.click(".follows .sign")
            a.message("You set Racecraft yourself now")
            self.assertNotEqual(own(), before)
            a.click("text=Let my games set Racecraft")
            a.message("Your games set Racecraft again")
            self.assertEqual(own(), before)
            # a number that was chosen meanwhile is the own one from then on
            a.click(".follows .sign")
            a.message("You set Racecraft yourself now")
            a.click("[aria-label='Racecraft, as a number']")
            a.type("12")
            a.key("Enter")
            a.click("text=Let my games set Racecraft")
            a.message("Your games set Racecraft again")
            self.assertEqual(own(), 12)
            self.assertEqual(a.errors, [])

    def test_the_bigger_pair_on_a_small_card_knows_it_too(self):
        with self.rated((1000, 620)) as a:
            a.hover(".info [data-part=stat-3]")
            a.until("document.querySelector('.lift .sign').checkVisibility()")
            self.assertFalse(a.js("[...document.querySelectorAll('.lift .step:not(.sign)')].some(e=>e.checkVisibility())"))
            a.click(".lift .sign")
            a.until("!document.querySelector('.lift .sign').checkVisibility()")
            now = int(a.kept()["Racecraft Rating"])
            a.click(".lift [aria-label=Down]")
            self.assertEqual(a.kept()["Racecraft Rating"], str(now - 1))
            self.assertEqual(a.errors, [])


class Pickers(OneApp):
    def rows(self):
        return self.a.js("document.querySelectorAll('.page .list > :is(button, .of-row)').length")

    def test_nationality(self):
        self.a.click(".info [data-part=nationality]")
        self.assertEqual(self.rows(), 253)
        self.a.type("united")
        self.assertEqual(self.rows(), 4)
        self.a.key("a", ctrl=True)
        self.a.type("cote")
        self.assertEqual(self.a.text(".page .list > button"), "Côte d'Ivoire")
        self.a.key("a", ctrl=True)
        self.a.type("uk")
        self.a.key("Enter")
        self.assertIsNone(self.a.js("document.querySelector('.page:not([inert])')"))
        self.assertEqual(self.a.kept()["Nationality"], "United Kingdom")
        self.a.click("text=Nationality, United Kingdom")
        self.a.click(".page .list > button")
        self.assertEqual(self.a.kept()["Nationality"], "")

    def test_a_country_with_its_own_flag_comes_before_a_larger_one(self):
        for search, country in (("england", "England"), ("scottish", "Scotland"), ("wales", "Wales"), ("uk", "United Kingdom")):
            self.a.click(".info [data-part=nationality]")
            self.a.type(search)
            self.a.key("Enter")
            self.assertEqual(self.a.kept()["Nationality"], country)

    def test_a_search_without_matches_says_so(self):
        self.a.click(".info [data-part=nationality]")
        self.a.type("qqq")
        self.assertIn("No countries match “qqq”", self.a.text(".page .none"))
        self.a.click("text=Clear search")
        self.assertEqual(self.rows(), 253)

    def test_trait_search_and_groups(self):
        self.a.click(".info [data-part=trait-4]")
        self.assertEqual(self.a.js("[...document.querySelectorAll('.chip')].map(c=>c.firstChild.data+' '+c.lastChild.innerText)"), ["All 126", "Driving 21", "Race Day 20", "Team 18", "Career 24", "Media 19", "Health and Life 24"])
        self.a.click(".chip:nth-child(3)")
        self.assertEqual(self.rows(), 20)
        for search, hits in (("fuel", 2), ("FUEL", 2), ("rain", 7)):
            self.a.click(".page .search input")
            self.a.key("a", ctrl=True)
            self.a.type(search)
            self.assertEqual(self.rows(), hits, search)
        self.assertEqual(self.a.js("document.querySelector('.page .list b').innerText"), "Wet Weather Pro")
        self.a.click(".chip:nth-child(1)")
        # every match shows why it is one
        for search in ("rain", "media", "overtak", "track", "health"):
            self.a.key("a", ctrl=True) if self.a.js("document.activeElement.matches('.search input')") else self.a.click(".page .search input")
            self.a.key("a", ctrl=True)
            self.a.type(search)
            self.assertGreater(self.rows(), 0, search)
            self.assertEqual(self.a.js("[...document.querySelectorAll('.page .list > button')].filter(b=>!b.querySelector('mark')).map(b=>b.innerText)"), [], search)

    def test_adding_a_fifth_trait_with_a_track(self):
        self.a.click(".info [data-part=trait-4]")
        self.a.type("wilts")
        self.a.key("Enter")
        self.a.until("document.querySelectorAll('.page .tile').length===25")
        self.a.type("monza")
        self.a.key("Enter")
        now = self.a.kept()["Trait"]
        self.assertEqual((len(now), now[4]), (5, "Wilts at Home @ Monza"))
        self.assertFalse(self.a.js("!!document.querySelector('.section[aria-label=Traits] .add')"))

    def test_replacing_changing_the_track_and_removing(self):
        self.a.click(".info [data-part=trait-1]")
        self.a.type("easy on fuel")
        self.a.key("Enter")
        self.a.until("!document.querySelector('.page')")
        self.a.click(".info [data-part=trait-2]")
        self.a.click("text=Change track")
        self.a.type("spa-")
        self.a.key("Enter")
        self.a.until("!document.querySelector('.page')")
        self.a.section("Traits")
        self.a.twice("text=Remove Born Leader")
        self.a.message("Removed Born Leader")
        self.a.click(".message .button:not(.icon)")
        self.assertEqual(self.a.kept()["Trait"], ["Born Leader", "Easy on Fuel", "Big Crash at %Location Name% @ Spa-Francorchamps", "Home Race Hero @ Suzuka"])
        self.a.section("Traits")
        self.a.twice("text=Remove Born Leader")
        self.assertEqual(self.a.kept()["Trait"], ["Easy on Fuel", "Big Crash at %Location Name% @ Spa-Francorchamps", "Home Race Hero @ Suzuka"])

    def test_all_traits_go_at_once(self):
        a, all_ = self.a, "text=Remove all 4 traits"
        a.section("Traits")
        before = a.kept()["Trait"]
        # one click alone removes nothing
        a.click(all_)
        time.sleep(0.7)
        a.click(".stage", dy=-200)
        self.assertEqual(a.kept()["Trait"], before)
        time.sleep(3)
        a.section("Traits")
        a.twice(all_)
        a.message("Removed 4 traits")
        self.assertEqual(a.js("document.querySelectorAll('.traits [data-trait], .traits .row').length"), 0)
        self.assertFalse(a.js("!!document.querySelector('.traits-foot .button')"))
        # one step brings all of them back, tracks included
        a.click(".message .button:not(.icon)")
        self.assertEqual(a.kept()["Trait"], before)
        # a single trait has its own bin
        for name in ("Born Leader", "Chatty", "Home Race Hero – Suzuka"):
            a.section("Traits")
            a.twice(f"text=Remove {name}")
        self.assertEqual(len(a.kept()["Trait"]), 1)
        self.assertFalse(a.js("!!document.querySelector('.traits-foot .button')"))

    def test_a_chosen_trait_is_marked_and_not_added_twice(self):
        self.a.click(".info [data-part=trait-4]")
        self.a.type("born leader")
        self.assertTrue(self.a.js("document.querySelector('.page .row').classList.contains('on')"))
        # choosing it again leads to its place and neither adds nor removes it
        self.a.click(".page .list .row")
        self.a.until("document.querySelector('.page .slot').matches('.on')")
        self.a.key("Escape")
        self.assertEqual(len(self.a.kept()["Trait"]), 4)

    def test_the_next_search_replaces_the_last_one(self):
        self.a.section("Traits")
        self.a.twice("text=Remove Home Race Hero – Suzuka")
        self.a.click(".info [data-part=trait-4]")
        for search in ("smart", "stable"):
            self.a.type(search)
            self.a.key("Enter")
        self.a.until("!document.querySelector('.page')")
        self.assertEqual(self.a.kept()["Trait"][-2:], ["Smart", "Stable"])

    def test_escape_goes_one_step_back(self):
        self.a.click(".info [data-part=trait-2]")
        for back in (lambda: self.a.key("Escape"), lambda: self.a.click(".page .back")):
            self.a.click("text=Change track")
            back()
            self.assertTrue(self.a.js("!!document.querySelector('.page .slots')"))
        self.a.key("Escape")
        self.a.until("!document.querySelector('.page')")


class SmallWindow(Pickers):
    """The same pickers in the smallest window."""
    size = (860, 600)


if __name__ == "__main__":
    unittest.main()
