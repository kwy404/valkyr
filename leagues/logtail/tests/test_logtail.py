import os
import sys
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import logtail  # noqa: E402


class Fake:
    def __init__(self):
        self.calls = []

    def __getattr__(self, name):
        return lambda *a, **k: self.calls.append((name,) + a)


class TailTests(unittest.TestCase):
    def test_quake3_lines(self):
        c = Fake()
        t = logtail.Tailer({"preset": "quake3"}, c)
        t.feed(r"ClientUserinfoChanged: 3 n\Bob\t\0\model\sarge\cl_guid\ABCDEF0123456789")
        t.feed("ClientConnect: 3")
        t.feed("ClientConnect: 4")
        t.feed("Kill: 3 4 7: Bob killed Al by MOD_RAILGUN")
        t.feed("say: Bob: hello there")
        kinds = [x[0] for x in c.calls]
        self.assertEqual(kinds.count("spawn"), 2)
        self.assertIn("kill", kinds)
        self.assertIn("death", kinds)
        self.assertEqual(c.calls[kinds.index("chat")][2], len("hello there"))

    def test_ark_ids(self):
        c = Fake()
        t = logtail.Tailer({"preset": "ark"}, c)
        t.feed("Bob [UniqueNetId:76561198000000001] joined this ARK!")
        self.assertEqual(c.calls[0][1], 76561198000000001)

    def test_source_packet(self):
        p = logtail.source_packet(1, 3, "pw")
        self.assertEqual(len(p), 4 + 8 + 2 + 2)

    def test_apply_respects_enforce(self):
        c = Fake()
        t = logtail.Tailer({"preset": "ark"}, c)
        sent = []
        logtail.rcon_send = lambda cfg, cmd: sent.append(cmd)
        t.apply({"player": "7", "action": "kick"}, {"enforce": False})
        self.assertEqual(sent, [])
        t.apply({"player": "7", "action": "kick"}, {"enforce": True})
        self.assertEqual(sent, ["KickPlayer 7"])
        t.apply({"player": "7", "action": "ban"}, {"enforce": True, "allow_ban": False})
        self.assertEqual(sent[-1], "KickPlayer 7")


if __name__ == "__main__":
    unittest.main()
