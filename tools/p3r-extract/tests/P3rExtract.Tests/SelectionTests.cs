using P3rExtract;
using Xunit;

public class SelectionTests
{
    static readonly string[] Paths =
    {
        "P3R/Content/Xrd777/UI/DayChange/Param/A.uasset",
        "P3R/Content/Xrd777/UI/DayChange/B.uasset",
        "P3R/Content/Xrd777/UI/DayChange/B.ubulk",
        "P3R/Content/L10N/en/Xrd777/UI/DayChange/B.uasset",
        "P3R/Content/L10N/it/Xrd777/UI/DayChange/B.uasset",
    };

    static string[] Pick(params string[] lines) => Selection.Parse(lines).Resolve(Paths).ToArray();

    [Fact]
    public void single_star_stays_in_one_directory() =>
        Assert.Equal(new[] { Paths[1] }, Pick("P3R/Content/Xrd777/UI/DayChange/*.uasset"));

    [Fact]
    public void double_star_crosses_directories() =>
        Assert.Equal(new[] { Paths[0], Paths[1], Paths[2] }, Pick("P3R/Content/Xrd777/UI/**"));

    [Fact]
    public void exclusions_comments_and_blank_lines_work() =>
        Assert.Equal(new[] { Paths[1] }, Pick("# day change", "", "P3R/Content/Xrd777/UI/**", "!**/Param/**", "!**.ubulk"));

    [Fact]
    public void matching_ignores_case() => Assert.Single(Pick("p3r/content/xrd777/ui/daychange/b.uasset"));

    [Fact]
    public void a_pattern_that_matches_nothing_is_reported() =>
        Assert.Equal(new[] { "P3R/Nope/**" }, Selection.Parse(new[] { "P3R/Content/**", "P3R/Nope/**" }).Unmatched(Paths));

    [Theory]
    [InlineData("P3R/Content/L10N/it/Xrd777/UI/B.uasset", "P3R/Content/Xrd777/UI/B.uasset")]
    [InlineData("P3R/Content/L10N/en/Xrd777/UI/B.uasset", "P3R/Content/L10N/en/Xrd777/UI/B.uasset")]
    [InlineData("P3R/Content/Xrd777/UI/B.uasset", "P3R/Content/Xrd777/UI/B.uasset")]
    public void other_languages_fall_back_to_the_base_file(string path, string expected) =>
        Assert.Equal(expected, Selection.BaseLanguage(path));
}
