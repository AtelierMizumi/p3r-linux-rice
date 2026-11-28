using CUE4Parse.Encryption.Aes;
using CUE4Parse.FileProvider;
using CUE4Parse.UE4.Objects.Core.Misc;
using CUE4Parse.UE4.Versions;
using Newtonsoft.Json;
using P3rExtract;

// Install-time extractor. Usage: p3r-extract --paks <dir> --out <dir> --list <file of pak paths>
// The AES key comes from P3R_AES_KEY only and is never printed.
ExtractOptions opts;
try
{
    var env = new Dictionary<string, string?>
    {
        ["P3R_AES_KEY"] = Environment.GetEnvironmentVariable("P3R_AES_KEY"),
        ["P3R_EXTRACT_DIR"] = Environment.GetEnvironmentVariable("P3R_EXTRACT_DIR"),
    };
    opts = ExtractOptions.Parse(args, env);
}
catch (OptionsException e)
{
    Console.Error.WriteLine($"error: {e.Message}");
    return 2;
}
if (opts.ListFile == null) { Console.Error.WriteLine("error: --list is required"); return 2; }

// Everything below runs inside one catch-all: an unhandled exception would abort the process and
// systemd-coredump would record the environment (including P3R_AES_KEY) in the journal.
try
{
    var wanted = File.ReadAllLines(opts.ListFile).Select(l => l.Trim()).Where(l => l.Length > 0).ToList();
    var provider = new DefaultFileProvider(opts.PaksDir, SearchOption.TopDirectoryOnly, new VersionContainer(EGame.GAME_UE4_27));
    provider.Initialize();
    provider.SubmitKey(new FGuid(), new FAesKey(opts.AesKey));

    var failed = new List<string>();
    foreach (var path in wanted)
    {
        try
        {
            var raw = PathGuard.SafeJoin(opts.OutDir, "raw", path);
            var json = PathGuard.SafeJoin(opts.OutDir, "json", path + ".json");
            Directory.CreateDirectory(Path.GetDirectoryName(raw)!);
            File.WriteAllBytes(raw, provider.SaveAsset(path));
            if (path.EndsWith(".uasset"))
            {
                var pkg = provider.LoadPackage(path);
                Directory.CreateDirectory(Path.GetDirectoryName(json)!);
                File.WriteAllText(json, JsonConvert.SerializeObject(pkg.GetExports(), Formatting.Indented));
            }
        }
        catch (Exception e)
        {
            failed.Add($"{path}: {e.GetType().Name}");
        }
    }
    foreach (var f in failed) Console.Error.WriteLine($"failed: {f}");
    Console.WriteLine($"extracted {wanted.Count - failed.Count}/{wanted.Count}");
    return failed.Count == 0 ? 0 : 1;
}
catch (Exception e)
{
    Console.Error.WriteLine($"error: extraction aborted ({e.GetType().Name})");
    return 1;
}
