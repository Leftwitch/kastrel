using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Reflection;
using BepInEx;
using BepInEx.Bootstrap;
using BepInEx.Logging;
using HarmonyLib;
using UnityEngine;

namespace Kastrel.ArchipelagoBridge
{
    /// <summary>
    /// Connects a game's Archipelago mod to the multiworld chosen in Kastrel.
    ///
    /// Kastrel writes `_state/kastrel-local/archipelago-bridge.txt` into the profile before the
    /// game starts: the connection data plus a recipe saying when and how to call the mod.
    /// Without that file the plugin does nothing.
    /// </summary>
    [BepInPlugin("kastrel.archipelago.bridge", "Kastrel Archipelago Bridge", "1.0.0")]
    public class Plugin : BaseUnityPlugin
    {
        internal static ManualLogSource Log;
        internal static Runner Active;

        void Awake()
        {
            Log = Logger;
            try
            {
                var profile = Path.GetDirectoryName(Paths.BepInExRootPath.TrimEnd('/', '\\'));
                var file = Path.Combine(Path.Combine(Path.Combine(profile, "_state"), "kastrel-local"), "archipelago-bridge.txt");
                if (!File.Exists(file))
                {
                    Log.LogInfo("No Archipelago connection set in Kastrel for this profile.");
                    return;
                }
                var ins = Instructions.Parse(File.ReadAllLines(file));
                if (ins.Steps.Count == 0) return;
                // own object, so it keeps running in games that destroy the BepInEx manager object
                var go = new GameObject("KastrelArchipelagoBridge");
                go.hideFlags = HideFlags.HideAndDontSave;
                DontDestroyOnLoad(go);
                Active = go.AddComponent<Runner>();
                Active.Ins = ins;
            }
            catch (Exception e)
            {
                Log.LogError("Could not read the instructions from Kastrel: " + e.Message);
            }
        }

        /// <summary>Harmony postfix target for `method:` triggers.</summary>
        public static void OnTrigger()
        {
            if (Active != null) Active.Fire();
        }

        /// <summary>Harmony prefix target: runs before the game method and before the mod reacts to it.</summary>
        public static void OnBefore()
        {
            if (Active != null) Active.Before();
        }
    }

    public class Instructions
    {
        public readonly Dictionary<string, string> Values = new Dictionary<string, string>();
        public string Plugin = "";
        public string Trigger = "start";
        public float Delay;
        public float Timeout = 20f;
        public readonly List<string> Wait = new List<string>();
        public readonly List<string> Guard = new List<string>();
        public readonly List<string> Steps = new List<string>();
        /// <summary>Checked and run right before the trigger method, e.g. to point a save at Kastrel.</summary>
        public readonly List<string> BeforeGuard = new List<string>();
        public readonly List<string> BeforeSteps = new List<string>();

        public static Instructions Parse(IEnumerable<string> lines)
        {
            var ins = new Instructions();
            var inv = System.Globalization.CultureInfo.InvariantCulture;
            foreach (var raw in lines)
            {
                var line = raw.TrimEnd('\r');
                if (line.Length == 0 || line[0] == '#') continue;
                var eq = line.IndexOf('=');
                if (eq <= 0) continue;
                var key = line.Substring(0, eq);
                var value = line.Substring(eq + 1);
                switch (key)
                {
                    case "host": case "port": case "slot": case "password": ins.Values[key] = value; break;
                    case "plugin": ins.Plugin = value.Trim(); break;
                    case "trigger": ins.Trigger = value.Trim(); break;
                    case "delay": float.TryParse(value, System.Globalization.NumberStyles.Float, inv, out ins.Delay); break;
                    case "timeout": float.TryParse(value, System.Globalization.NumberStyles.Float, inv, out ins.Timeout); break;
                    case "wait": ins.Wait.Add(value); break;
                    case "guard": ins.Guard.Add(value); break;
                    case "step": ins.Steps.Add(value); break;
                    case "before_guard": ins.BeforeGuard.Add(value); break;
                    case "before_step": ins.BeforeSteps.Add(value); break;
                }
            }
            return ins;
        }
    }

    public class Runner : MonoBehaviour
    {
        public Instructions Ins;
        Script script;
        readonly Stopwatch clock = Stopwatch.StartNew();
        double nextPoll;
        bool armed;          // trigger installed
        double armUntil = 90;
        bool pending;
        double fireAt, deadline;
        string lastProblem;

