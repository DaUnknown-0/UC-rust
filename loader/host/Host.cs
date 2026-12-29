// TorRustHost - the managed rest of the Rust mods. Copyright (C) 2026 DaUnknown-0, GPL-3.0-or-later.
// BepInEx only loads .NET plugins, and The Other Roles is a .NET assembly: this file starts the native DLLs, lends them
// BepInEx' log and config, and makes native function pointers for .NET members on request. No mod logic lives here.
using System;
using System.Collections.Generic;
using System.IO;
using System.Reflection;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using System.Text;
using BepInEx;
using BepInEx.Configuration;
using BepInEx.Logging;
using BepInEx.Unity.IL2CPP;

namespace TorRust;

/// <summary>Base of every loader: the subclass carries the BepInEx attributes and the name of the native DLL.</summary>
public abstract class RustPlugin : BasePlugin
{
    protected abstract string Native { get; }
    public override void Load()
    {
        string dir = Path.GetDirectoryName(GetType().Assembly.Location)!;
        Host.Start(this, Path.Combine(dir, "native", Native + ".dll"));
    }
}

public static unsafe class Host
{
    [StructLayout(LayoutKind.Sequential)]
    internal struct Text { public byte* P; public int N; public override string ToString() => N <= 0 ? "" : Encoding.UTF8.GetString(P, N); }

    [StructLayout(LayoutKind.Sequential)]
    private struct Api
    {
        public uint Version; public int* Failed;
        public delegate* unmanaged[Cdecl]<uint, uint, byte*, int, void> Log;
        public delegate* unmanaged[Cdecl]<byte*, int, int> LastError;
        public delegate* unmanaged[Cdecl]<int, byte*, int, int> Path;
        public delegate* unmanaged[Cdecl]<uint, Text, Text, Text, Text, int, Text, uint> CfgBind;
        public delegate* unmanaged[Cdecl]<uint, byte*, int, int> CfgGet;
        public delegate* unmanaged[Cdecl]<uint, Text, void> CfgSet;
        public delegate* unmanaged[Cdecl]<uint, uint, int, float, float, float, Text, Text, Text, void> Manager;
        public delegate* unmanaged[Cdecl]<IntPtr, void> Free;
        public delegate* unmanaged[Cdecl]<IntPtr, IntPtr> Clone;
        public delegate* unmanaged[Cdecl]<Text, IntPtr> Bind;
        public delegate* unmanaged[Cdecl]<IntPtr, IntPtr, int, IntPtr> Action;
        public delegate* unmanaged[Cdecl]<uint, Text, Handler*, Handler*, Handler*, int> Patch;
        public delegate* unmanaged[Cdecl]<IntPtr, IntPtr, int> Same;
        public delegate* unmanaged[Cdecl]<Text, IntPtr> DataGet;
        public delegate* unmanaged[Cdecl]<Text, IntPtr, void> DataSet;
        public delegate* unmanaged[Cdecl]<int, void> Batch;
        public delegate* unmanaged[Cdecl]<int> Epoch;
        public delegate* unmanaged[Cdecl]<IntPtr*, int, int> Wrappers;
        public int* CfgSerial;
        public delegate* unmanaged[Cdecl]<Text, IntPtr, IntPtr, IntPtr> Delegate;
        /// <summary>A place all native DLLs share: where The Other Roles in Rust answers. Null while there is only the original.</summary>
        public IntPtr* Own;
        /// <summary>Since version 2: the word with this name that all native DLLs share, zero at first</summary>
        public delegate* unmanaged[Cdecl]<Text, IntPtr*> Slot;
        // Only ever add here, at the end, and count Version up: the newest host is installed, and mods of any age use it.
    }
    [StructLayout(LayoutKind.Sequential)]
    internal struct Handler { public IntPtr Code; public int Priority; }

