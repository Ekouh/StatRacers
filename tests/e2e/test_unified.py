"""One career out of many games: imports of several games, repeated pictures, sources that disagree, names that are learned,
and everything that is removed or cleared with two clicks."""
import json, shutil, time, unittest
from pathlib import Path
from driver import App
from profiles import folder, write
from test_games import SIZE, add, driver, line, place, reading, saved, shown, value

PICTURES = Path(__file__).parent.parent / "pictures"
FIRST, LATER = PICTURES / "career-1.png", PICTURES / "career-2.png"
CROWN = "test-drive-unlimited-solar-crown"
LEVELS = "[...document.querySelectorAll('.section[aria-label=Statistics] .number')].map(b=>+b.value.replace(/\\D/g,'')||null)"


def ready():
    """Whether this Windows can read pictures at all."""
    with App(size=SIZE) as a:
        return a.js("fetch('/api/methods',{method:'POST',body:JSON.stringify({game:'nfs-heat'})}).then(r=>r.json()).then(r=>r.pictures)")


def drop(a, *files):
    a.js("window.statracers(" + json.dumps({"type": "drop", "paths": [str(f) for f in files], "x": 1300, "y": 500}) + ");1")


def bring(a, game, *files, take=True):
    """Imports files into a game, from its page or the panel."""
    if not a.js("!!document.querySelector('.page:not([inert]) .entries')"):
        a.section("Games")
        a.click(f"[data-game='{game}']")
    a.click("text=Import values…")
    a.until("!!document.querySelector('.page .ways')")
    drop(a, *files)
    a.until("!!document.querySelector('.page:not([inert]) .sheet-foot')", 30)
    if take:
        a.click(".sheet-foot .primary")
        # the page of the game lies under the review all the time
        a.until("!!document.querySelector('.page:not([inert]) .entries')")


def finding(name):
    return f"[...document.querySelectorAll('.finding')].find(f=>f.querySelector('.what').selectedOptions[0]?.textContent==={json.dumps(name)})"


def total(a, entry):
    """What stands beside a total on the page of all games."""
    return a.text(f"[data-sum='{entry}'] .total")


def everything(a):
    if a.js("!!document.querySelector('.page:not([inert])')"):
        a.click("text=Done")
    a.section("Games")
    a.click("[data-all]")
    a.until("!!document.querySelector('.tally')")


