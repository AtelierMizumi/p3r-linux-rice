// Compiles only if `Renderer` is NOT `Sync`: Vulkan queues and command pools need external synchronisation,
// so the safe API must not let two threads share one renderer.
trait AmbiguousIfSync<A> {
    fn check() {}
}
impl<T: ?Sized> AmbiguousIfSync<()> for T {}
impl<T: ?Sized + Sync> AmbiguousIfSync<u8> for T {}

#[test]
fn renderer_is_not_sync() {
    let _ = <p3r_render::Renderer as AmbiguousIfSync<_>>::check;
}
