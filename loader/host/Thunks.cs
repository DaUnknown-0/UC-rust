// Native function pointers for .NET members, made on request from a text like "get|TheOtherRoles.Objects.CustomButton|Timer".
using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using System.Reflection.Emit;
using System.Runtime.InteropServices;
using HarmonyLib;
using HarmonyLib.Public.Patching;
using Il2CppInterop.Runtime;
using Il2CppInterop.Runtime.InteropTypes;
using Il2CppInterop.Runtime.Runtime;

namespace TorRust;

internal static class Thunks
{
    private const BindingFlags All = BindingFlags.Static | BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.FlattenHierarchy;
    private static readonly List<Delegate> Keep = new();
    private static readonly Dictionary<string, Type> Types = new();
    private static int count;

    /// <summary>A type as text: bool, byte, int, uint, float, string, ushort, action, ask (Func of bool) or the full name; nested with '+',
    /// generic `Name{A,B}`, then any of `[]` array, `?` nullable, `&amp;` ref. Without an assembly name The Other Roles is asked first.</summary>
    internal static Type Find(string x)
    {
        if (Types.TryGetValue(x, out var t)) return t;
        return Types[x] = x switch
        {
            "object" => typeof(object), "bool" => typeof(bool), "byte" => typeof(byte), "int" => typeof(int), "uint" => typeof(uint), "float" => typeof(float), "string" => typeof(string), "ushort" => typeof(ushort),
            "action" => typeof(Action), "ask" => typeof(Func<bool>),
            _ => x[^1] == '&' ? Find(x[..^1]).MakeByRefType() : x[^1] == '?' ? typeof(Nullable<>).MakeGenericType(Find(x[..^1])) : x.EndsWith("[]") ? Find(x[..^2]).MakeArrayType() : x[^1] == '}' ? Generic(x) : Plain(x),
        };
    }
    private static Type Generic(string x) { int i = x.IndexOf('{'); var a = Args(x[(i + 1)..^1]); return Plain(x[..i] + "`" + a.Length).MakeGenericType(a); }
    private static readonly string[] First = { "TheOtherRoles", "Assembly-CSharp", "UnityEngine.CoreModule" };
    private static readonly string[] Mods = { "Unknowns", "TOR_", "TheOtherRoles.", "UsefulTORStuff.", "Submerged.", "HostFix" };
    /// <summary>The first question to an assembly makes the runtime read all its type names, a second for all of the game's. So the likely
    /// ones come first, and classes of other mods, which are often not installed, are not looked for in the game.</summary>
    private static Type Plain(string name)
    {
        if (Type.GetType(name) is { } known) return known;
        bool mod = Array.Exists(Mods, name.StartsWith);
        return AppDomain.CurrentDomain.GetAssemblies().Where(a => !mod || !a.IsDynamic && a.Location.StartsWith(BepInEx.Paths.PluginPath, StringComparison.OrdinalIgnoreCase))
            .OrderBy(a => Array.IndexOf(First, a.GetName().Name) is >= 0 and var i ? i : First.Length).Select(a => a.GetType(name)).FirstOrDefault(x => x != null) ?? Engine(name) ?? (mod ? null : Game(name)) ?? throw new TypeLoadException("no type " + name);
    }
    /// <summary>A mod that starts before anything in .NET has used a class of the game: the game's own classes are not loaded yet either.</summary>
    private static Type Game(string name) { try { return Assembly.Load("Assembly-CSharp").GetType(name); } catch { return null; } }
    /// <summary>Without a mod in C# that uses it, a module of the engine is not loaded yet (AudioClip).</summary>
    private static Type Engine(string name)
    {
        if (!name.StartsWith("UnityEngine.")) return null;
        var loaded = AppDomain.CurrentDomain.GetAssemblies().Select(a => a.GetName().Name).ToHashSet();
        var folder = System.IO.Path.GetDirectoryName(typeof(UnityEngine.GameObject).Assembly.Location);
        return System.IO.Directory.GetFiles(folder, "UnityEngine.*Module.dll").Select(System.IO.Path.GetFileNameWithoutExtension).Where(n => !loaded.Contains(n))
            .OrderBy(n => n != "UnityEngine.AudioModule").Select(n => Assembly.Load(n).GetType(name)).FirstOrDefault(x => x != null);
    }

    /// <summary>Types separated by commas outside of brackets.</summary>
    internal static Type[] Args(string s)
    {
        var list = new List<Type>();
        for (int i = 0, from = 0, depth = 0; i <= s.Length && s.Length > 0; i++)
        {
            if (i < s.Length && (s[i] is '[' or '{')) depth++;
            else if (i < s.Length && (s[i] is ']' or '}')) depth--;
            else if (i == s.Length || s[i] == ',' && depth == 0) { list.Add(Find(s[from..i])); from = i + 1; }
        }
        return list.ToArray();
    }

    internal static MethodBase Method(string[] p)
    {
        var t = Find(p[1]);
        if (p.Length > 3)
        {
            var a = Args(p[3]);
            return t.GetMethod(p[2], All, null, a, null) ?? throw new MissingMethodException(p[1], p[2]);
        }
        var m = t.GetMethods(All).Where(x => x.Name == p[2]).ToArray();
        if (t.IsGenericType) m = m.OrderBy(x => x.GetParameters().Length).Take(1).ToArray(); // Dictionary.Remove(key) before Remove(key, out value)
        return m.Length == 1 ? m[0] : throw new AmbiguousMatchException($"{p[1]}.{p[2]}: {m.Length} matches");
    }

    /// <summary>What crosses the border for a type, the same letters as `Pass::SIGN` in host.rs.</summary>
    private static char Sign(Type t)
    {
        if (t == typeof(void)) return 'v';
        if (t == typeof(string)) return 's';
        if (IsGame(t)) return 'g';
        var n = Native(t);
        if (n == typeof(IntPtr)) return t == typeof(IntPtr) || t.IsPointer || t.IsByRef ? '?' : 'm';
        return n == typeof(float) ? 'f' : ManagedPatch.Size(n) is var size && n.IsPrimitive ? size == 8 ? '8' : 'i' : (char)('0' + size / 4);
    }

