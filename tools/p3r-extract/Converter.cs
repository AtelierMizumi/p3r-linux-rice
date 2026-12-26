using System.Collections.Concurrent;
using System.Numerics;
using System.Runtime.InteropServices;
using CUE4Parse.UE4.Assets.Exports;
using CUE4Parse.UE4.Assets.Exports.Animation;
using CUE4Parse.UE4.Assets.Exports.Engine;
using CUE4Parse.UE4.Assets.Exports.StaticMesh;
using CUE4Parse.UE4.Assets.Exports.Texture;
using CUE4Parse.UE4.Objects.Core.Math;
using CUE4Parse_Conversion.Animations;
using CUE4Parse_Conversion.Dto;
using CUE4Parse_Conversion.Options;
using CUE4Parse_Conversion.Textures;
using CUE4Parse_Conversion.Writers.Gltf;
using Newtonsoft.Json;
using SharpGLTF.Scenes;
using SixLabors.ImageSharp;
using SixLabors.ImageSharp.PixelFormats;

namespace P3rExtract;

/// <summary>Turns grabbed packages into PNG, GLB and JSON. The kind of each file is decided by what the package holds.</summary>
public sealed class Converter(LooseProvider provider, string store, bool force)
{
    static readonly ExportOptions MeshOptions = new(meshFormat: EMeshFormat.Gltf2);

    public ConcurrentDictionary<string, int> Counts { get; } = new();
    public ConcurrentBag<GrabFailure> Failed { get; } = new();

    public void Run(IEnumerable<string> paths, string[] kinds) =>
        Parallel.ForEach(paths, new ParallelOptions { MaxDegreeOfParallelism = Math.Max(1, Environment.ProcessorCount / 2) }, path =>
        {
            var json = Target("json", path, null);
            List<UObject> exports;
            try { exports = provider.LoadPackage(path).GetExports().ToList(); }
            catch (Exception e) { Failed.Add(new GrabFailure(path, $"load: {e.GetType().Name}: {e.Message}")); return; }

            void Do(string kind, string target, Func<byte[]> make)
            {
                if (!kinds.Contains(kind)) return;
                if (!force && File.Exists(target)) { Counts.AddOrUpdate(kind + " kept", 1, (_, n) => n + 1); return; }
                try
                {
                    Grabber.WriteWhole(target, make());
                    Counts.AddOrUpdate(kind, 1, (_, n) => n + 1);
                }
                catch (Exception e) { Failed.Add(new GrabFailure(path, $"{kind}: {e.GetType().Name}: {e.Message}")); }
            }

            Do("json", json, () => Json(exports));
            // One package holds one asset; the other exports are its helpers.
            if (exports.OfType<UTexture2D>().FirstOrDefault() is { } texture) Do("texture", Target("textures", path, ".png"), () => Png(texture));
            if (exports.OfType<USkinnedAsset>().FirstOrDefault() is { } skinned) Do("mesh", Target("meshes", path, ".glb"), () => Skinned(skinned));
            if (exports.OfType<UStaticMesh>().FirstOrDefault() is { } mesh) Do("mesh", Target("meshes", path, ".glb"), () => Static(mesh));
            if (exports.OfType<UAnimSequence>().FirstOrDefault() is { } anim) Do("anim", Target("anims", path, ".glb"), () => Anim(anim));
        });

    string Target(string kind, string path, string? ext) =>
        PathGuard.SafeJoin(store, kind, ext == null ? path + ".json" : Path.ChangeExtension(path, ext));

    static byte[] Json(object value) => System.Text.Encoding.UTF8.GetBytes(JsonConvert.SerializeObject(value, Formatting.Indented));

    static byte[] Skinned(USkinnedAsset asset)
    {
        using var dto = new SkeletalMeshDto(asset, MeshOptions);
        return new Gltf(asset.Name, dto.LODs[0], MeshOptions).Model.WriteGLB().ToArray();
    }

    static byte[] Static(UStaticMesh asset)
    {
        using var dto = new StaticMeshDto(asset, MeshOptions, null);
        return new Gltf(asset.Name, dto.LODs[0], MeshOptions).Model.WriteGLB().ToArray();
    }

