// The roles as others know them: who has it (`Native.Seat` writes it), how a host gives it away or takes it (255), what cleans up after it, and
// "am I this one?". Classes without a player only have fields a stream guard looks for; what they stood for is hidden by the native part itself
// (`stream::hide`), so they stay empty. Copyright (C) 2026 DaUnknown-0, GPL-3.0-or-later.
using System.Collections.Generic;
using TheOtherRoles;
using TheOtherRoles.Objects;
using UnityEngine;
using static UnknownsCollection.Native;

namespace UnknownsCollection;

// ---- Impostors
public static class Tesla { public static PlayerControl tesla; public static bool active; public static void SendSetTesla(byte id) => Give("tesla", id); public static void SendClear() => Clean("tesla"); }
public static class Saboteur
{
    public static PlayerControl saboteur; public static bool active;
    /// <summary>The search of the crew: a mod with a view of its own gives it a key, by the name of this field.</summary>
    private static CustomButton searchButton;
    public static void SendSetSaboteur(byte id) => Give("saboteur", id);
    public static void SendClear() { }
    public static void SendClearSabotage() => Clean("saboteur");
    internal static bool IsLocalSaboteur() => Mine(active, saboteur);
}
public static class Poisoner { public static PlayerControl poisoner; public static bool active; public static void SendSetPoisoner(byte id) => Give("poisoner", id); }
public static class Silencer
{
    public static PlayerControl silencer; public static bool active; public static int marksLeftThisRound;
    public static void SendSetSilencer(byte id) => Give("silencer", id);
    public static void SendClearSilences() => Clean("silencer");
}
public static class Illusionist
{
    public static PlayerControl illusionist; public static bool active; private static object recordIndicatorText;
    public static void SendSetIllusionist(byte id) => Give("illusionist", id);
    public static void SendDespawnClone() => Clean("illusionist");
    public static bool IsLocalIllusionist() => Mine(active, illusionist);
}
public static class Maniac { public static PlayerControl maniac; public static bool active; public static void SendSetManiac(byte id) => Give("maniac", id); internal static void SendClear() => Clean("maniac"); }
public static class Shade { public static PlayerControl shade; public static bool active; private static object bodyMarkers; public static void SendSetShade(byte id) => Give("shade", id); public static bool IsLocalShade() => Mine(active, shade); }
public static class Manipulator { public static PlayerControl manipulator; public static bool active; public static void SendSetManipulator(byte id) => Give("manipulator", id); public static bool IsLocalManipulator() => Mine(active, manipulator); }
public static class Auditor { public static PlayerControl auditor; public static bool active; public static void SendSetAuditor(byte id) => Give("auditor", id); public static bool IsLocalAuditor() => Mine(active, auditor); }
public static class Hypnotist { public static PlayerControl hypnotist; public static bool active; public static void SendSet(byte id) => Give("hypnotist", id); public static bool IsLocalHypnotist() => Mine(active, hypnotist); }
public static class Skinwalker
{
    public static PlayerControl skinwalker; public static bool active;
    public static void SendSet(byte id) => Give("skinwalker", id);
    public static bool IsLocalSkinwalker() => Mine(active, skinwalker);
    public static bool IsDisguised(PlayerControl p) => Is(4, p);
}
public static class CursedPirate { public static PlayerControl pirate; public static bool active; private static object mapPoints; public static void SendSet(byte id) => Give("cursed_pirate", id); public static bool IsLocalPirate() => Mine(active, pirate); }
public static class Faker { public static PlayerControl faker; public static bool active; public static void SendSet(byte id) => Give("faker", id); }
public static class Mistweaver { public static PlayerControl mistweaver; public static bool active; public static void SendSet(byte id) => Give("mistweaver", id); }
public static class Werewolf
{
    public static PlayerControl werewolf; public static bool active;
    /// <summary>The beast, the night of the howl; written by the native part</summary>
    public static bool wolfForm, howlNight;
    /// <summary>When the beast ends. Others may move it, the native part looks here while he is one.</summary>
    private static float formEndTime;
    /// <summary>Its option, once there are options</summary>
    public static CustomOption FormDuration;
    public static void SendSetWerewolf(byte id, byte variant) => Give("werewolf", id, variant);
    public static bool IsLocalWerewolf() => Mine(active, werewolf);
    public static bool WolfDarkActive() => active && (wolfForm || howlNight) && UCPromotion.IsAlive(werewolf);
    private static float TorchRadius(ShipStatus ship) => Torch?.Invoke(ship) ?? 0f;
}