    /// <summary>`what`, then after a line break how the Rust side sees the result and the arguments (may be missing).</summary>
    internal static IntPtr Make(string what)
    {
        var parts = what.Split('\n');
        var p = parts[0].Split('|');
        if (p[0] == "rows") return Rows(p);
        if (p[0] == "all") return All_(p);
        if (p[0] == "addr") return Address(p);
        if (p[0] is "statics" or "fields") return Together(p);
        var t = Find(p[1]);
        MethodBase m = null;
        FieldInfo f = null;
        switch (p[0])
        {
            case "call": m = Method(p); break;
            case "run": // "run|Type|field": calls the delegate that stands in the field right now
                f = t.GetField(p[2], All) ?? throw new MissingFieldException(p[1], p[2]);
                m = f.FieldType.GetMethod("Invoke") ?? throw new NotSupportedException($"{p[1]}.{p[2]} is no delegate");
                break;
            case "new": m = t.GetConstructor(BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic, null, Args(p[2]), null) ?? throw new MissingMethodException(p[1], ".ctor"); break;
            default:
                f = t.GetField(p[2], All);
                if (f == null)
                {
                    var prop = t.GetProperty(p[2], All) ?? throw new MissingMemberException(p[1], p[2]);
                    m = p[0].EndsWith("get") ? prop.GetMethod : prop.SetMethod;
                }
                break;
        }
        bool run = p[0] == "run";
        var owner = f?.IsStatic == true || m is { IsStatic: true } || m is ConstructorInfo ? null : t;
        var args = m != null ? m.GetParameters().Select(x => x.ParameterType).ToArray() : p[0].EndsWith("set") ? new[] { f.FieldType } : Type.EmptyTypes;
        var ret = m is MethodInfo mi ? mi.ReturnType : m is ConstructorInfo ? t : p[0].EndsWith("set") ? typeof(void) : f.FieldType;
        var native = args.Select(Native).ToList();
        if (owner != null) native.Insert(0, typeof(IntPtr));
        if (parts.Length > 1)
        {
            var sign = Sign(ret) + (owner == null ? "" : IsGame(owner) ? "g" : "m") + string.Concat(args.Select(Sign));
            if (sign.Length != parts[1].Length || sign.Zip(parts[1]).Any(x => x.First != x.Second && x.First != '?' && x.Second != '?')) throw new InvalidCastException($"{parts[0]}: result and arguments are {sign} in .NET, {parts[1]} in Rust");
        }

        var dm = new DynamicMethod("native_" + count++, Native(ret), native.ToArray(), typeof(Thunks).Module, true);
        var il = dm.GetILGenerator();
        var result = ret == typeof(void) ? null : il.DeclareLocal(Native(ret));
        il.BeginExceptionBlock();
        int at = 0;
        if (owner != null)
        {
            il.Emit(OpCodes.Ldarg_0);
            if (owner.IsValueType) { il.Emit(OpCodes.Call, typeof(Host).GetMethod(nameof(Host.FromHandle))); il.Emit(OpCodes.Unbox, owner); }
            else ToManaged(il, owner);
            at = 1;
        }
        if (run) il.Emit(f.IsStatic ? OpCodes.Ldsfld : OpCodes.Ldfld, f);
        for (int i = 0; i < args.Length; i++) { il.Emit(OpCodes.Ldarg, i + at); ToManaged(il, args[i]); }
        if (m is ConstructorInfo c) il.Emit(OpCodes.Newobj, c);
        else if (m is MethodInfo call) il.Emit(run || call.IsVirtual && !owner!.IsValueType ? OpCodes.Callvirt : OpCodes.Call, call);
        else if (f.IsLiteral) Literal(il, f.GetRawConstantValue());
        else if (p[0].EndsWith("set")) il.Emit(f.IsStatic ? OpCodes.Stsfld : OpCodes.Stfld, f);
        else il.Emit(f.IsStatic ? OpCodes.Ldsfld : OpCodes.Ldfld, f);
        if (result != null) { ToNative(il, ret); il.Emit(OpCodes.Stloc, result); }
        il.BeginCatchBlock(typeof(Exception));
        il.Emit(OpCodes.Call, typeof(Host).GetMethod(nameof(Host.Fail), BindingFlags.Static | BindingFlags.NonPublic));
        il.EndExceptionBlock();
        if (result != null) il.Emit(OpCodes.Ldloc, result);
        il.Emit(OpCodes.Ret);
        return Pointer(dm);
    }

    /// <summary>"addr|Type|field": where a static number or plain struct lives. Numbers never move, a struct sits in a box the collector may move, so that box gets pinned.</summary>
    private static unsafe IntPtr Address(string[] p)
    {
        var t = Find(p[1]);
        System.Runtime.CompilerServices.RuntimeHelpers.RunClassConstructor(t.TypeHandle);
        var f = t.GetField(p[2], All) ?? throw new MissingFieldException(p[1], p[2]);
        if (!f.IsStatic || f.IsLiteral || Native(f.FieldType) == typeof(IntPtr) && f.FieldType != typeof(IntPtr)) throw new NotSupportedException($"{p[1]}.{p[2]} has no fixed address");
        var dm = new DynamicMethod("addr", typeof(IntPtr), Type.EmptyTypes, typeof(Thunks).Module, true);
        var il = dm.GetILGenerator();
        var hold = il.DeclareLocal(f.FieldType.MakeByRefType(), true);
        il.Emit(OpCodes.Ldsflda, f); il.Emit(OpCodes.Stloc, hold); il.Emit(OpCodes.Ldloc, hold); il.Emit(OpCodes.Conv_U);
        if (!f.FieldType.IsPrimitive && !f.FieldType.IsEnum) { il.Emit(OpCodes.Ldtoken, f.FieldType); il.Emit(OpCodes.Call, typeof(Thunks).GetMethod(nameof(PinBox), All)!); }
        il.Emit(OpCodes.Ret);
        return (IntPtr)dm.Invoke(null, null)!;
    }
    /// <summary>The caller holds the value still. In front of a boxed value stands its type, that is how we know the box.</summary>
    private static unsafe IntPtr PinBox(IntPtr value, RuntimeTypeHandle type)
    {
        var box = value - IntPtr.Size;
        if (*(IntPtr*)box == type.Value) GCHandle.Alloc(System.Runtime.CompilerServices.Unsafe.Read<object>(&box), GCHandleType.Pinned);
        return value;
    }

