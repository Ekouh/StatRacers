"""Games: typing values, reading screenshots and files, services, all games together, and game statistics on the cards."""
import json, time, unittest
from pathlib import Path
import filewindow
from driver import App
from profiles import folder, write
from standin import StandIn

SIZE = (1920, 1000)
PICTURE = Path(__file__).parent.parent / "pictures" / "statistics.png"


def reading(value, unit="", kind="typed", checked=True, date="2026-12-01", name=""):
    return {"value": value, "unit": unit, "source": {"kind": kind, **({"name": name} if name else {})}, "date": date, "checked": checked}


def driver(*games, picks=(), info=False, trading=False):
    """A profile with games beside it. Each game: (id, platform, {entry: reading or a whole entry})."""
    f = write()
    list_ = [{"key": g, "game": g, "platform": p, "entries": [e if "key" in e else {"key": k, "group": "statistic", "now": e} for k, e in ((k, dict(v)) for k, v in entries.items())]} for g, p, entries in games]
    f.with_name(f.stem + ".games.json").write_text(json.dumps({"version": 1, "games": list_, "card": {side: {"on": on, "picks": [{"game": g, "entry": e} for g, e in picks]} for side, on in (("info", info), ("trading", trading))}}), encoding="utf-8")
    return f


def saved(a, game=None):
    """Saves, and returns what stands in the file with the games."""
    a.kept()
    f = Path(a.js("document.querySelector('.state').title"))
    r = json.loads(f.with_name(f.stem + ".games.json").read_text(encoding="utf-8"))
    return r if game is None else {e["key"]: e for e in next(g for g in r["games"] if g["key"] == game)["entries"]}


def add(a, name, platform="PC"):
    a.section("Games")
    a.click("text=Add a game")
    a.type(name)
    # Enter takes the first game that is found
    a.key("Enter")
    place(a, platform)


def place(a, platform):
    """Answers the popup before a game is added: chooses the platform, then adds it."""
    a.until("!!document.querySelector('.about-game')")
    a.click(f".about-game .chip:nth-child({a.js(f"[...document.querySelectorAll('.about-game .choose .chip')].findIndex(c=>c.textContent==={json.dumps(platform)})") + 1})")
    # a click right after the popup has opened is a nervous finger and not a decision
    time.sleep(0.5)
    a.click("text=Add this game")
    a.until("!document.querySelector('.about-game') && !!document.querySelector('.page:not([inert]) .entries')")


def value(a, entry, text):
    a.click(f"[data-entry='{entry}'] input.val")
    a.key("a", ctrl=True)
    a.key("Delete")
    a.type(text)
    a.key("Enter")
    time.sleep(0.25)


def record(a):
    """Puts the cursor into the box for the name of a new personal record."""
    a.js("(()=>{const s=document.querySelector('.adding select');s.value='record';s.dispatchEvent(new Event('change'))})()")
    a.click(".adding [aria-label=Name]")


def line(a, entry):
    return a.text(f"[data-entry='{entry}'] .about small")


def shown(a, entry):
    return a.js(f"document.querySelector('[data-entry=\"{entry}\"] .val').value")


