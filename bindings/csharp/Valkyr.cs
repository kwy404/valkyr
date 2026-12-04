// Valkyr.cs - P/Invoke wrapper over the valkyr C ABI (valkyr.h).
//
// Works on .NET Framework 4.x, .NET (Core) and Unity (Mono or IL2CPP on
// desktop and dedicated server builds). Strings are marshaled as UTF-8 by
// hand so the behavior is the same on every runtime.
//
// Ownership: every handle class owns a SafeHandle and frees the native
// object on Dispose (or, as a fallback, on finalization). Call Dispose (or
// use a using block) to free it deterministically. An object must not be
// used by two threads at the same time.
//
// Licensed under MIT OR Apache-2.0.

using System;
using System.Runtime.InteropServices;
using System.Text;
using Microsoft.Win32.SafeHandles;

namespace Valkyr
{
    /// <summary>Error raised when a native call fails.</summary>
    public sealed class ValkyrException : Exception
    {
        /// <summary>Negative VALKYR_ERR_* code, or 0 when the call returned NULL.</summary>
        public int Code { get; private set; }

        public ValkyrException(int code, string message) : base(message)
        {
            Code = code;
        }
    }

    /// <summary>Policy action codes (VALKYR_ACTION_*).</summary>
    public enum ValkyrAction
    {
        None = 0,
        Log = 1,
        Review = 2,
        ShadowQueue = 3,
        Kick = 4,
        Restrict = 5,
        Ban = 6,
    }

    /// <summary>Body part codes for shots (VALKYR_BONE_*).</summary>
    public enum ValkyrBone
    {
        None = -1,
        Head = 0,
        Body = 1,
        Limb = 2,
    }

    /// <summary>Standing of one player.</summary>
    public struct TrustInfo
    {
        /// <summary>Posterior probability of cheating, 0..1.</summary>
        public double Probability;
        /// <summary>Trust score, 100 means fully trusted.</summary>
        public double Trust;
        /// <summary>Action chosen by the policy.</summary>
        public ValkyrAction Action;
    }

    /// <summary>Raw native entry points. Prefer the wrapper classes.</summary>
    public static class Native
    {
        // Library name without prefix or extension: valkyr_ffi.dll on
        // Windows, libvalkyr_ffi.so on Linux, libvalkyr_ffi.dylib on macOS.
        // Static linking with DllImport("__Internal") (iOS IL2CPP) is out
        // of scope for this wrapper.
        public const string Lib = "valkyr_ffi";

        public const int AbiVersion = 1;
        public const int Ok = 0;
        public const int ErrNull = -1;
        public const int ErrUtf8 = -2;
        public const int ErrJson = -3;
        public const int ErrPanic = -4;
        public const int ErrTampered = -5;
        public const int ErrState = -6;
        public const int ErrIo = -7;
        public const int ErrArg = -8;

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern IntPtr valkyr_version();
        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern int valkyr_abi_version();
        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern IntPtr valkyr_last_error();
        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern void valkyr_string_free(IntPtr s);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern EngineHandle valkyr_engine_new(byte[] configJson);
        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern void valkyr_engine_free(IntPtr engine);
        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern int valkyr_engine_set_world_json(EngineHandle engine, byte[] worldJson);
        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern IntPtr valkyr_engine_ingest_json(EngineHandle engine, byte[] eventJson);
        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern int valkyr_engine_frame(EngineHandle engine, ulong player, ulong seq,
            ulong clientMs, ulong serverMs, double x, double y, double z, double yaw, double pitch,
            int onGround, int jump);
        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern int valkyr_engine_shot(EngineHandle engine, ulong player, ulong clientMs,
            ulong serverMs, uint weapon, double yaw, double pitch, int hasTarget, ulong target,
            int bone, uint latencyMs);
        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern IntPtr valkyr_engine_last_verdicts_json(EngineHandle engine);
        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern int valkyr_engine_trust(EngineHandle engine, ulong player, ulong nowMs,
            out double probability, out double trust, out int action);
        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern IntPtr valkyr_engine_trust_json(EngineHandle engine, ulong player, ulong nowMs);
        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern IntPtr valkyr_engine_evidence_json(EngineHandle engine, ulong player,
            ulong nowMs, byte[] replayRef);
        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern IntPtr valkyr_engine_match_reports_json(EngineHandle engine);
        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern int valkyr_engine_recording_start(EngineHandle engine);
        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern IntPtr valkyr_engine_recording_take_json(EngineHandle engine);
        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern IntPtr valkyr_engine_cull_json(EngineHandle engine, byte[] viewerJson,
            byte[] entitiesJson);
        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern IntPtr valkyr_cull_json(byte[] worldJson, byte[] viewerJson, byte[] entitiesJson);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern ClientHandle valkyr_client_new(byte[] configJson, byte[] seed);
        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern void valkyr_client_free(IntPtr client);
        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern IntPtr valkyr_client_hello_json(ClientHandle client);
        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern int valkyr_client_handle_challenge_json(ClientHandle client, byte[] challengeJson);
        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern IntPtr valkyr_client_heartbeat_json(ClientHandle client);
        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern int valkyr_client_set_manifest_root(ClientHandle client, byte[] rootHex);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern IntPtr valkyr_manifest_build_json(byte[] rootDir, byte[] filesJson);
        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern IntPtr valkyr_manifest_root_hash(byte[] manifestJson);
        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern IntPtr valkyr_manifest_verify_json(byte[] manifestJson, byte[] rootDir);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern ProtectedI64Handle valkyr_protected_i64_new(long value);
        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern int valkyr_protected_i64_get(ProtectedI64Handle p, out long value);
        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern int valkyr_protected_i64_set(ProtectedI64Handle p, long value);
        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern void valkyr_protected_i64_free(IntPtr p);
        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern ProtectedF64Handle valkyr_protected_f64_new(double value);
        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern int valkyr_protected_f64_get(ProtectedF64Handle p, out double value);
        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern int valkyr_protected_f64_set(ProtectedF64Handle p, double value);
        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern void valkyr_protected_f64_free(IntPtr p);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern int valkyr_debugger_present();