    /// <summary>"all|ContainerType": int f(handle, buffer, room for how many), copies every element (a dictionary: key, value) as 4-byte slots.</summary>
    private static IntPtr All_(string[] p)
    {
        var t = Find(p[1]);
        var m = typeof(Thunks).GetMethod(t.IsArray ? nameof(CopyArray) : t.GetGenericArguments().Length == 2 ? nameof(CopyPairs) : nameof(CopyItems), All)!.MakeGenericMethod(t.IsArray ? new[] { t.GetElementType()! } : t.GetGenericArguments());
        var d = (Func<IntPtr, IntPtr, int, int>)m.CreateDelegate(typeof(Func<IntPtr, IntPtr, int, int>));
        CopyDelegate c = (h, b, n) => { try { return d(h, b, n); } catch (Exception e) { Host.Fail(e); return 0; } };
        Keep.Add(c);
        return Marshal.GetFunctionPointerForDelegate(c);
    }
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate int CopyDelegate(IntPtr h, IntPtr buf, int cap);
    private static int CopyArray<T>(IntPtr h, IntPtr buf, int cap) => Copy((T[])Host.FromHandle(h), ((T[])Host.FromHandle(h))?.Length ?? 0, buf, cap);
    private static int CopyItems<T>(IntPtr h, IntPtr buf, int cap) { var c = (ICollection<T>)Host.FromHandle(h); return Copy(c, c?.Count ?? 0, buf, cap); }
    private static int Copy<T>(IEnumerable<T> c, int n, IntPtr buf, int cap) { if (n > cap || c == null) return n; foreach (var x in c) Store(x, ref buf); return n; }
    private static int CopyPairs<K, V>(IntPtr h, IntPtr buf, int cap) { var c = (Dictionary<K, V>)Host.FromHandle(h); if (c == null || c.Count > cap) return c?.Count ?? 0; foreach (var x in c) { Store(x.Key, ref buf); Store(x.Value, ref buf); } return c.Count; }
    private static unsafe void Store<T>(T v, ref IntPtr at)
    {
        int n = 4;
        if (typeof(T) == typeof(bool)) *(int*)at = (bool)(object)v ? 1 : 0;
        else if (typeof(T).IsValueType && Native(typeof(T)) != typeof(IntPtr))
        {
            if (IsSmall(typeof(T).IsEnum ? Enum.GetUnderlyingType(typeof(T)) : typeof(T))) *(int*)at = Convert.ToInt32(v);
            else { System.Runtime.CompilerServices.Unsafe.WriteUnaligned((void*)at, v); n = (System.Runtime.CompilerServices.Unsafe.SizeOf<T>() + 3) & ~3; }
        }
        else if (typeof(T) == typeof(string)) *(IntPtr*)at = IL2CPP.ManagedStringToIl2Cpp((string)(object)v);
        else if (IsGame(typeof(T))) *(IntPtr*)at = v == null ? IntPtr.Zero : ((Il2CppObjectBase)(object)v).Pointer;
        else *(IntPtr*)at = Host.ToHandle(v);
        at += n;
    }

    /// <summary>"rows|Type|list|Field,Field": int f(slots, room for how many rows), writes one row per item and returns the number of items.</summary>
    private static IntPtr Rows(string[] p)
    {
        var owner = Find(p[1]);
        var list = owner.GetField(p[2], All) ?? throw new MissingFieldException(p[1], p[2]);
        var item = list.FieldType.GetGenericArguments()[0];
        var fields = p[3].Split(',').Select(x => (MemberInfo)item.GetField(x, All) ?? item.GetProperty(x, All) ?? throw new MissingFieldException(item.Name, x)).ToArray();
        var dm = new DynamicMethod("rows_" + count++, typeof(int), new[] { typeof(IntPtr), typeof(int) }, typeof(Thunks).Module, true);
        var il = dm.GetILGenerator();
        var l = il.DeclareLocal(list.FieldType); var n = il.DeclareLocal(typeof(int)); var i = il.DeclareLocal(typeof(int)); var it = il.DeclareLocal(item); var at = il.DeclareLocal(typeof(IntPtr));
        Label test = il.DefineLabel(), body = il.DefineLabel(), next = il.DefineLabel(), done = il.DefineLabel();
        il.BeginExceptionBlock();
        il.Emit(OpCodes.Ldsfld, list); il.Emit(OpCodes.Stloc, l);
        il.Emit(OpCodes.Ldloc, l); il.Emit(OpCodes.Brfalse, done);
        il.Emit(OpCodes.Ldloc, l); il.Emit(OpCodes.Callvirt, list.FieldType.GetProperty("Count")!.GetMethod!); il.Emit(OpCodes.Stloc, n);
        il.Emit(OpCodes.Ldloc, n); il.Emit(OpCodes.Ldarg_1); il.Emit(OpCodes.Bgt, done);
        il.Emit(OpCodes.Ldarg_0); il.Emit(OpCodes.Stloc, at); il.Emit(OpCodes.Br, test);
        il.MarkLabel(body);
        il.Emit(OpCodes.Ldloc, l); il.Emit(OpCodes.Ldloc, i); il.Emit(OpCodes.Callvirt, list.FieldType.GetProperty("Item")!.GetMethod!); il.Emit(OpCodes.Stloc, it);
        int size = 0;
        var have = il.DefineLabel();
        var types = fields.Select(f => f is FieldInfo fi ? fi.FieldType : ((PropertyInfo)f).PropertyType).ToArray();
        foreach (var t in types) { if (Native(t) == typeof(IntPtr) && !IsGame(t)) throw new NotSupportedException($"rows: {t} would need a handle"); size += ManagedPatch.Size(Native(t)); }
        if (!item.IsValueType)
        {
            il.Emit(OpCodes.Ldloc, it); il.Emit(OpCodes.Brtrue, have);
            il.Emit(OpCodes.Ldloc, at); il.Emit(OpCodes.Ldc_I4_0); il.Emit(OpCodes.Ldc_I4, size); il.Emit(OpCodes.Initblk); il.Emit(OpCodes.Br, next);
        }
        il.MarkLabel(have);
        int off = 0;
        for (int k = 0; k < fields.Length; k++)
        {
            var nt = Native(types[k]);
            il.Emit(OpCodes.Ldloc, at); il.Emit(OpCodes.Ldc_I4, off); il.Emit(OpCodes.Add);
            il.Emit(item.IsValueType ? OpCodes.Ldloca : OpCodes.Ldloc, it);
            if (fields[k] is FieldInfo fi) il.Emit(OpCodes.Ldfld, fi); else il.Emit(OpCodes.Call, ((PropertyInfo)fields[k]).GetMethod!);
            ToNative(il, types[k]);
            il.Emit(OpCodes.Stobj, nt);
            off += ManagedPatch.Size(nt);
        }
        il.MarkLabel(next);
        il.Emit(OpCodes.Ldloc, i); il.Emit(OpCodes.Ldc_I4_1); il.Emit(OpCodes.Add); il.Emit(OpCodes.Stloc, i);
        il.Emit(OpCodes.Ldloc, at); il.Emit(OpCodes.Ldc_I4, size); il.Emit(OpCodes.Add); il.Emit(OpCodes.Stloc, at);
        il.MarkLabel(test);
        il.Emit(OpCodes.Ldloc, i); il.Emit(OpCodes.Ldloc, n); il.Emit(OpCodes.Blt, body);
        il.MarkLabel(done);
        il.BeginCatchBlock(typeof(Exception));
        il.Emit(OpCodes.Call, typeof(Host).GetMethod(nameof(Host.Fail), BindingFlags.Static | BindingFlags.NonPublic));
        il.EndExceptionBlock();
        il.Emit(OpCodes.Ldloc, n); il.Emit(OpCodes.Ret);
        return Pointer(dm);
    }