        double Now { get { return clock.Elapsed.TotalSeconds; } }

        void Update()
        {
            if (Ins == null || Now < nextPoll) return;
            nextPoll = Now + 0.25;
            try
            {
                if (script == null) script = new Script(Ins.Values);
                if (!armed) Arm();
                if (pending) Step();
            }
            catch (Exception e)
            {
                pending = false;
                Plugin.Log.LogError("Archipelago bridge failed: " + Describe(e));
            }
        }

        bool ModLoaded()
        {
            return Ins.Plugin.Length == 0 || Chainloader.PluginInfos.ContainsKey(Ins.Plugin);
        }

        void Arm()
        {
            if (Now > armUntil)
            {
                Plugin.Log.LogWarning("Archipelago bridge gave up: " + (lastProblem ?? "trigger not found") + ". Connect in the game as usual.");
                Ins = null;
                return;
            }
            if (!ModLoaded()) { lastProblem = "the Archipelago mod " + Ins.Plugin + " is not loaded"; return; }
            var t = Ins.Trigger;
            if (t.StartsWith("method:"))
            {
                var name = t.Substring(7);
                var dot = name.LastIndexOf('.');
                var type = dot < 0 ? null : script.FindType(name.Substring(0, dot));
                var method = type == null ? null : type.GetMethod(name.Substring(dot + 1), BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance | BindingFlags.Static);
                if (method == null) { lastProblem = "game method " + name + " not found"; return; }
                var before = Ins.BeforeSteps.Count > 0 ? new HarmonyMethod(typeof(Plugin).GetMethod("OnBefore")) : null;
                new Harmony("kastrel.archipelago.bridge").Patch(method, before, new HarmonyMethod(typeof(Plugin).GetMethod("OnTrigger")));
            }
            else if (t.StartsWith("scene:"))
            {
                var scene = t.Substring(6);
                UnityEngine.SceneManagement.SceneManager.sceneLoaded += (s, mode) => { if (s.name == scene) Fire(); };
            }
            else
            {
                Fire();
            }
            armed = true;
            Plugin.Log.LogInfo("Archipelago bridge ready (" + t + ").");
        }

        /// <summary>
        /// Runs inside the trigger method's prefix, so before the game and the mod act on it.
        /// Must never throw into the game.
        /// </summary>
        public void Before()
        {
            if (Ins == null) return;
            try
            {
                if (script == null) script = new Script(Ins.Values);
                string problem;
                foreach (var g in Ins.BeforeGuard)
                    if (!script.Check(g, out problem)) return;
                foreach (var s in Ins.BeforeSteps) script.Run(s);
                Plugin.Log.LogInfo("Archipelago bridge: this save now connects through " + Ins.Values["host"] + ":" + Ins.Values["port"] + ".");
            }
            catch (Exception e)
            {
                Plugin.Log.LogError("Archipelago bridge could not prepare the save: " + Describe(e));
            }
        }

        public void Fire()
        {
            if (pending || Ins == null) return;
            pending = true;
            fireAt = Now + Ins.Delay;
            deadline = fireAt + Ins.Timeout;
        }

        void Step()
        {
            if (Now < fireAt) return;
            string problem;
            foreach (var w in Ins.Wait)
            {
                if (script.Check(w, out problem)) continue;
                if (Now > deadline)
                {
                    pending = false;
                    Plugin.Log.LogWarning("Archipelago bridge timed out waiting for: " + w + (problem == null ? "" : " (" + problem + ")"));
                }
                return;
            }
            pending = false;
            foreach (var g in Ins.Guard)
            {
                if (script.Check(g, out problem)) continue;
                Plugin.Log.LogInfo("Archipelago bridge: nothing to do (" + g + ").");
                return;
            }
            Plugin.Log.LogInfo("Connecting to " + Ins.Values["host"] + ":" + Ins.Values["port"] + " as " + Ins.Values["slot"] + ".");
            foreach (var s in Ins.Steps) script.Run(s);
        }

        static string Describe(Exception e)
        {
            while (e is TargetInvocationException && e.InnerException != null) e = e.InnerException;
            return e.GetType().Name + ": " + e.Message;
        }
    }
}
