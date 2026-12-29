// What our other mods, as long as they are C#, use of this assembly: by reference, by reflection and with Harmony patches. Names, signatures and the
// names of parameters are fixed (tools/refs checks them against those mods). The work is done by the native part (mods/uc/base/src/facade.rs),
// which puts its functions into `Native`. A method marked with Stay is patched by others: the native part calls it at the moment the C# version did
// and goes on with what it gives back. Copyright (C) 2026 DaUnknown-0, GPL-3.0-or-later.
using System;
using System.Collections;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Runtime.CompilerServices;
using Hazel;
using TheOtherRoles;
using TheOtherRoles.Modules.CustomHats;
using UnityEngine;

namespace UnknownsCollection;

internal static class Native
{
    /// <summary>Neither inlined nor compiled anew: a Harmony patch on it stays.</summary>
    public const MethodImplOptions Stay = MethodImplOptions.NoInlining | MethodImplOptions.NoOptimization;
    /// <summary>A word and its arguments with tabs between them, for everything that is asked rarely</summary>
    public static Func<string, string> Call;
    /// <summary>0 alive, 1 lover, 2 crewmate without a role, 3 has a modifier, 4 looks like somebody else (Skinwalker)</summary>
    public static Func<int, PlayerControl, bool> About;
    public static Func<bool> Everyone, Enabled;
    public static Action Picks;
    public static Action<GameData, NetworkedPlayerInfo> Subtract;
    public static Func<string, Sprite> Picture;
    public static Func<ShipStatus, float> Torch;
    /// <summary>A full-body hat stays on the head when the player walks.</summary>
    public static Action<HatParent> Head;
    /// <summary>Three functions: open, read, close</summary>
    public static IntPtr Ogg;

    /// <summary>Whose option is it? Others find out by looking through the static fields of every assembly, for packets and for the list of settings.</summary>
    private static CustomOption[] options;
    public static void Options(string ids) { var mine = new HashSet<string>(ids.Split(',')); options = CustomOption.options.Where(o => mine.Contains(o.id.ToString())).ToArray(); }

    private static string Text(object x) => x switch
    {
        null => "", string s => s, bool b => b ? "1" : "0", IFormattable f => f.ToString(null, CultureInfo.InvariantCulture), IEnumerable l => string.Join(',', l.Cast<object>()), _ => x.ToString(),
    };
    public static string Ask(params object[] a) => Call?.Invoke(string.Join('\t', a.Select(Text))) ?? "";
    public static bool Yes(params object[] a) => Ask(a) == "1";
    public static string[] Lines(params object[] a) => Ask(a).Split('\n', StringSplitOptions.RemoveEmptyEntries);
    public static bool Is(int question, PlayerControl p) => About?.Invoke(question, p) ?? false;
    /// <summary>The host gives a role, 255 takes it away. Without `more` the native part finds what belongs to it by itself.</summary>
    public static void Give(string role, byte id, params object[] more) => Ask(more.Prepend(id).Prepend(role).Prepend("give").ToArray());
    /// <summary>What an ability has left behind is gone for everybody.</summary>
    public static void Clean(string role) => Ask("clean", role);
    public static bool Mine(bool active, PlayerControl p) => active && p != null && PlayerControl.LocalPlayer is { } me && me != null && me.PlayerId == p.PlayerId;

    /// <summary>Who has a role stands in two fields of its class: the first PlayerControl, and `active`.</summary>
    private static readonly Dictionary<string, (FieldInfo who, FieldInfo on)> Seats = typeof(Native).Assembly.GetTypes().Where(t => t.GetField("active") != null)
        .ToDictionary(t => t.Name.ToLowerInvariant(), t => (t.GetFields().First(f => f.FieldType == typeof(PlayerControl)), t.GetField("active")));
    /// <summary>Called whenever a role is given, taken or forgotten</summary>
    public static void Seat(string role, PlayerControl p)
    {
        if (!Seats.TryGetValue(role == "void" ? "voidmodifier" : role.Replace("_", ""), out var s)) return;
        s.who.SetValue(null, p);
        s.on.SetValue(null, p != null);
    }
    public static void Judges(string ids) { Judge.judges.Clear(); Judge.judges.AddRange(ids.Split(',', StringSplitOptions.RemoveEmptyEntries).Select(i => Helpers.playerById(byte.Parse(i))).Where(p => p != null)); }
    public static void Lost(byte player, int cause) => UCRoleLoss.Raise(player, (UCRoleLoss.Cause)cause);
    public static void Failed(string what, Exception e) => Ask("warn", $"{what}: {e}");
}

