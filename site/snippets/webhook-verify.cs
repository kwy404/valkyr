using System;
using System.Linq;
using System.Security.Cryptography;
using System.Text;

public static class ValkyrWebhook
{
    // header: the Valkyr-Signature value. body: the raw request bytes.
    public static bool Verify(byte[] secret, string header, byte[] body, long toleranceMs = 300_000)
    {
        var fields = header.Split(',')
            .Select(p => p.Trim().Split(new[] { '=' }, 2))
            .Where(p => p.Length == 2)
            .ToList();
        var t = fields.FirstOrDefault(p => p[0] == "t")?[1];
        var sigs = fields.Where(p => p[0] == "v1").Select(p => p[1]).ToList();
        if (t == null || !long.TryParse(t, out var ts) || sigs.Count == 0) return false;
        if (Math.Abs(DateTimeOffset.UtcNow.ToUnixTimeMilliseconds() - ts) > toleranceMs) return false;

        using var hmac = new HMACSHA256(secret);
        var expected = hmac.ComputeHash(Encoding.ASCII.GetBytes(t + ".").Concat(body).ToArray());
        foreach (var s in sigs)
        {
            if (s.Length != 64) continue;
            byte[] got;
            try { got = Convert.FromHexString(s); } catch (FormatException) { continue; }
            if (CryptographicOperations.FixedTimeEquals(got, expected)) return true;
        }
        return false;
    }
}
