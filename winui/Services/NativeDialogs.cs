using System.Runtime.InteropServices;

namespace Whallie.Services;

/// <summary>
/// Rock-solid native Win32 COM IFileOpenDialog helpers.
/// Works 100% reliably in unpackaged WinUI 3 apps, elevated/admin mode, and Windows 11 Insider builds
/// where WinRT FileOpenPicker / FolderPicker can throw COM exceptions or crash.
/// </summary>
public static class NativeDialogs
{
    [Flags]
    private enum FOS : uint
    {
        OVERWRITEPROMPT = 0x2,
        NOCHANGEDIR = 0x8,
        PICKFOLDERS = 0x20,
        FORCEFILESYSTEM = 0x40,
        ALLOWMULTISELECT = 0x200,
        PATHMUSTEXIST = 0x800,
        FILEMUSTEXIST = 0x1000,
    }

    private enum SIGDN : uint
    {
        FILESYSPATH = 0x80058000,
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct COMDLG_FILTERSPEC
    {
        public string pszName;
        public string pszSpec;
    }

    [ComImport, Guid("43826D1E-E718-42EE-BC55-A1E261C37BFE"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IShellItem
    {
        void BindToHandler(nint pbc, in Guid bhid, in Guid riid, out nint ppv);
        void GetParent(out IShellItem ppsi);
        void GetDisplayName(SIGDN sigdnName, [MarshalAs(UnmanagedType.LPWStr)] out string ppszName);
        void GetAttributes(uint sfgaoMask, out uint psfgaoAttribs);
        void Compare(IShellItem psi, uint hint, out int piOrder);
    }

    [ComImport, Guid("B63EA76D-1F85-456F-A19C-48159EFA858B"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IShellItemArray
    {
        void BindToHandler(nint pbc, in Guid bhid, in Guid riid, out nint ppvOut);
        void GetPropertyStore(int flags, in Guid riid, out nint ppv);
        void GetPropertyDescriptionList(nint keyType, in Guid riid, out nint ppv);
        void GetAttributes(int attribFlags, uint sfgaoMask, out uint psfgaoAttribs);
        void GetCount(out uint pdwNumItems);
        void GetItemAt(uint dwIndex, out IShellItem ppsi);
    }

    [ComImport, Guid("42F85136-DB7E-439C-85F1-E4075D135FC8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IFileDialog
    {
        [PreserveSig] int Show(nint hwndOwner);
        void SetFileTypes(uint cFileTypes, [MarshalAs(UnmanagedType.LPArray)] COMDLG_FILTERSPEC[] rgFilterSpec);
        void SetFileTypeIndex(uint iFileType);
        void GetFileTypeIndex(out uint piFileType);
        void Advise(nint pfde, out uint pdwCookie);
        void Unadvise(uint dwCookie);
        void SetOptions(FOS fos);
        void GetOptions(out FOS pfos);
        void SetDefaultFolder(IShellItem psi);
        void SetFolder(IShellItem psi);
        void GetFolder(out IShellItem ppsi);
        void GetCurrentSelection(out IShellItem ppsi);
        void SetFileName([MarshalAs(UnmanagedType.LPWStr)] string pszName);
        void GetFileName([MarshalAs(UnmanagedType.LPWStr)] out string pszName);
        void SetTitle([MarshalAs(UnmanagedType.LPWStr)] string pszTitle);
        void SetOkButtonLabel([MarshalAs(UnmanagedType.LPWStr)] string pszText);
        void SetFileNameLabel([MarshalAs(UnmanagedType.LPWStr)] string pszLabel);
        void GetResult(out IShellItem ppsi);
        void AddPlace(IShellItem psi, int fdap);
        void SetDefaultExtension([MarshalAs(UnmanagedType.LPWStr)] string pszDefaultExtension);
        void Close(int hr);
        void SetClientGuid(in Guid guid);
        void ClearClientData();
        void SetFilter(nint pFilter);
    }

    [ComImport, Guid("D57C7288-D4AD-4768-BE02-9D969532D960"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IFileOpenDialog
    {
        // IModalWindow
        [PreserveSig] int Show(nint hwndOwner);
        // IFileDialog (exact vtable slots 4..26)
        void SetFileTypes(uint cFileTypes, [MarshalAs(UnmanagedType.LPArray)] COMDLG_FILTERSPEC[] rgFilterSpec);
        void SetFileTypeIndex(uint iFileType);
        void GetFileTypeIndex(out uint piFileType);
        void Advise(nint pfde, out uint pdwCookie);
        void Unadvise(uint dwCookie);
        void SetOptions(FOS fos);
        void GetOptions(out FOS pfos);
        void SetDefaultFolder(IShellItem psi);
        void SetFolder(IShellItem psi);
        void GetFolder(out IShellItem ppsi);
        void GetCurrentSelection(out IShellItem ppsi);
        void SetFileName([MarshalAs(UnmanagedType.LPWStr)] string pszName);
        void GetFileName([MarshalAs(UnmanagedType.LPWStr)] out string pszName);
        void SetTitle([MarshalAs(UnmanagedType.LPWStr)] string pszTitle);
        void SetOkButtonLabel([MarshalAs(UnmanagedType.LPWStr)] string pszText);
        void SetFileNameLabel([MarshalAs(UnmanagedType.LPWStr)] string pszLabel);
        void GetResult(out IShellItem ppsi);
        void AddPlace(IShellItem psi, int fdap);
        void SetDefaultExtension([MarshalAs(UnmanagedType.LPWStr)] string pszDefaultExtension);
        void Close(int hr);
        void SetClientGuid(in Guid guid);
        void ClearClientData();
        void SetFilter(nint pFilter);
        // IFileOpenDialog (slots 27..28)
        void GetResults(out IShellItemArray ppenum);
        void GetSelectedItems(out IShellItemArray ppsai);
    }

    [ComImport, Guid("DC1C5A9C-E88A-4dde-A5A1-60F82A20AEF7")]
    private class FileOpenDialogClass { }

    public static string? PickFile(nint ownerHwnd, string title, (string Name, string Pattern)[] filters)
    {
        var files = PickFilesInternal(ownerHwnd, title, filters, multi: false);
        return files.FirstOrDefault();
    }

    public static List<string> PickMultipleFiles(nint ownerHwnd, string title, (string Name, string Pattern)[] filters) =>
        PickFilesInternal(ownerHwnd, title, filters, multi: true);

    public static string? PickFolder(nint ownerHwnd, string title)
    {
        try
        {
            var dlg = (IFileDialog)new FileOpenDialogClass();
            dlg.GetOptions(out var opts);
            dlg.SetOptions(opts | FOS.PICKFOLDERS | FOS.FORCEFILESYSTEM | FOS.NOCHANGEDIR | FOS.PATHMUSTEXIST);
            dlg.SetTitle(title);
            if (dlg.Show(ownerHwnd) != 0) return null;
            dlg.GetResult(out var item);
            item.GetDisplayName(SIGDN.FILESYSPATH, out var path);
            return path;
        }
        catch { return null; }
    }

    private static List<string> PickFilesInternal(nint ownerHwnd, string title, (string Name, string Pattern)[] filters, bool multi)
    {
        var result = new List<string>();
        try
        {
            var dlg = (IFileOpenDialog)new FileOpenDialogClass();
            dlg.GetOptions(out var opts);
            opts |= FOS.FORCEFILESYSTEM | FOS.FILEMUSTEXIST | FOS.NOCHANGEDIR;
            if (multi) opts |= FOS.ALLOWMULTISELECT;
            dlg.SetOptions(opts);
            dlg.SetTitle(title);

            if (filters.Length > 0)
            {
                var specs = filters.Select(f => new COMDLG_FILTERSPEC { pszName = f.Name, pszSpec = f.Pattern }).ToArray();
                dlg.SetFileTypes((uint)specs.Length, specs);
                dlg.SetFileTypeIndex(1);
            }

            if (dlg.Show(ownerHwnd) != 0) return result;
            if (multi)
            {
                dlg.GetResults(out var arr);
                arr.GetCount(out var cnt);
                for (uint i = 0; i < cnt; i++)
                {
                    arr.GetItemAt(i, out var si);
                    si.GetDisplayName(SIGDN.FILESYSPATH, out var p);
                    if (!string.IsNullOrEmpty(p)) result.Add(p);
                }
            }
            else
            {
                dlg.GetResult(out var si);
                si.GetDisplayName(SIGDN.FILESYSPATH, out var p);
                if (!string.IsNullOrEmpty(p)) result.Add(p);
            }
        }
        catch { }
        return result;
    }
}
