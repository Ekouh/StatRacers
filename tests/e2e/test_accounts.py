"""Linked accounts: connecting, checking again, refreshing all games in one go, signing out, and the drivers that are remembered.
Everything goes to the stand-in; no test ever uses a real account."""
import json, os, time, unittest
from pathlib import Path
from driver import App
from profiles import folder
from standin import StandIn
from test_games import SIZE, driver, place, reading, saved

XBOX = "Xbox (through OpenXBL)"
ZOE = "https://steamcommunity.com/id/zoe"
OWNED = {"response": {"game_count": 2, "games": [{"appid": 1551360, "playtime_forever": 6000}, {"appid": 1222680, "playtime_forever": 90}]}}
LOOKS = "document.querySelectorAll('.section [data-look]').length"


def ask(a, call, **body):
    return a.js(f"fetch('/api/{call}',{{method:'POST',body:JSON.stringify({json.dumps(body)})}}).then(r=>r.json())")


class Accounts:
    """Starts the program with a stand-in, and always takes the keys out of Windows again."""
    games = (("forza-horizon-5", "PC", {}),)
    how = {}

    def setUp(self):
        self.services = StandIn()
        self.services.__enter__()
        self.addCleanup(self.services.__exit__)
        self.services.say["GetOwnedGames"] = (200, OWNED, {})
        self.file = driver(*self.games)
        self.a = App(self.file, size=SIZE, **self.how)
        self.addCleanup(self.end)
        self.a.section("Games")

    def end(self):
        try:
            for s in ("garage61", "steam", "xbox", "ai"):
                ask(self.a, "service-disconnect", id=s)
        finally:
            self.a.close()

    def open(self, service):
        """The page of an account, by its sign under the StatRacers name."""
        self.a.click(f"[data-service={service}]")
        self.a.until(f"!!document.querySelector('.page:not([inert]) .link[data-id={service}]')")

    def connect(self, service, key, extra=None):
        """The way a person goes: the sign at the top left, then the key on the page."""
        a = self.a
        self.open(service)
        a.until(f"!!document.querySelector('.page:not([inert]) [data-id={service}] input')")
        a.until(f"!!document.activeElement.closest('[data-id={service}]')")
        self.enter(service, key, extra)

    def enter(self, service, key, extra=None):
        a = self.a
        for kind, text in (("text", extra), ("password", key)):
            if text is not None:
                a.click(f".page [data-id={service}] input[type={kind}]")
                a.paste(text)
        a.click(f".page [data-id={service}] .link-body > .primary")

    def signed_in(self, *users):
        """Who is signed in to Steam on this PC."""
        f = self.a.home / "Roaming/StatRacers/steam/config/loginusers.vdf"
        f.parent.mkdir(parents=True, exist_ok=True)
        f.write_text('"users"\n{\n' + "".join(f'\t"{i}"\n\t{{\n\t\t"PersonaName"\t\t"{n}"\n\t}}\n' for i, n in users) + "}\n", encoding="utf-8")

    def done(self):
        self.a.click("text=Done")
        self.a.until("!document.querySelector('.page')")

    def quick(self, *services):
        """Connected without the way through the page, for tests about something else."""
        for s in services:
            self.assertNotIn("error", ask(self.a, "service-connect", id=s, key=f"good-{s}", extra=ZOE if s == "steam" else ""))
        self.open(services[0])
        self.done()

    def state(self, service):
        """What its sign says, and how it looks."""
        return self.a.js(f"document.querySelector('[data-service={service}]').ariaLabel")

    def sign(self, service):
        return self.a.js(f"document.querySelector('[data-service={service}]').className").removeprefix("sight ")

    def games_there(self):
        return self.a.js("[...document.querySelectorAll('.games [data-game]')].map(e=>e.dataset.game)")

    def beside(self, name, *games):
        """Another driver in the same folder."""
        f = driver(*games)
        for x in (f, f.with_name(f.stem + ".games.json")):
            to = self.file.with_name(x.name.replace(f.stem, name.split()[0]))
            to.write_text(x.read_text(encoding="utf-8").replace("Driver Name=Lily Yoshimi", f"Driver Name={name}"), encoding="utf-8")
        return self.file.with_name(name.split()[0] + ".txt")

    def boxes(self):
        return self.a.js("[...document.querySelectorAll('.page input')].map(b=>b.value).join('')")


