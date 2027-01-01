"""Stands in for the online services, so that no test ever talks to a real one. Only programs on this PC can reach it."""
import json, os, threading, time, unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

ANSWERS = {
    "/steam/ISteamUser/ResolveVanityURL/v1/": {"response": {"success": 1, "steamid": "76561190000000001"}},
    "/steam/ISteamUser/GetPlayerSummaries/v2/": {"response": {"players": [{"personaname": "Zoë"}]}},
    "/steam/IPlayerService/GetOwnedGames/v1/": {"response": {"game_count": 1, "games": [{"appid": 1222680, "playtime_forever": 90}]}},
    "/steam/ISteamUserStats/GetPlayerAchievements/v1/": {"playerstats": {"success": True, "achievements": [{"apiname": "a", "achieved": 1}, {"apiname": "b", "achieved": 0}, {"apiname": "c", "achieved": 1}]}},
    "/xbox/v2/account": {"content": {"profileUsers": [{"id": "2533270000000001", "settings": [{"id": "Gamertag", "value": "Zoë R"}, {"id": "Gamerscore", "value": "45678"}]}]}, "code": 200},
    "/xbox/v2/titles": {"content": {"xuid": "2533270000000001", "titles": [
        {"titleId": "2030093255", "name": "Forza Horizon 5", "type": "Game", "devices": ["PC", "XboxSeries"], "achievement": {"currentAchievements": 41, "totalAchievements": 0, "currentGamerscore": 720, "totalGamerscore": 1600, "progressPercentage": 45}, "titleHistory": {"lastTimePlayed": "2026-11-02T18:00:00Z", "visible": True}},
        {"titleId": "999", "name": "Need for Speed™ Undercover", "type": "Game", "devices": ["Xbox360"], "achievement": {"currentAchievements": 0, "totalAchievements": 0, "currentGamerscore": 0, "totalGamerscore": 0, "progressPercentage": 0}, "titleHistory": {"lastTimePlayed": "2012-01-02T18:00:00Z", "visible": True}}]}, "code": 200},
    "/xbox/v2/player/stats": {"content": {"groups": [], "statlistscollection": [{"arrangebyfield": "xuid", "arrangebyfieldid": "2533270000000001", "stats": [{"xuid": "2533270000000001", "name": "MinutesPlayed", "type": "Integer", "value": "1220"}]}]}, "code": 200},
    "/garage61/me": {"slug": "zoe-r", "firstName": "Zoë", "lastName": "R", "apiPermissions": ["driving_data"]},
    "/garage61/me/accounts": {"items": [{"platform": "iracing", "ratings": [{"category": "Formula Car", "type": "iRating", "rating": 3127}]}], "total": 1},
    "/garage61/me/statistics": {"drivingStatistics": [{"day": "2026-01-10", "car": 3, "track": 12, "sessionType": 3, "events": 1, "timeOnTrack": 3600, "lapsDriven": 40, "cleanLapsDriven": 31}]},
    "/garage61/cars": {"items": [{"id": 3, "name": "Dallara F3"}]},
    "/garage61/tracks": {"items": [{"id": 12, "name": "Suzuka", "variant": "GP"}]},
    "/claude/v1/models": {"data": [{"id": "claude-opus-5-6"}]},
    "/claude/v1/messages": {"stop_reason": "end_turn", "content": [{"type": "text", "text": json.dumps({"values": [{"statistic": "races", "name": "Total Races", "text": "1,284", "clear": True}, {"statistic": "wins", "name": "Race Wins", "text": "97", "clear": False}]})}]},
}


class StandIn:
    """While it runs, programs started by the test ask this in place of the real services. `heard` is what they asked.
    `say` gives other answers: a path, or the part of an address, with (status, answer, headers). `slow` holds every answer back."""
    def __enter__(self):
        # a released program knows no stand-in and would ask the real services
        from driver import find_program
        if b"STATRACERS_STANDIN" not in find_program().read_bytes():
            raise unittest.SkipTest("only a test build knows the stand-in: cargo build, then set STATRACERS_EXE")
        heard = self.heard = []
        standin = self
        self.down, self.say, self.slow = False, {}, 0

        class Handler(BaseHTTPRequestHandler):
            def do_GET(self):
                body = self.rfile.read(int(self.headers.get("Content-Length") or 0))
                heard.append((self.path, dict(self.headers), body))
                path = self.path.split("?")[0]
                key = f"{self.path} {self.headers}"
                status, answer = (503, {}) if standin.down else (401, {"message": "no"}) if "wrong" in key else (200, ANSWERS[path]) if path in ANSWERS else (404, {})
                more = {}
                for part, said in list(standin.say.items()):
                    if part in self.path:
                        status, answer, more = said() if callable(said) else said
                time.sleep(standin.slow)
                data = json.dumps(answer).encode()
                self.send_response(status)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(data)))
                for name, value in more.items():
                    self.send_header(name, value)
                self.end_headers()
                self.wfile.write(data)

            do_POST = do_GET

            def log_message(self, *_):
                pass

        self.server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        os.environ["STATRACERS_STANDIN"] = f"http://127.0.0.1:{self.server.server_port}"
        return self

    def __exit__(self, *_):
        os.environ.pop("STATRACERS_STANDIN", None)
        self.server.shutdown()