    /// <summary>Many values in one call, each in its own 4-byte slots. "statics|Type.member,Type.member#" writes static fields (# after a
    /// container: its Count, 0 for null): void f(slots). "fields|Type|member,member": void f(handle, slots).</summary>
    private static IntPtr Together(string[] p)
    {
        var owner = p[0] == "fields" ? Find(p[1]) : null;
        var dm = new DynamicMethod("together_" + count++, typeof(void), owner == null ? new[] { typeof(IntPtr) } : new[] { typeof(IntPtr), typeof(IntPtr) }, typeof(Thunks).Module, true);
        var il = dm.GetILGenerator();
        il.BeginExceptionBlock();
        LocalBuilder o = null;
        if (owner != null) { o = il.DeclareLocal(owner); il.Emit(OpCodes.Ldarg_0); ToManaged(il, owner); il.Emit(OpCodes.Stloc, o); }
        int off = 0;
        foreach (var x in p[^1].Split(','))
        {
            string name = x.TrimEnd('#');
            int dot = name.LastIndexOf('.');
            var t = owner ?? Find(name[..dot]);
            var f = t.GetField(name[(dot + 1)..], All) ?? throw new MissingFieldException(t.FullName, name[(dot + 1)..]);
            bool size = x != name;
            var nt = size ? typeof(int) : Native(f.FieldType);
            if (nt == typeof(IntPtr) && f.FieldType != typeof(string) && !IsGame(f.FieldType)) throw new NotSupportedException($"{x} would need a handle");
            il.Emit(owner == null ? OpCodes.Ldarg_0 : OpCodes.Ldarg_1); il.Emit(OpCodes.Ldc_I4, off); il.Emit(OpCodes.Add);
            if (!f.IsStatic) il.Emit(OpCodes.Ldloc, o!);
            il.Emit(f.IsStatic ? OpCodes.Ldsfld : OpCodes.Ldfld, f);
            if (size)
            {
                var some = il.DefineLabel(); var end = il.DefineLabel();
                il.Emit(OpCodes.Dup); il.Emit(OpCodes.Brtrue, some); il.Emit(OpCodes.Pop); il.Emit(OpCodes.Ldc_I4_0); il.Emit(OpCodes.Br, end);
                il.MarkLabel(some); il.Emit(OpCodes.Callvirt, f.FieldType.GetProperty("Count")!.GetMethod!); il.MarkLabel(end);
            }
            else ToNative(il, f.FieldType);
            il.Emit(OpCodes.Stobj, nt);
            off += ManagedPatch.Size(nt);
        }
        il.BeginCatchBlock(typeof(Exception));
        il.Emit(OpCodes.Call, typeof(Host).GetMethod(nameof(Host.Fail), BindingFlags.Static | BindingFlags.NonPublic));
        il.EndExceptionBlock();
        il.Emit(OpCodes.Ret);
        return Pointer(dm);
    }

    private static void Literal(ILGenerator il, object v)
    {
        switch (v)
        {
            case float x: il.Emit(OpCodes.Ldc_R4, x); break;
            case string s: il.Emit(OpCodes.Ldstr, s); break;
            default: il.Emit(OpCodes.Ldc_I4, Convert.ToInt32(v)); break;
        }
    }

    internal static IntPtr Pointer(MethodInfo dm)
    {
        var d = dm.CreateDelegate(Shape(dm.ReturnType, dm.GetParameters().Select(x => x.ParameterType).ToArray()));
        if (dm is DynamicMethod built) Wrapping.Slim(built);
        Keep.Add(d);
        return Marshal.GetFunctionPointerForDelegate(d);
    }
    private static readonly Dictionary<string, Type> Shapes = new();
    private static ModuleBuilder shapes;
    /// <summary>One delegate type for all functions with the same arguments. Harmony's DelegateTypeFactory loads an assembly for each (12 ms).</summary>
    private static Type Shape(Type ret, Type[] args)
    {
        string key = ret + "(" + string.Join(",", args.Select(a => a.FullName));
        if (Shapes.TryGetValue(key, out var t)) return t;
        shapes ??= AssemblyBuilder.DefineDynamicAssembly(new AssemblyName("TorRustShapes"), AssemblyBuilderAccess.Run).DefineDynamicModule("TorRustShapes");
        var b = shapes.DefineType("F" + Shapes.Count, TypeAttributes.Sealed | TypeAttributes.Public, typeof(MulticastDelegate));
        b.SetCustomAttribute(new CustomAttributeBuilder(typeof(UnmanagedFunctionPointerAttribute).GetConstructor(new[] { typeof(CallingConvention) })!, new object[] { CallingConvention.Cdecl }));
        b.DefineConstructor(MethodAttributes.RTSpecialName | MethodAttributes.HideBySig | MethodAttributes.Public, CallingConventions.Standard, new[] { typeof(object), typeof(IntPtr) }).SetImplementationFlags(MethodImplAttributes.Runtime);
        b.DefineMethod("Invoke", MethodAttributes.Public | MethodAttributes.HideBySig | MethodAttributes.Virtual | MethodAttributes.NewSlot, ret, args).SetImplementationFlags(MethodImplAttributes.Runtime);
        return Shapes[key] = b.CreateType()!;
    }

