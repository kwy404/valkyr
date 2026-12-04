// Unit and axis conversion from Source 2 to valkyr. Pure functions with no
// game dependency, so they can be checked on their own (see README).
//
// Source 2: positions in inches (Hammer units), Z up, yaw 0 along +X and
// 90 along +Y (counterclockwise seen from above), pitch positive looking
// down.
// valkyr: meters, Y up, yaw 0 along +Z and 90 along +X, pitch positive
// looking up.
//
// Mapping: valkyr (x, y, z) = (X, Z, Y) * 0.0254
//          valkyr yaw   = 90 - source yaw (wrapped to -180..180)
//          valkyr pitch = -source pitch

namespace Valkyr.CS2
{
    public static class Units
    {
        public const double MetersPerUnit = 0.0254;

        public static double[] Position(double x, double y, double z)
        {
            return new[] { x * MetersPerUnit, z * MetersPerUnit, y * MetersPerUnit };
        }

        public static double Yaw(double sourceYaw)
        {
            return Wrap(90.0 - sourceYaw);
        }

        public static double Pitch(double sourcePitch)
        {
            return -Wrap(sourcePitch);
        }

        public static double Wrap(double deg)
        {
            double a = deg % 360.0;
            if (a > 180.0) a -= 360.0;
            if (a <= -180.0) a += 360.0;
            return a;
        }

        /// <summary>
        /// Source hit groups to valkyr bones: 1 head; 2 chest, 3 stomach and
        /// 8 neck as body; 4..7 arms and legs as limb; anything else
        /// (generic, gear) as no bone.
        /// </summary>
        public static string? Bone(int hitgroup)
        {
            switch (hitgroup)
            {
                case 1: return "head";
                case 2:
                case 3:
                case 8: return "body";
                case 4:
                case 5:
                case 6:
                case 7: return "limb";
                default: return null;
            }
        }
    }
}
