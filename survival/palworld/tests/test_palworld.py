import os
import sys
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import palworld  # noqa: E402


class Fake:
    def __init__(self):
        self.calls = []

    def __getattr__(self, n):
        return lambda *a, **k: self.calls.append((n,) + a)


class T(unittest.TestCase):
    def test_poll_and_verdict(self):
        sent = []
        players = {"players": [{"userId": "steam_76561198000000001", "location_x": 1000, "location_y": 2000, "ping": 40, "level": 5}]}

        def http(method, path, body=None):
            if method == "GET":
                return players
            sent.append((path, body))
            return {}
        c = Fake()
        pw = palworld.Palworld({}, c, http)
        pw.poll_once()
        self.assertEqual(c.calls[0][0], "spawn")
        self.assertEqual(c.calls[0][1], 76561198000000001)
        self.assertEqual(c.calls[1][2]["x"], 10.0)
        players["players"][0]["level"] = 9
        pw.poll_once()
        self.assertTrue(any(x[0] == "economy" for x in c.calls))
        pw.on_verdict({"player": "76561198000000001", "action": "ban"}, {"enforce": True, "allow_ban": False})
        pw.apply_pending()
        self.assertEqual(sent[0][0], "/kick")
        pw.on_verdict({"player": "76561198000000001", "action": "ban"}, {"enforce": True, "allow_ban": True})
        pw.apply_pending()
        self.assertEqual(sent[1][0], "/ban")


if __name__ == "__main__":
    unittest.main()
