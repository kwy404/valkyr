// Standalone check of Units.cs (no CounterStrikeSharp needed):
//   csc -nullable:enable -out:UnitsCheck.exe ../Units.cs UnitsCheck.cs
// Exit code 0 means every conversion matched.

using System;
using Valkyr.CS2;

internal static class UnitsCheck
{
    private static int failures;

    private static void Near(double got, double want, string what)
    {
        bool ok = Math.Abs(got - want) < 1e-9;
        Console.WriteLine((ok ? "ok   " : "FAIL ") + what + " = " + got);
        if (!ok) failures++;
    }

    private static int Main()
    {
        // 100 units along Source +X (yaw 0) is 2.54 m along valkyr +x (yaw 90).
        var p = Units.Position(100, 0, 0);
        Near(p[0], 2.54, "x from X");
        Near(p[1], 0, "y");
        Near(p[2], 0, "z");
        // Source +Y is valkyr +z, Source +Z (up) is valkyr +y (up).
        p = Units.Position(0, 100, 50);
        Near(p[2], 2.54, "z from Y");
        Near(p[1], 1.27, "y from Z");
        Near(Units.Yaw(0), 90, "yaw along +X");
        Near(Units.Yaw(90), 0, "yaw along +Y");
        Near(Units.Yaw(180), -90, "yaw along -X");
        Near(Units.Yaw(-90), 180, "yaw along -Y");
        Near(Units.Pitch(30), -30, "looking down");
        Near(Units.Pitch(-89), 89, "looking up");
        Near(Units.Pitch(350), 10, "pitch 350 is 10 up");
        bool bones = Units.Bone(1) == "head" && Units.Bone(3) == "body" && Units.Bone(6) == "limb" && Units.Bone(0) == null;
        Console.WriteLine((bones ? "ok   " : "FAIL ") + "hit groups");
        if (!bones) failures++;
        Console.WriteLine(failures == 0 ? "ALL PASSED" : failures + " FAILED");
        return failures == 0 ? 0 : 1;
    }
}