        /// <summary>NUL terminated UTF-8 bytes, or null for a null string.</summary>
        public static byte[] Utf8(string s)
        {
            if (s == null) return null;
            int n = Encoding.UTF8.GetByteCount(s);
            byte[] b = new byte[n + 1];
            Encoding.UTF8.GetBytes(s, 0, s.Length, b, 0);
            return b;
        }

        /// <summary>Reads a NUL terminated UTF-8 string without freeing it.</summary>
        public static string Read(IntPtr p)
        {
            if (p == IntPtr.Zero) return null;
            int len = 0;
            while (Marshal.ReadByte(p, len) != 0) len++;
            byte[] b = new byte[len];
            Marshal.Copy(p, b, 0, len);
            return Encoding.UTF8.GetString(b);
        }

        /// <summary>Message of the last failed call on this thread, or null.</summary>
        public static string LastError()
        {
            return Read(valkyr_last_error());
        }

        /// <summary>Copies and frees a library owned string; throws on NULL.</summary>
        public static string Take(IntPtr p)
        {
            if (p == IntPtr.Zero)
            {
                throw new ValkyrException(0, LastError() ?? "valkyr call failed");
            }
            try
            {
                return Read(p);
            }
            finally
            {
                valkyr_string_free(p);
            }
        }

        /// <summary>Throws when a status code is negative; returns it otherwise.</summary>
        public static int Check(int code)
        {
            if (code < 0)
            {
                throw new ValkyrException(code, LastError() ?? ("valkyr error " + code));
            }
            return code;
        }
    }

    /// <summary>Owned ValkyrEngine pointer.</summary>
    public sealed class EngineHandle : SafeHandleZeroOrMinusOneIsInvalid
    {
        public EngineHandle() : base(true) { }
        protected override bool ReleaseHandle()
        {
            Native.valkyr_engine_free(handle);
            return true;
        }
    }

    /// <summary>Owned ValkyrClient pointer.</summary>
    public sealed class ClientHandle : SafeHandleZeroOrMinusOneIsInvalid
    {
        public ClientHandle() : base(true) { }
        protected override bool ReleaseHandle()
        {
            Native.valkyr_client_free(handle);
            return true;
        }
    }

    /// <summary>Owned ValkyrProtectedI64 pointer.</summary>
    public sealed class ProtectedI64Handle : SafeHandleZeroOrMinusOneIsInvalid
    {
        public ProtectedI64Handle() : base(true) { }
        protected override bool ReleaseHandle()
        {
            Native.valkyr_protected_i64_free(handle);
            return true;
        }
    }

    /// <summary>Owned ValkyrProtectedF64 pointer.</summary>
    public sealed class ProtectedF64Handle : SafeHandleZeroOrMinusOneIsInvalid
    {
        public ProtectedF64Handle() : base(true) { }
        protected override bool ReleaseHandle()
        {
            Native.valkyr_protected_f64_free(handle);
            return true;
        }
    }

