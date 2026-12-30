using System.Diagnostics;
using System.Net.Http.Headers;
using System.Text.Json;

namespace Whallie.Services;

public sealed record ReleaseInfo(
    string Version,
    string TagName,
    string Title,
    string Notes,
    string PageUrl,
    string? SetupUrl,
    string? SetupFileName,
    long SetupSize,
    string? PortableUrl,
    string? PortableFileName,
    long PortableSize);

public static class UpdateService
{
    public const string CurrentVersion = "26.12.30E";
    public const string RepoOwner = "narotechindia-code";
    public const string RepoName = "Whallie";
    public const string LatestApiUrl = $"https://api.github.com/repos/{RepoOwner}/{RepoName}/releases/latest";
    public const string ReleasesPageUrl = $"https://github.com/{RepoOwner}/{RepoName}/releases";

    private static readonly HttpClient Client = CreateClient();

    private static HttpClient CreateClient()
    {
        var http = new HttpClient { Timeout = TimeSpan.FromSeconds(15) };
        http.DefaultRequestHeaders.UserAgent.Add(new ProductInfoHeaderValue("Whallie-Updater", "1.0"));
        http.DefaultRequestHeaders.Accept.Add(new MediaTypeWithQualityHeaderValue("application/vnd.github+json"));
        return http;
    }

    public static async Task<(bool Ok, ReleaseInfo? Release, bool HasUpdate, string? Error)> CheckLatestAsync(CancellationToken ct = default)
    {
        try
        {
            using var resp = await Client.GetAsync(LatestApiUrl, ct);
            if (!resp.IsSuccessStatusCode)
                return (false, null, false, $"Update service returned status {(int)resp.StatusCode}.");

            await using var stream = await resp.Content.ReadAsStreamAsync(ct);
            using var doc = await JsonDocument.ParseAsync(stream, cancellationToken: ct);
            var root = doc.RootElement;

            var tag = root.TryGetProperty("tag_name", out var t) ? t.GetString() ?? "" : "";
            var version = tag.TrimStart('v', 'V');
            var title = root.TryGetProperty("name", out var nm) ? nm.GetString() ?? $"Whallie {tag}" : $"Whallie {tag}";
            var notes = root.TryGetProperty("body", out var b) ? b.GetString() ?? "" : "";
            var pageUrl = root.TryGetProperty("html_url", out var h) ? h.GetString() ?? ReleasesPageUrl : ReleasesPageUrl;

            string? setupUrl = null, setupName = null;
            long setupSize = 0;
            string? portUrl = null, portName = null;
            long portSize = 0;

            if (root.TryGetProperty("assets", out var assets) && assets.ValueKind == JsonValueKind.Array)
            {
                foreach (var a in assets.EnumerateArray())
                {
                    var name = a.TryGetProperty("name", out var an) ? an.GetString() ?? "" : "";
                    var url = a.TryGetProperty("browser_download_url", out var au) ? au.GetString() ?? "" : "";
                    var size = a.TryGetProperty("size", out var asz) ? asz.GetInt64() : 0;
                    if (string.IsNullOrEmpty(name) || string.IsNullOrEmpty(url)) continue;

                    if (name.Contains("setup", StringComparison.OrdinalIgnoreCase) &&
                        name.EndsWith(".exe", StringComparison.OrdinalIgnoreCase))
                    {
                        setupUrl = url;
                        setupName = name;
                        setupSize = size;
                    }
                    else if (name.Contains("portable", StringComparison.OrdinalIgnoreCase) &&
                             name.EndsWith(".zip", StringComparison.OrdinalIgnoreCase))
                    {
                        portUrl = url;
                        portName = name;
                        portSize = size;
                    }
                }
            }

            if (string.IsNullOrWhiteSpace(version))
                return (false, null, false, "Could not determine latest version.");

            var info = new ReleaseInfo(version, tag, title, notes, pageUrl, setupUrl, setupName, setupSize, portUrl, portName, portSize);
            bool hasUpdate = CompareVersions(version, CurrentVersion) > 0;
            return (true, info, hasUpdate, null);
        }
        catch (TaskCanceledException)
        {
            return (false, null, false, "Update check timed out.");
        }
        catch
        {
            return (false, null, false, "Unable to reach the update server. Check your internet connection.");
        }
    }

    public static int CompareVersions(string a, string b)
    {
        static (int[] Nums, string Suffix) Parse(string v)
        {
            var cleaned = v.Trim().TrimStart('v', 'V');
            var parts = cleaned.Split(['.', '+', '-'], StringSplitOptions.RemoveEmptyEntries);
            var nums = new List<int>(parts.Length);
            var suffix = "";
            foreach (var p in parts)
            {
                if (int.TryParse(p, out var n))
                {
                    nums.Add(n);
                }
                else
                {
                    int split = 0;
                    while (split < p.Length && char.IsDigit(p[split])) split++;
                    if (split > 0 && int.TryParse(p[..split], out var lead))
                    {
                        nums.Add(lead);
                        suffix = p[split..].ToUpperInvariant();
                    }
                    else
                    {
                        suffix = p.ToUpperInvariant();
                    }
                    break;
                }
            }
            return (nums.Count == 0 ? [0] : [.. nums], suffix);
        }

        var pa = Parse(a);
        var pb = Parse(b);
        int max = Math.Max(pa.Nums.Length, pb.Nums.Length);
        for (int i = 0; i < max; i++)
        {
            int va = i < pa.Nums.Length ? pa.Nums[i] : 0;
            int vb = i < pb.Nums.Length ? pb.Nums[i] : 0;
            if (va != vb) return va.CompareTo(vb);
        }
        return string.Compare(pa.Suffix, pb.Suffix, StringComparison.OrdinalIgnoreCase);
    }

    public static async Task<string> DownloadAssetAsync(
        string url,
        string fileName,
        IProgress<(long Received, long Total)>? progress = null,
        CancellationToken ct = default)
    {
        using var dlClient = new HttpClient { Timeout = TimeSpan.FromMinutes(15) };
        dlClient.DefaultRequestHeaders.UserAgent.Add(new ProductInfoHeaderValue("Whallie-Updater", "1.0"));

        using var resp = await dlClient.GetAsync(url, HttpCompletionOption.ResponseHeadersRead, ct);
        resp.EnsureSuccessStatusCode();

        var total = resp.Content.Headers.ContentLength ?? 0L;
        var safeName = string.Concat(fileName.Split(Path.GetInvalidFileNameChars()));
        if (string.IsNullOrWhiteSpace(safeName)) safeName = "Whallie-Update.exe";
        var outPath = Path.Combine(Path.GetTempPath(), safeName);

        await using var src = await resp.Content.ReadAsStreamAsync(ct);
        await using var dst = new FileStream(outPath, FileMode.Create, FileAccess.Write, FileShare.None, 81920, true);

        var buf = new byte[81920];
        long received = 0;
        int read;
        while ((read = await src.ReadAsync(buf, ct)) > 0)
        {
            await dst.WriteAsync(buf.AsMemory(0, read), ct);
            received += read;
            progress?.Report((received, total));
        }

        return outPath;
    }

    public static void LaunchInstaller(string filePath)
    {
        Process.Start(new ProcessStartInfo(filePath) { UseShellExecute = true });
    }
}
