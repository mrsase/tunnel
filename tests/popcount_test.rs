use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;
use std::time::Duration;

use zephyr_tunnel::popcount;

#[test]
fn test_entropy_measurement() {
    let low_entropy = vec![0x00u8; 1024];
    let high_entropy: Vec<u8> = (0..1024).map(|i| (i % 256) as u8).collect();

    let low_e = popcount::shannon_entropy(&low_entropy);
    let high_e = popcount::shannon_entropy(&high_entropy);

    assert!(
        low_e < high_e,
        "Low entropy data ({low_e}) should have lower entropy than high ({high_e})"
    );
    assert!(high_e > 7.5, "High entropy should be > 7.5, got {high_e}");
}

#[test]
fn test_popcount_ratio_distribution() {
    let obfuscated = popcount::build_low_entropy_header(0, 256, 0.35);
    let ratio = popcount::measure_popcount_ratio(&obfuscated);
    assert!(
        (ratio - 0.35).abs() < 0.1,
        "Should be near 0.35, got {ratio}"
    );
}
