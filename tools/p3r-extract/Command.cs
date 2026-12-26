namespace P3rExtract;

/// <summary>Command line of the find, grab and convert modes. Error messages never contain the AES key.</summary>
public sealed record Command(string Verb)
{
    public static readonly string[] Verbs = { "find", "grab", "convert" };
    public static readonly string[] AllKinds = { "texture", "mesh", "anim", "json" };
    public const string Usage =
        "usage: find <glob> --index <index.json>\n" +
        "       grab --paks <dir> --store <dir> --list <file>... [--max-gb <n>] [--dry-run [--index <index.json>]]\n" +
        "       convert --store <dir> [--match <glob>] [--kinds texture,mesh,anim,json] [--force]\n" +
        "       --paks <dir> --out <dir> --list <file>";

    public string? Pattern { get; private set; }
    public string? Paks { get; private set; }
    public string Store { get; private set; } = "";
    public string? Index { get; private set; }
    public string? AesKey { get; private set; }
    public List<string> Lists { get; } = new();
    public string Match { get; private set; } = "**";
    public string[] Kinds { get; private set; } = AllKinds;
    public double MaxGb { get; private set; } = 20;
    public bool DryRun { get; private set; }
    public bool Force { get; private set; }

    public static Command Parse(string[] args, IReadOnlyDictionary<string, string?> env)
    {
        var c = new Command(args[0]);
        for (var i = 1; i < args.Length; i++)
        {
            string Next() => i + 1 < args.Length ? args[++i] : throw new OptionsException($"{args[i]} needs a value");
            switch (args[i])
            {
                case "--paks": c.Paks = Next(); break;
                case "--store": c.Store = Next(); break;
                case "--index": c.Index = Next(); break;
                case "--list": c.Lists.Add(Next()); break;
                case "--match": c.Match = Next(); break;
                case "--dry-run": c.DryRun = true; break;
                case "--force": c.Force = true; break;
                case "--max-gb":
                    c.MaxGb = double.TryParse(Next(), System.Globalization.CultureInfo.InvariantCulture, out var gb) && gb > 0
                        ? gb : throw new OptionsException("--max-gb needs a positive number");
                    break;
                case "--kinds":
                    c.Kinds = Next().Split(',');
                    if (c.Kinds.Except(AllKinds).Any()) throw new OptionsException("--kinds takes texture, mesh, anim and json");
                    break;
                default:
                    if (c.Verb != "find" || c.Pattern != null || args[i].StartsWith("--")) throw new OptionsException("unknown argument\n" + Usage);
                    c.Pattern = args[i];
                    break;
            }
        }
        switch (c.Verb)
        {
            case "find":
                if (c.Pattern == null || c.Index == null) throw new OptionsException("find needs a glob and --index");
                return c;
            case "grab":
                if (c.Lists.Count == 0) throw new OptionsException("--list is required");
                if (!(c.DryRun && c.Index != null))
                {
                    if (string.IsNullOrWhiteSpace(c.Paks)) throw new OptionsException("--paks is required");
                    c.AesKey = ExtractOptions.RequireKey(env);
                }
                break;
        }
        if (string.IsNullOrWhiteSpace(c.Store)) throw new OptionsException("--store is required");
        ExtractOptions.GuardOutput("--store", c.Store, c.Paks, env);
        return c;
    }
}
