fn assert_send_sync<T: Send + Sync>() {}

#[test]
fn text_system_is_send_and_sync() {
    assert_send_sync::<surface_wgpu::TextSystem>();
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn renderer_is_send_and_sync_on_native() {
    assert_send_sync::<surface_wgpu::Renderer>();
}