class Connecting(Accounts, unittest.TestCase):
    def test_from_connect_to_sign_out(self):
        a, services = self.a, self.services
        self.assertEqual((a.js("[...document.querySelectorAll('.brand [data-service]')].map(e=>[e.dataset.service,e.className])"), services.heard), ([[s, "sight off"] for s in ("steam", "garage61", "xbox")], []))
        self.assertEqual((self.state("steam"), a.js("document.querySelector('.whole-library').hidden")), ("Steam: not linked", True))
        self.connect("steam", "wrong-key", ZOE)
        a.message("not accepted")
        self.assertEqual((self.boxes(), a.js("document.querySelector('.page [data-id=steam]').className")), (ZOE, "link not-connected off"))
        self.enter("steam", "good-steam")
        a.message("Steam is connected as Zoë")
        self.assertEqual(self.boxes(), "")
        # there is only one driver, so nobody was asked
        self.assertEqual((self.sign("steam"), self.state("steam"), self.sign("xbox")), ("here", "Steam: connected as Zoë, used for Lily Yoshimi", "off"))
        self.assertTrue(a.js("!!document.querySelector('[data-service=steam] .badge svg')"))
        self.assertIn("Used for\nLily Yoshimi", a.text(".page .used"))
        self.assertFalse(a.js("document.querySelector('.whole-library').hidden"))
        # checked again: fine, offline, refused
        a.click("[aria-label='Refresh connection: Steam']")
        a.message("the key works, connected as Zoë")
        services.down = True
        a.click("[aria-label='Refresh connection: Steam']")
        a.until("document.querySelector('[data-service=steam]').matches('.late')")
        self.assertIn("Offline at the last try", self.state("steam"))
        services.down = False
        services.say["/steam/"] = (401, {"message": "SECRET words"}, {})
        a.click("[aria-label='Refresh connection: Steam']")
        a.message("The key was not accepted")
        self.assertEqual((self.sign("steam"), self.state("steam"), a.text(".page [data-id=steam] .switch small")), ("bad", "Steam: needs a new key", "Needs a new key · Zoë"))
        self.assertNotIn("SECRET", a.js("document.body.innerText"))
        # a new key in the same place, and nothing else has to be entered again
        del services.say["/steam/"]
        services.heard.clear()
        a.click("text=Enter a new key")
        a.until("document.activeElement.matches('[data-id=steam] input[type=password]')")
        self.enter("steam", "newer-steam")
        a.message("Steam is connected as Zoë")
        self.assertFalse([p for p, _, _ in services.heard if "ResolveVanityURL" in p])
        # signing out needs two clicks and says what stays
        a.twice("[aria-label='Sign out of Steam']")
        a.message("Values you imported stay")
        self.assertEqual((self.sign("steam"), self.state("steam")), ("off", "Steam: not linked"))
        # the refused key is the only thing the browser has to complain about
        self.assertEqual([e for e in a.errors if "service-connect" not in e], [])

    def test_accounts_of_2_2_0_are_still_there(self):
        a = self.a
        self.quick("steam", "xbox")
        file = a.home / "Roaming/StatRacers/connections.json"
        before = json.loads(file.read_text(encoding="utf-8"))
        known = {"on", "name", "id", "trouble", "refused", "provider", "model", "address"}
        # word for word what 2.2.0 wrote
        file.write_text(json.dumps({s: {k: v for k, v in link.items() if k in known} for s, link in before.items() if s in ("garage61", "steam", "xbox", "ai")}, indent=2), encoding="utf-8")
        # and this Steam account is the one that is signed in on this PC
        self.signed_in(("76561190000000001", "Zoë"))
        a.js("location.reload()")
        time.sleep(.5)
        a.until("!!document.querySelector('[data-ready]')")
        # nobody had to say for whom: there is only this driver
        for s in ("steam", "xbox"):
            self.assertEqual((self.sign(s), self.state(s)), ("here", f"{s.title()}: connected as {before[s]['name']}, used for Lily Yoshimi"))
        self.assertEqual(self.sign("garage61"), "off")

    def test_a_check_never_blocks_the_window(self):
        a = self.a
        self.quick("steam")
        self.open("steam")
        self.services.slow = 1.5
        a.click("[aria-label='Refresh connection: Steam']")
        a.until("document.querySelector('[data-service=steam]').ariaBusy === 'true'")
        self.done()
        a.fill("Name", "Zoe Field")
        self.assertEqual(a.js("[document.querySelector('.driver-name').textContent, document.querySelector('[data-service=steam]').ariaBusy]"), ["Zoe Field", "true"])
        a.message("the key works")

    def test_a_key_is_only_at_windows(self):
        a = self.a
        self.connect("xbox", "good-hidden-key")
        a.message("is connected as Zoë R")
        a.click("[data-id=xbox] [aria-label^='Use another key']")
        self.enter("xbox", "wrong-hidden-key")
        a.message("not accepted")
        self.assertIn("Connected as Zoë R", a.text(".page [data-id=xbox]"))
        self.assertEqual(self.boxes(), "")
        self.done()
        a.kept()
        self.assertNotIn("hidden-key", a.js("document.documentElement.outerHTML+JSON.stringify([localStorage,sessionStorage])+location"))
        self.assertNotIn("hidden-key", json.dumps(ask(a, "services")))
        self.assertTrue(all("hidden-key" not in p and b"hidden-key" not in b for p, _, b in self.services.heard))
        for f in (f for d in (a.home, Path(a.js("document.querySelector('.state').title")).parent) for f in d.rglob("*") if f.is_file() and f.stat().st_size < 5_000_000):
            try:
                self.assertNotIn(b"hidden-key", f.read_bytes(), f)
            except PermissionError:
                pass


class Refreshing(Accounts, unittest.TestCase):
    steam = {"kind": "service", "name": "Steam"}
    games = (("forza-horizon-5", "PC", {"playtime": {**reading(300000, "s"), "source": steam}}), ("nfs-heat", "PC", {"playtime": reading(7200, "s")}), ("iracing", "PC", {}), ("gran-turismo-7", "PlayStation", {}))

    def setUp(self):
        super().setUp()
        # Steam says nothing about the achievements of a game that is not owned
        self.services.say["appid=266410"] = (400, {}, {})

    def refresh(self):
        self.open("steam")
        self.a.click("[aria-label='Refresh data: Steam']")
        self.done()

    def values(self, game):
        return {k: e["now"]["value"] for k, e in saved(self.a, game).items()}

    def test_all_games_in_one_step(self):
        a, services = self.a, self.services
        self.quick("garage61", "steam")
        # one service fails, and the other one goes on; one game is not owned, and one value was typed
        services.say["/garage61/"] = (503, {}, {})
        self.open("steam")
        a.click("text=Refresh data from all accounts")
        a.message("2 games updated, 1 needs a look")
        self.assertIn("2 games updated", a.text(".page .outcome"))
        self.done()
        said = a.text(".section .outcome")
        for part in ("1 without an answer", "Garage 61: The service has a problem", "iRacing", "1 value from Steam to compare"):
            self.assertIn(part, said)
        self.assertEqual(self.values("forza-horizon-5"), {"playtime": 360000, "achievements": 2})
        self.assertEqual(self.values("nfs-heat"), {"playtime": 7200, "achievements": 2})
        # the rest is decided in the review that every import has
        a.click("[data-look='nfs-heat']")
        a.until("!!document.querySelector('.page:not([inert]) .finding')")
        self.assertEqual(a.js("document.querySelectorAll('.page .finding').length"), 1)
        a.click(".page .finding .tick")
        a.click(".sheet-foot .primary")
        a.message("1 value taken over")
        self.done()
        self.assertEqual(a.js(LOOKS), 0)
        self.assertEqual(self.values("nfs-heat")["playtime"], 5400)
        # two steps: the review, and everything before it
        a.key("z", ctrl=True)
        a.key("z", ctrl=True)
        a.until("document.querySelector('.bar [aria-label=Undo]').disabled")
        self.assertEqual((self.values("forza-horizon-5"), self.values("nfs-heat")), ({"playtime": 300000}, {"playtime": 7200}))
        self.assertTrue(a.js("document.querySelector('.section .outcome').hidden"), "the summary of something undone is not true any more")
        self.assertEqual(a.errors, [])

    def test_stopping_changes_nothing(self):
        a, services = self.a, self.services
        self.quick("steam")
        services.slow = 0.6
        self.refresh()
        a.until("document.querySelector('.section .run b')?.textContent.includes('of 3')")
        a.click(".section .run .button")
        a.message("Nothing was changed")
        services.slow = 0
        time.sleep(1)
        self.assertEqual(a.js("[document.querySelector('.bar [aria-label=Undo]').disabled, !!document.querySelector('.section .outcome:not([hidden])')]"), [True, False])
        # another driver in the middle of it: nothing of this belongs to them
        services.slow = 0.6
        self.refresh()
        a.until("document.querySelector('.section .run b')?.textContent.includes('of 3')")
        a.key("n", ctrl=True)
        a.until("document.querySelector('.driver-name').textContent === 'New driver'")
        time.sleep(1.5)
        self.assertEqual(a.js("[document.querySelector('.bar [aria-label=Undo]').disabled, !!document.querySelector('.section .outcome:not([hidden])'), document.querySelectorAll('[data-game]').length]"), [True, False, 0])

    def test_a_service_that_asks_to_wait_is_given_the_time(self):
        a, services = self.a, self.services
        self.quick("steam")
        asked = []

        def busy():
            asked.append(time.time())
            return (429, {}, {"Retry-After": "2"}) if len(asked) == 1 else (200, OWNED, {})
        services.say["GetOwnedGames"] = busy
        self.refresh()
        a.until("document.querySelector('.section .run span span')?.textContent.includes('asks to wait')")
        a.message("2 games updated, 1 needs a look, 1 not found", 12)
        self.assertGreaterEqual(asked[1] - asked[0], 2)
        # too long to sit it out: said, and the service is left alone for the other games
        asked.clear()
        services.say["GetOwnedGames"] = lambda: asked.append(1) or (429, {}, {"Retry-After": "3000"})
        self.refresh()
        a.message("3 without an answer")
        self.assertEqual(len(asked), 1)
        self.assertIn("50 minutes", a.text(".section .outcome"))

    def test_signing_out_keeps_the_values_and_removing_games_keeps_the_account(self):
        a = self.a
        self.quick("steam")
        self.refresh()
        a.message("games updated")
        self.open("steam")
        a.twice("[aria-label='Sign out of Steam']")
        a.message("Values you imported stay")
        self.done()
        self.assertEqual(self.values("forza-horizon-5")["playtime"], 360000)
        self.quick("steam")
        a.section("Games")
        a.twice("[aria-label='Remove Forza Horizon 5']")
        a.message("Removed")
        self.assertIn("connected as Zoë", self.state("steam"))