/// <summary>The message channel: others have modules of their own on it, the native part reads the first byte and hands theirs over.</summary>
public static class UCRpc
{
    public const byte CallId = 230;
    private static readonly Dictionary<byte, Action<MessageReader>> handlers = new();
    /// <summary>While a handler runs: who sent the message</summary>
    public static PlayerControl Sender { get; private set; }
    public static MessageWriter Begin(byte moduleId)
    {
        var w = AmongUsClient.Instance.StartRpcImmediately(PlayerControl.LocalPlayer.NetId, CallId, SendOption.Reliable, -1);
        w.Write(moduleId);
        return w;
    }
    public static void Register(byte moduleId, Action<MessageReader> handler) { if (handler == null) return; handlers[moduleId] = handler; Native.Ask("module", moduleId); }
    internal static void Receive(byte module, MessageReader reader, PlayerControl sender)
    {
        Sender = sender;
        try { handlers[module](reader); } finally { Sender = null; }
    }
    private static bool FromHost => Sender != null && AmongUsClient.Instance is { } c && c != null && Sender.OwnerId == c.HostId;
    private static bool Refuse(string kind, string what) { Native.Ask("warn", $"[UCRpc] {kind} message '{what}' from player {(Sender == null ? "?" : Sender.PlayerId)} - ignored."); return false; }
    public static bool RequireHost(string what) => FromHost || Refuse("host-only", what);
    public static bool RequireOwnerOrHost(PlayerControl owner, string what) => FromHost || owner != null && Sender != null && Sender.PlayerId == owner.PlayerId || Refuse("owner-only", what);
}

public static class UCFx
{
    /// <summary>How many ticks there are; the native part reads it in every frame.</summary>
    private static int ticking;
    private static readonly List<Action> ticks = new(), resets = new();
    public static Sprite Dot => Native.Picture?.Invoke("dot");
    public static void RegisterTick(Action tick) { if (tick != null) { ticks.Add(tick); ticking = ticks.Count; } }
    public static void RegisterReset(Action reset) { if (reset != null) resets.Add(reset); }
    private static void Run(List<Action> all, string what) { for (int i = 0; i < all.Count; i++) try { all[i](); } catch (Exception e) { Native.Failed("[UCFx] " + what, e); } }
    internal static void RunTicks() => Run(ticks, "tick");
    internal static void RunResets() => Run(resets, "reset");
}
public static class UCAssets { public static Sprite OverlayWhite => Native.Picture?.Invoke("white"); }
public static class UCHats
{
    public static string HatIdOf(string hatName) => "hat_" + (hatName ?? "").Replace(' ', '_');
    // private in the original as well: others take these three by their names for hats of their own
    private static object Internal(Func<Type, object> of) { try { return of(typeof(CustomHatManager)); } catch { return null; } }
    private static string ResolveHatsDirectory() => Internal(t => t.GetProperty("HatsDirectory", BindingFlags.NonPublic | BindingFlags.Static)?.GetValue(null)) is string { Length: > 0 } s
        ? s : Path.Combine(Path.GetDirectoryName(Application.dataPath), CustomHatManager.ResourcesDirectory);
    /// <summary>Hats whose name is taken leave the list.</summary>
    private static bool Register(List<CustomHat> hats)
    {
        if (Internal(t => t.GetField("UnregisteredHats", BindingFlags.NonPublic | BindingFlags.Static)?.GetValue(null)) is not List<CustomHat> all) { Native.Ask("warn", "[Hats] The Other Roles has no list for hats - those of another mod are skipped."); return false; }
        foreach (var hat in hats.Where(h => all.Any(o => o?.Name == h.Name)).ToList()) { hats.Remove(hat); Native.Ask("warn", $"[Hats] a hat named '{hat.Name}' is already registered - that of another mod is skipped."); }
        all.AddRange(hats);
        return true;
    }
    private static void SetBounceNode(HatParent parentHat) => Native.Head?.Invoke(parentHat);
}
public static class UCLocalization { public static string ActiveCode { get; internal set; } = "en"; }
public static class UCRevealFx { private static object effects; public static void PlayReveal() => Native.Ask("reveal"); }