    /// <summary>Library level helpers.</summary>
    public static class ValkyrLib
    {
        /// <summary>Library version, for example "0.1.0".</summary>
        public static string Version { get { return Native.Read(Native.valkyr_version()); } }

        /// <summary>True when the loaded library matches this wrapper's ABI version.</summary>
        public static bool AbiMatches { get { return Native.valkyr_abi_version() == Native.AbiVersion; } }

        /// <summary>Stateless culling with default parameters (worldJson may be null).</summary>
        public static string Cull(string worldJson, string viewerJson, string entitiesJson)
        {
            return Native.Take(Native.valkyr_cull_json(Native.Utf8(worldJson), Native.Utf8(viewerJson),
                Native.Utf8(entitiesJson)));
        }

        /// <summary>Builds a manifest JSON for the listed files (JSON array of relative paths).</summary>
        public static string ManifestBuild(string rootDir, string filesJson)
        {
            return Native.Take(Native.valkyr_manifest_build_json(Native.Utf8(rootDir), Native.Utf8(filesJson)));
        }

        /// <summary>Root hash (64 hex digits) of a manifest JSON.</summary>
        public static string ManifestRootHash(string manifestJson)
        {
            return Native.Take(Native.valkyr_manifest_root_hash(Native.Utf8(manifestJson)));
        }

        /// <summary>Mismatches between a manifest and the files on disk (JSON array).</summary>
        public static string ManifestVerify(string manifestJson, string rootDir)
        {
            return Native.Take(Native.valkyr_manifest_verify_json(Native.Utf8(manifestJson), Native.Utf8(rootDir)));
        }

        /// <summary>1 debugger attached, 0 clear, -1 unsupported. A hint only.</summary>
        public static int DebuggerPresent()
        {
            return Native.valkyr_debugger_present();
        }
    }

    /// <summary>
    /// Server side detection engine, one per match. Coordinates: meters, Y
    /// up, yaw 0 along +Z and 90 along +X, pitch positive up.
    /// </summary>
    public sealed class Engine : IDisposable
    {
        private readonly EngineHandle h;

        /// <summary>Creates an engine; configJson null means defaults.</summary>
        public Engine(string configJson = null)
        {
            h = Native.valkyr_engine_new(Native.Utf8(configJson));
            if (h.IsInvalid)
            {
                throw new ValkyrException(0, Native.LastError() ?? "valkyr_engine_new failed");
            }
        }

        public void SetWorld(string worldJson)
        {
            Native.Check(Native.valkyr_engine_set_world_json(h, Native.Utf8(worldJson)));
        }

        /// <summary>One event object or an array; returns the verdicts JSON array.</summary>
        public string Ingest(string eventJson)
        {
            return Native.Take(Native.valkyr_engine_ingest_json(h, Native.Utf8(eventJson)));
        }

        /// <summary>Fast path frame; returns the number of flags raised.</summary>
        public int Frame(ulong player, ulong seq, ulong clientMs, ulong serverMs, double x, double y,
            double z, double yaw, double pitch, bool onGround, bool jump)
        {
            return Native.Check(Native.valkyr_engine_frame(h, player, seq, clientMs, serverMs, x, y, z,
                yaw, pitch, onGround ? 1 : 0, jump ? 1 : 0));
        }

        /// <summary>Fast path shot; returns the number of flags raised.</summary>
        public int Shot(ulong player, ulong clientMs, ulong serverMs, uint weapon, double yaw,
            double pitch, ulong? target = null, ValkyrBone bone = ValkyrBone.None, uint latencyMs = 0)
        {
            return Native.Check(Native.valkyr_engine_shot(h, player, clientMs, serverMs, weapon, yaw,
                pitch, target.HasValue ? 1 : 0, target.GetValueOrDefault(), (int)bone, latencyMs));
        }

        /// <summary>Verdicts of the last ingest, frame or shot call (JSON array).</summary>
        public string LastVerdicts()
        {
            return Native.Take(Native.valkyr_engine_last_verdicts_json(h));
        }

        public TrustInfo Trust(ulong player, ulong nowMs)
        {
            double p, t;
            int a;
            Native.Check(Native.valkyr_engine_trust(h, player, nowMs, out p, out t, out a));
            return new TrustInfo { Probability = p, Trust = t, Action = (ValkyrAction)a };
        }

        public string TrustJson(ulong player, ulong nowMs)
        {
            return Native.Take(Native.valkyr_engine_trust_json(h, player, nowMs));
        }