class Whose(Accounts, unittest.TestCase):
    """An account belongs to one driver, and nothing from it ever goes to another one."""
    games = (("nfs-heat", "PC", {}),)

    def dialog(self):
        self.a.until("!!document.querySelector('dialog.question[open]')")
        return self.a.text("dialog.question")

    def open_file(self, f, name):
        a = self.a
        a.click("text=Open")
        a.answer(f)
        a.until(f"document.querySelector('.driver-name').textContent === {json.dumps(name)}")
        a.until("!document.querySelector('.sight[aria-busy=true]')")

    def test_with_two_drivers_the_person_says_it_once(self):
        a, services = self.a, self.services
        max_ = self.beside("Max Example", ("forza-horizon-5", "PC", {}))
        self.connect("steam", "good-steam", ZOE)
        self.assertIn("Which driver is Steam for?", self.dialog())
        self.assertEqual(a.js("[...document.querySelectorAll('.choices b')].map(b=>b.textContent)"), ["Lily Yoshimi", "Max Example"])
        a.click(".choices .row:nth-child(2)")
        a.message("Steam is connected as Zoë. Steam is used for Max Example.")
        self.assertTrue(a.js("[...document.querySelectorAll('.message .button')].some(b=>b.textContent==='Open this driver')"))
        # connected, and visibly not for the driver on screen
        self.assertEqual((self.sign("steam"), self.state("steam"), a.js("!!document.querySelector('[data-service=steam] .badge svg')")), ("away", "Steam: connected as Zoë, used for Max Example", False))
        self.done()
        before = a.js("JSON.stringify([...document.querySelectorAll('.games [data-game] .words')].map(e=>e.textContent))")
        services.heard.clear()
        # importing for Lily asks first, and Cancel changes nothing
        a.click("text=Import all racing games")
        self.assertIn("Steam is used for Max Example", self.dialog())
        a.click("text=Cancel")
        time.sleep(.3)
        self.assertEqual((services.heard, a.js("JSON.stringify([...document.querySelectorAll('.games [data-game] .words')].map(e=>e.textContent))"), a.text(".state")), ([], before, "Saved"))
        # the other driver has it without another word
        a.click("text=Import all racing games")
        self.dialog()
        a.click("dialog .buttons .button:nth-child(2)")
        a.until("document.querySelector('.driver-name').textContent === 'Max Example'")
        a.until("document.querySelector('[data-service=steam]').matches('.here')")
        a.section("Games")
        a.click("text=Import all racing games")
        a.message("1 game added, 1 game updated", 12)
        a.kept()
        self.assertEqual({g["key"] for g in json.loads(max_.with_name("Max.games.json").read_text(encoding="utf-8"))["games"]}, {"forza-horizon-5", "nfs-heat"})
        self.assertEqual([len(g.get("entries", [])) for g in json.loads(self.file.with_name(self.file.stem + ".games.json").read_text(encoding="utf-8"))["games"]], [0], "nothing of it went to Lily")
        # changed later without connecting again
        services.heard.clear()
        self.open_file(self.file, "Lily Yoshimi")
        a.until("document.querySelector('[data-service=steam]').matches('.away')")
        self.open("steam")
        a.click("[aria-label='Change the driver for Steam']")
        self.dialog()
        a.click(".choices .row:nth-child(1)")
        a.until("document.querySelector('[data-service=steam]').matches('.here')")
        self.assertEqual((services.heard, self.state("steam")), ([], "Steam: connected as Zoë, used for Lily Yoshimi"))
        self.assertEqual(a.errors, [])

    def test_whoever_closes_the_question_means_the_driver_on_screen(self):
        a = self.a
        self.beside("Max Example")
        self.connect("xbox", "good-xbox")
        self.dialog()
        a.key("Escape")
        a.message("Xbox is connected as Zoë R")
        self.assertEqual((self.sign("xbox"), self.state("xbox")), ("here", "Xbox: connected as Zoë R, used for Lily Yoshimi"))
        # and it is not asked again, not even after a new start
        a.js("location.reload()")
        time.sleep(.5)
        a.until("!!document.querySelector('[data-ready]')")
        self.assertEqual((self.sign("xbox"), a.js("!!document.querySelector('dialog')")), ("here", False))

    def test_another_driver_during_an_import_gets_nothing(self):
        a, services = self.a, self.services
        max_ = self.beside("Max Example")
        self.quick("steam")
        ask(a, "service-use", ids=["steam"], profile=str(self.file))
        self.open("steam")
        self.done()
        self.assertEqual(self.sign("steam"), "here")
        services.slow = .5
        a.click("text=Import all racing games")
        a.until("!!document.querySelector('.section .run b')")
        self.open_file(max_, "Max Example")
        services.slow = 0
        time.sleep(1.5)
        a.section("Games")
        self.assertEqual((self.games_there(), a.text(".state"), a.js("document.querySelector('.section .outcome').hidden"), self.sign("steam")), ([], "Saved", True, "away"))