public static class TeslaVersionHandshake
{
    public static bool EveryoneHasMod() => Native.Everyone?.Invoke() ?? true;
    [MethodImpl(Native.Stay)] public static bool AnyUCRoleEnabled() => Native.Enabled?.Invoke() ?? false;
}

public static class UCPromotion
{
    private static readonly HashSet<string> NeutralPickers = new() { "Bug", "Follower", "Copycat", "Collector", "Pelican", "Necromancer", "Stalker" };
    public static bool IsClaimed(byte playerId) => Native.Yes("claimed", playerId);
    public static void Claim(byte playerId, bool suppressFx = false) => Native.Ask("claim", playerId, suppressFx);
    public static bool IsAlive(PlayerControl p) => Native.Is(0, p);
    public static bool IsLover(PlayerControl p) => Native.Is(1, p);
    public static bool IsPlainCrewmate(PlayerControl p) => Native.Is(2, p);
    [MethodImpl(Native.Stay)] public static bool HasAnyModifier(PlayerControl p) => Native.Is(3, p);
    [MethodImpl(Native.Stay)] public static void RunPicks() => Native.Picks?.Invoke();
}

/// <summary>The Role Draft. Our own roles are drafted by the native part, here lie those that others add to `Entries`.</summary>
public static class UCRoleDraft
{
    private class Entry { public byte id; public RoleInfo info; public bool impostor; public Func<CustomOption> rate, min; public Action<byte> mark; public Func<bool> gate; }
    private static List<Entry> entries;
    private static readonly HashSet<string> NeutralEntries = new() { "Bug", "Follower", "Copycat", "Collector", "Pelican", "Necromancer", "Stalker" };
    /// <summary>Number of the role, player who took it</summary>
    private static readonly Dictionary<byte, byte> pickedBy = new();

    [MethodImpl(Native.Stay)] private static List<Entry> Entries() => entries ??= new();
    private static Entry Make(byte id, string name, Color color, string desc, bool impostor, Func<CustomOption> rateOpt, Func<CustomOption> minOpt, Action<byte> mark, Func<bool> gate = null) => new()
        { id = id, info = new RoleInfo(name, color, desc, desc, (RoleId)id, NeutralEntries.Contains(name)), impostor = impostor, rate = rateOpt, min = minOpt, mark = mark, gate = gate };
    [MethodImpl(Native.Stay)] public static bool DraftWillRun() => CustomOptionHolder.isDraftMode?.getBool() ?? false;

    /// <summary>The chance, 0 when it cannot be had in this lobby</summary>
    private static int Chance(Entry e)
    {
        try { return DraftWillRun() && TeslaVersionHandshake.EveryoneHasMod() && int.Parse(Native.Ask("players")) >= (e.min()?.getFloat() ?? 6f) && e.gate?.Invoke() != false ? e.rate()?.getSelection() ?? 0 : 0; }
        catch (Exception x) { Native.Failed("[UCRoleDraft] " + e.info.name, x); return 0; }
    }
    internal static void Offer() { pickedBy.Clear(); foreach (var e in Entries()) if (Chance(e) > 0) RoleInfo.allRoleInfos.Add(e.info); }
    internal static void RemoveAll() { pickedBy.Clear(); foreach (var e in Entries()) RoleInfo.allRoleInfos.Remove(e.info); }
    internal static void Rates(Dictionary<byte, int> impostors, Dictionary<byte, int> crew)
    {
        foreach (var e in Entries())
        {
            var to = e.impostor ? impostors : crew;
            if (to == null) continue;
            int chance = Chance(e);
            if (pickedBy.ContainsKey(e.id)) to[e.id] = 0; else if (chance > 0) to[e.id] = chance; else to.Remove(e.id);
        }
    }
    /// <summary>False: not one of these</summary>
    internal static bool Take(byte number, byte player)
    {
        var e = Entries().Find(e => e.id == number);
        if (e == null) return false;
        if (pickedBy.TryAdd(number, player) || pickedBy[number] == player) e.mark(player);
        else Native.Ask("warn", $"[Draft] {e.info.name} was already taken by player {pickedBy[number]}, player {player} does not get it as well.");
        return true;
    }
}

