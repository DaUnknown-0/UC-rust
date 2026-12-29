// The sound decoder others borrow from this assembly by reflection (NVorbis was in the C# version). Copyright (C) 2026 DaUnknown-0, GPL-3.0-or-later.
using System;
using System.IO;
using UnknownsCollection;

namespace NVorbis;

/// <summary>Also usable on a thread of its own: the native decoder has no tie to the game.</summary>
public sealed unsafe class VorbisReader : IDisposable
{
    private IntPtr native;
    private static IntPtr* Table => (IntPtr*)Native.Ogg;
    public int Channels { get; }
    public int SampleRate { get; }
    /// <summary>Of one channel</summary>
    public long TotalSamples { get; }
    public VorbisReader(Stream stream, bool closeOnDispose)
    {
        using var all = new MemoryStream();
        stream.CopyTo(all);
        if (closeOnDispose) stream.Dispose();
        long* head = stackalloc long[3];
        if (Native.Ogg != IntPtr.Zero) fixed (byte* data = all.GetBuffer()) native = ((delegate* unmanaged[Cdecl]<byte*, int, long*, IntPtr>)Table[0])(data, (int)all.Length, head);
        if (native == IntPtr.Zero) throw new InvalidDataException("no Ogg Vorbis");
        (Channels, SampleRate, TotalSamples) = ((int)head[0], (int)head[1], head[2]);
    }
    /// <summary>All channels in turn. 0: the end</summary>
    public int ReadSamples(float[] buffer, int offset, int count)
    {
        if (native == IntPtr.Zero || offset < 0 || count < 0 || offset + count > buffer.Length) return 0;
        fixed (float* to = buffer) return ((delegate* unmanaged[Cdecl]<IntPtr, float*, int, int>)Table[1])(native, to + offset, count);
    }
    public void Dispose() { if (native != IntPtr.Zero) ((delegate* unmanaged[Cdecl]<IntPtr, void>)Table[2])(native); native = IntPtr.Zero; }
}