class ImportAll(Accounts, unittest.TestCase):
    """Everything an account has, in one go, and as often as one likes."""
    games = (("gran-turismo-7", "PlayStation", {"races": reading(50)}), ("nfs-heat", "PC", {"playtime": reading(7200, "s")}))

    def setUp(self):
        super().setUp()
        self.services.say["GetOwnedGames"] = (200, {"response": {"game_count": 5, "games": [{"appid": 1551360, "playtime_forever": 6000}, {"appid": 1222680, "playtime_forever": 90}, {"appid": 266410, "playtime_forever": 0}, {"appid": 570, "playtime_forever": 90}, {"appid": 730, "playtime_forever": 90}]}}, {})

        # nothing is known about the time on Xbox, and about one game there nothing at all
        self.services.say["/player/stats"] = (200, {"content": {"statlistscollection": []}, "code": 200}, {})

    def go(self, said):
        self.a.click("text=Import all racing games")
        self.a.message(said, 15)

    def test_it_brings_what_there_is_and_nothing_twice(self):
        a, services = self.a, self.services
        self.quick("steam", "xbox", "garage61")
        services.heard.clear()
        self.go("2 games added")
        self.assertEqual(sorted(self.games_there()), ["forza-horizon-5", "gran-turismo-7", "iracing", "nfs-heat"])
        said = a.text(".section .outcome")
        for part in ("Added: ", "Forza Horizon 5", "iRacing", "1 value from Steam to compare", "No data, so not added: Need for Speed Undercover", "2 other games at Steam"):
            self.assertIn(part, said)
        # each list of games is asked for once, however many games there are
        for path in ("GetOwnedGames", "/titles"):
            self.assertEqual(len([p for p, _, _ in services.heard if path in p]), 1, path)
        first = saved(a)
        there = {g["key"]: {e["key"]: e["now"]["value"] for e in g["entries"]} for g in first["games"]}
        self.assertEqual((there["gran-turismo-7"], there["nfs-heat"]), ({"races": 50}, {"playtime": 7200, "achievements": 2}), "what the person typed stays")
        self.assertEqual(there["forza-horizon-5"]["playtime"], 360000)
        # the same once more
        self.go("No new game")
        again = saved(a)
        self.assertEqual([[g["key"], [(e["key"], e["now"]["value"], len(e.get("others", []))) for e in g["entries"]]] for g in again["games"]], [[g["key"], [(e["key"], e["now"]["value"], len(e.get("others", []))) for e in g["entries"]]] for g in first["games"]])
        # a game that was bought since
        services.say["GetOwnedGames"] = (200, {"response": {"game_count": 2, "games": [{"appid": 1551360, "playtime_forever": 6060}, {"appid": 1222680, "playtime_forever": 90}, {"appid": 1293830, "playtime_forever": 30}]}}, {})
        self.go("1 game added, 1 game updated")
        self.assertIn("forza-horizon-4", self.games_there())
        # and all of it is one step
        a.key("z", ctrl=True)
        a.until("!document.querySelector('.games [data-game=forza-horizon-4]')")
        self.assertEqual(a.errors, [])

    def test_one_account_that_fails_does_not_stop_the_others(self):
        a, services = self.a, self.services
        self.quick("steam", "xbox")
        services.say["/steam/"] = (503, {}, {})
        self.go("1 game added")
        self.assertIn("Steam: The service has a problem", a.text(".section .outcome"))
        a.until("document.querySelector('[data-service=steam]').matches('.late')")
        services.say["/steam/"] = (401, {}, {})
        self.go("No new game")
        self.assertIn("Steam: The key was not accepted", a.text(".section .outcome"))
        a.until("document.querySelector('[data-service=steam]').matches('.bad')")
        a.click("[aria-label='Enter a new key: Steam']")
        a.until("document.activeElement.matches('.page [data-id=steam] input[type=password]')")
        self.done()
        # hidden games are no empty account
        del services.say["/steam/"]
        self.quick("steam")
        services.say["GetOwnedGames"] = (200, {"response": {}}, {})
        self.go("No new game")
        self.assertIn("set Game details to public", a.text(".section .outcome"))

    def test_stopping_leaves_everything_as_it_was(self):
        a = self.a
        self.quick("steam")
        self.services.slow = .5
        a.click("text=Import all racing games")
        a.until("document.querySelector('.section .run b')?.textContent.startsWith('Importing from Steam, 2 of')", 10)
        self.assertEqual(a.js("[document.querySelector('.whole-library').disabled, document.querySelector('[data-service=steam]').ariaBusy]"), [True, "true"])
        a.click(".section .run .button")
        a.message("Nothing was changed")
        time.sleep(1)
        self.assertEqual((sorted(self.games_there()), a.text(".state")), (["gran-turismo-7", "nfs-heat"], "Saved"))


class FirstGame(Accounts, unittest.TestCase):
    """Before the first game, linking an account is offered: once, and without standing in the way."""
    games = ()
    how = {"tutorial": True}

    def setUp(self):
        super().setUp()
        # the tutorial of a new version comes first
        self.a.until("!!document.querySelector('.guide')")
        self.a.key("Escape")
        self.a.until("!document.querySelector('dialog')")

    def test_going_on_without_an_account(self):
        a = self.a
        a.click("text=Add a game")
        a.until("!!document.querySelector('dialog.question[open]')")
        words = a.text("dialog.question")
        for part in ("Link an account first?", "Steam", "Garage 61", "Xbox", "never asks for a password"):
            self.assertIn(part, words)
        self.assertEqual(self.services.heard, [])
        a.click("text=Continue without an account")
        a.until("!!document.querySelector('.page:not([inert]) .search')")
        self.done()
        # never again by itself, also not after a new start
        a.click("text=Add a game")
        a.until("!!document.querySelector('.page:not([inert]) .search')")
        self.assertTrue(json.loads(a.settings("program.json"))["offered"])
        self.assertEqual(a.errors, [])

    def test_linking_one_and_importing_at_once(self):
        a = self.a
        a.click("text=Add a game")
        a.until("!!document.querySelector('dialog.question[open]')")
        a.click(".choices .row:nth-child(1)")
        a.until("document.activeElement.matches('.page [data-id=steam] input')")
        self.enter("steam", "good-steam", ZOE)
        a.until("document.querySelector('dialog.question')?.innerText.includes('Steam is connected as Zoë')", 10)
        a.click("dialog .primary")
        a.message("2 games added", 12)
        self.assertEqual(self.sign("steam"), "here")
        self.done()
        self.assertEqual(sorted(self.games_there()), ["forza-horizon-5", "nfs-heat"])

    def test_who_has_an_account_is_not_asked(self):
        a = self.a
        self.quick("steam")
        a.click("text=Add a game")
        a.until("!!document.querySelector('.page:not([inert]) .search')")
        self.assertFalse(a.js("!!document.querySelector('dialog')"))