class OneCareer(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if not ready():
            raise unittest.SkipTest("this Windows has no text recognition")

    def test_two_games_a_week_later_and_a_source_taken_away(self):
        with App(driver((CROWN, "PC", {}), ("iracing", "PC", {"wins": reading(10), "races": reading(60)}), picks=((CROWN, "wins"), ("iracing", "wins")), info=True), size=SIZE) as a:
            bring(a, CROWN, FIRST)
            a.message("Your games now set the driver statistics")
            self.assertEqual([shown(a, e) for e in ("races", "wins", "second-places", "third-places", "challenges-won")], ["640", "384", "120", "56", "20"])
            everything(a)
            self.assertEqual([total(a, e) for e in ("races", "wins")], ["700", "394"])
            # the later picture takes the place of the first one and is not added to it
            a.click("text=Done")
            bring(a, CROWN, LATER)
            everything(a)
            self.assertEqual([total(a, e) for e in ("races", "wins")], ["715", "402"])
            # how the sum came about, and that a rating is not made of counts from one part of the game
            a.click("[data-sum=wins] .about")
            part = a.text("[data-sum=wins] .more")
            self.assertIn("392 + 10 = 402", part)
            self.assertIn("career-2.png", part)
            self.assertIn("read automatically", part)
            # the same pictures again, one of them under another name, change nothing
            copy = folder() / "holiday.png"
            shutil.copyfile(FIRST, copy)
            a.click("text=Done")
            bring(a, CROWN, LATER, copy, take=False)
            self.assertEqual(a.js(f"[!!{finding('Wins')},!!{finding('Races')}]"), [False, False])
            a.click("text=Cancel")
            a.until("!document.querySelector('.page:not([inert])')")
            a.click(f"[data-game='{CROWN}']")
            # without the later picture the first one counts again, and with undo the later one
            a.twice("[aria-label='Remove career-2.png and what came from it']")
            a.message("Removed career-2.png")
            a.until("document.querySelector('[data-entry=wins] .val').value === '384'")
            a.key("z", ctrl=True)
            a.until("document.querySelector('[data-entry=wins] .val').value === '392'")
            a.key("y", ctrl=True)
            everything(a)
            self.assertEqual([total(a, e) for e in ("races", "wins")], ["700", "394"])
            a.click("text=Done")
            # the whole game goes, the other one stays, and the card follows
            a.twice("text=Remove Test Drive Unlimited Solar Crown")
            a.message("Removed Test Drive")
            everything(a)
            self.assertEqual([total(a, e) for e in ("races", "wins")], ["60", "10"])
            # what it showed on the card goes with it, and nothing else
            self.assertEqual([p["game"] for p in saved(a)["card"]["info"]["picks"]], ["iracing"])
            self.assertEqual(a.errors, [])

    def test_the_nine_follow_and_the_own_numbers_come_back(self):
        with App(driver((CROWN, "PC", {})), size=SIZE) as a:
            a.section("Statistics")
            mine = a.js(LEVELS)
            bring(a, CROWN, FIRST)
            a.message("Your games now set")
            a.click("text=Done")
            a.section("Statistics")
            now = a.js(LEVELS)
            self.assertNotEqual(mine, now)
            # what no game says anything about stays as it was
            self.assertEqual([now[i] for i in (0, 1, 7)], [mine[i] for i in (0, 1, 7)])
            follows = "[...document.querySelectorAll('.stats .stat')].map(s=>s.classList.contains('follows'))"
            on = a.js(follows)
            self.assertTrue(on[3] and not on[0])
            # one that the person takes over is theirs from then on, and starts where the games had put it
            everything(a)
            a.click("[data-sum=nine-3] .about")
            a.click("text=Set it myself")
            a.until("document.querySelector('[data-sum=nine-3]').innerText.includes('Set by you')")
            changed = now[3]
            r = saved(a)["nine"]
            self.assertEqual((r["mode"], r["fixed"], r["own"][3]), ("games", [3], changed))
            f = a.js("document.querySelector('.state').title")
            # without the games the person's own numbers are back, also those that were missing
            a.click(".page [role=switch]")
            own = mine[:3] + [changed] + mine[4:]
            a.until(f"JSON.stringify({LEVELS}) === {json.dumps(json.dumps(own, separators=(',', ':')))}")
            a.key("z", ctrl=True)
            a.click("text=Let my games set it")
            a.until("document.querySelector('[data-sum=nine-3]').innerText.includes('confidence')")
            self.assertEqual((a.js(LEVELS), a.errors), (now, []))
        # opening the file again changes nothing
        with App(f, size=SIZE) as a:
            time.sleep(0.6)
            self.assertEqual(a.text(".state"), "Saved")
            a.section("Statistics")
            self.assertEqual(a.js(LEVELS)[3], changed)

    def test_an_old_profile_is_not_changed_by_opening_it(self):
        with App(driver(("iracing", "PC", {"wins": reading(100), "races": reading(120), "podiums": reading(110)})), size=SIZE) as a:
            time.sleep(0.6)
            a.section("Statistics")
            self.assertEqual((a.js(LEVELS), a.text(".state")), ([None, None, 45, None, 25, None, None, 65, None], "Saved"))
            self.assertRegex(a.text(".section[aria-label=Statistics]"), "Games can set \\d of 9")

    def test_sources_that_disagree_stand_side_by_side(self):
        typed = reading(300, date="2026-12-20")
        with App(driver((CROWN, "PC", {"wins": typed})), size=SIZE) as a:
            bring(a, CROWN, FIRST, take=False)
            wins = finding("Wins")
            self.assertEqual(a.js(f"[{wins}.querySelector('.tick').ariaChecked,{wins}.querySelectorAll('.side').length,!!{wins}.querySelector('.side canvas')]"), ["false", 2, True])
            a.click(".sheet-foot .primary")
            a.until("!!document.querySelector('.page .entries')")
            # nothing is replaced unasked, and the other value is not lost
            self.assertEqual(shown(a, "wins"), "300")
            a.click("[data-entry=wins] .about")
            sides = a.js("[...document.querySelectorAll('[data-entry=wins] .side')].map(s=>s.innerText)")
            self.assertEqual(len(sides), 2)
            self.assertIn("Typed", sides[0])
            for t in ("384", "Number of 1st place finishes", "career-1.png"):
                self.assertIn(t, sides[1])
            # the picture opens large and closes alone
            a.click("[data-entry=wins] .side .crop")
            a.until("!!document.querySelector('dialog.whole')")
            a.key("Escape")
            a.until("!document.querySelector('dialog') && !!document.querySelector('.page .entries')")
            a.click("[data-entry=wins] .side .button:not(.icon)")
            a.until("document.querySelector('[data-entry=wins] .val').value === '384'")
            a.key("z", ctrl=True)
            a.until("document.querySelector('[data-entry=wins] .val').value === '300'")
            self.assertEqual(a.errors, [])

    def test_one_import_at_a_time_and_cancel_means_cancel(self):
        with App(driver((CROWN, "PC", {})), size=SIZE) as a:
            a.section("Games")
            a.click(f"[data-game='{CROWN}']")
            a.click("text=Import values…")
            a.until("!!document.querySelector('.page .ways')")
            # enough pictures that Cancel comes while they are read, and not just after
            drop(a, *[FIRST, LATER] * 5)
            a.until("!!document.querySelector('.reading')")
            # a second import while the first is read would make that one disappear
            drop(a, LATER)
            a.message("One import at a time")
            a.click("text=Cancel")
            a.until("!document.querySelector('.reading')")
            time.sleep(3)
            self.assertFalse(a.js("!!document.querySelector('.page:not([inert]) .sheet-foot')"))
            self.assertTrue(a.js("!!document.querySelector('.page:not([inert]) .ways')"))
            # and the page still works
            drop(a, FIRST)
            a.until("!!document.querySelector('.page:not([inert]) .sheet-foot')", 30)
            self.assertEqual(a.errors, [])

    def test_something_added_by_hand_stays_in_its_game(self):
        with App(driver((CROWN, "PC", {"wins": reading(97)})), size=SIZE) as a:
            a.section("Games")
            a.click(f"[data-game='{CROWN}']")
            a.js("(()=>{const [n,v]=document.querySelectorAll('.adding input');for(const [b,t] of [[n,'Races won'],[v,'12']]){b.focus();b.value=t;b.dispatchEvent(new Event('input',{bubbles:true}))}})()")
            a.click(".adding button")
            a.until("[...document.querySelectorAll('.page .entry .about b')].some(b=>b.textContent==='Races won')")
            self.assertEqual(a.js("document.querySelectorAll('.page .known-questions, .page .ways .row').length"), 0)
            everything(a)
            self.assertEqual(total(a, "wins"), "97")
            self.assertEqual(a.errors, [])

    def test_a_wrong_number_of_an_earlier_version_can_be_put_right(self):
        old = {**reading(3, kind="picture"), "file": str(FIRST), "seen": "3", "checked": False}
        with App(driver((CROWN, "PC", {"wins": old})), size=SIZE) as a:
            bring(a, CROWN, FIRST, take=False)
            row = finding("Wins")
            self.assertEqual(a.js(f"[...{row}.querySelectorAll('.side .value')].map(b=>b.textContent)"), ["3", "384"])
            self.assertIn("Several times as much", a.js(f"{row}.innerText"))
            self.assertEqual(a.js(f"{row}.querySelector('.tick').getAttribute('aria-checked')"), "false")
            a.js(f"[...{row}.querySelectorAll('.side button')].find(b=>b.textContent==='Use this').click()")
            self.assertEqual(a.js(f"[{row}.querySelector('.tick').getAttribute('aria-checked'),{row}.querySelectorAll('.side').length]"), ["true", 2])
            a.click(".sheet-foot .primary")
            a.until("!!document.querySelector('.page .entries')")
            self.assertEqual(shown(a, "wins"), "384")
            self.assertEqual(a.errors, [])

    def test_a_picture_that_is_gone(self):
        copy = folder() / "gone.png"
        shutil.copyfile(FIRST, copy)
        with App(driver((CROWN, "PC", {"wins": reading(300, date="2026-12-20")})), size=SIZE) as a:
            bring(a, CROWN, copy)
            f = a.js("document.querySelector('.state').title")
            saved(a)
        copy.unlink()
        with App(f, size=SIZE) as a:
            a.section("Games")
            a.click(f"[data-game='{CROWN}']")
            a.click("[data-entry=wins] .about")
            a.until("document.querySelector('[data-entry=wins] .sides').innerText.includes('not in its place any more')")
            self.assertIn("384", a.text("[data-entry=wins] .sides"))
            # a browser notes the refused request; no script failed
            self.assertEqual([e for e in a.errors if "Failed to load resource" not in e], [])


class Names(unittest.TestCase):
    def test_a_corrected_name_is_known_the_next_time(self):
        to = folder()
        (to / "a.csv").write_text("Statistic,Value\nGolden Cups,12\nRaces,40\n", encoding="utf-8")
        (to / "b.csv").write_text("Statistic,Value\nGolden Cups,15\n", encoding="utf-8")
        with App(driver(("nfs-heat", "PC", {}), ("iracing", "PC", {})), size=SIZE) as a:
            bring(a, "nfs-heat", to / "a.csv", take=False)
            row = "[...document.querySelectorAll('.finding')].find(f=>f.innerText.includes('Golden Cups') || [...f.querySelectorAll('input')].some(i=>i.value==='Golden Cups'))"
            a.js(f"(()=>{{const w={row}.querySelector('.what');w.value='wins';w.dispatchEvent(new Event('change'))}})()")
            a.js(f"(()=>{{const t={finding('Wins')}.querySelector('.tick');if(t.ariaChecked==='false')t.click()}})()")
            a.click(".sheet-foot .primary")
            a.message("1 name remembered")
            self.assertEqual(shown(a, "wins"), "12")
            self.assertIn("“Golden Cups”", a.text(".place.name"))
            bring(a, "nfs-heat", to / "b.csv")
            self.assertEqual(shown(a, "wins"), "15")
            # another game does not know this name
            a.click("text=Done")
            bring(a, "iracing", to / "b.csv", take=False)
            self.assertFalse(a.js(f"!!{finding('Wins')}"))
            a.click("text=Cancel")
            a.until("!document.querySelector('.page:not([inert])')")
            # and it can be forgotten
            a.click("[data-game='nfs-heat']")
            a.twice("[aria-label='Forget “Golden Cups”']")
            a.until("!document.querySelector('.place.name')")
            self.assertEqual(a.errors, [])

    def test_an_own_statistic_turns_out_to_be_a_known_one(self):
        entries = {"own-1": {"key": "own-1", "group": "statistic", "label": "Trophies on the shelf", "kind": "count", "now": reading(25)}}
        with App(driver(("nfs-heat", "PC", entries)), size=SIZE) as a:
            a.section("Games")
            a.click("[data-game='nfs-heat']")
            a.click("[data-entry=own-1] .about")
            a.js("(()=>{const s=document.querySelector('[data-entry=own-1] select');s.value='wins';s.dispatchEvent(new Event('change'))})()")
            a.message("counts as Wins now")
            self.assertEqual((shown(a, "wins"), a.js("!!document.querySelector('[data-entry=own-1]')")), ("25", False))
            self.assertEqual(a.js("[...document.querySelectorAll('.page .heading')].filter(h=>h.checkVisibility() && h.innerText.toUpperCase().includes('ONLY IN THIS GAME')).length"), 0)
            everything(a)
            self.assertEqual(total(a, "wins"), "25")
            self.assertEqual(a.errors, [])


class TwoClicks(unittest.TestCase):
    ARMED = "document.querySelectorAll('.armed').length"

    def test_the_first_click_only_asks(self):
        with App(driver(("nfs-heat", "PC", {"wins": reading(3)}), ("iracing", "PC", {})), size=SIZE) as a:
            a.section("Games")
            heat, iracing = "text=Remove Need for Speed Heat", "text=Remove iRacing"
            there = lambda: a.js("[...document.querySelectorAll('.panel [data-game]')].map(g=>g.dataset.game)")
            a.click(heat)
            self.assertEqual((a.js(self.ARMED), there()), (1, ["iracing", "nfs-heat"]))
            # a click elsewhere, another bin, Escape, and time each take it back
            a.click(".crumb")
            self.assertEqual(a.js(self.ARMED), 0)
            a.click(heat)
            a.click(iracing)
            self.assertEqual((a.js(self.ARMED), a.js("document.querySelector('.armed').title")), (1, "Remove iRacing? Click again"))
            a.key("Escape")
            self.assertEqual(a.js(self.ARMED), 0)
            a.click(heat)
            a.until(f"{self.ARMED} === 0", 5)
            # a double click is one nervous finger, not a decision
            a.click(heat, times=2)
            self.assertEqual(there(), ["iracing", "nfs-heat"])
            a.click(".crumb")
            a.twice(heat)
            a.message("Removed Need for Speed Heat")
            self.assertEqual(there(), ["iracing"])
            # the keyboard stays in the list, on the bin that took its place
            self.assertEqual(a.js("document.activeElement.getAttribute('aria-label') ?? document.activeElement.textContent"), "Remove iRacing")
            a.key("z", ctrl=True)
            a.until("document.querySelectorAll('.panel [data-game]').length === 2")
            self.assertEqual(a.errors, [])

    def test_a_held_key_or_hammering_deletes_nothing_more(self):
        games = [("nfs-heat", "PC", {}), ("iracing", "PC", {}), ("forza-horizon-5", "PC", {}), ("gran-turismo-7", "PS5", {})]
        with App(driver(*games), size=SIZE) as a:
            a.section("Games")
            there = "document.querySelectorAll('.panel [data-game]').length"
            # a section that is still opening takes no keyboard yet
            a.until("(()=>{const b=[...document.querySelectorAll('.panel .twice')].find(b=>b.title==='Remove iRacing');b.focus();return document.activeElement===b})()")
            a.hold("Enter", 1.5)
            self.assertEqual((a.js(there), a.js(self.ARMED)), (4, 1))
            a.click(".crumb")
            a.js("window.clicks=[];addEventListener('click',()=>clicks.push(performance.now()),true);1")
            at = a.spot("text=Remove iRacing")
            # on a busy PC a click can come so late that it is a decision and no hammering; then the round says nothing
            for _ in range(6):
                a.js("clicks.length=0")
                for _ in range(12):
                    a.click(at)
                    time.sleep(0.09)
                times, left = a.js("clicks"), a.js(there)
                if left < 4:
                    a.key("z", ctrl=True)
                    a.until(f"{there} === 4")
                a.click(".crumb")
                if max(b - c for b, c in zip(times[1:], times)) < 450:
                    break
            else:
                self.fail("this PC is too busy for quick clicks")
            self.assertEqual((left, len(times)), (4, 12))
            a.click(".crumb")
            a.section("Traits")
            a.until("(()=>{const b=document.querySelector('.panel .chosen-trait .twice');b.focus();return document.activeElement===b})()")
            n = "document.querySelectorAll('.panel .chosen-trait').length"
            before = a.js(n)
            a.hold("Enter", 1.5)
            self.assertEqual(a.js(n), before)
            self.assertEqual(a.errors, [])

    def test_traits_in_both_places(self):
        with App(write(), size=SIZE) as a:
            a.section("Traits")
            n = "document.querySelectorAll('.panel .chosen-trait').length"
            a.click("text=Remove Born Leader", times=2)
            self.assertEqual(a.js(n), 4)
            a.twice("text=Remove Born Leader")
            self.assertEqual(a.js(n), 3)
            a.click(".panel .chosen-trait .row")
            a.type("chatty")
            # the row of a trait that is there leads to it; only its bin removes it
            a.click(".page .list .row")
            self.assertEqual(a.js(n), 3)
            a.twice(".page .list .twice")
            a.until(f"{n} === 2")
            self.assertEqual(a.errors, [])

    def test_clearing_texts_and_career(self):
        with App(write(), size=SIZE) as a:
            for title, line_ in (("Biography", "Biography"), ("Quote", "Quote")):
                a.section(title)
                box = f".section[aria-label={title}] textarea"
                old = a.js(f"document.querySelector('{box}').value")
                self.assertTrue(old)
                a.hover(box)
                x = f"text=Clear {title.lower()}"
                a.click(x)
                self.assertEqual(a.js(f"document.querySelector('{box}').value"), old)
                a.until(f"{self.ARMED} === 0", 5)
                a.twice(x)
                self.assertEqual((a.js(f"document.querySelector('{box}').value"), a.js(f"document.querySelector('.section[aria-label={title}] .clear').checkVisibility()")), ("", False))
                self.assertEqual(a.kept().get(line_), "")
                a.js("document.activeElement.blur()")
                a.key("z", ctrl=True)
                a.until(f"document.querySelector('{box}').value === {json.dumps(old)}")
            a.section("Career history")
            cell = "document.querySelector('.season .field:nth-of-type(2) input').value"
            self.assertEqual(a.js(cell), "REQUIEM")
            a.hover(".season .field:nth-of-type(2) input")
            a.twice("text=Clear team of season 1")
            self.assertEqual(a.js(cell), "")
            self.assertEqual(a.js("document.querySelector('.season .field input').value"), "2024")
            # all of it at once, and back
            everything_ = "[...document.querySelectorAll('.season input')].map(i=>i.value).join('|')"
            old = a.js(everything_)
            a.twice("text=Clear Career History")
            a.message("Cleared Career History")
            self.assertEqual((a.js(everything_).strip("|"), a.js("document.querySelector('.career > .twice').checkVisibility()")), ("", False))
            a.click(".message .button.quiet")
            a.until(f"{everything_} === {json.dumps(old)}")
            self.assertEqual(a.errors, [])


class TheList(unittest.TestCase):
    def test_the_totals_are_there_before_the_window(self):
        # a row that appears later moves the list, and a click lands on the game above the one that was meant
        with App(driver(("nfs-heat", "PC", {"wins": reading(30), "races": reading(60)})), size=SIZE) as a:
            self.assertIn("60 races · 30 wins", a.js("document.querySelector('.panel [data-all]').innerText || document.querySelector('.panel [data-all]').textContent"))
            self.assertEqual(a.errors, [])

    def test_series_and_no_game_twice(self):
        with App(driver(("nfs-heat", "PC", {})), size=SIZE) as a:
            a.section("Games")
            a.click("text=Add a game")
            heads = a.js("[...document.querySelectorAll('.page [data-series]')].map(h=>h.dataset.series)")
            for s in ("Forza Horizon", "Forza Motorsport", "Gran Turismo", "Need for Speed", "Test Drive Unlimited"):
                self.assertIn(s, heads)
            self.assertEqual(a.js("document.querySelectorAll('.page [data-game]').length + [...document.querySelectorAll('.page [data-series] .words span')].reduce((n,s)=>n+parseInt(s.textContent),0)"), a.js("fetch('/api/start',{method:'POST',body:'{}'}).then(r=>r.json()).then(s=>s.games.list.length)"))
            nfs = "[data-series='Need for Speed']"
            self.assertIn("1 added", a.text(f"{nfs}"))
            a.click(nfs)
            years = a.js(f"[...document.querySelector(\"{nfs}\").nextElementSibling.querySelectorAll('.words span')].map(s=>parseInt(s.textContent))")
            self.assertEqual(years, sorted(years))
            # a game that is there is marked, and choosing it opens it
            self.assertTrue(a.js("document.querySelector(\".page [data-game='nfs-heat']\").matches('.added')"))
            a.click(".page [data-game='nfs-heat']")
            a.message("already one of your games")
            a.until("!!document.querySelector('.page .entries')")
            a.click("text=Done")
            # by search, by its first letters, and typed as a game of one's own
            for words, first in (("need for speed heat", "nfs-heat"), ("gt7", "gran-turismo-7"), ("fh5", "forza-horizon-5"), ("tdu", "test-drive-unlimited"),
                                 ("Need for Speed: Heat", "nfs-heat"), ("Gran-Turismo 7", "gran-turismo-7"), ("F1® 23", "f1-23")):
                a.click("text=Add a game")
                a.type(words)
                self.assertIn(first, a.js("[...document.querySelectorAll('.page [data-game]')].map(g=>g.dataset.game)"), words)
                a.click("text=Done")
            a.click("text=Add a game")
            a.type("NEED FOR SPEED  HEAT")
            self.assertFalse(a.js("[...document.querySelectorAll('.page .row b')].some(b=>b.textContent.startsWith('Add “'))"))
            a.key("Enter")
            a.message("already one of your games")
            self.assertEqual(len(saved(a)["games"]), 1)
            self.assertEqual(a.errors, [])


def names(a):
    """The games and series of the panel in the order they are seen."""
    return a.js("[...document.querySelectorAll('.panel :is([data-game],[data-series])')].filter(e=>e.checkVisibility()).map(e=>e.dataset.game ?? e.dataset.series)")


class TheGamesScreen(unittest.TestCase):
    """The list of the driver's games: series, kinds, what each game feeds, and taking all of them away."""

    def test_series_as_in_the_list_of_all_games(self):
        own = lambda n: {"key": f"own-game-{n}", "game": "", "name": f"Kart {n}", "platform": "Other", "entries": []}
        games = driver(("nfs-heat", "PC", {}), ("forza-horizon-5", "Xbox", {}), ("iracing", "PC", {}), ("forza-horizon-4", "PC", {}), ("test-drive-unlimited", "PC", {}))
        f = games.with_name(games.stem + ".games.json")
        r = json.loads(f.read_text(encoding="utf-8"))
        # one of the person's own, and one game on two platforms
        r["games"] += [own(1), {"key": "forza-horizon-4-2", "game": "forza-horizon-4", "platform": "Xbox", "entries": []}]
        r["games"][4]["favourite"] = True
        f.write_text(json.dumps(r), encoding="utf-8")
        with App(games, size=SIZE) as a:
            a.section("Games")
            # the favorite comes first; then everything by name, a series in the order its games came out
            self.assertEqual(names(a), ["test-drive-unlimited", "Forza Horizon", "forza-horizon-4", "forza-horizon-4-2", "forza-horizon-5", "iracing", "own-game-1", "Need for Speed", "nfs-heat"])
            self.assertEqual(a.js("document.querySelector(\".panel [data-series='Forza Horizon'] .words\").textContent"), "Forza Horizon3 games")
            # two entries of one game can be told apart, also by ear
            self.assertEqual(a.js("[...document.querySelectorAll('.panel .twice')].map(b=>b.title).filter(t=>t.includes('Horizon 4'))"), ["Remove Forza Horizon 4 (PC)", "Remove Forza Horizon 4 (Xbox)"])
            # a closed series stays closed while the program runs, whatever changes
            # while the section is still opening nothing in it can take the keyboard
            a.until("(h=>{h.focus();return document.activeElement===h})(document.querySelector(\".panel [data-series='Forza Horizon']\"))")
            a.key("Enter")
            self.assertEqual(names(a)[1:3], ["Forza Horizon", "iracing"])
            a.twice("text=Remove iRacing")
            a.message("Removed iRacing")
            self.assertEqual(names(a)[1:3], ["Forza Horizon", "own-game-1"])
            # the kinds are the same as where games are added
            kinds = "[...document.querySelectorAll('%s .chips[aria-label=\"Kinds of games\"] .chip')].map(c=>c.firstChild.textContent)"
            a.key("z", ctrl=True)
            a.until("!!document.querySelector('.panel .chips:not([hidden])')")
            mine = a.js(kinds % ".panel")
            self.assertEqual(mine, ["All", "Simulation", "Open world"])
            a.click(".panel .chips .chip:nth-child(3)")
            self.assertEqual(names(a), ["test-drive-unlimited", "Forza Horizon", "Need for Speed", "nfs-heat"])
            a.click(".panel .chips .chip")
            a.click("text=Add a game")
            self.assertEqual([k for k in a.js(kinds % ".page") if k in mine], mine)
            self.assertEqual(a.js("document.querySelector(\".page [data-series='Forza Horizon'] b\").textContent"), "Forza Horizon")
            self.assertEqual(a.errors, [])

    def test_none_one_and_sixty(self):
        with App(size=SIZE) as a:
            a.section("Games")
            self.assertEqual((names(a), a.js("document.querySelector('.remove-all').checkVisibility()")), ([], False))
            ids = a.js("fetch('/api/start',{method:'POST',body:'{}'}).then(r=>r.json()).then(s=>s.games.list.map(g=>[g.id,g.platforms[0],g.series]))")
        # one game needs no series around it
        with App(driver(("nfs-heat", "PC", {})), size=SIZE) as a:
            a.section("Games")
            self.assertEqual(names(a), ["nfs-heat"])
        sixty = ids[:60]
        with App(driver(*[(i, p, {"wins": reading(30), "races": reading(60)}) for i, p, _ in sixty]), size=(1366, 688)) as a:
            a.section("Games")
            alone = [i for i, _, s in sixty if not s]
            self.assertEqual(sorted(names(a)), sorted(alone + list({s for _, _, s in sixty if s})))
            a.js("document.querySelector('.message').hidden = true")
            a.click(".panel [data-series='Forza Horizon']")
            self.assertIn("forza-horizon-5", names(a))
            # one more is seen at once, although its series was closed like all others
            add(a, "need for speed unbound")
            a.click("text=Done")
            a.message("Nothing was imported or typed")
            a.click("text=Keep it")
            a.until("!!document.querySelector('.panel [data-game=nfs-unbound]')")
            self.assertIn("nfs-unbound", names(a))
            self.assertNotIn("f1-23", names(a))
            self.assertEqual(a.text(".section[aria-label=Games] .head .value"), "61 games")
            self.assertEqual(a.errors, [])

    def test_what_each_game_feeds(self):
        with App(driver((CROWN, "PC", {"races": reading(1495, kind="picture"), "wins": reading(1057, kind="picture")}), ("nfs-heat", "PC", {})), size=SIZE) as a:
            a.section("Games")
            signs = lambda g: a.js(f"[...document.querySelector('.panel [data-game=\"{g}\"] .nine').children].map(e=>e.className)")
            crown, heat = signs(CROWN), signs("nfs-heat")
            self.assertEqual((len(crown), len(heat)), (9, 9))
            # Racecraft follows from races and wins; the other game has said nothing yet
            self.assertIn("lit", crown[3])
            self.assertFalse(any("lit" in s for s in heat))
            label = a.js(f"document.querySelector('.panel [data-game=\"{CROWN}\"] .nine').ariaLabel")
            self.assertRegex(label, "^Feeds .*Racecraft")
            shares = a.js("fetch('/api/support',{method:'POST',body:JSON.stringify({game:'nfs-heat',platform:'PC'})}).then(r=>r.json()).then(r=>r.shares)")
            titles = a.js("[...document.querySelector('.panel [data-game=\"nfs-heat\"] .nine').children].map(e=>e.title)")
            # every word comes from the program
            self.assertEqual(titles, [f"{s['name']}: {s['text']}" for s in shares])
            # the page of the game has all nine in groups
            a.click(f"[data-game='{CROWN}']")
            a.until("!!document.querySelector('.page .brings')")
            groups = a.js("Object.fromEntries([...document.querySelectorAll('.page .brings [data-way]')].map(g=>[g.dataset.way,g.innerText]))")
            self.assertIn("Racecraft", groups["screenshot"])
            self.assertEqual(sum(t.count(s["name"]) for t in groups.values() for s in shares), 9)
            # a value that was typed is not said to come from a screenshot
            a.click("text=Done")
            a.click("[data-game='nfs-heat']")
            value(a, "races", "60")
            value(a, "wins", "30")
            a.until("document.querySelector('.page [data-way=typed]')?.innerText.includes('Racecraft')")
            # all games together: the word for the value, its source, how sure it is, and who says it
            everything(a)
            a.click(".page [role=switch]")
            a.until("document.querySelector('[data-sum=nine-3]').innerText.includes('confidence')")
            line_ = a.text("[data-sum=nine-3]")
            self.assertRegex(line_, r"(Good|Great|Excellent|Average|Elite|Strong|Exceptional|Outstanding).* · .* · (High|Medium|Low) confidence")
            a.click("[data-sum=nine-3] .about")
            more = a.text("[data-sum=nine-3] .more")
            for t in ("Test Drive Unlimited Solar Crown", "Need for Speed Heat"):
                self.assertIn(t, more)
            self.assertNotIn("%", a.text("[data-sum=nine-3] .about"))
            self.assertEqual(a.errors, [])

    def test_all_games_go_at_once(self):
        games = driver((CROWN, "PC", {"races": reading(1495), "wins": reading(1057)}), ("nfs-heat", "PC", {"wins": reading(3)}), picks=((CROWN, "wins"), ("nfs-heat", "wins"), ("all", "wins")), info=True, trading=True)
        f = games.with_name(games.stem + ".games.json")
        r = json.loads(f.read_text(encoding="utf-8"))
        r |= {"alias": "SpeedyLily", "disciplines": ["Drifting"], "accomplishments": ["Won a league"], "custom": [{"label": "Wheel", "text": "Old one"}]}
        f.write_text(json.dumps(r), encoding="utf-8")
        with App(games, size=SIZE) as a:
            a.section("Statistics")
            mine = a.js(LEVELS)
            everything(a)
            a.click(".page [role=switch]")
            a.until(f"{LEVELS}[3] !== null")
            with_games = a.js(LEVELS)
            a.click("text=Done")
            before = saved(a)
            state = lambda: a.js("JSON.stringify([...document.querySelectorAll('.panel [data-game]')].map(g=>g.dataset.game))")
            there = state()
            # Cancel is where the keyboard is; Enter, Escape and the button all change nothing
            for no in (lambda: a.key("Enter"), lambda: a.key("Escape"), lambda: a.click("text=Cancel")):
                a.click("text=Remove all game connections")
                a.until("document.activeElement.textContent === 'Cancel'")
                no()
                a.until("!document.querySelector('dialog')")
                self.assertEqual((state(), a.text(".state"), a.js(LEVELS)), (there, "Saved", with_games))
            a.click("text=Remove all game connections")
            words = a.text("dialog.question")
            self.assertIn("This action will remove all connected game sources from your Driver Card. Restoring your previous data sources will require you to select and configure your games again. Are you sure you want to continue?", words)
            self.assertIn("Your linked accounts stay signed in.", words)
            asked = a.js("window.calls=[];const f=window.fetch;window.fetch=(u,...x)=>{calls.push(String(u));return f(u,...x)};1")
            a.click("text=Remove all")
            a.message("Removed all games")
            a.until(f"JSON.stringify({LEVELS}) === {json.dumps(json.dumps(mine, separators=(',', ':')))}")
            self.assertEqual((names(a), a.js("document.querySelector('.remove-all').checkVisibility()")), ([], False))
            after = saved(a)
            self.assertEqual((after.get("games", []), [after["card"][s] for s in ("info", "trading")] if "card" in after else None), ([], [{"on": False, "picks": []}] * 2 if "card" in after else None))
            # what the person wrote stays, and no key or account was touched
            self.assertEqual([after[k] for k in ("alias", "disciplines", "accomplishments", "custom")], [before[k] for k in ("alias", "disciplines", "accomplishments", "custom")])
            self.assertFalse([c for c in a.js("calls") if any(w in c for w in ("service", "connect", "key", "account", "sign"))])
            # one step back brings everything back, and one forward takes it again
            a.key("z", ctrl=True)
            a.until(f"JSON.stringify({LEVELS}) === {json.dumps(json.dumps(with_games, separators=(',', ':')))}")
            a.until(f"document.querySelectorAll('.panel [data-game]').length === 2")
            back = saved(a)
            self.assertEqual({k: back.get(k) for k in ("games", "card", "nine")}, {k: before.get(k) for k in ("games", "card", "nine")})
            a.key("y", ctrl=True)
            a.until("!document.querySelector('.panel [data-game]')")
            self.assertEqual(a.errors, [])


class TheGuide(unittest.TestCase):
    """The popup before a game is added: what it says, and that nothing incomplete is ever added."""
    BUTTON = "(b=>[b.textContent,b.disabled])(document.querySelector('.about-game .buttons button'))"

    def ask(self, a, words):
        a.section("Games")
        a.click("text=Add a game")
        a.type(words)
        a.key("Enter")
        a.until("!!document.querySelector('.about-game')")

    def test_nothing_incomplete_is_added(self):
        with App(write(), size=SIZE) as a:
            none = lambda: self.assertEqual((names(a), a.js("document.querySelector('.state').innerText")), ([], "Saved"))
            self.ask(a, "forza horizon 5")
            self.assertEqual(a.js(self.BUTTON), ["Choose a platform first", True])
            a.click(".about-game .buttons button")
            a.key("Escape")
            a.until("!document.querySelector('.about-game')")
            # the search is as it was, with the cursor in it
            self.assertEqual(a.js("[document.activeElement.value,!!document.querySelector('.page')]"), ["forza horizon 5", True])
            none()
            # a platform is chosen, and then it is called off
            a.key("Enter")
            a.until("!!document.querySelector('.about-game')")
            a.click(".about-game .chip")
            self.assertEqual(a.js(self.BUTTON), ["Add this game", False])
            a.click("text=Cancel")
            a.until("!document.querySelector('.about-game')")
            none()
            # a double click on a game, and Enter held down, only open the popup, also when there is one platform and nothing to choose
            a.key("a", ctrl=True)
            a.type("gran turismo 7")
            a.click(".page [data-game='gran-turismo-7']", times=2)
            time.sleep(0.7)
            self.assertEqual(a.js(self.BUTTON), ["Add this game", False])
            none()
            a.key("Escape")
            a.until("!document.querySelector('.about-game')")
            a.js("document.querySelector('.page input').focus()")
            a.hold("Enter", 1.5)
            self.assertTrue(a.js("!!document.querySelector('.about-game')"))
            none()
            a.key("Escape")
            a.until("!document.querySelector('.about-game')")
            # a game of one's own needs a name that is more than blanks
            a.js("document.querySelector('.page input').focus()")
            a.key("a", ctrl=True)
            a.type("   ")
            a.key("Enter")
            time.sleep(0.2)
            self.assertFalse(a.js("!!document.querySelector('.about-game')"))
            a.key("a", ctrl=True)
            a.type("Lawn mower league")
            a.key("Enter")
            a.until("!!document.querySelector('.about-game')")
            a.click(".about-game .chip")
            for blank in ("", "   "):
                a.click(".about-game input")
                a.key("a", ctrl=True)
                a.key("Delete")
                a.type(blank)
                self.assertEqual(a.js(self.BUTTON), ["Type a name first", True])
                a.key("Enter")
            self.assertTrue(a.js("!!document.querySelector('.about-game')"))
            none()
            # a name that is in the list is that game
            a.click(".about-game input")
            a.type("IRACING")
            time.sleep(0.3)
            a.click("text=Add this game")
            a.until("document.querySelector('.about-game h2')?.textContent === 'Add iRacing'")
            place(a, "PC")
            self.assertEqual([g["game"] for g in saved(a)["games"]], ["iracing"])
            self.assertEqual(a.errors, [])

    def test_with_the_keyboard_alone(self):
        with App(write(), size=(860, 600)) as a:
            self.ask(a, "forza horizon 5")
            self.assertEqual(a.js("document.activeElement.textContent"), "PC")
            a.key("Tab")
            a.key("Enter")
            self.assertEqual(a.js("[document.activeElement.textContent,document.activeElement.ariaPressed]"), ["PlayStation", "true"])
            self.assertIn("Create button", a.text(".about-game .howto"))
            self.assertNotIn("PrtScn", a.text(".about-game .howto"))
            time.sleep(0.5)
            for _ in range(6):
                if a.js("document.activeElement.textContent") == "Add this game":
                    break
                a.key("Tab")
            a.key("Enter")
            a.until("!document.querySelector('.about-game') && !!document.querySelector('.page:not([inert]) .entries')")
            self.assertEqual([(g["game"], g["platform"]) for g in saved(a)["games"]], [("forza-horizon-5", "PlayStation")])
            self.assertEqual(a.errors, [])

    def test_what_it_says(self):
        with App(write(), size=SIZE) as a:
            # a game whose menu was checked
            self.ask(a, "solar crown")
            a.click(".about-game .chip")
            a.until("!!document.querySelector('.about-game .brings')")
            t = a.text(".about-game .howto")
            for w in ("Open Profile & Stats", "Windows+PrtScn", "F12", "Show on disk", "language of the game to English", "Second places", "Racecraft"):
                self.assertIn(w, t)
            self.assertNotIn("not checked", t)
            a.key("Escape")
            # one nobody has checked says so and pretends nothing
            a.key("a", ctrl=True)
            a.type("need for speed heat")
            a.key("Enter")
            a.until("!!document.querySelector('.about-game .brings')")
            self.assertIn("were not checked", a.text(".about-game .howto"))
            a.key("Escape")
            # result files are named where the game leaves some
            a.key("a", ctrl=True)
            a.type("rfactor 2")
            a.key("Enter")
            a.until("document.querySelector('.about-game .howto')?.innerText.includes('Other ways to get values')")
            place(a, "PC")
            # the same help from the page of the game and before an import, without anything to add
            for way in ("", "text=Import values…"):
                if way:
                    a.click(way)
                    how = "[...document.querySelectorAll('.page:not([inert]) .ways .row')].find(r=>r.textContent.startsWith('How to get the numbers'))"
                    a.until(f"!!{how}")
                    a.js(f"{how}.click()")
                else:
                    a.click("text=How to get the numbers")
                a.until("!!document.querySelector('.about-game .brings')")
                self.assertEqual(a.js("[document.querySelector('.about-game h2').textContent,!!document.querySelector('.about-game .choose'),document.activeElement.textContent]"), ["How to get the numbers: rFactor 2", False, "Close"])
                self.assertIn("Windows+PrtScn", a.text(".about-game .howto"))
                a.key("Escape")
                a.until("!document.querySelector('.about-game')")
            self.assertEqual(a.errors, [])

    def test_it_fits_small_and_large_windows(self):
        with App(write(), size=(860, 600)) as a:
            self.ask(a, "A game with a rather long name of")
            for w, h in ((860, 600), (1366, 688), (1920, 1010), (2560, 1360)):
                a.size(w, h)
                time.sleep(0.2)
                box = a.look(".about-game")
                self.assertTrue(box[0] >= 0 and box[1] >= 0 and box[0] + box[2] <= w and box[1] + box[3] <= h, (w, h, box))
                # the buttons are always there, and no text is wider than its place
                self.assertTrue(a.js("[...document.querySelectorAll('.about-game .buttons button')].every(b=>{const r=b.getBoundingClientRect();return document.elementFromPoint(r.x+r.width/2,r.y+r.height/2)?.closest('button')===b||b.disabled})"))
                self.assertEqual(a.js("[...document.querySelectorAll('.about-game *')].filter(e=>e.scrollWidth>e.clientWidth+1&&e.clientWidth&&getComputedStyle(e).display!=='inline'&&!e.matches('input')).map(e=>e.className+e.textContent.slice(0,30))"), [])
            self.assertEqual(a.errors, [])


if __name__ == "__main__":
    unittest.main()
