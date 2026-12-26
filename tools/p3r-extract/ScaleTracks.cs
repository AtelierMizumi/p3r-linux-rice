namespace P3rExtract;

public static class ScaleTracks
{
    /// <summary>
    /// A constant scale of zero is stored as a missing track (-1), a constant scale of one is stored in full. CUE4Parse
    /// reads the missing one as one, which shows parts the game hides. Only animations that carry scale data do this.
    /// </summary>
    public static bool IsHidden(int[]? offsets, int track) =>
        offsets is { Length: > 0 } && track >= 0 && track < offsets.Length && offsets[track] == -1;
}
