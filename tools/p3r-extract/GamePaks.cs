using CUE4Parse.Encryption.Aes;
using CUE4Parse.FileProvider;
using CUE4Parse.UE4.IO;
using CUE4Parse.UE4.IO.Objects;
using CUE4Parse.UE4.Objects.Core.Misc;
using CUE4Parse.UE4.Versions;

namespace P3rExtract;

/// <summary>The encrypted paks. The only class that touches the key.</summary>
public sealed class GamePaks : IPakSource
{
    readonly DefaultFileProvider _provider;
    readonly Dictionary<FPackageId, FPackageId[]> _imports = new();

    public IReadOnlyDictionary<string, long> Files { get; }

    public GamePaks(string dir, string key)
    {
        _provider = new DefaultFileProvider(dir, SearchOption.TopDirectoryOnly, new VersionContainer(EGame.GAME_UE4_27), StringComparer.OrdinalIgnoreCase);
        _provider.Initialize();
        _provider.SubmitKey(new FGuid(), new FAesKey(key));
        var files = new Dictionary<string, long>(StringComparer.OrdinalIgnoreCase);
        foreach (var (path, file) in _provider.Files) files.TryAdd(path, file.Size);
        Files = files;
        // A wrong key mounts only the few unencrypted files.
        if (!files.Keys.Any(p => p.StartsWith("P3R/Content/", StringComparison.OrdinalIgnoreCase)))
            throw new OptionsException("the key did not open the paks");
        foreach (var reader in _provider.MountedVfs.OfType<IoStoreReader>())
            if (reader.ContainerHeader is { } h)
                for (var i = 0; i < Math.Min(h.PackageIds.Length, h.StoreEntries.Length); i++)
                    _imports[h.PackageIds[i]] = h.StoreEntries[i].ImportedPackages;
        if (_imports.Count == 0) throw new OptionsException("the paks list no package imports");
    }

    public byte[] Read(string path) => _provider.SaveAsset(path);

    public IEnumerable<string> Imports(string path)
    {
        if (Selection.PackageName(path) is not { } name || !_imports.TryGetValue(FPackageId.FromName(name), out var ids)) yield break;
        foreach (var id in ids)
            if (_provider.FilesById.TryGetValue(id, out var file)) yield return file.Path;
    }
}
