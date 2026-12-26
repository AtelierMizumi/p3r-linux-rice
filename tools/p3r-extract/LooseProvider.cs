using System.Diagnostics.CodeAnalysis;
using CUE4Parse.FileProvider.Objects;
using CUE4Parse.FileProvider.Vfs;
using CUE4Parse.UE4.Assets;
using CUE4Parse.UE4.Assets.Objects;
using CUE4Parse.UE4.IO.Objects;
using CUE4Parse.UE4.Readers;
using CUE4Parse.UE4.Versions;

namespace P3rExtract;

/// <summary>
/// Reads packages that were already grabbed from the paks. They keep the IoStore (zen) layout, and the global container
/// that names the engine classes is not encrypted, so no key is involved.
/// </summary>
public sealed class LooseProvider : AbstractVfsFileProvider, IVfsFileProvider
{
    readonly Dictionary<FPackageId, GameFile> _byId = new();

    /// <param name="rawDir">Directory that holds "P3R/Content/..." and so on.</param>
    /// <param name="globalDir">Directory with global.utoc and global.ucas.</param>
    public LooseProvider(string rawDir, string globalDir)
        : base(new VersionContainer(EGame.GAME_UE4_27), StringComparer.OrdinalIgnoreCase)
    {
        var root = new DirectoryInfo(rawDir);
        var files = new Dictionary<string, GameFile>(StringComparer.OrdinalIgnoreCase);
        foreach (var f in root.EnumerateFiles("*", SearchOption.AllDirectories).Where(f => f.Extension != ".part"))
        {
            var file = new OsGameFile(root, f, "", Versions);
            files[file.Path] = file;
            if (file.IsUePackage && Selection.PackageName(file.Path) is { } name) _byId[FPackageId.FromName(name)] = file;
        }
        Files.AddFiles(files);
        RegisterVfs(Path.Combine(globalDir, "global.utoc"));
        Mount();
        if (GlobalData == null) throw new InvalidOperationException("global.utoc could not be read");
    }

    public override void Initialize() { }

    public override IPackage LoadPackage(GameFile file)
    {
        Files.FindPayloads(file, out _, out var ubulks, out var uptnls);
        Func<FByteBulkDataHeader?, FArchive?>? Reader(IReadOnlyList<GameFile> p) =>
            p.Count > 0 ? h => p[0].SafeCreateReader(h) : null;
        return new IoPackage(file.CreateReader(), null, Reader(ubulks), Reader(uptnls), this);
    }

    public override Task<IPackage> LoadPackageAsync(GameFile file) => Task.Run(() => LoadPackage(file));

    // The base class resolves imports through the container index, which loose files are not part of.
    bool IVfsFileProvider.TryLoadPackage(FPackageId id, [MaybeNullWhen(false)] out IoPackage ioPackage)
    {
        ioPackage = _byId.TryGetValue(id, out var file) && TryLoadPackage(file, out var p) ? p as IoPackage : null;
        return ioPackage != null;
    }
}