    private static Api* api;
    internal static int* Failed;
    private static IntPtr* Own;
    private static string lastError = "";
    internal static readonly List<BasePlugin> Plugins = new();
    private static readonly List<ConfigEntryBase> Entries = new() { null };
    private static readonly HashSet<ConfigFile> Watched = new();
    private static readonly Dictionary<string, ConfigFile> ExtraFiles = new();

    internal static void Start(BasePlugin plugin, string file)
    {
        Heap(plugin, "before");
        if (api == null) Connect();
        Plugins.Add(plugin);
        IntPtr lib;
        int ok;
        try
        {
            lib = NativeLibrary.Load(file);
            var load = (delegate* unmanaged[Cdecl]<Api*, uint, Text, int>)NativeLibrary.GetExport(lib, "rustmod_load");
            byte[] name = Encoding.UTF8.GetBytes(plugin.GetType().Assembly.GetName().Name!); // several mods may live in one native DLL
            using (new OneSave(plugin.Config)) using (new OneSave(TorConfig())) fixed (byte* p = name) ok = load(api, (uint)Plugins.Count - 1, new Text { P = p, N = name.Length });
        }
        catch (Exception e) { Started.Failed(plugin.GetType().Assembly.GetName().Name, e.Message); throw; }
        Heap(plugin, "after");
        if (ok == 0) { plugin.Log.LogError("the native part did not start"); Started.Failed(plugin.GetType().Assembly.GetName().Name, "the native part did not start"); return; }
        if (Libraries.Count == 0) IL2CPPChainloader.Instance.Finished += AllLoaded;
        if (!Libraries.Contains(lib)) Libraries.Add(lib);
    }

    /// <summary>All plugins are there. First every DLL says what it wants (which methods it patches), then every one of them does its part of
    /// what came together: a method that several mods patch gets a single detour.</summary>
    private static void AllLoaded()
    {
        foreach (var lib in Libraries) ((delegate* unmanaged[Cdecl]<void>)NativeLibrary.GetExport(lib, "rustmod_ready"))();
        foreach (var lib in Libraries) if (NativeLibrary.TryGetExport(lib, "rustmod_go", out var go)) ((delegate* unmanaged[Cdecl]<void>)go)();
        Heap(Plugins[^1], "ready");
        Wrapping.Tidy();
    }
    private static readonly List<IntPtr> Libraries = new();
    private static readonly Dictionary<string, IntPtr> Slots = new();
    [UnmanagedCallersOnly(CallConvs = new[] { typeof(CallConvCdecl) })]
    private static IntPtr* Slot(Text name)
    {
        string n = name.ToString();
        lock (Slots)
        {
            if (!Slots.TryGetValue(n, out var at)) Slots[n] = at = (IntPtr)NativeMemory.AllocZeroed((nuint)sizeof(IntPtr));
            return (IntPtr*)at;
        }
    }

    private static ConfigFile TorConfig() => IL2CPPChainloader.Instance.Plugins.TryGetValue("me.eisbison.theotherroles", out var i) && i.Instance is BasePlugin p ? p.Config : null;
    /// <summary>BepInEx writes the whole file after every new entry. A mod with hundreds of options needs that once, at the end.</summary>
    private readonly struct OneSave : IDisposable
    {
        private readonly ConfigFile file; private readonly int before; private readonly EventHandler<SettingChangedEventArgs> seen; private readonly bool[] changed;
        public OneSave(ConfigFile f)
        {
            file = f != null && f.SaveOnConfigSet ? f : null; before = f?.Count ?? 0;
            var flag = changed = new bool[1];
            seen = (_, _) => flag[0] = true;
            if (file != null) { file.SaveOnConfigSet = false; file.SettingChanged += seen; }
        }
        public void Dispose()
        {
            if (file == null) return;
            file.SaveOnConfigSet = true; file.SettingChanged -= seen;
            if (changed[0] || file.Count != before) file.Save();
        }
    }

