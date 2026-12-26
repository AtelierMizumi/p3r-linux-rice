using P3rExtract;
using Xunit;

public class ScaleTracksTests
{
    // The Dark Hour clock hides unlit digits this way: 88 was shown instead of 56.
    [Fact]
    public void a_track_left_out_of_a_scaled_animation_is_hidden() => Assert.True(ScaleTracks.IsHidden(new[] { 40, -1 }, 1));

    [Fact]
    public void a_stored_track_is_not_hidden() => Assert.False(ScaleTracks.IsHidden(new[] { 40, -1 }, 0));

    [Fact]
    public void an_animation_without_scale_hides_nothing()
    {
        Assert.False(ScaleTracks.IsHidden(null, 0));
        Assert.False(ScaleTracks.IsHidden(Array.Empty<int>(), 0));
        Assert.False(ScaleTracks.IsHidden(new[] { -1 }, -1)); // the bone has no track at all
    }
}
