// Example MonoBehaviour for a Unity dedicated server (or a headless server
// build): feeds the server side state of every tracked player into a valkyr
// Engine each fixed tick and reacts to the verdicts.
//
// Untested example: it needs UnityEngine and is not compiled by the
// valkyr test suite (Valkyr.cs itself is). Put Valkyr.cs and this file in
// Assets/, and the native library in Assets/Plugins/x86_64/ (valkyr_ffi.dll
// on Windows, libvalkyr_ffi.so on Linux servers).
//
// Feed only state that the server itself owns or validated (positions after
// your movement code ran, view angles received from the client input).
// Unity is already meters, Y up, and its euler yaw is 0 along +Z and 90 along
// +X like valkyr; only the pitch sign differs (Unity euler x is positive when
// looking down), see Coords.PitchFromUnityEulerX.

using System.Collections.Generic;
using UnityEngine;
using Valkyr;

public class ValkyrServerExample : MonoBehaviour
{
    /// <summary>One tracked player on the server.</summary>
    [System.Serializable]
    public class TrackedPlayer
    {
        public ulong playerId;
        public Transform body;   // feet position and yaw
        public Transform head;   // pitch (local euler x)
        public CharacterController controller;
        [System.NonSerialized] public ulong seq;
    }

    public List<TrackedPlayer> players = new List<TrackedPlayer>();

    [Tooltip("Optional engine config JSON (empty for defaults).")]
    [TextArea] public string configJson = "";

    private Engine engine;
    private readonly System.Diagnostics.Stopwatch clock = System.Diagnostics.Stopwatch.StartNew();

    private void Awake()
    {
#if !UNITY_SERVER && !UNITY_EDITOR
        // Detection belongs on the server. A client build has nothing to judge.
        enabled = false;
        return;
#else
        engine = new Engine(string.IsNullOrEmpty(configJson) ? null : configJson);
        Debug.Log("valkyr " + ValkyrLib.Version + " ready");
#endif
    }

    private void FixedUpdate()
    {
        if (engine == null) return;
        ulong now = (ulong)clock.ElapsedMilliseconds;
        foreach (var p in players)
        {
            if (p.body == null) continue;
            Vector3 pos = p.body.position;
            double yaw = Coords.YawFromUnityEulerY(p.body.eulerAngles.y);
            double pitch = p.head != null ? Coords.PitchFromUnityEulerX(p.head.localEulerAngles.x) : 0.0;
            bool grounded = p.controller != null && p.controller.isGrounded;
            // client_ms: use the timestamp the client sent with its input
            // when you have one; the server time is a stand in here.
            int flags = engine.Frame(p.playerId, p.seq++, now, now, pos.x, pos.y, pos.z, yaw, pitch,
                grounded, false);
            if (flags > 0)
            {
                OnVerdicts(p, engine.LastVerdicts());
            }
        }
    }

    /// <summary>Call this from your weapon code when the server accepts a shot.</summary>
    public void ReportShot(TrackedPlayer shooter, uint weapon, ulong? target, ValkyrBone bone, uint latencyMs)
    {
        if (engine == null) return;
        ulong now = (ulong)clock.ElapsedMilliseconds;
        double yaw = Coords.YawFromUnityEulerY(shooter.body.eulerAngles.y);
        double pitch = shooter.head != null ? Coords.PitchFromUnityEulerX(shooter.head.localEulerAngles.x) : 0.0;
        if (engine.Shot(shooter.playerId, now, now, weapon, yaw, pitch, target, bone, latencyMs) > 0)
        {
            OnVerdicts(shooter, engine.LastVerdicts());
        }
    }

    private void OnVerdicts(TrackedPlayer p, string verdictsJson)
    {
        TrustInfo t = engine.Trust(p.playerId, (ulong)clock.ElapsedMilliseconds);
        Debug.Log("valkyr player " + p.playerId + " trust " + t.Trust.ToString("0.0") + " action " + t.Action +
                  "\n" + verdictsJson);
        if (t.Action >= ValkyrAction.Kick)
        {
            // Hook your own kick or review flow here. valkyr never bans by
            // itself; keep a human in the loop for anything permanent.
        }
    }

    private void OnDestroy()
    {
        if (engine != null)
        {
            engine.Dispose();
            engine = null;
        }
    }
}