class Adding(Accounts, unittest.TestCase):
    """A game comes with its values. One that has none does not stay, and a service that fails is not taken for an empty one."""
    games = (("gran-turismo-7", "PlayStation", {}),)

    def pick(self, name, platform="PC"):
        """Chooses a game and its platform, up to where the accounts are asked."""
        a = self.a
        a.click("text=Add a game")
        a.type(name)
        a.key("Enter")
        a.until("!!document.querySelector('.about-game')")
        if a.js("document.querySelectorAll('.about-game .choose .chip').length") > 1:
            a.click(f".about-game .chip:nth-child({a.js(f'[...document.querySelectorAll(`.about-game .choose .chip`)].findIndex(c=>c.textContent===`{platform}`)') + 1})")
        time.sleep(.55)
        a.click("text=Add this game")
        a.until("!document.querySelector('.about-game')")

    def test_a_game_comes_with_its_values(self):
        a = self.a
        self.quick("steam")
        self.pick("forza horizon 5")
        a.message("Added Forza Horizon 5 with 2 values from Steam")
        a.until("!!document.querySelector('.page:not([inert]) .entries')")
        self.done()
        self.assertEqual({k: e["now"]["value"] for k, e in saved(a, "forza-horizon-5").items()}, {"playtime": 360000, "achievements": 2})
        # one step, and it is gone completely
        a.key("z", ctrl=True)
        a.until("!document.querySelector('.games [data-game=forza-horizon-5]')")
        self.assertEqual(self.games_there(), ["gran-turismo-7"], "an empty game from before is none of this business")

    def test_a_game_without_data_is_not_added(self):
        a = self.a
        self.quick("steam")
        self.services.say["Achievements"] = (400, {}, {})
        self.pick("need for speed payback")
        a.message("No importable data was found for Need for Speed Payback at Steam")
        self.assertTrue(a.js("!!document.querySelector('.page:not([inert]) .search')"), "still among the games, for another try")
        self.assertEqual((self.games_there(), a.text(".state")), (["gran-turismo-7"], "Saved"))
        # who wants it all the same gets it, and it stays
        a.click("text=Add it anyway")
        a.until("!!document.querySelector('.page:not([inert]) .entries')")
        self.done()
        time.sleep(.3)
        self.assertEqual(sorted(self.games_there()), ["gran-turismo-7", "nfs-payback"])

    def test_a_service_that_fails_is_not_an_empty_one(self):
        a, services = self.a, self.services
        self.quick("steam")
        services.say["GetOwnedGames"] = (503, {}, {})
        self.pick("forza horizon 5")
        a.until("document.querySelector('dialog.asking')?.innerText.includes('has a problem of its own')")
        self.assertIn("Nothing was added", a.text("dialog.asking"))
        # refused: then a new key is the way
        services.say["GetOwnedGames"] = (401, {}, {})
        a.click("text=Try again")
        a.until("document.querySelector('dialog.asking')?.innerText.includes('not accepted')")
        self.assertTrue(a.js("[...document.querySelectorAll('dialog .button')].some(b=>b.textContent==='Enter a new key')"))
        a.click("text=Cancel")
        a.until("!document.querySelector('dialog')")
        self.assertEqual((self.games_there(), a.text(".state")), (["gran-turismo-7"], "Saved"))
        self.done()
        # it works again
        services.say["GetOwnedGames"] = (200, OWNED, {})
        self.quick("steam")
        services.say["GetOwnedGames"] = (503, {}, {})
        self.pick("forza horizon 5")
        a.until("document.querySelector('dialog.asking')?.innerText.includes('has a problem of its own')")
        services.say["GetOwnedGames"] = (200, OWNED, {})
        a.click("text=Try again")
        a.message("Added Forza Horizon 5")

    def test_nobody_has_to_wait(self):
        a, services = self.a, self.services
        self.quick("steam")
        services.slow = 3
        self.pick("forza horizon 5")
        a.until("!!document.querySelector('dialog.asking .run')")
        a.click("text=Add it without waiting")
        a.until("!!document.querySelector('.page:not([inert]) .entries')", 2)
        self.done()
        time.sleep(3)
        self.assertEqual((sorted(self.games_there()), saved(a, "forza-horizon-5")), (["forza-horizon-5", "gran-turismo-7"], {}))

    def test_an_empty_game_goes_when_it_is_left(self):
        a = self.a
        # no account knows PlayStation, so it is for typing
        self.pick("gran turismo sport", "PlayStation")
        a.message("Now import or type the first value")
        a.until("!!document.querySelector('.page:not([inert]) .entries')")
        # the pages of the game itself are no reason
        a.click("text=Import values…")
        a.until("!!document.querySelector('.page:not([inert]) .ways')")
        a.click(".page:not([inert]) .button.back")
        a.until("!!document.querySelector('.page:not([inert]) .entries')")
        self.assertIn("gran-turismo-sport", self.games_there())
        self.done()
        a.message("Nothing was imported or typed for Gran Turismo Sport")
        self.assertEqual((self.games_there(), a.text(".state")), (["gran-turismo-7"], "Saved"))
        a.click("text=Keep it")
        a.until("!!document.querySelector('.games [data-game=gran-turismo-sport]')")
        # with a value it stays from the start, also when the value is only just being typed
        self.pick("forza motorsport 7", "Xbox")
        a.until("!!document.querySelector('.page:not([inert]) .entries')")
        a.click(".page .entry input.val")
        a.type("12")
        self.done()
        time.sleep(.4)
        self.assertIn("forza-motorsport-7", self.games_there())
        # and so does a game of one's own: nobody else knows anything about it
        a.click("text=Add a game")
        a.type("Backyard Karts")
        a.click("text=Add “Backyard Karts”A game of your own. You choose what it shows.")
        a.until("!!document.querySelector('.about-game')")
        a.click(".about-game .chip:nth-child(1)")
        time.sleep(.55)
        a.click("text=Add this game")
        a.until("!!document.querySelector('.page:not([inert]) .entries')")
        self.done()
        time.sleep(.4)
        self.assertEqual(len(self.games_there()), 4)
        self.assertEqual(a.errors, [])

    def test_an_account_of_another_driver_is_left_alone(self):
        a = self.a
        other = self.beside("Max Example")
        self.quick("steam")
        ask(a, "service-use", ids=["steam"], profile=str(other))
        self.open("steam")
        self.done()
        self.services.heard.clear()
        self.pick("forza horizon 5")
        a.until("!!document.querySelector('.page:not([inert]) .entries')")
        self.assertEqual(([p for p, _, _ in self.services.heard], a.js("!!document.querySelector('dialog')")), ([], False))


