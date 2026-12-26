using P3rExtract;
using Xunit;

public sealed class GrabberTests : IDisposable
{
    sealed class FakePaks : IPakSource
    {
        public Dictionary<string, byte[]> Data = new(StringComparer.OrdinalIgnoreCase);
        public Dictionary<string, string[]> Links = new();
        public HashSet<string> Broken = new();
        public List<string> Reads = new();
        public IReadOnlyDictionary<string, long> Files => Data.ToDictionary(d => d.Key, d => (long)d.Value.Length, StringComparer.OrdinalIgnoreCase);
        public byte[] Read(string path)
        {
            Reads.Add(path);
            return Broken.Contains(path) ? throw new IOException("bad block") : Data[path];
        }
        public IEnumerable<string> Imports(string path) => Links.TryGetValue(path, out var l) ? l : Array.Empty<string>();
    }

    readonly string _store = Directory.CreateTempSubdirectory().FullName;
    readonly FakePaks _paks = new();
    public void Dispose() => Directory.Delete(_store, true);

    void Add(string path, int size, params string[] imports) { _paks.Data[path] = new byte[size]; _paks.Links[path] = imports; }
    GrabPlan Plan(params string[] lines) => Grabber.Plan(_paks, Selection.Parse(lines));
    string Raw(string path) => Path.Combine(_store, "raw", path);

    [Fact]
    public void payloads_come_with_their_package()
    {
        Add("P3R/Content/T.uasset", 10); Add("P3R/Content/T.ubulk", 100);
        var plan = Plan("P3R/Content/T.uasset");
        Assert.Equal(new[] { "P3R/Content/T.uasset", "P3R/Content/T.ubulk" }, plan.Files.Order());
        Assert.Equal(110, plan.Bytes);
    }

    [Fact]
    public void imports_are_followed_transitively_and_survive_cycles()
    {
        Add("P3R/Content/Anim.uasset", 1, "P3R/Content/Skel.uasset");
        Add("P3R/Content/Skel.uasset", 1, "Engine/Content/Codec.uasset");
        Add("Engine/Content/Codec.uasset", 1, "P3R/Content/Anim.uasset");
        Assert.Equal(3, Plan("P3R/Content/Anim.uasset").Files.Count);
    }

    [Fact]
    public void exclusions_also_stop_imports()
    {
        Add("P3R/Content/A.uasset", 1, "P3R/Content/Maps/M.umap");
        Add("P3R/Content/Maps/M.umap", 999);
        Assert.Equal(new[] { "P3R/Content/A.uasset" }, Plan("P3R/Content/A.uasset", "!**.umap").Files);
    }

    [Fact]
    public void a_plus_line_takes_a_file_that_a_shared_exclusion_skips()
    {
        Add("P3R/Content/Maps/Title/L.umap", 1, "P3R/Content/Maps/Town.umap");
        Add("P3R/Content/Maps/Town.umap", 999);
        Assert.Equal(new[] { "P3R/Content/Maps/Title/L.umap" }, Plan("!**.umap", "+P3R/Content/Maps/Title/**").Files);
    }

    [Fact]
    public void a_tilde_line_lets_only_plus_files_follow_excluded_imports()
    {
        Add("P3R/Content/Title.umap", 1, "P3R/Content/F1/Wall.uasset");
        Add("P3R/Content/F1/Wall.uasset", 1, "P3R/Content/F1/WallT.uasset");
        Add("P3R/Content/F1/WallT.uasset", 1);
        Add("P3R/Content/Other.uasset", 1, "P3R/Content/F1/Shop.uasset");
        Add("P3R/Content/F1/Shop.uasset", 999);
        var plan = Plan("!P3R/Content/F1/**", "!**.umap", "P3R/Content/Other.uasset", "+P3R/Content/Title.umap", "~P3R/Content/F1/**");
        Assert.Equal(new[] { "P3R/Content/F1/Wall.uasset", "P3R/Content/F1/WallT.uasset", "P3R/Content/Other.uasset", "P3R/Content/Title.umap" }, plan.Files.Order());
    }

    [Fact]
    public void a_file_met_first_from_a_plain_package_still_lifts_for_a_plus_one()
    {
        Add("P3R/Content/A.uasset", 1, "P3R/Content/Mat.uasset");
        Add("P3R/Content/Title.umap", 1, "P3R/Content/Mat.uasset");
        Add("P3R/Content/Mat.uasset", 1, "P3R/Content/F1/T.uasset");
        Add("P3R/Content/F1/T.uasset", 1);
        Assert.Contains("P3R/Content/F1/T.uasset", Plan("P3R/Content/A.uasset", "!P3R/Content/F1/**", "+P3R/Content/Title.umap", "~P3R/Content/F1/**").Files);
    }

    [Fact]
    public void an_import_in_another_language_takes_the_base_file()
    {
        Add("P3R/Content/S.uasset", 1, "P3R/Content/L10N/it/T.uasset");
        Add("P3R/Content/L10N/it/T.uasset", 1); Add("P3R/Content/T.uasset", 1);
        Assert.Equal(new[] { "P3R/Content/S.uasset", "P3R/Content/T.uasset" }, Plan("P3R/Content/S.uasset").Files.Order());
    }

    [Fact]
    public void a_second_run_reads_only_what_is_missing()
    {
        Add("P3R/Content/A.uasset", 5); Add("P3R/Content/B.uasset", 5);
        var plan = Plan("P3R/Content/**");
        Assert.Equal(2, Grabber.Run(_paks, plan, _store).Written);
        File.Delete(Raw("P3R/Content/B.uasset"));
        File.WriteAllBytes(Raw("P3R/Content/A.uasset"), new byte[2]); // cut short
        _paks.Data["P3R/Content/C.uasset"] = new byte[5];
        _paks.Reads.Clear();
        var second = Grabber.Run(_paks, plan, _store);
        Assert.Equal((2, 0), (second.Written, second.Skipped));
        Assert.Equal((0, 2), (Grabber.Run(_paks, plan, _store).Written, Grabber.Run(_paks, plan, _store).Skipped));
        Assert.Equal(5, new FileInfo(Raw("P3R/Content/A.uasset")).Length);
    }

    [Fact]
    public void one_broken_file_does_not_stop_the_rest_and_leaves_no_partial_file()
    {
        Add("P3R/Content/A.uasset", 5); Add("P3R/Content/B.uasset", 5);
        _paks.Broken.Add("P3R/Content/A.uasset");
        var r = Grabber.Run(_paks, Plan("P3R/Content/**"), _store);
        Assert.Equal(1, r.Written);
        Assert.Equal("P3R/Content/A.uasset", Assert.Single(r.Failed).Path);
        Assert.Equal(new[] { Raw("P3R/Content/B.uasset") }, Directory.GetFiles(_store, "*", SearchOption.AllDirectories));
    }

    [Fact]
    public void a_plan_above_the_limit_is_refused_before_anything_is_written()
    {
        Add("P3R/Content/A.uasset", 500);
        Assert.Throws<OptionsException>(() => Grabber.Run(_paks, Plan("P3R/Content/**"), _store, maxBytes: 499));
        Assert.Empty(Directory.GetFileSystemEntries(_store));
    }
}
