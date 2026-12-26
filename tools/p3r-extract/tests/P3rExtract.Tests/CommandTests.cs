using P3rExtract;
using Xunit;

public class CommandTests
{
    const string Key = "0xAAAAAAAABBBBBBBBCCCCCCCCDDDDDDDDAAAAAAAABBBBBBBBCCCCCCCCDDDDDDDD";
    static readonly Dictionary<string, string?> WithKey = new() { ["P3R_AES_KEY"] = Key };
    static readonly Dictionary<string, string?> NoKey = new();

    [Fact]
    public void convert_and_find_need_no_key()
    {
        Assert.Equal("/s", Command.Parse(new[] { "convert", "--store", "/s" }, NoKey).Store);
        Assert.Equal("**Moon**", Command.Parse(new[] { "find", "**Moon**", "--index", "/i.json" }, NoKey).Pattern);
    }

    [Fact]
    public void grab_needs_the_key_but_its_dry_run_does_not()
    {
        var grab = new[] { "grab", "--paks", "/p", "--store", "/s", "--list", "/l" };
        Assert.Contains("P3R_AES_KEY", Assert.Throws<OptionsException>(() => Command.Parse(grab, NoKey)).Message);
        Assert.Equal(Key, Command.Parse(grab, WithKey).AesKey);
        Assert.True(Command.Parse(new[] { "grab", "--store", "/s", "--list", "/l", "--dry-run", "--index", "/i" }, NoKey).DryRun);
    }

    [Fact]
    public void several_lists_can_be_joined() =>
        Assert.Equal(new[] { "/a", "/b" }, Command.Parse(
            new[] { "grab", "--paks", "/p", "--store", "/s", "--list", "/a", "--list", "/b" }, WithKey).Lists);

    [Fact]
    public void the_store_is_guarded_like_the_old_out_directory()
    {
        Assert.Throws<OptionsException>(() => Command.Parse(new[] { "grab", "--paks", "/p", "--store", "/p/x", "--list", "/l" }, WithKey));
        var env = new Dictionary<string, string?>(NoKey) { ["P3R_EXTRACT_DIR"] = "/e" };
        Assert.Throws<OptionsException>(() => Command.Parse(new[] { "convert", "--store", "/e/x" }, env));
    }

    [Fact]
    public void unknown_kinds_and_arguments_are_refused_without_echoing_the_key()
    {
        foreach (var a in new[] { new[] { "convert", "--store", "/s", "--kinds", "video" }, new[] { "convert", "--store", "/s", Key }, new[] { "find" } })
            Assert.DoesNotContain(Key, Assert.Throws<OptionsException>(() => Command.Parse(a, WithKey)).Message);
    }

    [Theory]
    [InlineData("P3R/Content/A/B.uasset", "/Game/A/B")]
    [InlineData("Engine/Content/Animation/C.uasset", "/Engine/Animation/C")]
    [InlineData("P3R/Plugins/CharacterBase/Content/Human/D.uasset", "/CharacterBase/Human/D")]
    [InlineData("P3R/Config/D.ini", null)]
    public void package_names_follow_the_engine(string path, string? expected) =>
        Assert.Equal(expected, Selection.PackageName(path));
}
