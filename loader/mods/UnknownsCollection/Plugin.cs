// Loader only: BepInEx needs a .NET plugin, the mod itself is native/uc.dll. Copyright (C) 2026 DaUnknown-0, GPL-3.0-or-later.
using BepInEx;

namespace UnknownsCollection;

[BepInPlugin("com.tormod.unknownscollection", "Unknown's Collection", "2.0.0")]
[BepInProcess("Among Us.exe")]
[BepInDependency("me.eisbison.theotherroles")]
public class UnknownsCollectionPlugin : TorRust.RustPlugin
{
    protected override string Native => "uc";
}
