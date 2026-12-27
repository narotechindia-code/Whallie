using System.IO.Compression;
using System.Text;
using System.Text.RegularExpressions;
using System.Xml.Linq;
using Windows.Data.Pdf;
using Windows.Storage;
using Windows.Storage.Streams;
using Microsoft.UI.Xaml.Media.Imaging;

namespace Whallie.Services;

public sealed class SpreadsheetSheet
{
    public string Name { get; set; } = "Sheet1";
    public List<string> Columns { get; set; } = [];
    public List<string[]> Rows { get; set; } = [];
}

public static class DocumentViewerService
{
    // ---- Native Windows PDF Viewer (100% offline via Windows.Data.Pdf) ----
    public static async Task<PdfDocument?> OpenPdfAsync(string path)
    {
        var file = await StorageFile.GetFileFromPathAsync(path);
        return await PdfDocument.LoadFromFileAsync(file);
    }

    public static async Task<BitmapImage> RenderPdfPageAsync(PdfDocument doc, uint pageIndex, double zoom = 1.0)
    {
        using var page = doc.GetPage(pageIndex);
        using var stream = new InMemoryRandomAccessStream();
        uint destW = (uint)Math.Clamp(page.Size.Width * 1.6 * zoom, 320, 3200);
        var opts = new PdfPageRenderOptions { DestinationWidth = destW };
        await page.RenderToStreamAsync(stream, opts);
        stream.Seek(0);
        var bmp = new BitmapImage();
        await bmp.SetSourceAsync(stream);
        return bmp;
    }

    // ---- Offline Excel (.xlsx / .xlsm) OOXML Parser ----
    public static List<SpreadsheetSheet> ParseXlsx(string path)
    {
        var sheets = new List<SpreadsheetSheet>();
        using var fs = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite);
        using var zip = new ZipArchive(fs, ZipArchiveMode.Read);

        // 1. Read shared strings table
        var shared = new List<string>();
        var ssEntry = zip.GetEntry("xl/sharedStrings.xml");
        if (ssEntry != null)
        {
            using var s = ssEntry.Open();
            var doc = XDocument.Load(s);
            XNamespace ns = doc.Root?.GetDefaultNamespace() ?? "";
            foreach (var si in doc.Descendants(ns + "si"))
            {
                var sb = new StringBuilder();
                foreach (var t in si.Descendants(ns + "t")) sb.Append(t.Value);
                shared.Add(sb.ToString());
            }
        }

        // 2. Map relationship IDs -> worksheet paths
        var rels = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
        var relsEntry = zip.GetEntry("xl/_rels/workbook.xml.rels");
        if (relsEntry != null)
        {
            using var s = relsEntry.Open();
            var doc = XDocument.Load(s);
            foreach (var r in doc.Descendants().Where(e => e.Name.LocalName == "Relationship"))
            {
                var id = r.Attribute("Id")?.Value;
                var target = r.Attribute("Target")?.Value;
                if (!string.IsNullOrEmpty(id) && !string.IsNullOrEmpty(target))
                {
                    target = target.TrimStart('/');
                    if (!target.StartsWith("xl/", StringComparison.OrdinalIgnoreCase)) target = "xl/" + target;
                    rels[id] = target;
                }
            }
        }

        // 3. Read workbook sheets
        var wbEntry = zip.GetEntry("xl/workbook.xml");
        var sheetDefs = new List<(string Name, string EntryPath)>();
        if (wbEntry != null)
        {
            using var s = wbEntry.Open();
            var doc = XDocument.Load(s);
            int idx = 1;
            foreach (var sh in doc.Descendants().Where(e => e.Name.LocalName == "sheet"))
            {
                var name = sh.Attribute("name")?.Value ?? $"Sheet{idx}";
                var rid = sh.Attributes().FirstOrDefault(a => a.Name.LocalName == "id")?.Value;
                var entryPath = (rid != null && rels.TryGetValue(rid, out var tp)) ? tp : $"xl/worksheets/sheet{idx}.xml";
                sheetDefs.Add((name, entryPath));
                idx++;
            }
        }

        if (sheetDefs.Count == 0)
            sheetDefs.Add(("Sheet1", "xl/worksheets/sheet1.xml"));

