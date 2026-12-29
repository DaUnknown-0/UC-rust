// TorRustSwitch: changes the mods between C# and Rust before BepInEx looks for plugins. Copyright (C) 2026 DaUnknown-0, GPL-3.0-or-later.
using System;
using System.Security.Cryptography;
using System.Text;
using System.Threading;
using BepInEx;
using BepInEx.Preloader.Core.Patching;

namespace TorRust
{
    [PatcherPluginInfo("com.tormod.rustswitch", "TOR Mods Rust Switch", "1.0.0")]
    public class Patcher : BasePatcher
    {
        private static Mutex running;
        public override void Initialize()
        {
            try
            {
                // A second copy of the game out of the same folder must not move the files of the first.
                string folder = Convert.ToHexString(MD5.HashData(Encoding.UTF8.GetBytes(Paths.BepInExRootPath.ToLowerInvariant())));
                running = new Mutex(true, "TorRustSwitch-" + folder, out bool first);
                if (first) Swap.AtStart(Paths.BepInExRootPath, Paths.PluginPath, s => Log.LogInfo(s));
                else Log.LogInfo("another copy of the game runs from this folder, nothing is changed");
            }
            catch (Exception e) { Log.LogError(e); }
        }
    }
}