// ---- crew
public static class Siphoner { public static PlayerControl siphoner; public static bool active; public static void SendSetSiphoner(byte id) => Give("siphoner", id); public static bool IsLocalSiphoner() => Mine(active, siphoner); }
public static class Witness { public static PlayerControl witness; public static bool active; public static void SendSetWitness(byte id) => Give("witness", id); }
public static class Scout
{
    public static PlayerControl scout; public static bool active;
    /// <summary>Hard to see right now; written by the native part</summary>
    public static bool abilityActive;
    public static void SendSetScout(byte id) => Give("scout", id);
    public static void SendDeactivate() => Clean("scout");
    public static bool IsLocalScout() => Mine(active, scout);
}
public static class Beacon { public static PlayerControl beacon; public static bool active; public static void SendSetBeacon(byte id) => Give("beacon", id); public static bool IsLocalBeacon() => Mine(active, beacon); }
public static class King { public static PlayerControl king; public static bool active; public static void SendSet(byte id, byte advisor) => Give("king", id, advisor); }
public static class Paramedic { public static PlayerControl paramedic; public static bool active; public static void SendSet(byte id) => Give("paramedic", id); }
public static class Surveyor { public static PlayerControl surveyor; public static bool active; private static object hudText; public static void SendSet(byte id) => Give("surveyor", id); public static bool IsLocalSurveyor() => Mine(active, surveyor); }
public static class Mixer { public static PlayerControl mixer; public static bool active; public static void SendSet(byte id) => Give("mixer", id); }
public static class Bellringer { public static PlayerControl bellringer; public static bool active; private static object bells, notice; public static void SendSet(byte id) => Give("bellringer", id); private static bool IsLocalBellringer() => Mine(active, bellringer); }
public static class Judge { public static readonly List<PlayerControl> judges = new(); public static bool active => judges.Count > 0; public static void SendSet(IList<byte> ids) => Ask("judges", ids); }
public static class Hunter
{
    public static PlayerControl hunter; public static bool active;
    private static void SendSetHunter(byte id, bool naturalGuesser) => Give("hunter", id, naturalGuesser);
    public static void SendClearHunter() => Give("hunter", byte.MaxValue);
    public static bool IsLocalHunter() => Mine(active, hunter);
}
/// <summary>He wears his costume; written by the native part</summary>
public static class HunterFx { public static bool SkinAttached { get; internal set; } }

// ---- neutral
public static class Bug { public static PlayerControl bug; public static bool active; public static void SendSetBug(byte id) => Give("bug", id); }
public static class Follower { public static PlayerControl follower; public static bool active; public static void SendSetFollower(byte id) => Give("follower", id); public static bool IsLocalFollower() => Mine(active, follower); }
public static class Copycat { public static PlayerControl copycat; public static bool active; public static void SendSetCopycat(byte id) => Give("copycat", id); public static bool IsLocalCopycat() => Mine(active, copycat); }
public static class Collector { public static PlayerControl collector; public static bool active; public static void SendSetCollector(byte id) => Give("collector", id); public static bool IsLocalCollector() => Mine(active, collector); }
public static class Pelican { public static PlayerControl pelican; public static bool active; public static void SendSetPelican(byte id, byte variant) => Give("pelican", id, variant); public static bool IsLocalPelican() => Mine(active, pelican); }
public static class Necromancer { public static PlayerControl necromancer; public static bool active; public static void SendSetNecromancer(byte id) => Give("necromancer", id); }
public static class Stalker
{
    public static PlayerControl stalker; public static bool active; private static object meterText;
    /// <summary>His own light, not to be seen in a stream; written by the native part</summary>
    private static LightSource coneLight;
    public static void SendSet(byte id, byte target) => Give("stalker", id, target);
    public static bool IsLocalStalker() => Mine(active, stalker);
}
/// <summary>`promoted`: the first death makes no other one. The native part knows that as soon as somebody has the role.</summary>
public static class Poltergeist { public static PlayerControl poltergeist; public static bool active; private static bool promoted; public static void SendSetPoltergeist(byte id) => Give("poltergeist", id); public static bool IsLocalPoltergeist() => Mine(active, poltergeist); }

// ---- modifiers
public static class Gambler { public static PlayerControl gambler; public static bool active; public static void SendSetGambler(byte id) => Give("gambler", id); public static bool IsLocalGambler() => Mine(active, gambler); }
public static class VoidModifier { public static PlayerControl voidPlayer; public static bool active; public static void SendSet(byte id) => Give("void", id); }
public static class Sleepwalker { public static PlayerControl sleepwalker; public static bool active; private static object blackOverlay, wakeText; public static void SendSet(byte id) => Give("sleepwalker", id); public static bool IsLocalSleepwalker() => Mine(active, sleepwalker); }
public static class LastWords { public static PlayerControl carrier; public static bool active; private static object hintText; public static void SendSet(byte id) => Give("last_words", id); public static bool IsLocalCarrier() => Mine(active, carrier); }
public static class SixthSense { public static PlayerControl carrier; public static bool active; private static object vignette; public static void SendSet(byte id) => Give("sixth_sense", id); public static bool IsLocalCarrier() => Mine(active, carrier); }
public static class Colorblind { public static PlayerControl carrier; public static bool active; public static void SendSet(byte id) => Give("colorblind", id); public static bool IsLocalCarrier() => Mine(active, carrier); }
public static class Giant { public static PlayerControl giant; public static bool active; public static void SendSet(byte id) => Give("giant", id); }
public static class MuddyBoots { public static PlayerControl carrier; public static bool active; public static void SendSet(byte id) => Give("muddyboots", id); }

// ---- only looked for by a stream guard
public static class SaboteurTrap { private static object traps; }
public static class SaboteurKillFx { private static object markerGo; }
public static class SaboteurScanUI { private static object root; }
public static class CollectorRelics { private static object relics, bursts; }
public static class CollectorFx { private static object auraGo; }
public static class CopycatFx { private static object auraGo; }
public static class PoltergeistFx { private static object auraGo, channelGo, hexIndicatorGo; }
public static class SiphonerFx { private static object ringGo; }
public static class ManipulatorFx { private static object swirls; }
public static class FollowerFx { private static object effects; }
public static class WerewolfFx { private static object flares; }
public static class PelicanHud { private static object bellyIcon, bellyText, huntText; }
public static class GamblerUI { private static object panel, strip; }
public static class AuditorHud { private static object panel, notice; }
public static class BeaconFx { private static object badgeText, vignetteGo; }
public static class TeslaIndicator { private static object text, iconParts, selfText; }
public static class HypnotistView { private static object overlay; }
public static class ManiacDefuse { private static object panel; }