    private static void Connect()
    {
        Failed = (int*)NativeMemory.AllocZeroed(4);
        Own = (IntPtr*)NativeMemory.AllocZeroed((nuint)sizeof(IntPtr));
        api = (Api*)NativeMemory.AllocZeroed((nuint)sizeof(Api));
        *api = new Api
        {
            Version = 2, Failed = Failed, Log = &Log, LastError = &LastError, Path = &PathOf, CfgBind = &CfgBind, CfgGet = &CfgGet, CfgSet = &CfgSet,
            Manager = &Manager, Free = &Free, Clone = &Clone, Bind = &Bind, Action = &MakeAction, Patch = &Patch, Same = &Same, DataGet = &DataGet, DataSet = &DataSet,
            Batch = &Batch, Epoch = &Epoch, Wrappers = &Wrappers, CfgSerial = (int*)NativeMemory.AllocZeroed(4), Delegate = &MakeDelegate, Own = Own, Slot = &Slot,
        };
    }

    internal static void Fail(Exception e) { lastError = (e is TargetInvocationException { InnerException: { } i } ? i : e).ToString(); *Failed = 1; }

    private static int Give(string s, byte* buf, int cap)
    {
        int n = Encoding.UTF8.GetByteCount(s);
        if (n <= cap) fixed (char* c = s) Encoding.UTF8.GetBytes(c, s.Length, buf, cap);
        return n;
    }

    [UnmanagedCallersOnly(CallConvs = new[] { typeof(CallConvCdecl) })]
    private static void Log(uint plugin, uint level, byte* p, int n) { try { Plugins[(int)plugin].Log.Log((LogLevel)level, Encoding.UTF8.GetString(p, n)); } catch { } }
    [UnmanagedCallersOnly(CallConvs = new[] { typeof(CallConvCdecl) })]
    private static int LastError(byte* buf, int cap) => Give(lastError, buf, cap);
    [UnmanagedCallersOnly(CallConvs = new[] { typeof(CallConvCdecl) })]
    private static int PathOf(int which, byte* buf, int cap) => Give(which switch { 0 => Paths.ConfigPath, 1 => Paths.PluginPath, 2 => Paths.BepInExRootPath, _ => Paths.GameRootPath }, buf, cap);

    [UnmanagedCallersOnly(CallConvs = new[] { typeof(CallConvCdecl) })]
    private static uint CfgBind(uint plugin, Text section, Text key, Text def, Text about, int kind, Text range)
    {
        try
        {
            var c = Plugins[(int)plugin].Config;
            string s = section.ToString(), k = key.ToString(), d = def.ToString();
            // "@treats|Section": the mod keeps these in <its config>.treats.cfg, the file of its C# version
            if (s.StartsWith('@') && s.IndexOf('|') is var bar && bar > 1)
            {
                string file = Path.ChangeExtension(c.ConfigFilePath, s[1..bar] + ".cfg");
                if (!ExtraFiles.TryGetValue(file, out c)) ExtraFiles[file] = c = new ConfigFile(file, true);
                s = s[(bar + 1)..];
            }
            if (Watched.Add(c)) c.SettingChanged += (_, _) => ++*api->CfgSerial;
            var inv = System.Globalization.CultureInfo.InvariantCulture;
            var r = range.N > 0 ? range.ToString().Split(';') : null;
            var a = new ConfigDescription(about.ToString(), r == null ? null : kind == 1 ? new AcceptableValueRange<int>(int.Parse(r[0], inv), int.Parse(r[1], inv)) : new AcceptableValueRange<float>(float.Parse(r[0], inv), float.Parse(r[1], inv)));
            Entries.Add(kind switch
            {
                0 => c.Bind(s, k, d == "true", a),
                1 => c.Bind(s, k, int.Parse(d, inv), a),
                2 => c.Bind(s, k, float.Parse(d, inv), a),
                4 => c.Bind(s, k, Enum.Parse<UnityEngine.KeyCode>(d), a),
                _ => c.Bind(s, k, d, a),
            });
            return (uint)Entries.Count - 1;
        }
        catch (Exception e) { Fail(e); return 0; }
    }
    [UnmanagedCallersOnly(CallConvs = new[] { typeof(CallConvCdecl) })]
    private static int CfgGet(uint h, byte* buf, int cap)
    {
        var v = h == 0 ? null : Entries[(int)h].BoxedValue;
        return Give(v switch { bool b => b ? "true" : "false", UnityEngine.KeyCode k => ((int)k).ToString(), IFormattable f => f.ToString(null, System.Globalization.CultureInfo.InvariantCulture), _ => v?.ToString() ?? "" }, buf, cap);
    }
    [UnmanagedCallersOnly(CallConvs = new[] { typeof(CallConvCdecl) })]
    private static void CfgSet(uint h, Text text)
    {
        if (h == 0) return;
        var e = Entries[(int)h];
        try { string s = text.ToString(); if (e.SettingType == typeof(string)) e.BoxedValue = s; else if (e.SettingType == typeof(UnityEngine.KeyCode)) e.BoxedValue = (UnityEngine.KeyCode)int.Parse(s); else e.SetSerializedValue(s); } catch (Exception x) { Fail(x); }
    }

