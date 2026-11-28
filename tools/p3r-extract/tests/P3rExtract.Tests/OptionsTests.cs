using P3rExtract;
using Xunit;

public class OptionsTests
{
    const string Key = "0xAAAAAAAABBBBBBBBCCCCCCCCDDDDDDDDAAAAAAAABBBBBBBBCCCCCCCCDDDDDDDD";
    static Dictionary<string, string?> Env(string? key = Key, string? extract = null) =>
        new() { ["P3R_AES_KEY"] = key, ["P3R_EXTRACT_DIR"] = extract };

    [Fact]
    public void valid_options_parse()
    {
        var o = ExtractOptions.Parse(new[] { "--paks", "/data/paks", "--out", "/data/out" }, Env());
        Assert.Equal("/data/paks", o.PaksDir);
        Assert.Equal("/data/out", o.OutDir);
        Assert.Equal(Key, o.AesKey);
    }

    [Fact]
    public void missing_key_fails_without_echoing_anything()
    {
        var ex = Assert.Throws<OptionsException>(() =>
            ExtractOptions.Parse(new[] { "--paks", "/p", "--out", "/o" }, Env(key: null)));
        Assert.Contains("P3R_AES_KEY", ex.Message);
    }

    [Fact]
    public void out_inside_paks_is_rejected() =>
        Assert.Throws<OptionsException>(() =>
            ExtractOptions.Parse(new[] { "--paks", "/p/paks", "--out", "/p/paks/sub" }, Env()));

    [Fact]
    public void out_equal_to_paks_is_rejected() =>
        Assert.Throws<OptionsException>(() =>
            ExtractOptions.Parse(new[] { "--paks", "/p/paks", "--out", "/p/paks/" }, Env()));

    [Fact]
    public void out_equal_to_P3R_EXTRACT_DIR_is_rejected() =>
        Assert.Throws<OptionsException>(() =>
            ExtractOptions.Parse(new[] { "--paks", "/p", "--out", "/e/r2" }, Env(extract: "/e/r2")));

    [Fact]
    public void missing_arguments_are_rejected() =>
        Assert.Throws<OptionsException>(() => ExtractOptions.Parse(new[] { "--paks", "/p" }, Env()));

    [Fact]
    public void error_messages_do_not_contain_key()
    {
        var cases = new (string[] args, Dictionary<string, string?> env)[]
        {
            (new[] { "--paks", "/p" }, Env()),
            (new[] { "--paks", "/p", "--out", "/p/x" }, Env()),
            (new[] { "--paks", "/p", "--out", "/e" }, Env(extract: "/e")),
            (new[] { "--bogus", "--key", Key }, Env()),
        };
        foreach (var (args, env) in cases)
        {
            var ex = Assert.Throws<OptionsException>(() => ExtractOptions.Parse(args, env));
            Assert.DoesNotContain(Key, ex.Message);
        }
    }

    [Fact]
    public void malformed_key_is_rejected_without_echo()
    {
        foreach (var bad in new[] { "0xZZSECRETZZ1234", "SECRETSHORT", "0x1234" })
        {
            var ex = Assert.Throws<OptionsException>(() =>
                ExtractOptions.Parse(new[] { "--paks", "/p", "--out", "/o" }, Env(key: bad)));
            Assert.DoesNotContain(bad, ex.Message);
        }
    }

    [Fact]
    public void out_through_a_symlink_into_paks_is_rejected()
    {
        var root = Directory.CreateTempSubdirectory().FullName;
        try
        {
            var paks = Directory.CreateDirectory(Path.Combine(root, "paks")).FullName;
            var link = Path.Combine(root, "link");
            Directory.CreateSymbolicLink(link, paks);
            Assert.Throws<OptionsException>(() =>
                ExtractOptions.Parse(new[] { "--paks", paks, "--out", Path.Combine(link, "x") }, Env()));
        }
        finally { Directory.Delete(root, true); }
    }

    [Theory]
    [InlineData("../x")]
    [InlineData("a/../../x")]
    [InlineData("/abs/x")]
    [InlineData("")]
    public void safe_join_rejects_escapes(string rel) =>
        Assert.Throws<OptionsException>(() => PathGuard.SafeJoin("/out", "raw", rel));

    [Fact]
    public void safe_join_keeps_paths_inside_root() =>
        Assert.Equal("/out/raw/P3R/Content/a.uasset", PathGuard.SafeJoin("/out", "raw", "P3R/Content/a.uasset"));
}
