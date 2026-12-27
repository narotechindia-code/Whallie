using System.Runtime.InteropServices;
using System.Text;
using Windows.ApplicationModel.DataTransfer;
using Windows.Storage;

namespace Whallie.Services;

/// <summary>
/// Universal Windows shell transfer helper:
/// - Win32 CF_HDROP Clipboard file copy (retry loop, zero CLIPBRD_E_CANT_OPEN crashes, Ctrl+V anywhere)
/// - Thread-safe StorageItem resolution for Drag-OUT (any file type)
/// - Copy / Move to folder with collision handling & cross-volume fallback
/// - Unpackaged WinUI 3 native Windows Share Sheet (fully crash-guarded)
/// </summary>
public static class ShellTransferService
{
    public static List<IStorageItem> ResolveStorageItems(IEnumerable<string> paths)
    {
        var targets = paths
            .Where(x => !string.IsNullOrWhiteSpace(x))
            .Distinct(StringComparer.OrdinalIgnoreCase)
            .Take(64)
            .ToList();
        if (targets.Count == 0) return [];

        try
        {
            return Task.Run(async () =>
            {
                var list = new List<IStorageItem>(targets.Count);
                foreach (var p in targets)
                {
                    try
                    {
                        if (File.Exists(p))
                            list.Add(await StorageFile.GetFileFromPathAsync(p));
                        else if (Directory.Exists(p))
                            list.Add(await StorageFolder.GetFolderFromPathAsync(p));
                    }
                    catch { }
                }
                return list;
            }).WaitAsync(TimeSpan.FromSeconds(2)).GetAwaiter().GetResult();
        }
        catch
        {
            return [];
        }
    }

    // ---- Rock-solid Win32 CF_HDROP Clipboard (never throws 0x800401D0!) ----
    private const uint CF_HDROP = 15;
    private const uint CF_UNICODETEXT = 13;
    private const uint GMEM_MOVEABLE = 0x0002;
    private const uint GMEM_ZEROINIT = 0x0040;

    [StructLayout(LayoutKind.Sequential)]
    private struct DROPFILES
    {
        public uint pFiles;
        public int ptX;
        public int ptY;
        public int fNC;
        public int fWide;
    }

    [DllImport("user32.dll", SetLastError = true)]
    private static extern bool OpenClipboard(nint hWndNewOwner);

    [DllImport("user32.dll", SetLastError = true)]
    private static extern bool EmptyClipboard();

    [DllImport("user32.dll", SetLastError = true)]
    private static extern nint SetClipboardData(uint uFormat, nint hMem);

    [DllImport("user32.dll", SetLastError = true)]
    private static extern bool CloseClipboard();

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern nint GlobalAlloc(uint uFlags, nuint dwBytes);

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern nint GlobalLock(nint hMem);

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool GlobalUnlock(nint hMem);

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern nint GlobalFree(nint hMem);

    private static bool TryOpenClipboardWithRetry(nint hwnd)
    {
        for (int i = 0; i < 12; i++)
        {
            if (OpenClipboard(hwnd)) return true;
            Thread.Sleep(15);
        }
        return false;
    }

    public static Task<int> CopyToClipboardAsync(IEnumerable<string> paths, nint ownerHwnd = 0)
    {
        var valid = paths
            .Where(p => !string.IsNullOrWhiteSpace(p) && (File.Exists(p) || Directory.Exists(p)))
            .Distinct(StringComparer.OrdinalIgnoreCase)
            .ToList();
        if (valid.Count == 0) return Task.FromResult(0);

        return Task.FromResult(CopyFilesWin32(valid, ownerHwnd) ? valid.Count : 0);
    }

