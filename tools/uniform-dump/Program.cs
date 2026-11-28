// Throwaway research tool. Usage:
//   dotnet run --project tools/uniform-dump -- <paksDir> <outJson> <assetPath> [<assetPath> ...]
// Writes, per material, the uniform expression set summary of every loaded shader map.
using System.Reflection;
using System.Runtime.Loader;
using CUE4Parse.UE4.Assets.Exports.Material;
using Newtonsoft.Json;

// Resolve the Extractor's own dependencies (LZ4, Oodle wrappers, ...) from its build folder.
var extractorBin = Path.Combine(
    Environment.GetFolderPath(Environment.SpecialFolder.UserProfile),
    "Projects/Apps/p3r-reload-menu/extractor/bin/Release/net10.0");
AssemblyLoadContext.Default.Resolving += (ctx, name) =>
{
    var path = Path.Combine(extractorBin, name.Name + ".dll");
    return File.Exists(path) ? ctx.LoadFromAssemblyPath(path) : null;
};

if (args.Length < 3)
{
    Console.Error.WriteLine("usage: uniform-dump <paksDir> <outJson> <assetPath>...");
    return 2;
}

var paksDir = args[0];
var outJson = args[1];
var assets = args.Skip(2).ToList();

return Run(paksDir, outJson, assets);

static string? Hex(FUniformExpressionSet ues, FMaterialUniformPreshaderHeader h)
{
    var data = ues.UniformPreshaderData?.Data;
    if (data == null || h.OpcodeOffset + h.OpcodeSize > data.Length) return null;
    return Convert.ToHexString(data, (int)h.OpcodeOffset, (int)h.OpcodeSize);
}

static int Run(string paksDir, string outJson, List<string> assets)
{
    var provider = Extractor.ExtractorContext.CreateProvider(paksDir, null, readScriptData: false, readShaderMaps: true);
    var result = new List<object>();

    foreach (var asset in assets)
    {
        try
        {
            var pkg = provider.LoadPackage(asset);
            var mat = pkg.GetExports().OfType<UMaterialInterface>().FirstOrDefault();
            if (mat == null) { result.Add(new { asset, error = "no UMaterialInterface" }); continue; }

            var maps = new List<object>();
            foreach (var res in mat.LoadedMaterialResources ?? [])
            {
                var content = res.LoadedShaderMap?.Content as FMaterialShaderMapContent;
                var ues = content?.MaterialCompilationOutput?.UniformExpressionSet;
                if (ues == null) { maps.Add(new { error = "no uniform expression set" }); continue; }

                maps.Add(new
                {
                    vectorPreshaderCount = ues.UniformVectorPreshaders.Length,
                    scalarPreshaderCount = ues.UniformScalarPreshaders.Length,
                    preshaderCount = ues.UniformPreshaders.Length,
                    vectorPreshaders = ues.UniformVectorPreshaders.Select((h, i) => new { index = i, h.OpcodeOffset, h.OpcodeSize, bytes = Hex(ues, h) }),
                    scalarPreshaders = ues.UniformScalarPreshaders.Select((h, i) => new { index = i, h.OpcodeOffset, h.OpcodeSize, bytes = Hex(ues, h) }),
                    preshaderNames = ues.UniformPreshaderData?.Names?.Select(n => n.Text),
                    vectorParameters = ues.UniformVectorParameters.Select((p, i) => new
                    {
                        index = i,
                        name = p.ParameterInfo?.Name.Text ?? p.ParameterName,
                        infoIndex = p.ParameterInfo?.Index,
                        defaultValue = new { p.DefaultValue.R, p.DefaultValue.G, p.DefaultValue.B, p.DefaultValue.A },
                    }),
                    scalarParameters = ues.UniformScalarParameters.Select((p, i) => new
                    {
                        index = i,
                        name = p.ParameterInfo?.Name.Text ?? p.ParameterName,
                        infoIndex = p.ParameterInfo?.Index,
                        p.DefaultValue,
                    }),
                    numericParameters = ues.UniformNumericParameters.Select(p => new
                    {
                        name = p.ParameterInfo?.ToString(),
                        type = p.ParameterType.ToString(),
                        offset = p.DefaultValueOffset,
                    }),
                    parameterCollections = ues.ParameterCollections?.Select(g => g.ToString()),
                    bufferLayout = ues.UniformBufferLayoutInitializer == null ? null : new
                    {
                        ues.UniformBufferLayoutInitializer.Name,
                        ues.UniformBufferLayoutInitializer.ConstantBufferSize,
                    },
                });
            }
            result.Add(new { asset, maps });
        }
        catch (Exception ex)
        {
            result.Add(new { asset, error = ex.GetType().Name + ": " + ex.Message });
        }
    }

    Directory.CreateDirectory(Path.GetDirectoryName(Path.GetFullPath(outJson))!);
    File.WriteAllText(outJson, JsonConvert.SerializeObject(result, Formatting.Indented));
    Console.WriteLine($"wrote {outJson} ({result.Count} materials)");
    return 0;
}
