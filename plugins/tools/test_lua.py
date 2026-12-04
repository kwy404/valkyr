"""Runs the pure Lua cores under a real Lua runtime (pip install lupa). Used locally and in CI."""
import os
import sys
import unittest

from lupa import LuaRuntime

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
LUA_DIRS = [os.path.join(ROOT, "shared", "lua")]


def rt():
    lua = LuaRuntime(unpack_returned_tuples=True)
    lua.execute("package.path = package.path .. ';%s/?.lua'" % LUA_DIRS[0].replace("\\", "/"))
    return lua


class LuaCore(unittest.TestCase):
    def test_hash_vectors(self):
        lua = rt()
        self.assertEqual(lua.eval("require('sha256_native').fnv1a64('valkyr')"), "10993481095083297986")
        self.assertEqual(lua.eval("require('sha256_native').fnv1a64('')"), "14695981039346656037")
        self.assertEqual(lua.eval("require('sha256_native').sha256('abc')"),
                         "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        self.assertEqual(lua.eval("require('sha256_native').sha256(string.rep('a', 1000))"),
                         "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3")
        self.assertEqual(
            lua.eval("require('sha256_native').hmac('my-shared-secret', '1700000000000.{\"id\":\"evt_1\",\"type\":\"verdict\",\"created_ms\":1,\"data\":{}}')"),
            "6afdb0aedcdad0a878345d218ace04b398d65bee1339fe40a57f9f9b7168c542")

    def test_json(self):
        lua = rt()
        lua.execute("V = require('valkyr_core')")
        self.assertEqual(lua.eval("V.encode({a=1, b={1,2,3}, c=V.u64('76561198000000001'), d=V.array({}), e='x\\n'})"),
                         '{"a":1,"b":[1,2,3],"c":76561198000000001,"d":[],"e":"x\\n"}')
        self.assertEqual(lua.eval("V.decode('{\"player\":76561198000000001,\"n\":[1,2.5]}').player"), "76561198000000001")

    def test_client_pipeline(self):
        lua = rt()
        lua.execute(r"""
          V = require('valkyr_core'); H = require('sha256_native')
          clock = 1000000
          calls, got, fails = {}, {}, 1
          timers = {}
          c = V.new{ api_key='k', signing_secret='s', match_id='m1', retry_base_ms=1, frame_hz=2,
            now_ms=function() return clock end,
            after=function(ms, fn) timers[#timers+1] = fn end,
            hmac=H.hmac,
            on_verdict=function(v, ctx) got[#got+1] = v; assert(ctx.enforce == false) end,
            http=function(method, url, headers, body, cb)
              if method == 'POST' and fails > 0 then fails = fails - 1; return cb(503, '') end
              calls[#calls+1] = {method=method, url=url, headers=headers, body=body}
              if method == 'GET' then
                return cb(200, '{"actions":[{"id":5,"player":76561198000000001,"action":"kick","reason":"r"}],"cursor":5}')
              end
              cb(200, '{"accepted":3,"verdicts":[{"player":7,"action":"log"},{"player":7,"action":"shadow_queue","reason":"x"}]}')
            end }
          P = {x=0,y=0,z=0}
          r1 = c:frame('7', P, 0, 0, true, false)
          r2 = c:frame('7', P, 0, 0, true, false)
          clock = clock + 600
          r3 = c:frame('7', P, 0, 0, true, false)
          c:chat('7', 12)
          c:flush()
          while #timers > 0 do local f = table.remove(timers, 1); f() end
        """)
        self.assertTrue(lua.eval("r1"))
        self.assertFalse(lua.eval("r2"))
        self.assertTrue(lua.eval("r3"))
        self.assertEqual(lua.eval("#calls"), 1)
        self.assertIn('"resource":"chat_messages"', lua.eval("calls[1].body"))
        self.assertIn("t=1000600,v1=", lua.eval("calls[1].headers['Valkyr-Signature']"))
        self.assertEqual(lua.eval("#got"), 1)
        self.assertEqual(lua.eval("got[1].action"), "shadow_queue")
        lua.execute("c:poll()")
        self.assertEqual(lua.eval("got[2].action"), "kick")
        self.assertEqual(lua.eval("got[2].player"), "76561198000000001")
        self.assertEqual(lua.eval("c.cursor"), 5)


BIT32 = '''
bit32 = {}
local M = 0xffffffff
function bit32.band(a, ...) for i = 1, select('#', ...) do a = a & select(i, ...) end return a & M end
function bit32.bxor(a, ...) for i = 1, select('#', ...) do a = a ~ select(i, ...) end return a & M end
function bit32.bnot(a) return (~a) & M end
function bit32.rshift(a, n) return (a & M) >> n end
function bit32.lshift(a, n) return (a << n) & M end
function bit32.rrotate(a, n) a = a & M return ((a >> n) | (a << (32 - n))) & M end
'''


class LuaBit32(unittest.TestCase):
    def test_sha_and_hmac(self):
        lua = rt()
        lua.execute(BIT32)
        self.assertEqual(lua.eval("require('sha256_bit32').sha256('abc')"),
                         "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        self.assertEqual(lua.eval("require('sha256_bit32').sha256(string.rep('a', 1000))"),
                         "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3")
        self.assertEqual(
            lua.eval("require('sha256_bit32').hmac('my-shared-secret', '1700000000000.{\"id\":\"evt_1\",\"type\":\"verdict\",\"created_ms\":1,\"data\":{}}')"),
            "6afdb0aedcdad0a878345d218ace04b398d65bee1339fe40a57f9f9b7168c542")


FIREWALL = os.path.join(ROOT, "shared", "lua", "rp_firewall.lua")
if os.path.exists(FIREWALL):
    class Firewall(unittest.TestCase):
        def test_firewall_and_state(self):
            lua = rt()
            lua.execute(open(os.path.join(ROOT, "tools", "test_rp.lua"), encoding="utf-8").read())


if __name__ == "__main__":
    unittest.main()