    public static bool CopyFilesWin32(List<string> paths, nint ownerHwnd = 0)
    {
        if (paths.Count == 0) return false;
        nint hMem = 0;
        bool transferred = false;
        try
        {
            if (!TryOpenClipboardWithRetry(ownerHwnd)) return false;
            try
            {
                if (!EmptyClipboard()) return false;

                var fileBytes = Encoding.Unicode.GetBytes(string.Join('\0', paths) + "\0\0");
                int hdrSize = Marshal.SizeOf<DROPFILES>();
                nuint total = (nuint)(hdrSize + fileBytes.Length);

                hMem = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, total);
                if (hMem == 0) return false;

                var ptr = GlobalLock(hMem);
                if (ptr == 0) return false;
                try
                {
                    var df = new DROPFILES { pFiles = (uint)hdrSize, fWide = 1 };
                    Marshal.StructureToPtr(df, ptr, false);
                    Marshal.Copy(fileBytes, 0, ptr + hdrSize, fileBytes.Length);
                }
                finally
                {
                    GlobalUnlock(hMem);
                }

                if (SetClipboardData(CF_HDROP, hMem) == 0) return false;
                transferred = true;
                return true;
            }
            finally
            {
                CloseClipboard();
                if (!transferred && hMem != 0) GlobalFree(hMem);
            }
        }
        catch
        {
            if (!transferred && hMem != 0) GlobalFree(hMem);
            return false;
        }
    }

    public static bool CopyTextWin32(string text, nint ownerHwnd = 0)
    {
        nint hMem = 0;
        bool transferred = false;
        try
        {
            if (!TryOpenClipboardWithRetry(ownerHwnd)) return false;
            try
            {
                if (!EmptyClipboard()) return false;
                var bytes = Encoding.Unicode.GetBytes((text ?? "") + "\0");
                hMem = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, (nuint)bytes.Length);
                if (hMem == 0) return false;
                var ptr = GlobalLock(hMem);
                if (ptr == 0) return false;
                try { Marshal.Copy(bytes, 0, ptr, bytes.Length); }
                finally { GlobalUnlock(hMem); }
                if (SetClipboardData(CF_UNICODETEXT, hMem) == 0) return false;
                transferred = true;
                return true;
            }
            finally
            {
                CloseClipboard();
                if (!transferred && hMem != 0) GlobalFree(hMem);
            }
        }
        catch
        {
            if (!transferred && hMem != 0) GlobalFree(hMem);
            return false;
        }
    }

    public static List<(string Src, string Dst)> CopyToFolder(IEnumerable<string> paths, string destFolder)
    {
        var done = new List<(string, string)>();
        if (!Directory.Exists(destFolder)) return done;
        foreach (var src in paths.Where(File.Exists).Distinct(StringComparer.OrdinalIgnoreCase))
        {
            try
            {
                var dst = UniqueDestPath(destFolder, Path.GetFileName(src));
                File.Copy(src, dst, overwrite: false);
                done.Add((src, dst));
            }
            catch { }
        }
        return done;
    }

    public static List<(string Src, string Dst)> MoveToFolder(IEnumerable<string> paths, string destFolder)
    {
        var done = new List<(string, string)>();
        if (!Directory.Exists(destFolder)) return done;
        foreach (var src in paths.Where(File.Exists).Distinct(StringComparer.OrdinalIgnoreCase))
        {
            try
            {
                var srcDir = Path.GetDirectoryName(Path.GetFullPath(src)) ?? "";
                if (srcDir.Equals(Path.GetFullPath(destFolder), StringComparison.OrdinalIgnoreCase)) continue;
                var dst = UniqueDestPath(destFolder, Path.GetFileName(src));
                try
                {
                    File.Move(src, dst, overwrite: false);
                }
                catch (IOException)
                {
                    File.Copy(src, dst, overwrite: false);
                    File.Delete(src);
                }
                done.Add((src, dst));
            }
            catch { }
        }
        return done;
    }

    private static string UniqueDestPath(string folder, string fileName)
    {
        var candidate = Path.Combine(folder, fileName);
        if (!File.Exists(candidate)) return candidate;
        var stem = Path.GetFileNameWithoutExtension(fileName);
        var ext = Path.GetExtension(fileName);
        for (int i = 2; i < 1000; i++)
        {
            var next = Path.Combine(folder, $"{stem} ({i}){ext}");
            if (!File.Exists(next)) return next;
        }
        return Path.Combine(folder, $"{stem}_{Guid.NewGuid():N}{ext}");
    }

    // ---- Native Windows Share Sheet for unpackaged WinUI 3 (fully guarded) ----
    private static readonly Guid DataTransferManagerIid = new("a5caee9b-8708-49d1-8d36-67d25a8da00c");

    [ComImport]
    [Guid("3A3DCD6C-3EAB-43DC-BCDE-45671CE800C8")]
    [InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IDataTransferManagerInterop
    {
        IntPtr GetForWindow([In] IntPtr appWindow, [In] ref Guid riid);
        void ShowShareUIForWindow([In] IntPtr appWindow);
    }

    private static List<IStorageItem> _pendingShareItems = [];
    private static string _pendingShareTitle = "Whallie";
    private static bool _shareHooked;
    private static DataTransferManager? _dtm;

    public static bool ShareFiles(nint hwnd, string title, IEnumerable<string> paths)
    {
        if (hwnd == 0) return false;
        var items = ResolveStorageItems(paths);
        if (items.Count == 0) return false;

        _pendingShareItems = items;
        _pendingShareTitle = string.IsNullOrWhiteSpace(title) ? "Whallie" : title;

        try
        {
            var interop = DataTransferManager.As<IDataTransferManagerInterop>();
            if (!_shareHooked)
            {
                var iid = DataTransferManagerIid;
                var ptr = interop.GetForWindow(hwnd, ref iid);
                if (ptr == 0) return false;
                _dtm = WinRT.MarshalInterface<DataTransferManager>.FromAbi(ptr);
                if (_dtm == null) return false;
                _dtm.DataRequested += (_, args) =>
                {
                    try
                    {
                        var req = args.Request;
                        req.Data.Properties.Title = _pendingShareTitle;
                        req.Data.Properties.Description = _pendingShareItems.Count == 1
                            ? _pendingShareItems[0].Name
                            : $"{_pendingShareItems.Count} items from Whallie";
                        req.Data.SetStorageItems(_pendingShareItems, readOnly: true);
                    }
                    catch { }
                };
                _shareHooked = true;
            }
            interop.ShowShareUIForWindow(hwnd);
            return true;
        }
        catch
        {
            return false;
        }
    }
}
