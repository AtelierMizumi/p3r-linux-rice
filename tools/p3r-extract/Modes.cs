using Newtonsoft.Json;
using Newtonsoft.Json.Linq;

namespace P3rExtract;

public static class Modes
{
    public static int Run(Command c) => c.Verb switch { "find" => Find(c), "grab" => Grab(c), _ => Convert(c) };

    static int Find(Command c)
    {
        var files = ReadIndex(c.Index!);
        var hits = Selection.Parse(new[] { c.Pattern! }).Resolve(files.Keys).ToList();
        foreach (var p in hits) Console.WriteLine($"{files[p] / 1e6,9:F2} MB  {p}");
        Console.WriteLine($"{hits.Count} files, {hits.Sum(p => files[p]) / 1e6:F1} MB");
        return hits.Count > 0 ? 0 : 1;
    }

    static int Grab(Command c)
    {
        var selection = Selection.Parse(c.Lists.SelectMany(File.ReadAllLines));
        var fromIndex = c.DryRun && c.Index != null;
        IPakSource paks = fromIndex ? new IndexOnly(ReadIndex(c.Index!)) : new GamePaks(c.Paks!, c.AesKey!);
        foreach (var line in selection.Unmatched(paks.Files.Keys)) Console.Error.WriteLine($"warning: nothing matches {line}");
        var plan = Grabber.Plan(paks, selection);
        Console.WriteLine($"plan: {plan.Files.Count} files, {plan.Bytes / 1e9:F2} GB" + (fromIndex ? " (imports are not known without the paks)" : ""));
        if (c.DryRun) return 0;

        var result = Grabber.Run(paks, plan, c.Store, (long)(c.MaxGb * 1e9), n =>
        {
            if (n % 500 == 0 || n == plan.Files.Count) Console.WriteLine($"  {n}/{plan.Files.Count}");
        });
        // The converter needs only this container of the game, and it is not encrypted.
        foreach (var f in new[] { "global.utoc", "global.ucas" })
            Grabber.WriteWhole(Path.Combine(c.Store, "global", f), File.ReadAllBytes(Path.Combine(c.Paks!, f)));
        return Report(c, "grab", result.Failed, $"grabbed {result.Written}, already there {result.Skipped}, failed {result.Failed.Count}");
    }

    static int Convert(Command c)
    {
        var raw = Path.Combine(c.Store, "raw");
        var global = Path.Combine(c.Store, "global");
        if (!Directory.Exists(raw) || !File.Exists(Path.Combine(global, "global.utoc")))
            throw new OptionsException("the store has no raw/ or global/ directory: run grab first");
        var provider = new LooseProvider(raw, global);
        var converter = new Converter(provider, c.Store, c.Force);
        converter.Run(Selection.Parse(new[] { c.Match }).Resolve(provider.Files.Keys).Where(Grabber.IsPackage), c.Kinds);
        var counts = string.Join(", ", converter.Counts.OrderBy(k => k.Key).Select(k => $"{k.Key} {k.Value}"));
        return Report(c, "convert", converter.Failed.OrderBy(f => f.Path).ToList(), $"converted: {counts}; failed {converter.Failed.Count}");
    }

    static int Report(Command c, string verb, IReadOnlyList<GrabFailure> failed, string summary)
    {
        var path = Path.Combine(c.Store, $"{verb}-failures.json");
        if (failed.Count > 0) File.WriteAllText(path, JsonConvert.SerializeObject(failed, Formatting.Indented));
        else File.Delete(path);
        foreach (var f in failed.Take(10)) Console.Error.WriteLine($"failed: {f.Path}: {f.Error}");
        Console.WriteLine(summary + (failed.Count > 0 ? $" (see {path})" : ""));
        return failed.Count == 0 ? 0 : 1;
    }

    /// <summary>The path index of an earlier listing: { packages: [ { path, size, companions: [ { ext, size } ] } ] }.</summary>
    static Dictionary<string, long> ReadIndex(string path)
    {
        var files = new Dictionary<string, long>(StringComparer.OrdinalIgnoreCase);
        foreach (var p in JObject.Parse(File.ReadAllText(path))["packages"]!)
        {
            var name = (string)p["path"]!;
            files[name] = (long)p["size"]!;
            if (p["companions"] is JArray extra)
                foreach (var e in extra) files[Path.ChangeExtension(name, (string)e["ext"]!)] = (long)e["size"]!;
        }
        return files;
    }

    sealed record IndexOnly(IReadOnlyDictionary<string, long> Files) : IPakSource
    {
        public byte[] Read(string path) => throw new NotSupportedException();
        public IEnumerable<string> Imports(string path) => Array.Empty<string>();
    }
}