class GameProfiles(unittest.TestCase):
    def test_typed_values_stay_with_their_game(self):
        with App(write(), size=SIZE) as a:
            add(a, "need for speed heat")
            value(a, "rep-level", "50")
            value(a, "distance", "1840.5 mi")
            self.assertEqual((shown(a, "distance"), line(a, "money")), ("1,840.5 mi", "Not entered yet"))
            # what is no number is refused, and the value that was there comes back
            value(a, "rep-level", "lots")
            self.assertEqual(shown(a, "rep-level"), "50")
            a.click("[data-entry='money'] .about")
            a.click("[data-entry='money'] .more button")
            a.until("document.querySelector('[data-entry=money]').classList.contains('is-hidden')")
            a.click("text=Done")
            # a second game knows nothing about the first; a game nobody listed works too
            add(a, "iracing")
            self.assertFalse(a.js("!!document.querySelector('[data-entry=\"rep-level\"]')"))
            a.click("text=Done")
            # nothing was typed for it, so it goes again, unless one wants it
            a.message("Nothing was imported or typed for iRacing")
            a.click("text=Keep it")
            a.until("!!document.querySelector('.games [data-game=iracing]')")
            a.click("text=Add a game")
            a.type("Grandpa's Kart Race")
            a.click("text=Add “Grandpa's Kart Race”A game of your own. You choose what it shows.")
            place(a, "Other")
            record(a)
            a.type("Village green")
            a.key("Tab")
            a.type("1:59.329")
            a.key("Enter")
            a.until("[...document.querySelectorAll('.page .entry')].some(e=>e.innerText.includes('Village green'))")
            # the statistics that many games have are offered for it, too
            self.assertTrue(a.js("!!document.querySelector('[data-entry=wins]')"))
            r = saved(a)
            path = a.js("document.querySelector('.state').title")
            self.assertEqual(a.errors, [])
        heat, iracing, kart = r["games"]
        self.assertEqual([(e["key"], e.get("now", {}).get("value"), e.get("hidden", False)) for e in heat["entries"]], [("rep-level", 50, False), ("distance", 1840.5, False), ("money", None, True)])
        self.assertEqual((iracing.get("entries", []), kart["name"], kart["entries"][0]["now"]["value"]), ([], "Grandpa's Kart Race", 119.329))
        with App(path, size=SIZE) as a:
            a.section("Games")
            a.click("[data-game='nfs-heat']")
            self.assertEqual((shown(a, "rep-level"), a.text("[data-entry='money'] .about small")), ("50", "Hidden"))

    def test_undo_and_starting_anew(self):
        with App(driver(("nfs-heat", "PC", {"wins": reading(12)})), size=SIZE) as a:
            a.section("Games")
            a.click("[data-game='nfs-heat']")
            value(a, "wins", "13")
            self.assertIn("1 other value", line(a, "wins"))
            a.key("z", ctrl=True)
            a.until("document.querySelector('[data-entry=wins] .val').value === '12'")
            a.twice("text=Remove Need for Speed Heat")
            a.message("Removed")
            a.key("z", ctrl=True)
            a.until("!!document.querySelector('[data-game=nfs-heat]')")
            a.until("document.querySelector('.state').innerText === 'Saved'")
            a.key("n", ctrl=True)
            a.until("!document.querySelector('[data-game]')")