        foreach (var (name, entryPath) in sheetDefs)
        {
            var wsEntry = zip.GetEntry(entryPath);
            if (wsEntry == null) continue;
            using var s = wsEntry.Open();
            var doc = XDocument.Load(s);
            var rawRows = new List<Dictionary<int, string>>();
            int maxCol = 0;

            foreach (var rowEl in doc.Descendants().Where(e => e.Name.LocalName == "row").Take(500))
            {
                var map = new Dictionary<int, string>();
                int fallbackCol = 0;
                foreach (var c in rowEl.Elements().Where(e => e.Name.LocalName == "c"))
                {
                    var cellRef = c.Attribute("r")?.Value;
                    int colIdx = cellRef != null ? ColRefToIndex(cellRef) : fallbackCol;
                    fallbackCol = colIdx + 1;
                    if (colIdx > maxCol) maxCol = colIdx;

                    var tAttr = c.Attribute("t")?.Value ?? "";
                    string val = "";
                    if (tAttr == "inlineStr")
                    {
                        val = string.Concat(c.Descendants().Where(e => e.Name.LocalName == "t").Select(e => e.Value));
                    }
                    else
                    {
                        var vEl = c.Elements().FirstOrDefault(e => e.Name.LocalName == "v");
                        if (vEl != null)
                        {
                            if (tAttr == "s" && int.TryParse(vEl.Value, out var sIdx) && sIdx >= 0 && sIdx < shared.Count)
                                val = shared[sIdx];
                            else if (tAttr == "b")
                                val = vEl.Value == "1" ? "TRUE" : "FALSE";
                            else
                                val = vEl.Value;
                        }
                    }
                    map[colIdx] = val;
                }
                rawRows.Add(map);
            }

            int colCount = Math.Clamp(maxCol + 1, 1, 60);
            var sheet = new SpreadsheetSheet { Name = name };
            for (int i = 0; i < colCount; i++) sheet.Columns.Add(IndexToColName(i));
            foreach (var map in rawRows)
            {
                var arr = new string[colCount];
                for (int i = 0; i < colCount; i++) arr[i] = map.TryGetValue(i, out var v) ? v : "";
                sheet.Rows.Add(arr);
            }
            sheets.Add(sheet);
        }

        return sheets;
    }

    // ---- CSV / TSV Parser ----
    public static SpreadsheetSheet ParseDelimited(string path, char sep)
    {
        var sheet = new SpreadsheetSheet { Name = Path.GetFileName(path) };
        var rows = new List<string[]>();
        int maxCol = 1;
        using var fs = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite);
        using var sr = new StreamReader(fs, Encoding.UTF8, detectEncodingFromByteOrderMarks: true);
        while (!sr.EndOfStream && rows.Count < 800)
        {
            var line = sr.ReadLine() ?? "";
            var fields = SplitCsvLine(line, sep);
            if (fields.Length > maxCol) maxCol = fields.Length;
            rows.Add(fields);
        }
        maxCol = Math.Clamp(maxCol, 1, 60);
        for (int i = 0; i < maxCol; i++) sheet.Columns.Add(IndexToColName(i));
        foreach (var r in rows)
        {
            var arr = new string[maxCol];
            Array.Copy(r, arr, Math.Min(r.Length, maxCol));
            for (int i = r.Length; i < maxCol; i++) arr[i] = "";
            sheet.Rows.Add(arr);
        }
        return sheet;
    }

    private static string[] SplitCsvLine(string line, char sep)
    {
        var list = new List<string>();
        var sb = new StringBuilder();
        bool inQuotes = false;
        for (int i = 0; i < line.Length; i++)
        {
            char ch = line[i];
            if (ch == '"')
            {
                if (inQuotes && i + 1 < line.Length && line[i + 1] == '"') { sb.Append('"'); i++; }
                else inQuotes = !inQuotes;
            }
            else if (ch == sep && !inQuotes)
            {
                list.Add(sb.ToString());
                sb.Clear();
            }
            else sb.Append(ch);
        }
        list.Add(sb.ToString());
        return list.ToArray();
    }

    // ---- Offline Word (.docx) OOXML Reader ----
    public static string ExtractDocxText(string path)
    {
        using var fs = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite);
        using var zip = new ZipArchive(fs, ZipArchiveMode.Read);
        var entry = zip.GetEntry("word/document.xml");
        if (entry == null) return "(No readable document text found.)";
        using var s = entry.Open();
        var doc = XDocument.Load(s);
        var sb = new StringBuilder();
        foreach (var p in doc.Descendants().Where(e => e.Name.LocalName == "p"))
        {
            var line = string.Concat(p.Descendants().Where(e => e.Name.LocalName is "t" or "tab" or "br").Select(e =>
                e.Name.LocalName == "tab" ? "\t" : e.Name.LocalName == "br" ? "\n" : e.Value));
            sb.AppendLine(line);
        }
        return sb.ToString();
    }

    public static string ReadTextFile(string path)
    {
        var fi = new FileInfo(path);
        if (fi.Length > 2 * 1024 * 1024)
        {
            using var fs = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite);
            using var sr = new StreamReader(fs, Encoding.UTF8, true);
            var buf = new char[256 * 1024];
            int n = sr.Read(buf, 0, buf.Length);
            return new string(buf, 0, n) + "\n\n[Truncated preview — file exceeds 2 MB]";
        }
        return File.ReadAllText(path);
    }

    private static int ColRefToIndex(string cellRef)
    {
        var m = Regex.Match(cellRef, "^([A-Za-z]+)");
        if (!m.Success) return 0;
        int col = 0;
        foreach (char c in m.Value.ToUpperInvariant()) col = col * 26 + (c - 'A' + 1);
        return Math.Max(0, col - 1);
    }

    private static string IndexToColName(int idx)
    {
        var sb = new StringBuilder();
        idx++;
        while (idx > 0)
        {
            idx--;
            sb.Insert(0, (char)('A' + (idx % 26)));
            idx /= 26;
        }
        return sb.ToString();
    }
}