    /// <summary>Same entries as ModManagerRegistry.RegisterMod in Forgotten Fixes, which reads them from the AppDomain.</summary>
    [UnmanagedCallersOnly(CallConvs = new[] { typeof(CallConvCdecl) })]
    private static void Manager(uint plugin, uint enabled, int running, float r, float g, float b, Text owner, Text repo, Text version)
    {
        try
        {
            var info = MetadataHelper.GetMetadata(Plugins[(int)plugin]);
            var data = new Dictionary<string, object>
            {
                { "Guid", info.GUID }, { "Name", info.Name }, { "Version", Version.Parse(version.ToString()) }, { "RepositoryOwner", owner.ToString() },
                { "RepositoryName", repo.ToString() }, { "ButtonColor", new UnityEngine.Color(r, g, b) }, { "Enabled", Entries[(int)enabled] }, { "RuntimeEnabled", running != 0 },
            };
            AppDomain.CurrentDomain.SetData($"ModManager.RegisteredMod.{info.GUID}", data);
            var manifest = AppDomain.CurrentDomain.GetData("ModManager.Manifest") as List<string> ?? new List<string>();
            if (!manifest.Contains(info.GUID)) { manifest.Add(info.GUID); AppDomain.CurrentDomain.SetData("ModManager.Manifest", manifest); }
        }
        catch (Exception e) { Plugins[(int)plugin].Log.LogError($"mod manager: {e}"); }
    }

    [UnmanagedCallersOnly(CallConvs = new[] { typeof(CallConvCdecl) })]
    private static void Free(IntPtr h) { if (h != IntPtr.Zero) GCHandle.FromIntPtr(h).Free(); }
    [UnmanagedCallersOnly(CallConvs = new[] { typeof(CallConvCdecl) })]
    private static IntPtr Clone(IntPtr h) => ToHandle(FromHandle(h));
    public static IntPtr ToHandle(object o) => o == null ? IntPtr.Zero : GCHandle.ToIntPtr(GCHandle.Alloc(o));
    public static object FromHandle(IntPtr h) => h == IntPtr.Zero ? null : ((int)h & 2) != 0 ? FromRust(h) : GCHandle.FromIntPtr(h).Target;
    /// <summary>A text, a number or a function of The Other Roles in Rust, on its way into .NET: its twin here</summary>
    private static object FromRust(IntPtr h)
    {
        var made = ((delegate* unmanaged[Cdecl]<IntPtr, IntPtr>)((IntPtr*)*Own)[3])(h);
        if (made == IntPtr.Zero) throw new InvalidOperationException("this object of The Other Roles is only known in Rust");
        var g = GCHandle.FromIntPtr(made); var o = g.Target; g.Free();
        return o;
    }