class NothingIsLost(unittest.TestCase):
    """What is still being typed counts when the card is saved or closed, and never lands in another driver."""

    def start(self, **more):
        return App(driver(("nfs-heat", "PC", {"wins": reading(12), "races": reading(30), "drift": {"key": "drift", "group": "record", "label": "Drift score", "kind": "number", "now": reading(98500)}}), **more), size=SIZE)

    def into(self, a, entry, text):
        a.click(f"[data-entry='{entry}'] input.val")
        a.key("a", ctrl=True)
        a.type(text)

    def test_saving_and_closing_while_typing(self):
        a = self.start()
        try:
            a.section("Games")
            a.click("[data-game='nfs-heat']")
            self.into(a, "wins", "77")
            self.assertEqual(saved(a, "nfs-heat")["wins"]["now"]["value"], 77)
            # what cannot be understood is said, and nothing is saved in its place
            self.into(a, "wins", "lots")
            a.key("s", ctrl=True)
            a.message("Write it like")
            self.assertEqual((a.js("document.activeElement.value"), a.errors), ("77", []))
            # a line that is filled in, but not added yet
            record(a)
            a.type("Village green")
            a.key("Tab")
            a.type("1:59.329")
            self.assertEqual([e["now"]["value"] for e in saved(a, "nfs-heat").values() if e.get("label") == "Village green"], [119.329])
            self.into(a, "wins", "78")
            f = Path(a.js("document.querySelector('.state').title"))
            filewindow.ask_to_close(a.process.pid)
            a.click("text=Save Profile & Exit")
            a.process.wait(8)
            r = json.loads(f.with_name(f.stem + ".games.json").read_text(encoding="utf-8"))
            self.assertEqual(next(e for e in r["games"][0]["entries"] if e["key"] == "wins")["now"]["value"], 78)
        finally:
            a.close()

    def test_own_entries(self):
        with self.start(picks=(("nfs-heat", "drift"), ("nfs-heat", "wins")), info=True, trading=True) as a:
            a.section("Games")
            a.click("[data-game='nfs-heat']")
            a.click("[data-entry='drift'] .about")
            name = "[data-entry='drift'] .named input"
            a.click(name)
            a.key("a", ctrl=True)
            a.key("Delete")
            # the box stays the same one while its name is typed, and an empty name is no name
            a.key("Tab")
            a.until(f"document.querySelector(\"{name}\").value === 'Drift score'")
            a.click(name)
            a.key("a", ctrl=True)
            a.type("Best drift")
            self.assertEqual(a.js("document.activeElement.value"), "Best drift")
            a.key("Enter")
            self.assertEqual(saved(a, "nfs-heat")["drift"]["label"], "Best drift")
            a.twice("[data-entry=drift] .more .twice")
            a.message("Removed")
            r = saved(a)
            self.assertEqual([[p["entry"] for p in r["card"][s]["picks"]] for s in ("info", "trading")], [["wins"], ["wins"]])
            self.assertEqual(a.errors, [])

    def test_a_review_is_not_left_without_a_question(self):
        to = folder()
        (to / "mine.csv").write_text("Statistic,Value\nWins,41\nPodiums,9\n", encoding="utf-8")
        with self.start() as a:
            def review():
                a.click("text=Import values…")
                a.until("[...document.querySelectorAll('.page .row')].some(r=>r.textContent.startsWith('A table or list'))")
                a.js("[...document.querySelectorAll('.page .row')].find(r=>r.textContent.startsWith('A table or list')).dataset.test='table'")
                a.click("[data-test=table]")
                a.answer(to / "mine.csv")
                a.until("!!document.querySelector('.page .finding')")
            a.section("Games")
            a.click("[data-game='nfs-heat']")
            review()
            # nothing was done here yet, so there is nothing to lose
            a.key("Escape")
            a.until("!document.querySelector('.finding') && !!document.querySelector('.page .ways')")
            a.click("text=Done")
            a.click("[data-game='nfs-heat']")
            review()
            a.click(".finding .tick")
            for leave in (lambda: a.key("Escape"), lambda: a.click("text=Cancel"), lambda: a.key("n", ctrl=True)):
                leave()
                a.until("document.querySelector('dialog[open]')?.innerText.includes('Leave without taking the values over?')")
                a.click("text=Back to the values")
                a.until("!document.querySelector('dialog[open]') && !!document.querySelector('.finding')")
            # a step back would change the game behind the review
            a.js("document.activeElement.blur()")
            a.key("z", ctrl=True)
            a.message("Finish checking")
            self.assertTrue(a.js("!!document.querySelector('.finding')"))
            # another driver: the review belongs to the one from before
            a.key("n", ctrl=True)
            a.click("text=Leave")
            a.message("New card")
            a.until("!document.querySelector('.page') && !document.querySelector('[data-game]')")
            self.assertEqual(a.errors, [])


