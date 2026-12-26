namespace P3rExtract;

/// <summary>What the grabber needs from the paks; the tests use a fake one.</summary>
public interface IPakSource
{
    IReadOnlyDictionary<string, long> Files { get; }
    byte[] Read(string path);
    /// <summary>Paths of the packages this one refers to.</summary>
    IEnumerable<string> Imports(string path);
}

public sealed record GrabPlan(IReadOnlyList<string> Files, long Bytes);
public sealed record GrabFailure(string Path, string Error);
public sealed record GrabResult(int Written, int Skipped, IReadOnlyList<GrabFailure> Failed);

/// <summary>Copies raw packages out of the paks once, with everything needed to convert them later without a key.</summary>
public static class Grabber
{
    static readonly string[] Payloads = { ".uexp", ".ubulk", ".uptnl" };

    public static GrabPlan Plan(IPakSource paks, Selection selection)
    {
        var files = paks.Files;
        var seen = new SortedSet<string>(StringComparer.OrdinalIgnoreCase);
        var forced = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        var queue = new Queue<(string Path, bool Forced)>(selection.Resolve(files.Keys).Select(p => (p, selection.Forces(p))));
        while (queue.TryDequeue(out var item))
        {
            var (path, isForced) = item;
            if (!files.ContainsKey(path)) continue;
            // Visited again only when a "+" file turns out to need it too: more imports are allowed then.
            if (!(seen.Add(path) | (isForced && forced.Add(path)))) continue;
            if (!IsPackage(path)) continue;
            foreach (var ext in Payloads) queue.Enqueue((Path.ChangeExtension(path, ext), isForced));
            foreach (var import in paks.Imports(path))
            {
                var wanted = Selection.BaseLanguage(import);
                if (!files.ContainsKey(wanted)) wanted = import;
                if (!selection.Excludes(wanted, isForced)) queue.Enqueue((wanted, isForced));
            }
        }
        return new GrabPlan(seen.ToList(), seen.Sum(p => files[p]));
    }

    public static bool IsPackage(string path) =>
        path.EndsWith(".uasset", StringComparison.OrdinalIgnoreCase) || path.EndsWith(".umap", StringComparison.OrdinalIgnoreCase);

    public static GrabResult Run(IPakSource paks, GrabPlan plan, string store, long maxBytes = long.MaxValue, Action<int>? progress = null)
    {
        if (plan.Bytes > maxBytes)
            throw new OptionsException($"the plan needs {plan.Bytes / 1e9:F1} GB, above the limit of {maxBytes / 1e9:F1} GB (--max-gb)");
        var files = paks.Files;
        int written = 0, skipped = 0, done = 0;
        var failed = new List<GrabFailure>();
        foreach (var path in plan.Files)
        {
            try
            {
                var target = PathGuard.SafeJoin(store, "raw", path);
                if (File.Exists(target) && new FileInfo(target).Length == files[path]) skipped++;
                else
                {
                    var data = paks.Read(path);
                    if (data.Length != files[path]) throw new IOException($"read {data.Length} of {files[path]} bytes");
                    WriteWhole(target, data);
                    written++;
                }
            }
            catch (Exception e)
            {
                failed.Add(new GrabFailure(path, e.GetType().Name));
            }
            progress?.Invoke(++done);
        }
        return new GrabResult(written, skipped, failed);
    }

    /// <summary>A stopped run never leaves a half-written file under the final name.</summary>
    public static void WriteWhole(string target, byte[] data)
    {
        Directory.CreateDirectory(Path.GetDirectoryName(target)!);
        var part = target + ".part";
        File.WriteAllBytes(part, data);
        File.Move(part, target, true);
    }
}