class AskedOnce(Accounts, unittest.TestCase):
    games = (("forza-horizon-5", "PC", {}), ("nfs-heat", "PC", {}), ("rfactor-2", "PC", {}), ("automobilista", "PC", {}))

    def get(self, game, row):
        a = self.a
        a.section("Games")
        a.click(f"[data-game='{game}']")
        a.click("text=Import values…")
        find = f"[...document.querySelectorAll('.page:not([inert]) :is(.row,.way .button)')].find(r=>r.textContent.startsWith({json.dumps(row)}))"
        a.until(f"!!{find}")
        a.js(f"{find}.click()")

    def test_the_account_serves_every_game(self):
        a = self.a
        self.connect("steam", "good-steam", ZOE)
        a.message("Steam is connected")
        self.done()
        for game in ("forza-horizon-5", "nfs-heat"):
            self.get(game, "Get values from SteamConnected as Zoë")
            a.until("!!document.querySelector('.page:not([inert]) .finding')", 10)
            self.assertEqual(a.js("document.querySelectorAll('.page input[type=password]').length"), 0)
            a.click(".sheet-foot .primary")
            a.message("taken over")
            self.done()
        self.assertEqual(len([p for p, _, _ in self.services.heard if "ResolveVanityURL" in p]), 1)

    def test_who_drives_is_asked_once(self):
        a = self.a
        man = lambda n, place: f"<Driver><Name>{n}</Name><isPlayer>1</isPlayer><Position>{place}</Position><Laps>5</Laps><FinishStatus>Finished Normally</FinishStatus></Driver>"
        places = []
        for names in (("Zoe Field", "Max Example"), ("Max Example", "Zoe Field", "Ann Other"), ("Ann Other", "Ben Nobody")):
            f = folder()
            (f / "race.xml").write_text(f"<rFactorXML><RaceResults><TrackCourse>Monza</TrackCourse><Race><DateTime>1456941184</DateTime>{''.join(man(n, i + 1) for i, n in enumerate(names))}</Race></RaceResults></rFactorXML>", encoding="utf-8")
            places.append(str(f))
        # the folder window is answered here, because it cannot be filled in like the others
        a.js("(()=>{const real=window.fetch;window.fetch=(u,o)=>u==='/api/pick-folder'?Promise.resolve(new Response(JSON.stringify({path:window.place}))):real(u,o)})()")

        def look(game, place):
            a.js(f"window.place={json.dumps(place)}")
            self.get(game, "Choose a folder…")
        names = "[...document.querySelectorAll('.page:not([inert]) .pick b')].map(b=>b.textContent)"
        look("rfactor-2", places[0])
        a.until(f"{names}.length === 2")
        a.js("[...document.querySelectorAll('.page .pick .row')].find(r=>r.textContent.includes('Zoe')).click()")
        a.click("text=Continue")
        a.until("!!document.querySelector('.page:not([inert]) .finding')")
        a.click(".sheet-foot .primary")
        a.message("taken over")
        self.done()
        # another game with the same kind of files: known by itself, and it can be changed
        look("automobilista", places[1])
        a.until("!!document.querySelector('.page:not([inert]) .me')")
        self.assertIn("Read as Zoe Field", a.text(".page:not([inert]) .me"))
        a.click("text=Not me")
        a.until(f"{names}.length === 3")
        a.js("[...document.querySelectorAll('.page .pick .row')].find(r=>r.textContent.includes('Ann')).click()")
        a.click("text=Continue")
        a.until("!!document.querySelector('.page:not([inert]) .finding')")
        a.click("text=Cancel")
        a.until("!document.querySelector('.page')")
        look("rfactor-2", places[2])
        a.until("document.querySelector('.page:not([inert]) .me')?.textContent.includes('Ann Other')")
        a.click("text=Cancel")
        a.until("!document.querySelector('.page')")
        # on this PC, not in the profile; and it can be forgotten
        self.assertIn("Ann Other", a.settings("drivers.json"))
        a.kept()
        for f in Path(a.js("document.querySelector('.state').title")).parent.iterdir():
            self.assertNotIn("Ann Other", f.read_text(encoding="utf-8", errors="replace"), f)
        self.open("steam")
        a.until("!!document.querySelector('.page [data-reader]')")
        self.assertIn("Ann Other", a.text(".page [data-reader]"))
        a.twice(".page [data-reader] .button")
        a.message("Forgotten")
        self.assertFalse(a.js("!!document.querySelector('.page [data-reader]')"))
        self.assertNotIn("Ann Other", a.settings("drivers.json"))
        self.assertEqual(a.errors, [])


class WithClaude(Accounts, unittest.TestCase):
    def test_how_to_get_a_key_and_what_an_empty_account_means(self):
        a = self.a
        a.click("[data-game='forza-horizon-5']")
        a.click("text=Import values…")
        a.click("text=Read screenshots with AISwitched off. Optional, for unusual lettering.")
        # only looking at it switches nothing on
        a.until("!!document.activeElement.closest('.page [data-id=ai]')")
        self.assertEqual((ask(a, "services")["ai"]["state"], self.services.heard), ("disabled", []))
        a.click(".page [data-id=ai] [role=switch]")
        a.until("!!document.querySelector('.page [data-id=ai] ol')")
        words = a.text(".page [data-id=ai]")
        for part in ("subscription cannot sign in", "Linked account: your own name", "one workspace, not Organization", "only this once", "Max, Ultra and Team", "Free, Pro and Enterprise", "only says that the key works"):
            self.assertIn(part, words)
        self.assertNotIn("$", words)
        self.assertEqual(a.js("[...document.querySelectorAll('.page [data-id=ai] .button')].filter(b=>b.title.startsWith('platform.')).map(b=>b.title)"), ["platform.claude.com/keys/api-keys", "platform.claude.com/spending/billing"])
        a.click(".page [data-id=ai] input[type=password]")
        a.paste("good-ai")
        a.key("Enter")
        a.message("Reading with AI is connected")
        self.assertEqual((self.boxes(), a.js("!!document.querySelector('.page [data-id=ai] ol')")), ("", False))
        self.services.say["/messages"] = (400, {"error": {"message": "Your credit balance is too low to access the Anthropic API. SECRET"}}, {})
        said = ask(a, "from-picture", game="forza-horizon-5", path=str(Path(__file__).parent.parent / "pictures" / "statistics.png"), send=True)["error"]
        self.assertIn("no credit", said)
        self.assertNotIn("SECRET", said)
        a.click("[aria-label='Refresh connection: AI']")
        a.message("the key works")
        a.twice("[aria-label='Delete the key for reading with AI']")
        a.message("was deleted")


