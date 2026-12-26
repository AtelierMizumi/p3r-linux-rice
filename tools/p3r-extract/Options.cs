using System.Text.RegularExpressions;

namespace P3rExtract;

public class OptionsException : Exception
{
    public OptionsException(string message) : base(message) { }
}

/// <summary>Validated command line. Error messages never contain the AES key.</summary>
public record ExtractOptions(string PaksDir, string OutDir, string AesKey, string? ListFile)
{
    public static ExtractOptions Parse(string[] args, IReadOnlyDictionary<string, string?> env)
    {
        string? paks = null, outDir = null, list = null;
        for (var i = 0; i < args.Length; i++)
        {
            string Next() => i + 1 < args.Length ? args[++i] : throw new OptionsException($"{args[i]} needs a value");
            switch (args[i])
            {
                case "--paks": paks = Next(); break;
                case "--out": outDir = Next(); break;
                case "--list": list = Next(); break;
                default: throw new OptionsException("unknown argument (usage: --paks <dir> --out <dir> [--list <file>])");
            }
        }
        if (string.IsNullOrWhiteSpace(paks)) throw new OptionsException("--paks is required");
        if (string.IsNullOrWhiteSpace(outDir)) throw new OptionsException("--out is required");
        var key = RequireKey(env);
        GuardOutput("--out", outDir, paks, env);
        return new ExtractOptions(paks, outDir, key, list);
    }

    public static string RequireKey(IReadOnlyDictionary<string, string?> env)
    {
        env.TryGetValue("P3R_AES_KEY", out var key);
        if (string.IsNullOrWhiteSpace(key)) throw new OptionsException("environment variable P3R_AES_KEY is required");

        // Validating the shape here means FAesKey can never throw (and never have its text echoed).
        if (!Regex.IsMatch(key, "^0x[0-9A-Fa-f]{64}$"))
            throw new OptionsException("P3R_AES_KEY must be 0x followed by 64 hex digits");
        return key;
    }

    /// <summary>Refuses to write into the pak directory or into the read-only P3R_EXTRACT_DIR.</summary>
    public static void GuardOutput(string option, string dir, string? paks, IReadOnlyDictionary<string, string?> env)
    {
        var full = Norm(dir);
        bool Inside(string root) => full == root || full.StartsWith(root + "/");
        if (!string.IsNullOrWhiteSpace(paks) && Inside(Norm(paks)))
            throw new OptionsException($"{option} must not be the pak directory or inside it");
        if (env.TryGetValue("P3R_EXTRACT_DIR", out var prot) && !string.IsNullOrWhiteSpace(prot) && Inside(Norm(prot)))
            throw new OptionsException($"{option} must not be P3R_EXTRACT_DIR or inside it");
    }

    /// <summary>Absolute path with every existing symlink component resolved (the path itself may not exist yet).</summary>
    static string Norm(string p)
    {
        var cur = "";
        foreach (var part in Path.GetFullPath(p).Split('/', StringSplitOptions.RemoveEmptyEntries))
        {
            cur += "/" + part;
            try
            {
                var target = new DirectoryInfo(cur).ResolveLinkTarget(true);
                if (target != null) cur = target.FullName.TrimEnd('/');
            }
            catch (IOException) { /* not a link or not readable: keep the lexical path */ }
        }
        return cur.Length == 0 ? "/" : cur;
    }
}

public static class PathGuard
{
    /// <summary>root/sub/rel, refusing absolute paths, '..' and empty components so nothing escapes root.</summary>
    public static string SafeJoin(string root, string sub, string rel)
    {
        if (rel.Length == 0 || rel.StartsWith('/') || rel.Split('/').Any(c => c == ".." || c.Length == 0))
            throw new OptionsException("asset path is not a safe relative path");
        var full = Path.GetFullPath(Path.Combine(root, sub, rel));
        var rootFull = Path.GetFullPath(root).TrimEnd('/') + "/";
        if (!full.StartsWith(rootFull)) throw new OptionsException("asset path escapes the output directory");
        return full;
    }
}