    internal static bool IsGame(Type t) => typeof(Il2CppObjectBase).IsAssignableFrom(t);
    private static bool IsSmall(Type t) => t == typeof(bool) || t == typeof(byte) || t == typeof(sbyte) || t == typeof(short) || t == typeof(ushort) || t == typeof(char);

    /// <summary>What is in a nullable number: `int?`, `KeyCode?`. Not in a `Vector3?`, which does not fit into an int.</summary>
    private static Type Number(Type t) => Nullable.GetUnderlyingType(t) is { } n && (n.IsEnum || n == typeof(int) || n == typeof(uint) || IsSmall(n)) ? n : null;

    /// <summary>How a type crosses the border: numbers and plain structs as they are, small integers as int, game objects and
    /// strings as il2cpp pointers, a nullable number as int with int.MinValue for null, everything else (a Vector3? too) as a GCHandle.</summary>
    internal static Type Native(Type t)
    {
        if (t == typeof(void)) return t;
        if (t.IsEnum) t = Enum.GetUnderlyingType(t);
        if (IsSmall(t) || Number(t) != null) return typeof(int);
        return t.IsValueType && (t.IsPrimitive || t.Namespace == "UnityEngine") ? t : typeof(IntPtr);
    }

    internal static void ToManaged(ILGenerator il, Type t)
    {
        if (Number(t) is { } inner)
        {
            var none = il.DefineLabel(); var end = il.DefineLabel(); var v = il.DeclareLocal(t);
            il.Emit(OpCodes.Dup); il.Emit(OpCodes.Ldc_I4, int.MinValue); il.Emit(OpCodes.Beq, none);
            il.Emit(OpCodes.Newobj, t.GetConstructor(new[] { inner })!); il.Emit(OpCodes.Br, end);
            il.MarkLabel(none); il.Emit(OpCodes.Pop); il.Emit(OpCodes.Ldloca, v); il.Emit(OpCodes.Initobj, t); il.Emit(OpCodes.Ldloc, v);
            il.MarkLabel(end);
        }
        else if (t == typeof(string)) il.Emit(OpCodes.Call, AccessTools.Method(typeof(IL2CPP), "Il2CppStringToManaged"));
        else if (IsGame(t)) il.Emit(OpCodes.Call, typeof(Thunks).GetMethod(nameof(Wrap)).MakeGenericMethod(t));
        else if (t == typeof(bool)) { il.Emit(OpCodes.Ldc_I4, 255); il.Emit(OpCodes.And); il.Emit(OpCodes.Ldc_I4_0); il.Emit(OpCodes.Cgt_Un); }
        else if (Native(t) == typeof(IntPtr) && t != typeof(IntPtr))
        {
            il.Emit(OpCodes.Call, typeof(Host).GetMethod(nameof(Host.FromHandle)));
            il.Emit(t.IsValueType ? OpCodes.Unbox_Any : OpCodes.Castclass, t);
        }
    }

    internal static void ToNative(ILGenerator il, Type t)
    {
        if (Number(t) != null)
        {
            var v = il.DeclareLocal(t); var none = il.DefineLabel(); var end = il.DefineLabel();
            il.Emit(OpCodes.Stloc, v); il.Emit(OpCodes.Ldloca, v); il.Emit(OpCodes.Call, t.GetProperty("HasValue")!.GetMethod!); il.Emit(OpCodes.Brfalse, none);
            il.Emit(OpCodes.Ldloca, v); il.Emit(OpCodes.Call, t.GetMethod("GetValueOrDefault", Type.EmptyTypes)!); il.Emit(OpCodes.Br, end);
            il.MarkLabel(none); il.Emit(OpCodes.Ldc_I4, int.MinValue); il.MarkLabel(end);
        }
        else if (t == typeof(string)) il.Emit(OpCodes.Call, AccessTools.Method(typeof(IL2CPP), "ManagedStringToIl2Cpp"));
        else if (IsGame(t)) il.Emit(OpCodes.Call, AccessTools.Method(typeof(IL2CPP), "Il2CppObjectBaseToPtr"));
        else if (Native(t) == typeof(IntPtr) && t != typeof(IntPtr))
        {
            if (t.IsValueType) il.Emit(OpCodes.Box, t);
            il.Emit(OpCodes.Call, typeof(Host).GetMethod(nameof(Host.ToHandle)));
        }
    }

    public static T Wrap<T>(IntPtr p) where T : Il2CppObjectBase => p == IntPtr.Zero ? null : Il2CppObjectPool.Get<T>(p);
}

/// <summary>Harmony patches on .NET methods whose body is native. The stub packs `this`, the arguments and the result into 4-byte slots.</summary>
internal static class ManagedPatch
{

    private static bool open;
    private static readonly List<MethodBase> Waiting = new();
    private const BindingFlags Hidden = BindingFlags.Static | BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic;
    private static readonly Type Functions = typeof(Harmony).Assembly.GetType("HarmonyLib.PatchFunctions");
    private static readonly MethodInfo UpdateWrapper = Functions.GetMethod("UpdateWrapper", Hidden);
    private static readonly MethodInfo AddReplacement = typeof(PatchManager).GetMethod("AddReplacementOriginal", Hidden);
    private static readonly MethodInfo[] Add = new[] { "AddPrefixes", "AddPostfixes", "AddFinalizers" }.Select(x => typeof(PatchInfo).GetMethod(x, Hidden)).ToArray();