class LooksRight(Accounts, unittest.TestCase):
    games = Refreshing.games

    def test_nothing_is_cut_off_at_any_size(self):
        a = self.a
        self.quick("garage61", "steam", "xbox")
        self.services.say["/garage61/"] = (401, {}, {})
        a.click("text=Import all racing games")
        a.until("!!document.querySelector('.section .came')", 15)
        wide = "[...document.querySelectorAll('%s')].filter(e=>e.checkVisibility()&&(e.scrollWidth>e.clientWidth+1&&!['inline','none'].includes(getComputedStyle(e).display)||e.getBoundingClientRect().right>document.querySelector('%s').getBoundingClientRect().right+1)).map(e=>e.className+' '+e.innerText)"
        for page in (False, True):
            if page:
                a.size(*SIZE)
                self.open("garage61")
            for w, h in ((2560, 1360), (1920, 1010), (1366, 688), (860, 600)):
                a.size(w, h)
                time.sleep(0.3)
                with self.subTest(page=page, w=w):
                    self.assertEqual(a.js(wide % ((".page .sheet *", ".page") if page else (".outcome *", ".section:has(.outcome)"))), [])
                    # name, signs, driver and buttons of the header never lie on each other, and stay inside it
                    self.assertEqual(a.js("(()=>{const h=document.querySelector('.bar').getBoundingClientRect(),p=[...document.querySelectorAll('.brand b, .sight, .crumb > *, .tools .button')].filter(e=>e.checkVisibility()).map(e=>e.getBoundingClientRect());return [p.filter((x,i)=>p.some((y,j)=>i<j&&x.left<y.right-1&&y.left<x.right-1&&x.top<y.bottom-1&&y.top<x.bottom-1)).length,p.filter(x=>x.top<h.top||x.bottom>h.bottom+.5).length,p.length>9]})()"), [0, 0, True])

    def test_the_keyboard_is_enough(self):
        a = self.a
        self.quick("steam")
        a.js("document.querySelector('[data-service=steam]').focus()")
        a.key("Enter")
        a.until("!!document.querySelector('.page:not([inert]) [aria-label=\"Refresh connection: Steam\"]')")
        a.js("document.querySelector(\"[aria-label='Refresh connection: Steam']\").focus()")
        a.key("Enter")
        a.message("the key works")
        self.assertEqual(a.js("document.activeElement.ariaLabel"), "Refresh connection: Steam")
        a.js("document.querySelector('[data-other=garage61]').focus()")
        a.key("Enter")
        a.until("document.activeElement.matches('[data-id=garage61] input')")
        a.type("good-garage")
        a.key("Enter")
        a.message("Garage 61 is connected as Zoë R")
        a.key("Escape")
        a.until("!document.querySelector('.page')")
        self.assertEqual(a.js("document.activeElement.dataset.service ?? document.activeElement.tagName"), "steam")