class Screenshots(unittest.TestCase):
    def read(self, a):
        a.click("text=Import values…")
        a.click(".page .ways button.row")
        a.answer(PICTURE)
        a.until("!!document.querySelector('.page .finding')", 20)

    def find(self, name):
        return f"[...document.querySelectorAll('.finding')].find(f=>f.querySelector('.what').selectedOptions[0]?.textContent==={json.dumps(name)})"

    def test_reading_checking_and_differences(self):
        with App(driver(("gran-turismo-7", "PlayStation", {"races": reading(1200)})), size=SIZE) as a:
            a.section("Games")
            a.click("[data-game='gran-turismo-7']")
            a.click("text=Import values…")
            if a.js("[...document.querySelectorAll('.page .help')].some(h=>h.textContent.startsWith('Windows has no text recognition'))"):
                self.skipTest("this Windows has no text recognition")
            a.click("text=Done")
            a.click("[data-game='gran-turismo-7']")
            self.read(a)
            # the number that is there already is not replaced unasked
            races = self.find("Races")
            self.assertEqual(a.js(f"[{races}.querySelector('.tick').ariaChecked,{races}.querySelector('.val').value]"), ["false", "1,284"])
            # both are there side by side, the new one with its place in the picture
            self.assertIn("1,200", a.js(f"{races}.querySelector('.side.on').innerText"))
            self.assertTrue(a.js(f"!!{races}.querySelector('.side:not(.on) canvas')"))
            a.js(f"{races}.querySelector('.tick').click()")
            podiums = self.find("Podiums")
            if a.js(f"{podiums}.querySelector('.tick').ariaChecked") == "true":
                a.js(f"{podiums}.querySelector('.tick').click()")
            a.js(f"{self.find('Wins')}.querySelector('.val').dataset.test='wins'")
            a.click("[data-test=wins]")
            a.key("a", ctrl=True)
            a.type("98")
            a.key("Enter")
            time.sleep(0.3)
            a.click(".sheet-foot .primary")
            a.message("taken over")
            self.assertEqual((shown(a, "races"), shown(a, "wins"), shown(a, "podiums")), ("1,284", "98", ""))
            self.assertIn("Screenshot", line(a, "wins"))
            got = saved(a, "gran-turismo-7")
            self.assertEqual((got["races"]["now"]["checked"], got["races"]["others"][0]["value"], got["wins"]["now"]["checked"]), (False, 1200, True))
            # the old value can be taken back
            a.click("[data-entry='races'] .about")
            a.click("[data-entry='races'] .side .crop")
            a.until("!!document.querySelector('dialog.whole')")
            a.key("Escape")
            time.sleep(0.3)
            a.click("text=Use this")
            a.until("document.querySelector('[data-entry=races] .val').value === '1,200'")
            self.assertEqual(a.errors, [])


class DataFiles(unittest.TestCase):
    def test_table_and_damaged_file(self):
        to = folder()
        (to / "mine.csv").write_text("Statistic,Value\nWins,41\nDrift score,\"98,500\"\nRaces,-\n", encoding="utf-8")
        (to / "bad.json").write_text('{"wins": ', encoding="utf-8")
        with App(driver(("nfs-heat", "PC", {"wins": reading(12)})), size=SIZE) as a:
            a.section("Games")
            a.click("[data-game='nfs-heat']")
            a.click("text=Import values…")
            table = "[...document.querySelectorAll('.page .row')].find(r=>r.textContent.startsWith('A table or list'))"
            a.until(f"!!{table}")
            a.js(f"{table}.dataset.test='table'")
            a.click("[data-test=table]")
            a.answer(to / "bad.json")
            a.until("!!document.querySelector('.message:not([hidden])')")
            self.assertTrue(a.js("!!document.querySelector('[data-test=table]')"))
            a.click("[data-test=table]")
            a.answer(to / "mine.csv")
            a.until("!!document.querySelector('.page .finding')")
            for t in a.js("[...document.querySelectorAll('.finding .tick')].map((t,i)=>[i,t.ariaChecked,t.disabled])"):
                if t[1] == "false" and not t[2]:
                    a.js(f"document.querySelectorAll('.finding .tick')[{t[0]}].click()")
            a.click(".sheet-foot .primary")
            a.message("taken over")
            got = saved(a, "nfs-heat")
            self.assertEqual((got["wins"]["now"]["value"], got["wins"]["now"]["source"]["kind"], got["wins"]["others"][0]["value"]), (41, "file", 12))
            own = next(e for e in got.values() if e.get("label") == "Drift score")
            self.assertEqual(own["now"]["value"], 98500)
            # no value is not zero
            self.assertNotEqual(got.get("races", {}).get("now", {}).get("value"), 0)
            # the damaged file is the only thing that was refused
            self.assertEqual(len(a.errors), 1)