    internal static unsafe void Apply(string id, string target, Host.Handler* pre, Host.Handler* post, Host.Handler* fin)
    {
        var p = ("x|" + target).Split('|');
        var m = p[2] == ".ctor" ? Thunks.Find(p[1]).GetConstructor(Hidden, null, Thunks.Args(p.Length > 3 ? p[3] : ""), null) ?? throw new MissingMethodException(target) : Thunks.Method(p);
        Steady.Keep(m);
        var info = m.ToPatchInfo();
        void Put(int kind, Host.Handler* h) { if (h != null) Add[kind].Invoke(info, new object[] { id, new[] { new HarmonyMethod(Factories.For(Stub(m, h->Code, kind))) { priority = h->Priority } } }); }
        Put(0, pre); Put(1, post); Put(2, fin);
        if (!open) Build(m); else if (!Waiting.Contains(m)) Waiting.Add(m);
    }
    /// <summary>Like the end of PatchProcessor.Patch. Goes through UpdateWrapper, so HarmonyBatch may still put it off.</summary>
    private static void Build(MethodBase m)
    {
        if (UpdateWrapper.Invoke(null, new object[] { m, m.ToPatchInfo() }) is MethodInfo r) AddReplacement.Invoke(null, new object[] { m, r });
        Wrapping.Forget(m);
    }
    internal static void Batch(bool on)
    {
        open = on;
        if (on) return;
        bool time = Environment.GetEnvironmentVariable("RUSTMOD_PROF") != null;
        var clock = System.Diagnostics.Stopwatch.StartNew();
        foreach (var m in Waiting) try { clock.Restart(); Build(m); if (time && clock.ElapsedMilliseconds > 3) Host.Plugins[^1].Log.LogInfo($"[lap] {m.DeclaringType?.Name}.{m.Name} {clock.ElapsedMilliseconds} ms, {m.GetMethodBody()?.GetILAsByteArray()?.Length} byte"); } catch (Exception e) { Host.Plugins[^1].Log.LogError($"patches of {m.DeclaringType?.Name}.{m.Name}: {(e.InnerException ?? e)}"); }
        Waiting.Clear();
    }

    /// <summary>kind: 0 prefix, 1 postfix, 2 finalizer (the text of the exception, or null, goes first; 1 as answer swallows it)</summary>
    private static DynamicMethod Stub(MethodBase m, IntPtr code, int kind)
    {
        var names = new List<string>(); var types = new List<Type>();
        if (!m.IsStatic) { names.Add("__instance"); types.Add(m.DeclaringType!); }
        int k = 0;
        foreach (var a in m.GetParameters()) { names.Add("__" + k++); types.Add(a.ParameterType.IsByRef ? a.ParameterType : a.ParameterType.MakeByRefType()); }
        if (m is MethodInfo { ReturnType: var r } && r != typeof(void)) { names.Add("__result"); types.Add(r.MakeByRefType()); }

        int head = kind == 2 ? 8 : 0;
        var body = new DynamicMethod("slots", kind == 0 ? typeof(bool) : kind == 1 ? typeof(void) : typeof(Exception), (kind == 2 ? types.Prepend(typeof(Exception)) : types).ToArray(), typeof(ManagedPatch).Module, true);
        var il = body.GetILGenerator();
        int first = kind == 2 ? 1 : 0;
        var elem = types.Select(t => t.IsByRef ? t.GetElementType()! : t).ToArray();
        var at = new int[elem.Length + 1];
        at[0] = head;
        for (int i = 0; i < elem.Length; i++) at[i + 1] = at[i] + Size(Thunks.Native(elem[i]));
        var slots = il.DeclareLocal(typeof(IntPtr));
        il.Emit(OpCodes.Ldc_I4, Math.Max(4, at[^1])); il.Emit(OpCodes.Conv_U); il.Emit(OpCodes.Localloc); il.Emit(OpCodes.Stloc, slots);
        if (kind == 2) { il.Emit(OpCodes.Ldloc, slots); il.Emit(OpCodes.Ldarg_0); il.Emit(OpCodes.Call, typeof(ManagedPatch).GetMethod(nameof(Text))!); }
        for (int i = 0; i < elem.Length; i++)
        {
            il.Emit(OpCodes.Ldloc, slots); il.Emit(OpCodes.Ldc_I4, at[i]); il.Emit(OpCodes.Add);
            il.Emit(OpCodes.Ldarg, i + first);
            if (types[i].IsByRef) il.Emit(OpCodes.Ldobj, elem[i]);
            Thunks.ToNative(il, elem[i]);
            il.Emit(OpCodes.Stobj, Thunks.Native(elem[i]));
        }
        var go = il.DeclareLocal(typeof(int));
        il.Emit(OpCodes.Ldloc, slots); il.Emit(OpCodes.Ldc_I4, code.ToInt32()); il.Emit(OpCodes.Conv_I);
        il.EmitCalli(OpCodes.Calli, System.Runtime.InteropServices.CallingConvention.Cdecl, typeof(int), new[] { typeof(IntPtr) });
        il.Emit(OpCodes.Stloc, go);
        for (int i = 0; i < elem.Length; i++)
        {
            var n = Thunks.Native(elem[i]);
            bool handle = n == typeof(IntPtr) && elem[i] != typeof(string) && !Thunks.IsGame(elem[i]) && elem[i] != typeof(IntPtr);
            if (types[i].IsByRef)
            {
                // Only values the native side changed are written back: game objects would get a new wrapper on every call.
                var same = il.DefineLabel();
                if (Thunks.IsGame(elem[i]))
                {
                    il.Emit(OpCodes.Ldloc, slots); il.Emit(OpCodes.Ldc_I4, at[i]); il.Emit(OpCodes.Add); il.Emit(OpCodes.Ldind_I);
                    il.Emit(OpCodes.Ldarg, i + first); il.Emit(OpCodes.Ldobj, elem[i]); Thunks.ToNative(il, elem[i]);
                    il.Emit(OpCodes.Beq, same);
                }
                il.Emit(OpCodes.Ldarg, i + first);
                il.Emit(OpCodes.Ldloc, slots); il.Emit(OpCodes.Ldc_I4, at[i]); il.Emit(OpCodes.Add); il.Emit(OpCodes.Ldobj, n);
                Thunks.ToManaged(il, elem[i]);
                il.Emit(OpCodes.Stobj, elem[i]);
                il.MarkLabel(same);
            }
            if (handle) { il.Emit(OpCodes.Ldloc, slots); il.Emit(OpCodes.Ldc_I4, at[i]); il.Emit(OpCodes.Add); il.Emit(OpCodes.Ldobj, typeof(IntPtr)); il.Emit(OpCodes.Call, typeof(ManagedPatch).GetMethod(nameof(Drop))!); }
        }
        if (kind == 2)
        {
            il.Emit(OpCodes.Ldloc, slots); il.Emit(OpCodes.Ldind_I); il.Emit(OpCodes.Call, typeof(ManagedPatch).GetMethod(nameof(DropText))!);
            var keep = il.DefineLabel();
            il.Emit(OpCodes.Ldloc, go); il.Emit(OpCodes.Brfalse, keep); il.Emit(OpCodes.Ldnull); il.Emit(OpCodes.Ret); il.MarkLabel(keep); il.Emit(OpCodes.Ldarg_0);
        }
        else if (kind == 0) { il.Emit(OpCodes.Ldloc, go); il.Emit(OpCodes.Ldc_I4_0); il.Emit(OpCodes.Cgt_Un); }
        il.Emit(OpCodes.Ret);
        if (kind == 2) names.Insert(0, "__exception");
        for (int i = 0; i < names.Count; i++) body.DefineParameter(i + 1, ParameterAttributes.None, names[i]);
        return body;
    }
    public static unsafe void Text(IntPtr slots, Exception e)
    {
        var s = (IntPtr*)slots;
        if (e == null) { s[0] = s[1] = IntPtr.Zero; return; }
        var b = System.Text.Encoding.UTF8.GetBytes(e.ToString());
        s[0] = Marshal.AllocHGlobal(b.Length + 1); s[1] = (IntPtr)b.Length;
        Marshal.Copy(b, 0, s[0], b.Length);
    }
    public static void DropText(IntPtr p) { if (p != IntPtr.Zero) Marshal.FreeHGlobal(p); }

