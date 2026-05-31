# Zephyr-Tunnel

High-performance, resilient, stealthy port-forwarding pipeline across adversarial national borders using AmneziaWG 2.0 transport with application-layer pop-count obfuscation.

## Architecture

```
[Local Client] → [Domestic VPS: Rust Binary] → [AWG 2.0 Tunnel] → [Foreign VPS: Rust Binary] → [VLESS Backend]
```

### Components

1. **Pop-Count Entropy Shifter** — Rust module that appends deterministic low-entropy chaff to the first N packets, skewing the 1/0 bit ratio away from the 50/50 distribution that DPI statistical analysis looks for.

2. **Stream Multiplexing** — Uses yamux to multiplex many TCP connections over a single long-lived tunnel stream, reducing connection overhead and traffic pattern visibility.

3. **AmneziaWG 2.0 Transport** — Configures dynamic header ranges (H1-H4), packet padding (S1-S4), and junk packet injection (Jc/Jmin/Jmax) to defeat structural DPI fingerprinting.

## Quick Start

### Prerequisites

- Debian 12+ or Ubuntu 24.04+ (amd64)
- Root access
- Two VPS instances (Domestic and Foreign)

### Installation

On both servers:

```bash
curl -sSf https://raw.githubusercontent.com/anomalyco/zephyr-tunnel/main/install.sh | sudo bash
```

The script will:
1. Detect the OS and architecture
2. Prompt for server role (Domestic or Foreign)
3. Install system dependencies (build-essential, wireguard-tools, kernel headers)
4. Install AmneziaWG 2.0 from the official PPA
5. Install the Rust toolchain
6. Build the Zephyr-Tunnel binary
7. Generate AmneziaWG keypairs
8. Create AWG configuration
9. Install and start the systemd service

### Manual Configuration

After installation, verify the service:

```bash
systemctl status zephyr-tunnel
journalctl -u zephyr-tunnel -f
```

To restart the tunnel:

```bash
systemctl restart zephyr-tunnel
```

## Configuration Reference

### Domestic Server (`config.toml`)

```toml
[domestic]
listen_port = 443
foreign_public_ip = "203.0.113.1"
foreign_awg_port = 51820
awg_tun_ip = "10.9.9.1"
obfuscated_packet_count = 5
```

### Foreign Server (`config.toml`)

```toml
[foreign]
vless_backend_port = 443
awg_tun_ip = "10.9.9.2"
obfuscated_packet_count = 5
```

## Development

```bash
# Build
cargo build --release

# Test
cargo test

# Run domestic
cargo run -- domestic --config examples/domestic.toml

# Run foreign
cargo run -- foreign --config examples/foreign.toml
```

## Verification Checklist

| Threat Vector | Mitigation | Verification |
|---|---|---|
| Protocol fingerprinting | AWG 2.0 dynamic H1-H4 ranges | Non-overlapping ranges in generated config |
| Handshake tracking | S1/S2 length randomization | S1 + 56 != S2 assertion |
| Statistical analysis | Pop-count entropy skew | Ratio not within 49-51% (tested) |
| Active probing | Foreign drops non-AWG traffic | AllowedIPs scoped to domestic IP |

## License

MIT