class Services(unittest.TestCase):
    def link(self, name):
        return f"[data-link='{name}']"

    def key(self, a, name, *texts):
        boxes = f"{self.link(name)} .link-body input"
        for i, t in enumerate(texts):
            a.js(f"document.querySelectorAll({json.dumps(boxes)})[{i}].dataset.test='k{i}'")
            a.click(f"[data-test=k{i}]")
            a.key("a", ctrl=True)
            a.type(t)
        a.click(f"{self.link(name)} .link-body .primary")

    def test_each_on_its_own_and_failures_stay_apart(self):
        with StandIn() as services, App(driver(("nfs-heat", "PC", {}), ("iracing", "PC", {})), size=SIZE) as a:
            self.assertEqual(a.js("[...document.querySelectorAll('.brand [data-service]')].map(l=>l.className)"), ["sight off"] * 3)
            a.click("[data-service=garage61]")
            # one account at a time, and reading with AI apart from them
            a.until("document.querySelectorAll('.link').length === 2")
            self.assertIn("Sony", a.text(".page .known"))
            self.assertEqual(services.heard, [])
            try:
                a.until("document.querySelector('.link').matches('.not-connected')")
                # its switch turns it off again, and back on
                for state in ("disabled", "not-connected"):
                    a.click(f"{self.link('Garage 61')} [role=switch]")
                    a.until(f"document.querySelector('.link').matches('.{state}')")
                self.key(a, "Garage 61", "wrong-key")
                a.message("not accepted")
                self.key(a, "Garage 61", "good-token")
                a.message("Garage 61 is connected")
                a.click("[data-other=steam]")
                a.until("document.querySelector('.page:not([inert]) .link')?.matches('[data-id=steam].not-connected')")
                self.key(a, "Steam", "steamcommunity.com/id/zoe", "good-steam")
                a.message("Steam is connected")
                self.assertIn("Zoë", a.text(self.link("Steam")))
                a.click("text=Done")
                a.section("Games")
                a.click("[data-game='iracing']")
                a.click("text=Import values…")
                a.until("[...document.querySelectorAll('.page .row b')].some(b=>b.textContent==='Get values from Garage 61')")
                g61 = "[...document.querySelectorAll('.page .row')].find(r=>r.textContent.startsWith('Get values from Garage 61'))"
                services.down = True
                a.js(f"{g61}.click()")
                a.until("!!document.querySelector('.message.bad:not([hidden])')", 12)
                self.assertTrue(a.js(f"!!{g61}"))
                services.down = False
                a.js(f"{g61}.click()")
                a.until("!!document.querySelector('.page .finding')", 10)
                a.click(".sheet-foot .primary")
                a.message("taken over")
                self.assertEqual((shown(a, "irating-formula-car"), line(a, "irating-formula-car").split(",")[0]), ("3,127", "Garage 61"))
                got = saved(a, "iracing")
                self.assertEqual(got["irating-formula-car"]["now"]["source"], {"kind": "service", "name": "Garage 61"})
                # no key in any file of the program or the profile
                files = [f for d in (a.home, Path(a.js("document.querySelector('.state').title")).parent) for f in d.rglob("*") if f.is_file() and f.stat().st_size < 5_000_000]
                for f in files:
                    try:
                        self.assertNotIn(b"good-token", f.read_bytes(), f)
                    except PermissionError:
                        pass
            finally:
                a.js("Promise.all(['garage61','steam','ai'].concat('xbox').map(id=>fetch('/api/service-disconnect',{method:'POST',body:JSON.stringify({id})}))).then(()=>1)")

    def test_xbox_brings_time_and_achievements_and_never_wins(self):
        xbox = "Xbox (through OpenXBL)"
        with StandIn() as services, App(driver(("forza-horizon-5", "Xbox", {}), ("nfs-undercover", "Xbox", {}), ("gran-turismo-7", "PlayStation", {})), size=SIZE) as a:
            a.click("[data-service=xbox]")
            get = "[...document.querySelectorAll('.page:not([inert]) .row')].find(r=>r.textContent.startsWith('Get values from Xbox'))"
            try:
                a.until("document.querySelector('.link')?.matches('[data-id=xbox].not-connected')")
                self.assertIn("not Microsoft", a.text(self.link(xbox)))
                self.key(a, xbox, "good-xbox")
                a.message("is connected")
                self.assertIn("Zoë R", a.text(self.link(xbox)))
                a.click("text=Done")
                a.section("Games")
                a.click("[data-game='forza-horizon-5']")
                a.click("text=Import values…")
                a.until(f"!!{get}")
                a.js(f"{get}.click()")
                a.until("!!document.querySelector('.page:not([inert]) .sheet-foot')", 10)
                a.click(".sheet-foot .primary")
                a.message("taken over")
                got = saved(a, "forza-horizon-5")
                self.assertEqual({k: e["now"]["value"] for k, e in got.items()}, {"achievements": 41, "playtime": 73200})
                self.assertEqual(got["playtime"]["now"]["source"], {"kind": "service", "name": xbox})
                a.click("text=Done")
                # nothing about achievements is not 0 achievements
                a.click("[data-game='nfs-undercover']")
                a.click("text=Import values…")
                a.until(f"!!{get}")
                a.js(f"{get}.click()")
                a.until("!!document.querySelector('.page:not([inert]) .sheet-foot')", 10)
                a.click(".sheet-foot .primary")
                a.message("taken over")
                self.assertNotIn("achievements", saved(a, "nfs-undercover"))
                a.click("text=Done")
                a.click("[data-game='gran-turismo-7']")
                a.click("text=Import values…")
                a.until("!!document.querySelector('.page:not([inert]) .ways')")
                self.assertFalse(a.js(f"!!{get}"))
                # the key travels in the header only, and only three addresses are asked
                self.assertEqual({p for p, _, _ in services.heard}, {"/xbox/v2/account", "/xbox/v2/titles", "/xbox/v2/player/stats"})
                self.assertTrue(all("good-xbox" in str(h) and b"good-xbox" not in b for _, h, b in services.heard))
                self.assertEqual(a.errors, [])
            finally:
                a.js("fetch('/api/service-disconnect',{method:'POST',body:JSON.stringify({id:'xbox'})}).then(()=>1)")

    def test_a_picture_is_only_sent_after_a_yes(self):
        with StandIn() as services, App(driver(("gran-turismo-7", "PlayStation", {})), size=SIZE) as a:
            a.click("[data-service=steam]")
            ai = "Reading screenshots with AI"
            try:
                a.click(f"{self.link(ai)} [role=switch]")
                a.until("document.querySelector('.link[data-id=ai]').matches('.not-connected')")
                self.key(a, ai, "ai-good")
                a.message("Reading with AI is connected")
                services.heard.clear()
                a.click("text=Done")
                a.section("Games")
                a.click("[data-game='gran-turismo-7']")
                a.click("text=Import values…")
                a.until("[...document.querySelectorAll('.page .row b')].some(b=>b.textContent==='Read screenshots with AI')")
                for yes in (False, True):
                    a.js("[...document.querySelectorAll('.page .row')].find(r=>r.textContent.startsWith('Read screenshots with AI')).click()")
                    a.answer(PICTURE)
                    a.until("!!document.querySelector('dialog[open]')")
                    self.assertIn("Anthropic", a.text("dialog[open]"))
                    self.assertIn("cent", a.text("dialog[open]"))
                    self.assertEqual(services.heard, [])
                    a.click("text=Send it" if yes else "text=Cancel")
                    time.sleep(0.4)
                a.until("!!document.querySelector('.page .finding')", 10)
                self.assertEqual(len(services.heard), 1)
                self.assertIn("Anthropic (Claude)", a.text(".page:has(.finding) .where"))
                # the unclear one is marked, and not taken over by itself
                self.assertEqual(a.js("[...document.querySelectorAll('.finding')].map(f=>[f.classList.contains('unsure'),f.querySelector('.tick').ariaChecked])"), [[False, "true"], [True, "false"]])
            finally:
                a.js("fetch('/api/service-disconnect',{method:'POST',body:JSON.stringify({id:'ai'})}).then(()=>1)")


