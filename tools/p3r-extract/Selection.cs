using System.Text.RegularExpressions;

namespace P3rExtract;

/// <summary>An asset list: one glob per line, "!" excludes, "#" comments. "*" stays in a directory, "**" crosses them.
/// "+" takes a file whatever is excluded; "~" lets what such a file needs come from an excluded place.</summary>
public sealed class Selection
{
    readonly List<(string Text, Regex Regex)> _include = new(), _exclude = new(), _forced = new(), _lifted = new();

    public static Selection Parse(IEnumerable<string> lines)
    {
        var s = new Selection();
        foreach (var line in lines.Select(l => l.Trim()).Where(l => l.Length > 0 && l[0] != '#'))
            if (line[0] == '!') s._exclude.Add((line, Glob(line[1..])));
            else if (line[0] == '+') { s._include.Add((line, Glob(line[1..]))); s._forced.Add((line, Glob(line[1..]))); }
            else if (line[0] == '~') s._lifted.Add((line, Glob(line[1..])));
            else s._include.Add((line, Glob(line)));
        return s;
    }

    public static Regex Glob(string glob)
    {
        var body = Regex.Escape(glob).Replace(@"\*\*", "\u0001").Replace(@"\*", "[^/]*").Replace("\u0001", ".*").Replace(@"\?", "[^/]");
        return new Regex($"^{body}$", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant);
    }

    public bool Forces(string path) => _forced.Any(f => f.Regex.IsMatch(path));

    /// <param name="forForced">Whether a "+" file needs this one.</param>
    public bool Excludes(string path, bool forForced = false) =>
        _exclude.Any(e => e.Regex.IsMatch(path)) && !Forces(path) && !(forForced && _lifted.Any(l => l.Regex.IsMatch(path)));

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

    /// <summary>P3R/Content/A/B.uasset is known to the engine as /Game/A/B, P3R/Plugins/X/Content/A.uasset as /X/A.</summary>
    public static string? PackageName(string path)
    {
        foreach (var (dir, name) in new[] { ("P3R/Content/", "/Game/"), ("Engine/Content/", "/Engine/") })
            if (path.StartsWith(dir, StringComparison.OrdinalIgnoreCase))
                return name + Path.ChangeExtension(path[dir.Length..], null);
        var plugin = Regex.Match(path, "^(?:P3R|Engine)/Plugins/(?:.+/)?([^/]+)/Content/(.+)$", RegexOptions.IgnoreCase);
        return plugin.Success ? $"/{plugin.Groups[1].Value}/{Path.ChangeExtension(plugin.Groups[2].Value, null)}" : null;
    }
}