    /// <summary>With RUSTMOD_HEAP=1: what lives in the .NET heap at this moment</summary>
    public static void Heap(BasePlugin p, string when) { if (HeapOn) p.Log.LogInfo($"[heap] {when}: {GC.GetTotalMemory(true) / 1024} KB"); }
    private static readonly bool HeapOn = Environment.GetEnvironmentVariable("RUSTMOD_HEAP") != null;
    /// <summary>With RUSTMOD_PROF=1: reports what took long while starting</summary>
    private readonly struct Lap : IDisposable
    {
        private static readonly bool On = Environment.GetEnvironmentVariable("RUSTMOD_PROF") != null;
        private static double sum; private static int n;
        private readonly long from; private readonly Text what;
        public Lap(Text t) { what = t; from = On ? System.Diagnostics.Stopwatch.GetTimestamp() : 0; }
        public void Dispose()
        {
            if (!On) return;
            double ms = (System.Diagnostics.Stopwatch.GetTimestamp() - from) * 1e3 / System.Diagnostics.Stopwatch.Frequency;
            sum += ms; n++;
            if (n % 100 == 0) Heap(Plugins[^1], n + " bindings");
            if (ms > 4 || n % 50 == 0) Plugins[^1].Log.LogInfo($"[lap] {ms:0.0} ms for {what.ToString().Replace('\n', ' ')} ({n} so far, {sum:0} ms)");
        }
    }
    [UnmanagedCallersOnly(CallConvs = new[] { typeof(CallConvCdecl) })]
    private static IntPtr Bind(Text what) { using var lap = new Lap(what); try { return Thunks.Make(what.ToString()); } catch (Exception e) { Fail(e); *Failed = 0; return IntPtr.Zero; } }
    [UnmanagedCallersOnly(CallConvs = new[] { typeof(CallConvCdecl) })]
    private static int Patch(uint plugin, Text target, Handler* pre, Handler* post, Handler* fin)
    {
        try { ManagedPatch.Apply(MetadataHelper.GetMetadata(Plugins[(int)plugin]).GUID, target.ToString(), pre, post, fin); return 1; } catch (Exception e) { Fail(e); *Failed = 0; return 0; }
    }
    [UnmanagedCallersOnly(CallConvs = new[] { typeof(CallConvCdecl) })]
    private static void Batch(int open) { try { ManagedPatch.Batch(open != 0); } catch (Exception e) { Plugins[^1].Log.LogError(e); } }
    [UnmanagedCallersOnly(CallConvs = new[] { typeof(CallConvCdecl) })]
    private static int Epoch() => Wrapping.Epoch;
    [UnmanagedCallersOnly(CallConvs = new[] { typeof(CallConvCdecl) })]
    private static int Wrappers(IntPtr* to, int cap) { try { return Wrapping.List(to, cap); } catch (Exception e) { Plugins[^1].Log.LogError(e); return 0; } }

    [UnmanagedCallersOnly(CallConvs = new[] { typeof(CallConvCdecl) })]
    private static int Same(IntPtr a, IntPtr b) => ReferenceEquals(FromHandle(a), FromHandle(b)) ? 1 : 0;
    [UnmanagedCallersOnly(CallConvs = new[] { typeof(CallConvCdecl) })]
    private static IntPtr DataGet(Text key) => ToHandle(AppDomain.CurrentDomain.GetData(key.ToString()));
    [UnmanagedCallersOnly(CallConvs = new[] { typeof(CallConvCdecl) })]
    private static void DataSet(Text key, IntPtr v) => AppDomain.CurrentDomain.SetData(key.ToString(), FromHandle(v));