        public string EvidenceJson(ulong player, ulong nowMs, string replayRef = null)
        {
            return Native.Take(Native.valkyr_engine_evidence_json(h, player, nowMs, Native.Utf8(replayRef)));
        }

        public string MatchReportsJson()
        {
            return Native.Take(Native.valkyr_engine_match_reports_json(h));
        }

        public void StartRecording()
        {
            Native.Check(Native.valkyr_engine_recording_start(h));
        }

        public string TakeRecording()
        {
            return Native.Take(Native.valkyr_engine_recording_take_json(h));
        }

        /// <summary>Culling with this engine's world and visibility config.</summary>
        public string Cull(string viewerJson, string entitiesJson)
        {
            return Native.Take(Native.valkyr_engine_cull_json(h, Native.Utf8(viewerJson), Native.Utf8(entitiesJson)));
        }

        public void Dispose()
        {
            h.Dispose();
        }
    }

    /// <summary>Client half of the heartbeat protocol. Signals are hints only.</summary>
    public sealed class ClientSession : IDisposable
    {
        private readonly ClientHandle h;

        /// <summary>configJson null means defaults; seed null means a random key (32 bytes for tests).</summary>
        public ClientSession(string configJson = null, byte[] seed = null)
        {
            if (seed != null && seed.Length != 32)
            {
                throw new ArgumentException("seed must be 32 bytes", "seed");
            }
            h = Native.valkyr_client_new(Native.Utf8(configJson), seed);
            if (h.IsInvalid)
            {
                throw new ValkyrException(0, Native.LastError() ?? "valkyr_client_new failed");
            }
        }

        public string Hello()
        {
            return Native.Take(Native.valkyr_client_hello_json(h));
        }

        public void HandleChallenge(string challengeJson)
        {
            Native.Check(Native.valkyr_client_handle_challenge_json(h, Native.Utf8(challengeJson)));
        }

        /// <summary>Signed heartbeat JSON answering the pending challenge.</summary>
        public string Heartbeat()
        {
            return Native.Take(Native.valkyr_client_heartbeat_json(h));
        }

        public void SetManifestRoot(string rootHex)
        {
            Native.Check(Native.valkyr_client_set_manifest_root(h, Native.Utf8(rootHex)));
        }

        public void Dispose()
        {
            h.Dispose();
        }
    }

    /// <summary>Protected 64 bit integer.</summary>
    public sealed class ProtectedLong : IDisposable
    {
        private readonly ProtectedI64Handle h;

        public ProtectedLong(long value = 0)
        {
            h = Native.valkyr_protected_i64_new(value);
            if (h.IsInvalid) throw new ValkyrException(0, "valkyr_protected_i64_new failed");
        }

        /// <summary>False when the value was tampered with.</summary>
        public bool TryGet(out long value)
        {
            return Native.valkyr_protected_i64_get(h, out value) == Native.Ok;
        }

        public void Set(long value)
        {
            Native.Check(Native.valkyr_protected_i64_set(h, value));
        }

        public void Dispose()
        {
            h.Dispose();
        }
    }

    /// <summary>Protected double.</summary>
    public sealed class ProtectedDouble : IDisposable
    {
        private readonly ProtectedF64Handle h;

        public ProtectedDouble(double value = 0)
        {
            h = Native.valkyr_protected_f64_new(value);
            if (h.IsInvalid) throw new ValkyrException(0, "valkyr_protected_f64_new failed");
        }

        /// <summary>False when the value was tampered with.</summary>
        public bool TryGet(out double value)
        {
            return Native.valkyr_protected_f64_get(h, out value) == Native.Ok;
        }

        public void Set(double value)
        {
            Native.Check(Native.valkyr_protected_f64_set(h, value));
        }

        public void Dispose()
        {
            h.Dispose();
        }
    }

    /// <summary>Coordinate helpers.</summary>
    public static class Coords
    {
        /// <summary>
        /// Unity transform euler pitch (x, 0..360, positive looks down) to
        /// valkyr pitch (degrees, positive looks up).
        /// </summary>
        public static double PitchFromUnityEulerX(double eulerX)
        {
            double a = eulerX % 360.0;
            if (a > 180.0) a -= 360.0;
            if (a < -180.0) a += 360.0;
            return -a;
        }

        /// <summary>Unity euler yaw (y) already matches valkyr yaw: 0 along +Z, 90 along +X.</summary>
        public static double YawFromUnityEulerY(double eulerY)
        {
            double a = eulerY % 360.0;
            if (a > 180.0) a -= 360.0;
            if (a < -180.0) a += 360.0;
            return a;
        }
    }
}
