using System.Runtime.InteropServices;
using System.Text;

namespace Whallie.Services;

/// <summary>
/// ABI-verified dynamic P/Invoke wrapper for libmpv-2.dll (API 2.7 + SW render API).
/// </summary>
public sealed unsafe class MpvNative : IDisposable
{
    public const int MPV_FORMAT_STRING = 1;
    public const int MPV_FORMAT_FLAG = 3;
    public const int MPV_FORMAT_INT64 = 4;
    public const int MPV_FORMAT_DOUBLE = 5;

    public const int MPV_EVENT_NONE = 0;
    public const int MPV_EVENT_SHUTDOWN = 1;
    public const int MPV_EVENT_END_FILE = 7;
    public const int MPV_EVENT_FILE_LOADED = 8;
    public const int MPV_EVENT_VIDEO_RECONFIG = 17;
    public const int MPV_EVENT_SEEK = 20;
    public const int MPV_EVENT_PLAYBACK_RESTART = 21;

    public const int MPV_END_FILE_REASON_EOF = 0;
    public const int MPV_END_FILE_REASON_STOP = 2;
    public const int MPV_END_FILE_REASON_QUIT = 3;
    public const int MPV_END_FILE_REASON_ERROR = 4;
    public const int MPV_END_FILE_REASON_REDIRECT = 5;

    [StructLayout(LayoutKind.Sequential)]
    public struct MpvEventEndFile
    {
        public int Reason;
        public int Error;
    }

    public const int MPV_RENDER_PARAM_INVALID = 0;
    public const int MPV_RENDER_PARAM_API_TYPE = 1;
    public const int MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME = 12;
    public const int MPV_RENDER_PARAM_SW_SIZE = 17;
    public const int MPV_RENDER_PARAM_SW_FORMAT = 18;
    public const int MPV_RENDER_PARAM_SW_STRIDE = 19;
    public const int MPV_RENDER_PARAM_SW_POINTER = 20;
    public const ulong MPV_RENDER_UPDATE_FRAME = 1;

    [StructLayout(LayoutKind.Sequential)]
    public struct MpvEvent
    {
        public int EventId;
        public int Error;
        public ulong ReplyUserdata;
        public nint Data;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct MpvRenderParam
    {
        public int Type;
        public nint Data;
    }

