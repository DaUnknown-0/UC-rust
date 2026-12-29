// The pictures and sounds of The Other Roles, taken out of the DLL the player has. Copyright (C) 2026 DaUnknown-0, GPL-3.0-or-later.
// So they are in no download. Format: mods/rules/src/pictures.rs, the same file as tools/torpack.py makes out of the source.
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using Mono.Cecil;

namespace TorRust
{
    internal static class TorPack
    {
        public const string File = "TheOtherRoles.pack";
        private const string Root = "TheOtherRoles.Resources.";
        // In a DLL a folder ends with a dot as well
        private static readonly string[] Folders = { "ThirdParty.Submerged", "ThirdParty", "conversion", "HorseHats", "IntroAnimation", "PortalAnimation", "SoundEffects", "TricksterAnimation", "Txt", "Updating" };
        // The updater of the original and notes are not needed
        private static readonly string[] Left = { ".exe", ".md", ".dll" };

        private static string PathOf(string name)
        {
            name = name[Root.Length..];
            return Folders.FirstOrDefault(f => name.StartsWith(f + ".", StringComparison.Ordinal)) is string f ? f.Replace('.', '/') + "/" + name[(f.Length + 1)..] : name;
        }
        public static void Write(string dll, string to)
        {
            using var a = AssemblyDefinition.ReadAssembly(new MemoryStream(System.IO.File.ReadAllBytes(dll)));
            var all = a.MainModule.Resources.OfType<EmbeddedResource>().Where(r => r.Name.StartsWith(Root, StringComparison.Ordinal) && !Left.Contains(Path.GetExtension(r.Name)))
                .Select(r => (Name: PathOf(r.Name), Data: r.GetResourceData())).OrderBy(r => r.Name.ToLowerInvariant(), StringComparer.Ordinal).ToList();
            using var w = new BinaryWriter(System.IO.File.Create(to));
            w.Write(Encoding.ASCII.GetBytes("TORP")); w.Write(all.Count);
            int at = 8 + all.Sum(r => 10 + Encoding.UTF8.GetByteCount(r.Name));
            foreach (var (name, data) in all)
            {
                byte[] n = Encoding.UTF8.GetBytes(name);
                w.Write(at); w.Write(data.Length); w.Write((ushort)n.Length); w.Write(n);
                at += data.Length;
            }
            foreach (var r in all) w.Write(r.Data);
        }
    }
}
