// Console smoke test for Valkyr.cs. Compile together with ../Valkyr.cs as
// a 64 bit console program and run it next to valkyr_ffi.dll (see
// ../README.md). Exit code 0 means every check passed.

using System;
using Valkyr;

internal static class SmokeTest
{
    private static int failures;

    private static void Expect(bool ok, string what)
    {
        Console.WriteLine((ok ? "ok   " : "FAIL ") + what);
        if (!ok) failures++;
    }

    private static int Main()
    {
        Console.WriteLine("valkyr " + ValkyrLib.Version);
        Expect(ValkyrLib.AbiMatches, "abi version matches");

        using (var engine = new Engine())
        {
            engine.Ingest("{\"type\":\"spawn\",\"player\":7,\"server_time_ms\":0,\"position\":{\"x\":0,\"y\":0,\"z\":0}}");
            int flags = 0;
            for (ulong i = 0; i < 100; i++)
            {
                flags += engine.Frame(7, i, i * 50, i * 50 + 30, i, 0, 0, 90, 0, true, false);
            }
            Expect(flags > 0, "speed hack raises flags (" + flags + ")");
            TrustInfo t = engine.Trust(7, 5000);
            Console.WriteLine("trust: probability=" + t.Probability.ToString("0.000") + " action=" + t.Action);
            Expect(t.Probability > 0.1, "probability rises");
            Expect(engine.EvidenceJson(7, 5000).Contains("movement.speed"), "evidence names the rule");
            Expect(engine.Shot(7, 6000, 6030, 1, 0, 0, 8UL, ValkyrBone.Head, 20) >= 0, "shot fast path");

            try
            {
                engine.Ingest("{broken");
                Expect(false, "bad JSON throws");
            }
            catch (ValkyrException e)
            {
                Expect(e.Message.Length > 0, "bad JSON throws: " + e.Message);
            }
        }

        string cull = ValkyrLib.Cull(
            "{\"colliders\":[{\"min\":{\"x\":-1,\"y\":0,\"z\":9},\"max\":{\"x\":1,\"y\":3,\"z\":10}}]}",
            "{\"position\":{\"x\":0,\"y\":0,\"z\":0},\"yaw\":0}",
            "[{\"id\":1,\"position\":{\"x\":0,\"y\":0,\"z\":15}},{\"id\":2,\"position\":{\"x\":6,\"y\":0,\"z\":15}}]");
        Expect(cull == "[{\"id\":1,\"relevance\":\"hidden\"},{\"id\":2,\"relevance\":\"visible\"}]", "cull " + cull);

        using (var gold = new ProtectedLong(10))
        {
            gold.Set(42);
            long v;
            Expect(gold.TryGet(out v) && v == 42, "protected long");
        }
        using (var hp = new ProtectedDouble(0.5))
        {
            double d;
            Expect(hp.TryGet(out d) && d == 0.5, "protected double");
        }

        using (var client = new ClientSession("{\"signals\":{\"timing\":false}}"))
        {
            Expect(client.Hello().Contains("client_key"), "hello");
            client.HandleChallenge("{\"session_id\":\"s\",\"nonce\":\"" + new string('b', 64) +
                "\",\"server_time_ms\":1,\"rotate_after\":0}");
            Expect(client.Heartbeat().Contains("signature"), "heartbeat");
        }

        Expect(Coords.PitchFromUnityEulerX(350) == 10, "unity pitch conversion");
        Expect(Coords.YawFromUnityEulerY(270) == -90, "unity yaw conversion");
        Console.WriteLine(failures == 0 ? "ALL PASSED" : failures + " FAILED");
        return failures == 0 ? 0 : 1;
    }
}
