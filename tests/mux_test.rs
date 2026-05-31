/// Integration tests for the mux module.
/// Full roundtrip tests require actual TCP connections and are
/// better suited for manual verification or CI with port forwarding.

#[test]
fn test_mux_types_compile() {
    // Verify that MuxStream implements tokio AsyncRead + AsyncWrite
    fn check_traits<T: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin>() {}
    check_traits::<zephyr_tunnel::mux::MuxStream>();
}