    internal static int Size(Type t) => t.IsPrimitive ? t == typeof(long) || t == typeof(ulong) || t == typeof(double) ? 8 : 4 : (Marshal.SizeOf(t) + 3) & ~3;
    public static void Drop(IntPtr h) { if (h != IntPtr.Zero) GCHandle.FromIntPtr(h).Free(); }
}

/// <summary>Harmony takes a DynamicMethod only from a factory method, and every patch needs one of its own. A generic class gives
/// as many as wanted from code that is compiled once: Factory of Tag{D3,Tag{D0,D11}} and so on.</summary>
internal static class Factories
{
    private static readonly List<DynamicMethod> Made = new();
    private static readonly Type[] Digits = typeof(Factories).GetNestedTypes(BindingFlags.NonPublic).Where(t => t.Name[0] == 'D').ToArray();
    private class D0 { } private class D1 { } private class D2 { } private class D3 { } private class D4 { } private class D5 { } private class D6 { } private class D7 { }
    private class Tag<A, B> { }
    private static class Factory<T>
    {
        public static int Slot;
        public static DynamicMethod Get(MethodBase original) => Made[Slot];
    }
    internal static void Slim() => Made.ForEach(Wrapping.Slim);
    internal static MethodInfo For(DynamicMethod body)
    {
        int n = Made.Count;
        Made.Add(body);
        var tag = Digits[n & 7];
        for (int k = n >> 3; k > 0; k >>= 3) tag = typeof(Tag<,>).MakeGenericType(Digits[k & 7], tag);
        var f = typeof(Factory<>).MakeGenericType(tag);
        f.GetField("Slot")!.SetValue(null, n);
        return f.GetMethod("Get")!;
    }
}

/// <summary>A .NET delegate of any type whose body is native: void f(ctx, slots). The slots hold the arguments, then room for the result.
/// Handles in the slots belong to the receiver.</summary>
internal static class NativeDelegate
{
    public sealed class Target { public IntPtr Code, Ctx; }
    internal static Delegate Make(Type type, IntPtr code, IntPtr ctx)
    {
        var invoke = type.GetMethod("Invoke") ?? throw new ArgumentException(type + " is no delegate");
        var args = invoke.GetParameters().Select(x => x.ParameterType).ToArray();
        var ret = invoke.ReturnType;
        var dm = new DynamicMethod("callback", ret, args.Prepend(typeof(Target)).ToArray(), typeof(NativeDelegate).Module, true);
        var il = dm.GetILGenerator();
        int size = args.Sum(a => ManagedPatch.Size(Thunks.Native(a))), at = 0, back = size;
        if (ret != typeof(void)) size += ManagedPatch.Size(Thunks.Native(ret));
        var slots = il.DeclareLocal(typeof(IntPtr));
        il.Emit(OpCodes.Ldc_I4, Math.Max(4, size)); il.Emit(OpCodes.Conv_U); il.Emit(OpCodes.Localloc); il.Emit(OpCodes.Stloc, slots);
        for (int i = 0; i < args.Length; i++)
        {
            il.Emit(OpCodes.Ldloc, slots); il.Emit(OpCodes.Ldc_I4, at); il.Emit(OpCodes.Add);
            il.Emit(OpCodes.Ldarg, i + 1); Thunks.ToNative(il, args[i]); il.Emit(OpCodes.Stobj, Thunks.Native(args[i]));
            at += ManagedPatch.Size(Thunks.Native(args[i]));
        }
        il.Emit(OpCodes.Ldarg_0); il.Emit(OpCodes.Ldfld, typeof(Target).GetField("Ctx")!);
        il.Emit(OpCodes.Ldloc, slots);
        il.Emit(OpCodes.Ldarg_0); il.Emit(OpCodes.Ldfld, typeof(Target).GetField("Code")!);
        il.EmitCalli(OpCodes.Calli, CallingConvention.Cdecl, typeof(void), new[] { typeof(IntPtr), typeof(IntPtr) });
        if (ret != typeof(void))
        {
            var n = Thunks.Native(ret);
            il.Emit(OpCodes.Ldloc, slots); il.Emit(OpCodes.Ldc_I4, back); il.Emit(OpCodes.Add); il.Emit(OpCodes.Ldobj, n);
            Thunks.ToManaged(il, ret);
            if (n == typeof(IntPtr) && ret != typeof(string) && !Thunks.IsGame(ret) && ret != typeof(IntPtr)) { il.Emit(OpCodes.Ldloc, slots); il.Emit(OpCodes.Ldc_I4, back); il.Emit(OpCodes.Add); il.Emit(OpCodes.Ldobj, n); il.Emit(OpCodes.Call, typeof(ManagedPatch).GetMethod(nameof(ManagedPatch.Drop))!); }
        }
        il.Emit(OpCodes.Ret);
        var made = dm.CreateDelegate(type, new Target { Code = code, Ctx = ctx });
        if (dm is DynamicMethod built) Wrapping.Slim(built);
        return made;
    }
}