    [UnmanagedCallersOnly(CallConvs = new[] { typeof(CallConvCdecl) })]
    private static IntPtr MakeDelegate(Text type, IntPtr code, IntPtr ctx) { try { return ToHandle(NativeDelegate.Make(Thunks.Find(type.ToString()), code, ctx)); } catch (Exception e) { Fail(e); *Failed = 0; return IntPtr.Zero; } }

    private sealed class Callback
    {
        internal IntPtr Code, Ctx;
        internal void Run() => ((delegate* unmanaged[Cdecl]<IntPtr, void>)Code)(Ctx);
        internal bool Ask() => ((delegate* unmanaged[Cdecl]<IntPtr, int>)Code)(Ctx) != 0;
    }
    [UnmanagedCallersOnly(CallConvs = new[] { typeof(CallConvCdecl) })]
    private static IntPtr MakeAction(IntPtr code, IntPtr ctx, int kind)
    {
        var c = new Callback { Code = code, Ctx = ctx };
        return ToHandle(kind == 0 ? (Action)c.Run : (Func<bool>)c.Ask);
    }
}

/// <summary>Plain values as objects and back: AppDomain data and object[] of other mods.</summary>
public static class Box
{
    public static object Text(string v) => v;
    /// <summary>The plugin object of a native mod, in the order they came</summary>
    public static object Plugin(int n) => Host.Plugins[n];
    // Entries of a config file for a mod whose entries other .NET code reads as well
    public static object BindInt(object plugin, string section, string key, int value) => ((BasePlugin)plugin).Config.Bind(section, key, value);
    public static object BindText(object plugin, string section, string key, string value) => ((BasePlugin)plugin).Config.Bind(section, key, value);
    public static object BindFlag(object plugin, string section, string key, bool value) => ((BasePlugin)plugin).Config.Bind(section, key, value);
    public static object BindPort(object plugin, string section, string key, int value) => ((BasePlugin)plugin).Config.Bind(section, key, (ushort)value);
    public static object Int(int v) => v;
    public static object Float(float v) => v;
    public static object Bool(bool v) => v;
    public static string AsText(object o) => o as string;
    /// <summary>The object of the game behind a value of .NET, null when it is none</summary>
    public static Il2CppInterop.Runtime.InteropTypes.Il2CppObjectBase Game(object o) => o as Il2CppInterop.Runtime.InteropTypes.Il2CppObjectBase;
    /// <summary>The items of an array of strings as one text with "|" between them, null when one of them is something else</summary>
    public static string Joined(object o) => o is object[] a && a.Length > 0 && Array.TrueForAll(a, x => x is string) ? string.Join("|", a) : null;
    static FieldInfo[] StaticFields(string type, string of) { var want = Thunks.Find(of); return Array.FindAll(Thunks.Find(type).GetFields(BindingFlags.Public | BindingFlags.Static), f => f.FieldType == want); }
    /// <summary>All public static fields of one type: names with "|" between them, and the values in the same order</summary>
    public static string StaticNames(string type, string of) => string.Join("|", Array.ConvertAll(StaticFields(type, of), f => f.Name));
    public static object[] StaticValues(string type, string of) => Array.ConvertAll(StaticFields(type, of), f => f.GetValue(null));
    /// <summary>A string array out of one text, items separated by U+0001</summary>
    public static string[] Split(string all) => all.Split('\u0001');
    /// <summary>ToString(), for lists of mixed values</summary>
    public static string Show(object o) => o is IFormattable f ? f.ToString(null, System.Globalization.CultureInfo.InvariantCulture) : o?.ToString();
    /// <summary>Appends object[]{a, b, c} to the List of objects in an AppDomain slot, which is made at the first use</summary>
    public static void AddRow(string slot, object a, object b, object c)
    {
        lock (AppDomain.CurrentDomain)
        {
            if (AppDomain.CurrentDomain.GetData(slot) is not System.Collections.Generic.List<object> list) AppDomain.CurrentDomain.SetData(slot, list = new());
            list.Add(new[] { a, b, c });
        }
    }
    /// <summary>How far the downloads of a mod are, in the table all our mods share. A total of 0 takes the entry out.</summary>
    public static void Download(string mod, long done, long total)
    {
        const string slot = "TORMods.Downloads";
        System.Collections.Concurrent.ConcurrentDictionary<string, long[]> table;
        lock (AppDomain.CurrentDomain)
        {
            table = AppDomain.CurrentDomain.GetData(slot) as System.Collections.Concurrent.ConcurrentDictionary<string, long[]>;
            if (table == null) AppDomain.CurrentDomain.SetData(slot, table = new());
        }
        if (total > 0) table[mod] = new[] { done, total }; else table.TryRemove(mod, out _);
    }
    public static int AsInt(object o, int other) => o is IConvertible c and not string ? c.ToInt32(null) : other;
    public static float AsFloat(object o, float other) => o is IConvertible c and not string ? c.ToSingle(null) : other;
    /// <summary>The code of a delegate or of a static method without arguments ("ModuleId#token") as hex, in front of it the id of its module.
    /// Null when it is a chain, patched, or has no code of its own.</summary>
    public static string Code(object f)
    {
        MethodBase m = f is Delegate d ? d.GetInvocationList().Length == 1 ? d.Method : null : f is string s ? Member(s) as MethodBase : null;
        if (m == null || m.DeclaringType == null || HarmonyLib.Harmony.GetPatchInfo(m) != null || m.GetMethodBody()?.GetILAsByteArray() is not { } il) return null;
        int id = Modules.IndexOf(m.Module);
        if (id < 0) { id = Modules.Count; Modules.Add(m.Module); }
        return $"{id}#{m.MetadataToken}#{Convert.ToHexString(il)}";
    }
    static readonly List<Module> Modules = new();
    static MemberInfo Member(string at) { var p = at.Split('#'); try { return Modules[int.Parse(p[0])].ResolveMember(int.Parse(p[1])); } catch (ArgumentException) { return null; } }
    /// <summary>What a token in such code means: "Type|name|type of the field or result|number of arguments", static ones with a leading "*"</summary>
    public static string Meaning(string at) => Member(at) switch
    {
        FieldInfo f => $"{(f.IsStatic ? "*" : "")}{f.DeclaringType}|{f.Name}|{f.FieldType}|0",
        MethodInfo m => $"{(m.IsStatic ? "*" : "")}{m.DeclaringType}|{m.Name}|{m.ReturnType}|{m.GetParameters().Length}",
        _ => null,
    };
    /// <summary>Who patches a .NET method: "owner:kind" with "|" between them</summary>
    public static string Patches(string target)
    {
        var i = HarmonyLib.Harmony.GetPatchInfo(Thunks.Method(("x|" + target).Split('|')));
        if (i == null) return "";
        var all = new List<string>();
        void Add(string kind, IEnumerable<HarmonyLib.Patch> l) { foreach (var p in l) all.Add(p.owner + ":" + kind); }
        Add("prefix", i.Prefixes); Add("postfix", i.Postfixes); Add("finalizer", i.Finalizers); Add("transpiler", i.Transpilers);
        return string.Join("|", all);
    }
    public static bool Is(object o, string type) => Thunks.Find(type).IsInstanceOfType(o);
    /// <summary>Hands every line of the log to native code from now on: level, source, text (UTF-8, only lent), from any thread</summary>
    public static void Listen(IntPtr code) => BepInEx.Logging.Logger.Listeners.Add(new Lines { Code = code });
    sealed class Lines : BepInEx.Logging.ILogListener
    {
        internal IntPtr Code;
        public BepInEx.Logging.LogLevel LogLevelFilter => BepInEx.Logging.LogLevel.All;
        public unsafe void LogEvent(object sender, BepInEx.Logging.LogEventArgs e)
        {
            try
            {
                byte[] from = System.Text.Encoding.UTF8.GetBytes(e.Source?.SourceName ?? "?"), text = System.Text.Encoding.UTF8.GetBytes(e.Data?.ToString() ?? "");
                fixed (byte* f = from, t = text) ((delegate* unmanaged[Cdecl]<int, byte*, int, byte*, int, void>)Code)((int)e.Level, f, from.Length, t, text.Length);
            }
            catch { } // an error in here would be logged, and logged again
        }
        public void Dispose() { }
    }
}

