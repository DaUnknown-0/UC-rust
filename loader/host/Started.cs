// Tells the switch between the C# and the Rust mods (loader/switch) how the start went. Copyright (C) 2026 DaUnknown-0, GPL-3.0-or-later.
using System;
using BepInEx;

namespace TorRust;

/// <summary>Does nothing when the Rust mods were not put in place by the switch.</summary>
public static class Started
{
    private static int seen;

    /// <summary>Asked once a second by the first Rust mod. True: no need to ask again. The menu has to stand for two seconds,
    /// a crash while it is being built still counts as a failed start.</summary>
    public static bool Look()
    {
        if (UnityEngine.SceneManagement.SceneManager.GetActiveScene().name != "MainMenu" || ++seen < 3) return false;
        Write(s => { if (s["failed"] == "") s["start"] = "ok"; });
        return true;
    }

    /// <summary>For the Mod Manager: the plugin that is loaded under this GUID is one of ours.</summary>
    public static bool IsRust(string guid) => BepInEx.Unity.IL2CPP.IL2CPPChainloader.Instance.Plugins.TryGetValue(guid, out var p) && p.Instance is RustPlugin;

    /// <summary>A mod could not be started: the next start brings the originals back and says why.</summary>
    internal static void Failed(string mod, string why) => Write(s => { if (s["failed"] == "") s["failed"] = $"{mod}: {why}"; });

    private static void Write(Action<RustState> change)
    {
        try
        {
            var s = new RustState(Paths.BepInExRootPath);
            if (!s.Active) return;
            change(s);
            s.Save();
        }
        catch (Exception e) { Host.Plugins[0].Log.LogWarning($"[RustSwitch] {e.Message}"); }
    }
}