class OnTheCards(unittest.TestCase):
    GAMES = (("iracing", "PC", {"wins": reading(41), "races": reading(312), "irating-sports-car": reading(2315)}), ("nfs-heat", "PC", {"wins": reading(118), "races": reading(0), "distance": reading(100, "mi")}))

    def test_choosing_what_the_cards_show(self):
        with App(driver(*self.GAMES), size=SIZE) as a:
            a.section("Games")
            a.click("text=Show on the cards")
            before = a.js("[...document.querySelectorAll('canvas:not(.solid)')].map(c=>c.toDataURL()).join()")
            a.click(".page [role=switch]")
            # with several games their totals come first; then only what the person leaves
            a.until("document.querySelectorAll('.page .picked').length > 2")
            n = a.js("document.querySelectorAll('.page .picked').length")
            self.assertEqual(a.js("new Set([...document.querySelectorAll('.page .picked .words small')].map(e=>e.textContent.split(' · ')[0])).size"), 1)
            self.assertEqual(a.js("document.querySelector('.info [data-part=stat-0]').ariaLabel"), "Races, All games: 312")
            a.until(f"!document.querySelector('.info [data-part=stat-{n - 1}]').hidden && document.querySelector('.info [data-part=stat-{n}]').hidden")
            for left in range(n - 1, 0, -1):
                a.click(".page .picked [aria-label^=Remove]")
                a.until(f"document.querySelectorAll('.page .picked').length === {left}")
            a.click(".page .pickable")
            a.until("document.querySelector('.info [data-part=stat-1]').ariaLabel.includes(',') && document.querySelector('.info [data-part=stat-2]').hidden")
            self.assertTrue(before != a.js("[...document.querySelectorAll('canvas:not(.solid)')].map(c=>c.toDataURL()).join()"))
            a.click("text=Done")
            # a click on the lines leads back here, and a key does not change the nine statistics below them
            a.click(".info [data-part=stat-0]")
            a.until("!!document.querySelector('.page')")
            a.click(".page [role=switch]")
            a.until("document.querySelector('.info [data-part=stat-0]').ariaLabel.startsWith('Pace')")
            r = saved(a)
            self.assertEqual((r["card"]["info"]["on"], len(r["card"]["info"]["picks"])), (False, 2))
            self.assertEqual(a.errors, [])

    def test_each_card_has_its_own_choice(self):
        picks = [(g, e) for g, e in (("iracing", "wins"), ("nfs-heat", "wins"), ("nfs-heat", "races"))]
        with App(driver(*self.GAMES, picks=picks, info=True), size=SIZE) as a:
            a.section("Games")
            a.click("text=Show on the cards")
            a.click("text=Trading Card")
            a.until("document.querySelector('.page [role=switch]').ariaChecked === 'false'")
            # the first time the other card's choice is taken over
            a.click(".page [role=switch]")
            a.until("document.querySelectorAll('.page .picked').length === 3")
            a.click(".page .picked [aria-label^=Remove]")
            a.until("document.querySelectorAll('.page .picked').length === 2")
            r = saved(a)["card"]
            self.assertEqual([[p["entry"] for p in r[s]["picks"]] for s in ("info", "trading")], [["wins", "wins", "races"], ["wins", "races"]])
            a.click("text=Same as on the Info Card")
            a.until("document.querySelectorAll('.page .picked').length === 3")
            # a value that is hidden stays in the list and says why it is not on the card
            a.click("text=Done")
            a.click("[data-game='nfs-heat']")
            a.click("[data-entry='races'] .about")
            a.js("[...document.querySelectorAll('[data-entry=races] .more button')].find(b=>b.textContent==='Hide').click()")
            a.click("text=Done")
            a.click("text=Show on the cards")
            a.until("document.querySelectorAll('.page .picked.off').length === 1")
            self.assertIn("Hidden", a.text(".page .picked.off"))
            self.assertEqual(a.errors, [])

    def test_all_games_together(self):
        with App(driver(*self.GAMES), size=SIZE) as a:
            a.section("Games")
            a.click("[data-all]")
            a.until("!!document.querySelector('.sum')")
            page = a.text(".page")
            self.assertRegex(page, r"Wins\s+Added up from 2 games\s+159")
            self.assertRegex(page, r"Races\s+Added up from 2 games\s+312")
            # a rating belongs to its game and is never added up
            self.assertIn("iRating Sports Car", page.split("RATINGS")[-1] if "RATINGS" in page else page.split("Ratings")[-1])