    static byte[] Anim(UAnimSequence asset)
    {
        if (asset.CompressedDataStructure == null)
            throw new InvalidOperationException("the codec settings are not in the store (Engine/Content/Animation): grab them first");
        var set = asset.ConvertAnims();
        using var skeleton = new SkeletonDto(set.Skeleton);
        var root = new NodeBuilder(set.Skeleton.Name);
        var nodes = Gltf.CreateGltfSkeleton(skeleton.Bones, root);
        var scene = new SceneBuilder();
        scene.AddNode(root);
        var scaleOffsets = asset.CompressedDataStructure is FUECompressedAnimData { KeyEncodingFormat: AnimationKeyFormat.AKF_PerTrackCompression } data
            ? data.CompressedScaleOffsets.OffsetData : null;
        var linear = asset.Interpolation != EAnimInterpolationType.Step;
        foreach (var seq in set.Sequences)
        {
            var frames = Math.Max(1, seq.NumFrames);
            var seconds = seq.AnimEndTime > 0 ? seq.AnimEndTime : (frames - 1) / 30f;
            for (var b = 0; b < nodes.Length && b < seq.Tracks.Count; b++)
            {
                if (nodes[b] == null || !seq.Tracks[b].HasKeys()) continue;
                var move = nodes[b].UseTranslation(asset.Name);
                var turn = nodes[b].UseRotation(asset.Name);
                var size = nodes[b].UseScale(asset.Name);
                var hidden = ScaleTracks.IsHidden(scaleOffsets, asset.FindTrackForBoneIndex(b));
                for (var f = 0; f < frames; f++)
                {
                    var rest = skeleton.Bones[b].Transform;
                    var (q, p, s) = (rest.Rotation, rest.Translation, rest.Scale3D);
                    seq.Tracks[b].GetBoneTransform(f, frames, ref q, ref p, ref s);
                    if (hidden) s = new FVector(0f, 0f, 0f);
                    var t = frames > 1 ? f * seconds / (frames - 1) : 0f;
                    var (gp, gq, gs) = (Gltf.SwapYZ(p * 0.01f), Gltf.SwapYZ(q), Gltf.SwapYZ(s)); // centimetres to metres
                    move.SetPoint(t, new Vector3(gp.X, gp.Y, gp.Z), linear);
                    turn.SetPoint(t, new Quaternion(gq.X, gq.Y, gq.Z, gq.W), linear);
                    size.SetPoint(t, new Vector3(gs.X, gs.Y, gs.Z), linear);
                }
            }
        }
        return scene.ToGltf2().WriteGLB().ToArray();
    }

    static byte[] Png(UTexture texture)
    {
        var t = texture.Decode() ?? throw new NotSupportedException($"cannot decode {texture.Format}");
        using Image image = t.PixelFormat switch
        {
            EPixelFormat.PF_R8G8B8A8 => Image.LoadPixelData<Rgba32>(t.Data, t.Width, t.Height),
            EPixelFormat.PF_B8G8R8A8 or EPixelFormat.PF_A8R8G8B8 => Image.LoadPixelData<Bgra32>(t.Data, t.Width, t.Height),
            EPixelFormat.PF_G8 or EPixelFormat.PF_R8 => Image.LoadPixelData<L8>(t.Data, t.Width, t.Height),
            EPixelFormat.PF_A16B16G16R16 or EPixelFormat.PF_R16G16B16A16_UINT => Image.LoadPixelData<Rgba64>(t.Data, t.Width, t.Height),
            EPixelFormat.PF_FloatRGBA => Image.LoadPixelData<Rgba32>(Clamp(t.Data), t.Width, t.Height),
            _ => throw new NotSupportedException($"decoded format {t.PixelFormat}"),
        };
        using var stream = new MemoryStream();
        image.SaveAsPng(stream);
        return stream.ToArray();
    }

    /// <summary>Values above 1 are cut: a PNG cannot hold them.</summary>
    static byte[] Clamp(byte[] halves) =>
        MemoryMarshal.Cast<byte, Half>(halves).ToArray().Select(h => (byte)MathF.Round(Math.Clamp((float)h, 0f, 1f) * 255f)).ToArray();
}