/// <summary>The grid of the Guesser: entries that others add to ours for the time of a meeting.</summary>
public static class UCGuesser
{
    [MethodImpl(Native.Stay)] internal static RoleInfo[] AllInfos() => Array.Empty<RoleInfo>();
    [MethodImpl(Native.Stay)] private static void Sync(bool add) { }
    private static void SetEntry(RoleInfo ri, bool want, RoleInfo after)
    {
        var all = RoleInfo.allRoleInfos;
        if (!want) all.Remove(ri); else if (!all.Contains(ri)) all.Insert(all.IndexOf(after) is >= 0 and var i ? i + 1 : all.Count, ri);
    }
    internal static List<RoleInfo> Foreign() => AllInfos().ToList();
}

public static class UCTaskCount
{
    public static void ExpectRecomplete(byte pid, IEnumerable<uint> ids) { if (ids != null) Native.Ask("expect", pid, ids); }
    internal static void Subtract(GameData gd, NetworkedPlayerInfo data) { if (gd != null && data != null) Native.Subtract?.Invoke(gd, data); }
}
public static class UCWinners
{
    /// <summary>The list on the end screen has no player numbers: name and colour together</summary>
    public static bool IsSameWinner(CachedPlayerData cached, NetworkedPlayerInfo player) =>
        cached != null && player != null && cached.PlayerName == player.PlayerName && (player.DefaultOutfit is not { } o || cached.ColorId == o.ColorId);
}
/// <summary>Host only: this player just lost his role.</summary>
public static class UCRoleLoss
{
    public enum Cause : byte { Sidekick, Eraser, Mixer, Shifter }
    public static event Action<byte, Cause> Lost;
    internal static void Raise(byte playerId, Cause cause)
    {
        foreach (var one in Lost?.GetInvocationList() ?? Array.Empty<Delegate>()) try { ((Action<byte, Cause>)one)(playerId, cause); } catch (Exception e) { Native.Failed("[RoleLoss] a listener", e); }
    }
}

public static class UCEvents
{
    public static string BugCrashNow() => Native.Ask("crash");
    public static string ManiacDefuse(byte playerId) => Native.Ask("defuse", playerId);
}
/// <summary>What a host tool sets for single players. The host sends it, false: it could not be sent.</summary>
public static class PlayerTuning
{
    public static bool SendSetTuning(byte pid, float speed, float cooldown, bool noVent, bool canVent = false) => Native.Yes("tune", pid, speed, cooldown, noVent, canVent);
    public static bool SendClear(byte pid) => Native.Yes("untune", pid);
    public static bool SendSetTasks(byte pid, byte[] taskIds) => Native.Yes("tasks", pid, taskIds);
    public static bool SendScrubTorRoles(byte pid) => Native.Yes("scrub", pid);
    public static bool SendSetFaction(byte pid, bool impostor) => Native.Yes("faction", pid, impostor);
    public static bool SendRevive(byte pid) => Native.Yes("revive", pid);
    public static bool SendArmKillFx(byte victimId, byte kind) => Native.Yes("killfx", victimId, kind);
    public static bool SendSetLook(byte pid, byte part, string id) => Native.Yes("look", pid, part, id);
    public static string DescribeTune(byte pid) => Native.Ask("tuned", pid);
    public static string TaskSummary(byte pid) => Native.Ask("tasksdone", pid);
    /// <summary>"index|kind|name|room"</summary>
    public static string[] TaskCatalog() => Native.Lines("taskcatalog");
    public static byte[] BuildTaskSelection(int common, int shortTasks, int longTasks) => Native.Ask("randomtasks", common, shortTasks, longTasks).Split(',', StringSplitOptions.RemoveEmptyEntries).Select(byte.Parse).ToArray();
    public static string[] KillFxKindNames() => Native.Lines("killfxnames");
    /// <summary>"productId|name"</summary>
    public static string[] LookCatalog(byte part) => Native.Lines("looks", part);
}