/// <summary>Sets Harmony's jump on a .NET method again after the runtime has compiled the method anew.</summary>
internal static class Detours
{
    [StructLayout(LayoutKind.Sequential)]
    private struct MemInfo { public IntPtr Base, AllocBase; public uint AllocProtect; public IntPtr Size; public uint State, Protect, Type; }
    [DllImport("kernel32.dll")] private static extern UIntPtr VirtualQuery(IntPtr at, out MemInfo info, UIntPtr length);

    /// <summary>`target` as in patch_tor!. Returns what became of the old jump; throws when the patch fails.</summary>
    public static string Renew(string target)
    {
        var m = Thunks.Method(("call|" + target).Split('|'));
        string old = Release(m);
        new HarmonyLib.Harmony("com.usefultorstuff.killcheckheal").Patch(m); // no patch of its own: only rebuilds and jumps again
        return old;
    }

    /// <summary>Undoing a jump writes the old bytes back. When the runtime has already given that memory to something else, this
    /// destroys foreign code ("IL Compile Error"). So a jump that is no longer ours is only marked as gone.</summary>
    private static string Release(MethodBase target)
    {
        const BindingFlags inst = BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic;
        var map = typeof(MonoMod.RuntimeDetour.Detour).GetField("_DetourMap", BindingFlags.Static | BindingFlags.NonPublic)?.GetValue(null) as System.Collections.IDictionary;
        var top = typeof(MonoMod.RuntimeDetour.Detour).GetField("_TopDetour", inst);
        var applied = typeof(MonoMod.RuntimeDetour.NativeDetour).GetProperty("IsApplied", inst)?.GetSetMethod(true);
        if (map == null || top == null || applied == null) return "not checked (MonoMod internals differ)";
        int live = 0, gone = 0;
        foreach (System.Collections.DictionaryEntry e in map)
        {
            if (e.Key is not MethodBase m || m.Module != target.Module || m.MetadataToken != target.MetadataToken || e.Value is not System.Collections.IEnumerable list) continue;
            foreach (var d in list)
            {
                if (d == null || top.GetValue(d) is not MonoMod.RuntimeDetour.NativeDetour n || !n.IsApplied) continue;
                if (Ours(n.Data.Method, n.Data.Target)) { live++; continue; }
                applied.Invoke(n, new object[] { false });
                gone++;
            }
        }
        return gone > 0 ? "left alone, nothing written back" : live > 0 ? "jump still in place, undone the normal way" : "none found";
    }

    /// <summary>x86: `jmp rel32` or `push imm32; ret` to our target.</summary>
    private static bool Ours(IntPtr at, IntPtr to)
    {
        if (at == IntPtr.Zero || VirtualQuery(at, out var i, (UIntPtr)(uint)Marshal.SizeOf<MemInfo>()) == UIntPtr.Zero) return false;
        if (i.State != 0x1000 || i.Protect == 0 || (i.Protect & 0x101) != 0 || i.Base.ToInt64() + i.Size.ToInt64() - at.ToInt64() < 6) return false;
        byte op = Marshal.ReadByte(at);
        int arg = Marshal.ReadInt32(at, 1);
        return op == 0xE9 ? at.ToInt32() + 5 + arg == to.ToInt32() : op == 0x68 && Marshal.ReadByte(at, 5) == 0xC3 && arg == to.ToInt32();
    }
}
