using System.Collections.Generic;
using System.Text;
using Valkyr;
using Xunit;

public class ValkyrTests
{
    [Fact]
    public void Vectors()
    {
        Assert.Equal(10993481095083297986UL, Signing.Fnv1a64("valkyr"));
        Assert.Equal(14695981039346656037UL, Signing.Fnv1a64(""));
        var body = Encoding.UTF8.GetBytes("{\"id\":\"evt_1\",\"type\":\"verdict\",\"created_ms\":1,\"data\":{}}");
        var h = Signing.SignHeader("my-shared-secret", 1700000000000L, body);
        Assert.Equal("t=1700000000000,v1=6afdb0aedcdad0a878345d218ace04b398d65bee1339fe40a57f9f9b7168c542", h);
        Assert.True(Signing.Verify("my-shared-secret", h, body, 1700000001000L, 300000));
        Assert.False(Signing.Verify("my-shared-secret", h, body, 1700000500000L, 300000));
    }

    [Fact]
    public void JsonKeepsUnsigned()
    {
        Assert.Equal("10993481095083297986", MiniJson.Write(10993481095083297986UL));
        var m = (Dictionary<string, object>)MiniJson.Parse("{\"player\":76561198000000001,\"x\":[1,2.5,\"a\\n\"]}");
        Assert.Equal(76561198000000001UL, m["player"]);
    }

    [Fact]
    public void Pipeline()
    {
        long clock = 1000000;
        int fails = 1;
        var bodies = new List<string>();
        var got = new List<Verdict>();
        var cfg = new ValkyrConfig { SigningSecret = "s", MatchId = "m1", RetryBaseMs = 1, FrameHz = 2 };
        var c = new ValkyrClient(cfg, null, () => clock, (method, url, headers, body) =>
        {
            if (method == "GET")
                return new KeyValuePair<int, string>(200, "{\"actions\":[{\"id\":5,\"player\":7,\"action\":\"kick\",\"reason\":\"r\"}],\"cursor\":5}");
            if (fails > 0) { fails--; return new KeyValuePair<int, string>(503, ""); }
            Assert.True(Signing.Verify("s", headers["Valkyr-Signature"], body, clock, 1000));
            bodies.Add(Encoding.UTF8.GetString(body));
            return new KeyValuePair<int, string>(200, "{\"accepted\":3,\"verdicts\":[{\"player\":7,\"action\":\"log\"},{\"player\":7,\"action\":\"shadow_queue\",\"reason\":\"x\"}]}");
        });
        c.OnVerdict += (v, enforce) => { Assert.False(enforce); got.Add(v); };
        Assert.True(c.Frame(7, 0, 0, 0, 0, 0, true, false));
        Assert.False(c.Frame(7, 0, 0, 0, 0, 0, true, false));
        clock += 600;
        Assert.True(c.Frame(7, 1, 0, 0, 0, 0, true, false));
        c.Chat(7, 12);
        c.Flush();
        Assert.Single(bodies);
        Assert.Contains("\"resource\":\"chat_messages\"", bodies[0]);
        Assert.Single(got);
        Assert.Equal("shadow_queue", got[0].Action);
        c.Poll();
        Assert.Equal("kick", got[1].Action);
    }
}
