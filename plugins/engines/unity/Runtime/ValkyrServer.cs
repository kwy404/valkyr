// Drop on one GameObject of your dedicated server scene. Compiled only for the Dedicated Server
// build target and the editor (see the asmdef define constraint), so it never ships in a client.
// Valkyr.cs is a copy of shared/csharp/Valkyr.cs (tools/sync.py keeps it identical).
using System.Collections.Concurrent;
using UnityEngine;

namespace Valkyr
{
    public class ValkyrServer : MonoBehaviour
    {
        public static ValkyrServer Instance { get; private set; }
        [Tooltip("Path of the key=value settings file, relative to the server working directory.")]
        public string ConfigPath = "valkyr.cfg";
        public ValkyrClient Client { get; private set; }
        readonly ConcurrentQueue<Verdict> verdicts = new ConcurrentQueue<Verdict>();
        /// <summary>Raised on the main thread. Map the player id back to your connection and act.</summary>
        public event System.Action<Verdict, ValkyrConfig> VerdictReceived;

        void Awake()
        {
            Instance = this;
            if (!System.IO.File.Exists(ConfigPath)) System.IO.File.WriteAllText(ConfigPath, ValkyrConfig.Template);
            var cfg = ValkyrConfig.Load(ConfigPath);
            Client = new ValkyrClient(cfg, s => Debug.Log("[Valkyr] " + s));
            Client.OnVerdict += (v, enforce) => verdicts.Enqueue(v);
            Client.Start();
        }

        void Update()
        {
            Verdict v;
            while (verdicts.TryDequeue(out v))
            {
                var h = VerdictReceived;
                if (h != null) h(v, Client.Config);
            }
        }

        void OnDestroy() { if (Client != null) { Client.EndMatch(); Client.Dispose(); } }

        // Helpers. Pass any stable account id string; Signing.Fnv1a64 turns it into the u64 id.
        public static ulong Id(string account) { return Signing.Fnv1a64(account); }
        public void Tick(string account, Vector3 p, float yaw, float pitch, bool grounded)
        {
            // Unity y is up, same as Valkyr.
            Client.Frame(Id(account), p.x, p.y, p.z, yaw, pitch, grounded, false);
        }
    }
}
