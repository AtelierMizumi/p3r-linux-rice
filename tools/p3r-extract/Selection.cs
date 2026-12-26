using System.Text.RegularExpressions;

namespace P3rExtract;

/// <summary>An asset list: one glob per line, "!" excludes, "#" comments. "*" stays in a directory, "**" crosses them.</summary>
public sealed class Selection
{
    readonly List<(string Text, Regex Regex)> _include = new(), _exclude = new();

    public static Selection Parse(IEnumerable<string> lines)
    {
        var s = new Selection();
        foreach (var line in lines.Select(l => l.Trim()).Where(l => l.Length > 0 && l[0] != '#'))
            if (line[0] == '!') s._exclude.Add((line, Glob(line[1..])));
            else s._include.Add((line, Glob(line)));
        return s;
    }

    public static Regex Glob(string glob)
    {
        var body = Regex.Escape(glob).Replace(@"\*\*", "\u0001").Replace(@"\*", "[^/]*").Replace("\u0001", ".*").Replace(@"\?", "[^/]");
        return new Regex($"^{body}$", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant);
    }

    public bool Excludes(string path) => _exclude.Any(e => e.Regex.IsMatch(path));

    public IEnumerable<string> Resolve(IEnumerable<string> paths) =>
        paths.Where(p => _include.Any(i => i.Regex.IsMatch(p)) && !Excludes(p));

    public IEnumerable<string> Unmatched(IEnumerable<string> paths)
    {
        var all = paths.ToList();
        return _include.Where(i => !all.Any(i.Regex.IsMatch)).Select(i => i.Text);
    }

    /// <summary>The game resolves imports to whichever language was mounted last; keep English, else the base file.</summary>
    public static string BaseLanguage(string path) =>
        Regex.Replace(path, "/Content/L10N/(?!en/)[^/]+/", "/Content/", RegexOptions.IgnoreCase);

    /// <summary>P3R/Content/A/B.uasset is known to the engine as /Game/A/B.</summary>
    public static string? PackageName(string path)
    {
        foreach (var (dir, name) in new[] { ("P3R/Content/", "/Game/"), ("Engine/Content/", "/Engine/") })
            if (path.StartsWith(dir, StringComparison.OrdinalIgnoreCase))
                return name + Path.ChangeExtension(path[dir.Length..], null);
        return null;
    }
}
