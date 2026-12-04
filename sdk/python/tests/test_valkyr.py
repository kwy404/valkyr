import json
import os
import sys
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
import valkyr  # noqa: E402


class Tests(unittest.TestCase):
    def test_fnv(self):
        self.assertEqual(valkyr.fnv1a64("valkyr"), 10993481095083297986)
        self.assertEqual(valkyr.fnv1a64(""), 14695981039346656037)

    def test_signature(self):
        body = '{"id":"evt_1","type":"verdict","created_ms":1,"data":{}}'
        h = valkyr.sign_header("my-shared-secret", 1700000000000, body)
        self.assertEqual(h, "t=1700000000000,v1=6afdb0aedcdad0a878345d218ace04b398d65bee1339fe40a57f9f9b7168c542")
        self.assertTrue(valkyr.verify_signature("my-shared-secret", h, body, 1700000001000))
        self.assertFalse(valkyr.verify_signature("my-shared-secret", h, body + " ", 1700000001000))
        self.assertFalse(valkyr.verify_signature("my-shared-secret", h, body, 1700000500000))

    def test_pipeline(self):
        clock = [1000000]
        calls, got, fail = [], [], [1]

        def transport(method, url, headers, body, timeout):
            if fail[0] and method == "POST":
                fail[0] -= 1
                return 503, ""
            calls.append((method, url, headers, body))
            if method == "GET":
                return 200, '{"actions":[{"id":5,"player":7,"action":"kick","reason":"r"}],"cursor":5}'
            return 200, '{"accepted":3,"verdicts":[{"player":7,"action":"log"},{"player":7,"action":"shadow_queue","reason":"x"}]}'

        c = valkyr.ValkyrClient(api_key="k", signing_secret="s", match_id="m1", batch_size=50, retry_base_ms=1,
                                frame_hz=2, transport=transport, now=lambda: clock[0], sleep=lambda s: None,
                                on_verdict=lambda v, ctx: got.append((v, ctx)))
        p = {"x": 0, "y": 0, "z": 0}
        self.assertTrue(c.frame(7, p, 0, 0, True))
        self.assertFalse(c.frame(7, p, 0, 0, True))
        clock[0] += 600
        self.assertTrue(c.frame(7, p, 0, 0, True))
        c.chat(7, 12)
        c.flush()
        posts = [x for x in calls if x[0] == "POST"]
        self.assertEqual(len(posts), 1)
        self.assertTrue(valkyr.verify_signature("s", posts[0][2]["Valkyr-Signature"], posts[0][3], clock[0], 1000))
        evs = json.loads(posts[0][3])["events"]
        self.assertEqual([e["type"] for e in evs], ["frame", "frame", "economy"])
        self.assertEqual(evs[1]["seq"], 1)
        self.assertEqual(evs[2]["resource"], "chat_messages")
        self.assertEqual(len(got), 1)
        self.assertFalse(got[0][1]["enforce"])
        c.poll()
        self.assertEqual(got[-1][0]["action"], "kick")
        self.assertEqual(c.cursor, 5)

    def test_bounded(self):
        c = valkyr.ValkyrClient(max_queue=2, batch_size=100, transport=lambda *a: (200, "{}"))
        for i in range(5):
            c.item(i, "create")
        self.assertEqual(len(c._queue), 2)
        self.assertEqual(c.dropped, 3)


if __name__ == "__main__":
    unittest.main()