    [UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate ulong FnApiVersion();
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate nint FnCreate();
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate int FnInitialize(nint ctx);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate void FnTerminateDestroy(nint ctx);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate int FnSetOptionString(nint ctx, byte* name, byte* value);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate int FnCommand(nint ctx, byte** args);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate int FnSetPropertyString(nint ctx, byte* name, byte* value);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate int FnSetProperty(nint ctx, byte* name, int format, void* data);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate int FnGetProperty(nint ctx, byte* name, int format, void* data);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate byte* FnGetPropertyString(nint ctx, byte* name);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate void FnFree(void* data);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate MpvEvent* FnWaitEvent(nint ctx, double timeout);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate int FnRenderCreate(out nint res, nint mpv, MpvRenderParam* param);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate ulong FnRenderUpdate(nint ctx);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate int FnRenderRender(nint ctx, MpvRenderParam* param);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate void FnRenderFree(nint ctx);

    private readonly nint _lib;
    private nint _handle;
    private nint _render;

    private readonly FnApiVersion _apiVersion;
    private readonly FnCreate _create;
    private readonly FnInitialize _initialize;
    private readonly FnTerminateDestroy _destroy;
    private readonly FnSetOptionString _setOptionString;
    private readonly FnCommand _command;
    private readonly FnSetPropertyString _setPropString;
    private readonly FnSetProperty _setProp;
    private readonly FnGetProperty _getProp;
    private readonly FnGetPropertyString _getPropString;
    private readonly FnFree _free;
    private readonly FnWaitEvent _waitEvent;
    private readonly FnRenderCreate _renderCreate;
    private readonly FnRenderUpdate _renderUpdate;
    private readonly FnRenderRender _renderRender;
    private readonly FnRenderFree _renderFree;

    public string ApiVersion { get; }

    public MpvNative(string dllPath, string hwdec = "auto-copy-safe", bool audioNull = false)
    {
        _lib = NativeLibrary.Load(dllPath);
        T Sym<T>(string name) where T : Delegate => Marshal.GetDelegateForFunctionPointer<T>(NativeLibrary.GetExport(_lib, name));

        _apiVersion = Sym<FnApiVersion>("mpv_client_api_version");
        _create = Sym<FnCreate>("mpv_create");
        _initialize = Sym<FnInitialize>("mpv_initialize");
        _destroy = Sym<FnTerminateDestroy>("mpv_terminate_destroy");
        _setOptionString = Sym<FnSetOptionString>("mpv_set_option_string");
        _command = Sym<FnCommand>("mpv_command");
        _setPropString = Sym<FnSetPropertyString>("mpv_set_property_string");
        _setProp = Sym<FnSetProperty>("mpv_set_property");
        _getProp = Sym<FnGetProperty>("mpv_get_property");
        _getPropString = Sym<FnGetPropertyString>("mpv_get_property_string");
        _free = Sym<FnFree>("mpv_free");
        _waitEvent = Sym<FnWaitEvent>("mpv_wait_event");
        _renderCreate = Sym<FnRenderCreate>("mpv_render_context_create");
        _renderUpdate = Sym<FnRenderUpdate>("mpv_render_context_update");
        _renderRender = Sym<FnRenderRender>("mpv_render_context_render");
        _renderFree = Sym<FnRenderFree>("mpv_render_context_free");

        var v = _apiVersion();
        ApiVersion = $"{v >> 16}.{v & 0xFFFF}";

        _handle = _create();
        if (_handle == 0) throw new InvalidOperationException("mpv_create returned null");

        SetOption("vo", "libmpv");
        SetOption("keep-open", "yes");
        SetOption("keep-open-pause", "yes");
        SetOption("hwdec", hwdec);
        SetOption("input-default-bindings", "no");
        SetOption("input-vo-keyboard", "no");
        SetOption("osc", "no");
        SetOption("osd-level", "0");
        SetOption("terminal", "no");
        SetOption("audio-display", "no");
        SetOption("sub-auto", "fuzzy");
        SetOption("sub-font", "Poppins");
        SetOption("volume-max", "150");
        SetOption("ytdl", "no");
        SetOption("hr-seek", "default");
        SetOption("vd-lavc-threads", "0");
        SetOption("framedrop", "vo");
        SetOption("sws-scaler", "fast-bilinear");
        SetOption("video-latency-hacks", "yes");
        SetOption("correct-pts", "yes");
        if (audioNull) SetOption("ao", "null");

        var rc = _initialize(_handle);
        if (rc < 0) throw new InvalidOperationException($"mpv_initialize failed: {rc}");
    }

    public void InitSwRender()
    {
        var sw = Encoding.UTF8.GetBytes("sw\0");
        fixed (byte* pSw = sw)
        {
            var prm = stackalloc MpvRenderParam[2];
            prm[0] = new MpvRenderParam { Type = MPV_RENDER_PARAM_API_TYPE, Data = (nint)pSw };
            prm[1] = new MpvRenderParam { Type = MPV_RENDER_PARAM_INVALID, Data = 0 };
            var rc = _renderCreate(out _render, _handle, prm);
            if (rc < 0 || _render == 0) throw new InvalidOperationException($"mpv_render_context_create failed: {rc}");
        }
    }

    public bool NeedsRender() => _render != 0 && (_renderUpdate(_render) & MPV_RENDER_UPDATE_FRAME) != 0;

    public bool RenderBgra(int width, int height, byte[] buffer)
    {
        if (_render == 0 || width <= 0 || height <= 0) return false;
        nuint stride = (nuint)(width * 4);
        if (buffer.Length < (int)stride * height) return false;

        int* size = stackalloc int[2];
        size[0] = width;
        size[1] = height;
        var fmt = Encoding.UTF8.GetBytes("bgr0\0");
        nuint strideVal = stride;
        int noBlock = 0;

        fixed (byte* pFmt = fmt)
        fixed (byte* pBuf = buffer)
        {
            var prm = stackalloc MpvRenderParam[6];
            prm[0] = new MpvRenderParam { Type = MPV_RENDER_PARAM_SW_SIZE, Data = (nint)size };
            prm[1] = new MpvRenderParam { Type = MPV_RENDER_PARAM_SW_FORMAT, Data = (nint)pFmt };
            prm[2] = new MpvRenderParam { Type = MPV_RENDER_PARAM_SW_STRIDE, Data = (nint)(&strideVal) };
            prm[3] = new MpvRenderParam { Type = MPV_RENDER_PARAM_SW_POINTER, Data = (nint)pBuf };
            prm[4] = new MpvRenderParam { Type = MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME, Data = (nint)(&noBlock) };
            prm[5] = new MpvRenderParam { Type = MPV_RENDER_PARAM_INVALID, Data = 0 };
            return _renderRender(_render, prm) >= 0;
        }
    }

    private static byte[] Z(string s) => Encoding.UTF8.GetBytes(s + "\0");

    public void SetOption(string name, string value)
    {
        var n = Z(name); var v = Z(value);
        fixed (byte* pn = n) fixed (byte* pv = v) _setOptionString(_handle, pn, pv);
    }

    public int Command(params string[] args)
    {
        var bufs = args.Select(Z).ToArray();
        var ptrs = new byte*[bufs.Length + 1];
        var handles = bufs.Select(b => GCHandle.Alloc(b, GCHandleType.Pinned)).ToArray();
        try
        {
            for (int i = 0; i < bufs.Length; i++) ptrs[i] = (byte*)handles[i].AddrOfPinnedObject();
            ptrs[bufs.Length] = null;
            fixed (byte** pp = ptrs) return _command(_handle, pp);
        }
        finally
        {
            foreach (var h in handles) h.Free();
        }
    }

    public void SetProperty(string name, string value)
    {
        var n = Z(name); var v = Z(value);
        fixed (byte* pn = n) fixed (byte* pv = v) _setPropString(_handle, pn, pv);
    }

    public void SetPropertyFlag(string name, bool value)
    {
        var n = Z(name); int f = value ? 1 : 0;
        fixed (byte* pn = n) _setProp(_handle, pn, MPV_FORMAT_FLAG, &f);
    }

    public void SetPropertyDouble(string name, double value)
    {
        var n = Z(name);
        fixed (byte* pn = n) _setProp(_handle, pn, MPV_FORMAT_DOUBLE, &value);
    }

    public void SetPropertyInt(string name, long value)
    {
        var n = Z(name);
        fixed (byte* pn = n) _setProp(_handle, pn, MPV_FORMAT_INT64, &value);
    }

    public double? GetDouble(string name)
    {
        var n = Z(name); double d = 0;
        fixed (byte* pn = n) return _getProp(_handle, pn, MPV_FORMAT_DOUBLE, &d) >= 0 ? d : null;
    }

    public long? GetInt(string name)
    {
        var n = Z(name); long v = 0;
        fixed (byte* pn = n) return _getProp(_handle, pn, MPV_FORMAT_INT64, &v) >= 0 ? v : null;
    }

    public bool? GetFlag(string name)
    {
        var n = Z(name); int f = 0;
        fixed (byte* pn = n) return _getProp(_handle, pn, MPV_FORMAT_FLAG, &f) >= 0 ? f != 0 : null;
    }

    public string? GetString(string name)
    {
        var n = Z(name);
        fixed (byte* pn = n)
        {
            var ptr = _getPropString(_handle, pn);
            if (ptr == null) return null;
            var s = Marshal.PtrToStringUTF8((nint)ptr);
            _free(ptr);
            return s;
        }
    }

    public (int EventId, int Error, int Reason) PollEvent()
    {
        var ev = _waitEvent(_handle, 0);
        if (ev == null) return (MPV_EVENT_NONE, 0, 0);
        int reason = 0;
        int err = ev->Error;
        if (ev->EventId == MPV_EVENT_END_FILE && ev->Data != 0)
        {
            var ef = (MpvEventEndFile*)ev->Data;
            reason = ef->Reason;
            if (ef->Error != 0) err = ef->Error;
        }
        return (ev->EventId, err, reason);
    }

    public void Dispose()
    {
        if (_render != 0) { _renderFree(_render); _render = 0; }
        if (_handle != 0) { _destroy(_handle); _handle = 0; }
        NativeLibrary.Free(_lib);
    }
}