class Stranger(Accounts, unittest.TestCase):
    """On Steam a typed name can be someone else's. It happened to the owner: nothing could be imported, and nothing said why."""
    MINE, THEIRS = "76561190000000002", "76561190000000001"

    def setUp(self):
        super().setUp()
        s = self.services.say
        s[f"steamids={self.MINE}"] = (200, {"response": {"players": [{"personaname": "Zoë"}]}}, {})
        s[f"steamids={self.THEIRS}"] = (200, {"response": {"players": [{"personaname": "zoë"}]}}, {})
        s[f"steamid={self.THEIRS}"] = (200, {"response": {}}, {})

    def asked(self):
        self.a.until("!!document.querySelector('dialog.question[open]')")
        return self.a.text("dialog.question")

    def names(self):
        return self.a.js("[...document.querySelectorAll('.page:not([inert]) [aria-label=\"Steam account\"] .row')].map(r=>[r.querySelector('b').textContent,r.ariaChecked])")

    def number(self):
        return next(s for s in ask(self.a, "services")["services"] if s["id"] == "steam")["number"]

    def test_a_wrong_account_is_put_right_with_one_click(self):
        a, services = self.a, self.services
        ask(a, "service-connect", id="steam", key="good-steam", extra="zoe")
        self.signed_in((self.MINE, "Zoë"))
        # as after an update: the account was linked before anybody asked, and the last import said it was hidden
        ask(a, "library", service="steam", racer={"games": []}, run=1)
        a.js("location.reload()")
        time.sleep(.5)
        a.until("!!document.querySelector('[data-ready]')")
        a.section("Games")
        a.until("document.querySelector('[data-service=steam]').matches('.bad')")
        self.assertEqual(self.state("steam"), "Steam: connected as zoë. Check whether this is your account")
        services.heard.clear()
        a.click("text=Import all racing games")
        said = self.asked()
        for part in ("Is “zoë” your Steam account?", "Zoë is signed in to Steam on this PC", "Your key stays", self.THEIRS):
            self.assertIn(part, said)
        self.assertNotIn("already got", said)
        # not now: nothing is asked and nothing changes
        a.key("Escape")
        a.until("!document.querySelector('dialog')")
        time.sleep(.3)
        self.assertEqual((services.heard, self.number()), ([], self.THEIRS))
        # one click, and the import that was wanted goes on
        a.click("text=Import all racing games")
        self.asked()
        a.click(".choices .row:nth-child(1)")
        a.message("game", 15)
        self.assertEqual((self.number(), self.sign("steam"), self.state("steam")), (self.MINE, "here", "Steam: connected as Zoë, used for Lily Yoshimi"))
        self.assertIn("nfs-heat", self.games_there())
        self.assertFalse([p for p, _, _ in services.heard if self.THEIRS in p])
        self.assertEqual(a.errors, [])

    def test_the_owners_case(self):
        """Steam linked to a stranger, Xbox linked and for nobody yet, and more than one driver: two questions, then everything comes."""
        a, services = self.a, self.services
        self.beside("Max Example")
        ask(a, "service-connect", id="steam", key="good-steam", extra="zoe")
        ask(a, "service-connect", id="xbox", key="good-xbox")
        file = a.home / "Roaming/StatRacers/connections.json"
        links = json.loads(file.read_text(encoding="utf-8"))
        links["steam"]["profile"], links["xbox"]["profile"] = str(self.file), ""
        for l in links.values():
            l.pop("sure", None)
        file.write_text(json.dumps(links), encoding="utf-8")
        self.signed_in((self.MINE, "Zoë"))
        a.js("location.reload()")
        time.sleep(.5)
        a.until("!!document.querySelector('[data-ready]')")
        a.section("Games")
        a.until("document.querySelector('[data-service=xbox]').matches('.away')")
        services.heard.clear()
        a.click("text=Import all racing games")
        self.assertIn("Which driver is Xbox for?", self.asked())
        a.click(".choices .row:nth-child(1)")
        a.until("document.querySelector('dialog.question')?.innerText.includes('your Steam account')")
        a.click(".choices .row:nth-child(1)")
        # what stands there while it runs is not the end of it
        a.until("!!document.querySelector('.section .came')", 15)
        self.assertEqual((self.number(), self.sign("steam"), self.sign("xbox")), (self.MINE, "here", "here"))
        self.assertIn("nfs-heat", self.games_there(), a.text(".section .outcome"))
        asked = [p for p, _, _ in services.heard]
        self.assertTrue(any("/xbox/" in p for p in asked) and any(f"steamid={self.MINE}" in p for p in asked))
        self.assertFalse([p for p in asked if self.THEIRS in p])
        # the next time nobody is asked anything
        a.click("text=Import all racing games")
        a.message("No new game", 15)
        self.assertEqual((a.js("!!document.querySelector('dialog')"), a.errors), (False, []))

    def test_the_account_of_this_pc_is_there_to_choose(self):
        a = self.a
        self.signed_in((self.MINE, "Zoë"), ("76561190000000003", "Max"))
        self.open("steam")
        a.until("document.querySelectorAll('.page [data-id=steam] [role=radio]').length === 3")
        self.assertEqual(self.names(), [["Zoë", "true"], ["Max", "false"], ["Another account", "false"]])
        # nothing has to be typed but the key
        a.until("document.activeElement.matches('[data-id=steam] input[type=password]')")
        self.assertEqual(a.js("document.querySelectorAll('.page [data-id=steam] input').length"), 1)
        self.enter("steam", "good-steam")
        a.message("Steam is connected as Zoë")
        self.assertEqual((self.number(), self.sign("steam"), a.js("!!document.querySelector('.page .doubt, dialog')")), (self.MINE, "here", False))
        self.assertFalse([p for p, _, _ in self.services.heard if "ResolveVanityURL" in p])

    def test_a_typed_name_is_asked_about(self):
        a = self.a
        self.signed_in((self.MINE, "Zoë"))
        self.open("steam")
        a.click(".page [data-id=steam] [role=radio]:last-child")
        a.click(".page [data-id=steam] .link-body > .primary")
        a.message("Enter the address or number")
        self.enter("steam", "good-steam", "zoe")
        self.asked()
        # it really is theirs, though someone else uses this PC
        a.click(".choices .row:nth-child(2)")
        a.message("Steam is connected as zoë")
        self.assertEqual((self.number(), self.sign("steam")), (self.THEIRS, "here"))
        # and to the other one later, without a new key
        a.click("[aria-label='Change account or key: Steam']")
        a.until("document.querySelectorAll('.page [data-id=steam] [role=radio]').length === 3")
        self.assertEqual(self.names(), [["Zoë", "false"], ["zoë", "true"], ["Another account", "false"]])
        a.click(".page [data-id=steam] [role=radio]:nth-child(1)")
        a.click("text=Use this account")
        a.message("Steam is connected as Zoë")
        self.assertEqual(self.number(), self.MINE)

    def test_without_steam_on_this_pc(self):
        a = self.a
        self.connect("steam", "good-steam", "zoe")
        self.assertIn("the account Steam found under the name", self.asked())
        a.key("Escape")
        a.until("!!document.querySelector('.page .doubt')")
        self.assertIn("Is “zoë” your account?", a.text(".page .doubt"))
        # the question leads to the box for another one
        a.click("[aria-label='Check whose Steam account this is']")
        self.asked()
        a.click("text=Another account")
        a.until("!!document.querySelector('.page:not([inert]) [data-id=steam] input[type=text]')")
        a.click(".page:not([inert]) [data-id=steam] input[type=text]")
        a.paste(self.MINE)
        a.click("text=Use this account")
        a.message("Steam is connected as Zoë")
        self.assertEqual((self.number(), a.js("!!document.querySelector('.page:not([inert]) .doubt')")), (self.MINE, False))


class OnWindows10(Accounts, unittest.TestCase):
    """OpenXBL only takes an encryption that Windows 10 does not have. Then the web view asks (`second.rs`). Here every request fails
    the first way as it does there."""
    def setUp(self):
        os.environ["STATRACERS_AS_WINDOWS_10"] = "1"
        self.addCleanup(os.environ.pop, "STATRACERS_AS_WINDOWS_10", None)
        super().setUp()

    def test_xbox_is_linked_and_brings_its_games(self):
        a, services = self.a, self.services
        self.connect("xbox", "good-hidden-key")
        a.message("Xbox is connected as Zoë R", 15)
        a.click("text=Import all racing games")
        a.message("game", 20)
        self.done()
        self.assertEqual(self.sign("xbox"), "here")
        self.assertEqual(saved(a, "forza-horizon-5")["playtime"]["now"]["source"]["name"], XBOX)
        asked = [(p, {k.lower(): v for k, v in h.items()}) for p, h, _ in services.heard if p.startswith("/xbox/")]
        # all of them came this way, with the key in its header and nowhere else
        self.assertTrue(asked and all("sec-fetch-mode" in h and h["x-authorization"] == "good-hidden-key" and "hidden-key" not in p for p, h in asked))
        self.assertEqual({h["user-agent"].split("/")[0] for _, h in asked}, {"StatRacers"})
        self.assertEqual(a.errors, [])
        # a refused key, and a service that is down, are told apart as always
        services.say["/xbox/"] = (401, {"message": "SECRET words"}, {})
        self.open("xbox")
        a.click("[aria-label='Refresh connection: Xbox (through OpenXBL)']")
        a.message("The key was not accepted")
        self.assertNotIn("SECRET", a.js("document.body.innerText"))
        # the web view that asked has written the key nowhere
        home = a.home / "Local/StatRacers/WebView2-Services"
        self.assertTrue(home.is_dir())
        time.sleep(1)
        for f in (f for f in home.rglob("*") if f.is_file()):
            try:
                self.assertNotIn(b"hidden-key", f.read_bytes(), f)
            except PermissionError:
                pass


if __name__ == "__main__":
    unittest.main()