/// <summary>Harmony's native detours around game methods: the Rust side puts its own around them, and one between a wrapper and the game.</summary>
public static class Wrapping
{
    private const BindingFlags Hidden = BindingFlags.Static | BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic;
    private static readonly System.Collections.ICollection Built = (System.Collections.ICollection)typeof(PatchManager).GetField("ReplacementToOriginals", Hidden)!.GetValue(null);
    private static readonly Dictionary<MethodBase, MethodPatcher> Patchers = (Dictionary<MethodBase, MethodPatcher>)typeof(PatchManager).GetField("MethodPatchers", Hidden)!.GetValue(null);
    private static FieldInfo original, modified, detour;
    /// <summary>Harmony keeps the whole taken-apart code of every patched .NET method, only to show it when a build fails. Around 80 KB each.</summary>
    private static readonly FieldInfo Body = typeof(ManagedMethodPatcher).GetField("hookBody", Hidden);
    /// <summary>With RUSTMOD_HEAP=1, see Host.Heap</summary>
    public static void Heap(string when) => Host.Heap(Host.Plugins[^1], when);
    /// <summary>The builder of a method made at run time is of no use once the method exists, but it holds buffers as long as the code.</summary>
    private static readonly FieldInfo Builder = typeof(DynamicMethod).GetField("m_ilGenerator", Hidden), Handle = typeof(DynamicMethod).GetField("m_methodHandle", Hidden);
    internal static void Slim(DynamicMethod m) { if (Builder != null && Handle?.GetValue(m) != null) Builder.SetValue(m, null); }
    private static readonly System.Collections.IDictionary Resolved = typeof(MonoMod.Utils.ReflectionHelper).GetField("ResolveReflectionCache", Hidden)?.GetValue(null) as System.Collections.IDictionary;
    /// <summary>After a round of building: lets go of everything that was only needed for it.</summary>
    public static void Tidy()
    {
        Forget(); Heap("without the code of the patches");
        lock (Built) foreach (KeyValuePair<WeakReference, MethodBase> r in Built) if (r.Key.Target is DynamicMethod m) Slim(m);
        Heap("without the builders of the replacements");
        Factories.Slim(); Heap("without the builders of the stubs");
        if (Resolved != null) lock (Resolved) Resolved.Clear();
        Heap("without the names MonoMod has looked up");
    }
    public static void Forget() { if (Body != null) lock (Patchers) foreach (var p in Patchers.Values) if (p is ManagedMethodPatcher) Body.SetValue(p, null); }
    public static void Forget(MethodBase m) { if (Body != null) lock (Patchers) if (Patchers.TryGetValue(m, out var p) && p is ManagedMethodPatcher) Body.SetValue(p, null); }
    internal static int Epoch => Built.Count;

    /// <summary>Pairs: the MethodInfo of the game method, the MethodInfo copy the wrapper calls (its first field is the address of the code).</summary>
    internal static unsafe int List(IntPtr* to, int cap)
    {
        int n = 0;
        lock (Patchers) foreach (var p in Patchers.Values)
        {
            if (p.GetType().Name != "Il2CppDetourMethodPatcher") continue;
            detour ??= p.GetType().GetField("nativeDetour", Hidden);
            original ??= p.GetType().GetField("originalNativeMethodInfo", Hidden);
            modified ??= p.GetType().GetField("modifiedNativeMethodInfo", Hidden);
            if (detour!.GetValue(p) == null) continue;
            if (n < cap)
            {
                to[2 * n] = ((Il2CppInterop.Runtime.Runtime.VersionSpecific.MethodInfo.INativeMethodInfoStruct)original!.GetValue(p)!).Pointer;
                to[2 * n + 1] = ((Il2CppInterop.Runtime.Runtime.VersionSpecific.MethodInfo.INativeMethodInfoStruct)modified!.GetValue(p)!).Pointer;
            }
            n++;
        }
        return n;
    }
}

/// <summary>.NET compiles a method again after some thirty calls. Harmony's jump stands in the first version, so from then on every patch on
/// the method is dead, without a word. A method that is marked as "not for the second round" before its first call keeps its patches.
/// The mark is a bit in the runtime's own record of the method; it is only touched when two methods whose state is known show that the
/// bit is where .NET 6 has it.</summary>
public static unsafe class Steady
{
    private const byte Tiered = 0x20;
    [System.Runtime.CompilerServices.MethodImpl(System.Runtime.CompilerServices.MethodImplOptions.NoInlining)] private static void Usual() { }
    [System.Runtime.CompilerServices.MethodImpl(System.Runtime.CompilerServices.MethodImplOptions.NoInlining | System.Runtime.CompilerServices.MethodImplOptions.NoOptimization)] private static void Fixed() { }
    private static byte* Bits(MethodBase m) => (byte*)m.MethodHandle.Value + 3;
    private static readonly bool Known = Environment.GetEnvironmentVariable("RUSTMOD_NOSTEADY") != "1" && Environment.Version.Major == 6
        && (*Bits(typeof(Steady).GetMethod(nameof(Usual), BindingFlags.Static | BindingFlags.NonPublic)!) & Tiered) != 0
        && (*Bits(typeof(Steady).GetMethod(nameof(Fixed), BindingFlags.Static | BindingFlags.NonPublic)!) & Tiered) == 0;
    /// <summary>For the core test: what the two known methods look like in memory.</summary>
    public static string Look()
    {
        static string Hex(string n) { var b = (byte*)typeof(Steady).GetMethod(n, BindingFlags.Static | BindingFlags.NonPublic)!.MethodHandle.Value; return string.Join(" ", Enumerable.Range(0, 12).Select(i => b[i].ToString("x2"))); }
        return $"{Environment.Version} known {Known} usual {Hex(nameof(Usual))} fixed {Hex(nameof(Fixed))} tiering {Environment.GetEnvironmentVariable("DOTNET_TieredCompilation") ?? "unset"} {AppContext.GetData("System.Runtime.TieredCompilation") ?? "default"}";
    }
    /// <summary>Methods kept, and methods that had already run when their first patch came.</summary>
    public static int Kept, Late;
    public static void Keep(MethodBase m)
    {
        if (!Known || m is DynamicMethod || m.DeclaringType == null || m.IsVirtual || m.IsGenericMethod || m.DeclaringType.IsGenericType || Thunks.IsGame(m.DeclaringType)) return;
        var bits = Bits(m);
        if ((*bits & Tiered) == 0) return;
        // A method that was never called is entered through a call into the runtime; after the first compilation that is a jump.
        var entry = (byte*)m.MethodHandle.GetFunctionPointer();
        if (*entry != 0xE8) { Late++; return; }
        *bits &= unchecked((byte)~Tiered);
        Kept++;
    }
}
