#!/usr/bin/env bash
#
# Zephyr-Tunnel Interactive Installation Wizard
# ===============================================
# This script auto-detects server role, installs dependencies,
# compiles the Rust binary, generates AWG keys, and provisions
# systemd services.
#
set -euo pipefail

# ─── Color helpers ───
RED='\033[0;31m'; GREEN='\033[0;32m'; YELLOW='\033[1;33m'
CYAN='\033[0;36m'; NC='\033[0m' # No Color
banner() { echo -e "${CYAN}${1}${NC}"; }
info()  { echo -e "${GREEN}[✓]${NC} ${1}"; }
warn()  { echo -e "${YELLOW}[!]${NC} ${1}"; }
err()   { echo -e "${RED}[✗]${NC} ${1}"; }

# ─── Banner ───
cat << "EOF"
       __          __ _               _____ _   _ _   _ _        _
       \ \        / /| |             |_   _| | | | \ | | |      | |
        \ \  /\  / /_| |__   ___ _ __  | | | |_| |  \| | |_   _| |__
         \ \/  \/ / _ | '_ \ / _ \ '__| | | |  _  | . ` | | | | | '_ \
          \  /\  /  __| | | |  __/ |   _| |_| | | | |\  | | |_| | |_) |
           \/  \/ \___|_| |_|\___|_|  |_____|_| |_|_| \_|_|\__,_|_.__/
EOF
banner "\nZephyr-Tunnel Installation Wizard\n"

# ─── Root check ───
if [[ $EUID -ne 0 ]]; then
    err "This script must be run as root (sudo)."
    exit 1
fi

# ─── OS detection ───
if [[ ! -f /etc/os-release ]]; then
    err "Unsupported OS (no /etc/os-release). Debian/Ubuntu required."
    exit 1
fi
source /etc/os-release
if [[ "$ID" != "debian" && "$ID" != "ubuntu" ]]; then
    err "Unsupported distribution: $ID. Debian or Ubuntu required."
    exit 1
fi
info "Detected OS: $ID $VERSION_ID"

# ─── Architecture check ───
ARCH=$(uname -m)
if [[ "$ARCH" != "x86_64" ]]; then
    err "Unsupported architecture: $ARCH. amd64 required."
    exit 1
fi
info "Architecture: $ARCH"

# ─── Role selection ───
echo ""
banner "Select server role:"
echo "  1) Domestic Relay Server   (receives local traffic, forwards through AWG tunnel)"
echo "  2) Foreign Destination Server (receives AWG tunnel traffic, proxies to VLESS backend)"
echo ""
read -rp "Enter choice [1/2]: " ROLE_CHOICE

case "$ROLE_CHOICE" in
    1) ROLE="domestic" ;;
    2) ROLE="foreign" ;;
    *) err "Invalid choice."; exit 1 ;;
esac
info "Selected role: ${ROLE}"

# ─── Configuration prompts ───
if [[ "$ROLE" == "domestic" ]]; then
    echo ""
    read -rp "Enter local listening port [443]: " LOCAL_PORT
    LOCAL_PORT=${LOCAL_PORT:-443}

    read -rp "Enter Foreign server public IP address: " FOREIGN_IP
    while [[ -z "$FOREIGN_IP" ]]; do
        err "Foreign server IP is required."
        read -rp "Enter Foreign server public IP address: " FOREIGN_IP
    done

    read -rp "Enter AWG listen port on Foreign server [51820]: " AWG_PORT
    AWG_PORT=${AWG_PORT:-51820}

    read -rp "Enter AWG tunnel IP for this server [10.9.9.1]: " TUN_IP
    TUN_IP=${TUN_IP:-10.9.9.1}
else
    echo ""
    read -rp "Enter VLESS backend port [443]: " VLESS_PORT
    VLESS_PORT=${VLESS_PORT:-443}

    read -rp "Enter AWG listen port [51820]: " AWG_PORT
    AWG_PORT=${AWG_PORT:-51820}

    read -rp "Enter AWG tunnel IP for this server [10.9.9.2]: " TUN_IP
    TUN_IP=${TUN_IP:-10.9.9.2}
fi

# ─── Dependency installation ───
echo ""
banner "Step 1: Installing system dependencies..."

apt-get update -qq

# Install build tools and kernel headers
DEPS=(
    software-properties-common
    build-essential
    linux-headers-$(uname -r)
    wireguard-tools
    curl
    git
)

DEPS_TO_INSTALL=()
for dep in "${DEPS[@]}"; do
    if ! dpkg -s "$dep" &>/dev/null 2>&1; then
        DEPS_TO_INSTALL+=("$dep")
    fi
done

if [[ ${#DEPS_TO_INSTALL[@]} -gt 0 ]]; then
    info "Installing: ${DEPS_TO_INSTALL[*]}"
    apt-get install -y -qq "${DEPS_TO_INSTALL[@]}"
else
    info "All system dependencies already satisfied."
fi

# ─── AmneziaWG installation ───
echo ""
banner "Step 2: Installing AmneziaWG 2.0..."

if command -v awg &>/dev/null; then
    info "AmneziaWG tools already installed."
else
    info "Adding AmneziaWG PPA..."
    add-apt-repository -y ppa:amnezia/ppa
    apt-get update -qq
    apt-get install -y -qq amneziawg amneziawg-tools
    info "AmneziaWG installed."
fi

# ─── Rust installation ───
echo ""
banner "Step 3: Installing Rust toolchain..."

if command -v cargo &>/dev/null; then
    info "Rust toolchain already installed (cargo $(cargo --version | cut -d' ' -f2))."
else
    info "Installing Rust via rustup..."
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
    source "$HOME/.cargo/env"
    info "Rust installed: $(cargo --version)"
fi

# ─── Build Rust binary ───
echo ""
banner "Step 4: Building Zephyr-Tunnel binary..."

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

# Check if we're in the source directory
if [[ -f Cargo.toml ]] && grep -q "zephyr-tunnel" Cargo.toml 2>/dev/null; then
    BUILD_DIR="$SCRIPT_DIR"
else
    # Clone or fetch source
    BUILD_DIR="/tmp/zephyr-tunnel-build"
    if [[ ! -d "$BUILD_DIR" ]]; then
        info "Cloning repository..."
        git clone https://github.com/anomalyco/zephyr-tunnel.git "$BUILD_DIR"
    fi
    cd "$BUILD_DIR"
    git pull origin main 2>/dev/null || true
fi

info "Compiling (this may take a few minutes)..."
cargo build --release --manifest-path "$BUILD_DIR/Cargo.toml"

# ─── Create directory structure ───
echo ""
banner "Step 5: Installing binary and configuration..."

INSTALL_DIR="/opt/zephyr-tunnel"
mkdir -p "$INSTALL_DIR"

cp "$BUILD_DIR/target/release/zephyr-tunnel" "$INSTALL_DIR/zephyr-tunnel"
chmod 755 "$INSTALL_DIR/zephyr-tunnel"
info "Binary installed to $INSTALL_DIR/zephyr-tunnel"

# ─── AWG keypair generation ───
echo ""
banner "Step 6: Generating AmneziaWG keys..."

AWG_CONF_DIR="/etc/amnezia/amneziawg"
mkdir -p "$AWG_CONF_DIR"

# Generate keypair
PRIVATE_KEY=$(awg genkey)
PUBLIC_KEY=$(echo "$PRIVATE_KEY" | awg pubkey)

if [[ "$ROLE" == "domestic" ]]; then
    AWG_CONF_FILE="${AWG_CONF_DIR}/awg0.conf"

    cat > "$AWG_CONF_FILE" << AWGEOF
[Interface]
PrivateKey = ${PRIVATE_KEY}
Address = ${TUN_IP}/24
ListenPort = ${AWG_PORT}
# AmneziaWG 2.0 parameters will be generated by zephyr-tunnel
# or configured manually after key exchange
AWGEOF

    info "Domestic public key: ${PUBLIC_KEY}"
    echo ""
    warn "IMPORTANT: Share this public key with the Foreign server administrator."
    warn "You will also need the Foreign server's public key to complete setup."
    echo ""
    read -rp "Enter the Foreign server's public key: " FOREIGN_PUBKEY
    read -rp "Enter the Foreign server's endpoint (ip:port) [${FOREIGN_IP}:${AWG_PORT}]: " FOREIGN_ENDPOINT
    FOREIGN_ENDPOINT=${FOREIGN_ENDPOINT:-${FOREIGN_IP}:${AWG_PORT}}

    # Generate AWG config with zephyr-tunnel
    cat > "$AWG_CONF_FILE" << AWGEOF
[Interface]
PrivateKey = ${PRIVATE_KEY}
Address = ${TUN_IP}/24
ListenPort = ${AWG_PORT}

$(awg genpsk > /dev/null 2>&1 || true)

[Peer]
PublicKey = ${FOREIGN_PUBKEY}
Endpoint = ${FOREIGN_ENDPOINT}
AllowedIPs = 10.9.9.2/32
PersistentKeepalive = 25
AWGEOF

else
    AWG_CONF_FILE="${AWG_CONF_DIR}/awg0.conf"

    cat > "$AWG_CONF_FILE" << AWGEOF
[Interface]
PrivateKey = ${PRIVATE_KEY}
Address = ${TUN_IP}/24
ListenPort = ${AWG_PORT}

[Peer]
# PublicKey will be set after domestic server shares theirs
AllowedIPs = 10.9.9.1/32
PersistentKeepalive = 25
AWGEOF

    info "Foreign public key: ${PUBLIC_KEY}"
    echo ""
    warn "IMPORTANT: Share this public key with the Domestic server administrator."
    warn "You will also need the Domestic server's public key to complete setup."
    echo ""
    read -rp "Enter the Domestic server's public key: " DOMESTIC_PUBKEY

    # Update peer with domestic public key
    cat > "$AWG_CONF_FILE" << AWGEOF
[Interface]
PrivateKey = ${PRIVATE_KEY}
Address = ${TUN_IP}/24
ListenPort = ${AWG_PORT}

[Peer]
PublicKey = ${DOMESTIC_PUBKEY}
AllowedIPs = 10.9.9.1/32
PersistentKeepalive = 25
AWGEOF
fi

chmod 600 "$AWG_CONF_FILE"
info "AWG configuration written to ${AWG_CONF_FILE}"

# ─── Generate Zephyr-Tunnel config ───
echo ""
banner "Step 7: Creating Zephyr-Tunnel configuration..."

if [[ "$ROLE" == "domestic" ]]; then
    cat > "$INSTALL_DIR/config.toml" << CONFEOF
[domestic]
listen_port = ${LOCAL_PORT}
foreign_public_ip = "${FOREIGN_IP}"
foreign_awg_port = ${AWG_PORT}
awg_tun_ip = "${TUN_IP}"
obfuscated_packet_count = 5
CONFEOF
else
    cat > "$INSTALL_DIR/config.toml" << CONFEOF
[foreign]
vless_backend_port = ${VLESS_PORT}
awg_tun_ip = "${TUN_IP}"
obfuscated_packet_count = 5
CONFEOF
fi

info "Configuration written to $INSTALL_DIR/config.toml"

# ─── systemd service installation ───
echo ""
banner "Step 8: Installing systemd service..."

# Copy the service file template (replace role placeholder)
cp "$BUILD_DIR/systemd/zephyr-tunnel.service" /etc/systemd/system/zephyr-tunnel.service

# The service uses %I for role: we create a symlink or override
# Using template instance naming: zephyr-tunnel@domestic.service or zephyr-tunnel@foreign.service
# For simplicity, we use the ExecStart directly with the role

sed -i "s|%I|${ROLE}|g" /etc/systemd/system/zephyr-tunnel.service

systemctl daemon-reload
systemctl enable zephyr-tunnel.service

info "systemd service installed and enabled."

# ─── AWG interface bring-up ───
echo ""
banner "Step 9: Bringing up AWG interface..."

systemctl enable amneziawg-quick@awg0.service 2>/dev/null || true
systemctl start amneziawg-quick@awg0.service 2>/dev/null || true

# Also try awg-quick directly if systemd service not available
if ! systemctl is-active --quiet amneziawg-quick@awg0.service 2>/dev/null; then
    info "Starting AWG interface directly..."
    awg-quick up "$AWG_CONF_FILE" 2>/dev/null || true
fi

# ─── Start Zephyr-Tunnel service ───
echo ""
banner "Step 10: Starting Zephyr-Tunnel..."

systemctl start zephyr-tunnel.service || {
    warn "Service failed to start. Checking logs..."
    journalctl -u zephyr-tunnel.service --no-pager -n 20 2>/dev/null || true
}

# ─── Summary ───
echo ""
banner "═══════════════════════════════════════════════════════════════"
banner "                    INSTALLATION COMPLETE                     "
banner "═══════════════════════════════════════════════════════════════"
echo ""
echo -e "  Role:       ${CYAN}${ROLE}${NC}"
echo -e "  Binary:     ${CYAN}${INSTALL_DIR}/zephyr-tunnel${NC}"
echo -e "  Config:     ${CYAN}${INSTALL_DIR}/config.toml${NC}"
echo -e "  AWG conf:   ${CYAN}${AWG_CONF_FILE}${NC}"
echo -e "  AWG Port:   ${CYAN}${AWG_PORT}${NC}"
echo -e "  Public Key: ${YELLOW}${PUBLIC_KEY}${NC}"
echo ""

if [[ "$ROLE" == "domestic" ]]; then
    echo -e "  Listening:  ${CYAN}0.0.0.0:${LOCAL_PORT}${NC}"
    echo -e "  Tunnel to:  ${CYAN}${FOREIGN_IP}:${AWG_PORT}${NC}"
else
    echo -e "  Backend:    ${CYAN}127.0.0.1:${VLESS_PORT}${NC}"
fi
echo ""

# Check service status
if systemctl is-active --quiet zephyr-tunnel.service; then
    info "Zephyr-Tunnel service is ACTIVE."
else
    warn "Zephyr-Tunnel service is NOT active. Check: journalctl -u zephyr-tunnel.service"
fi

if systemctl is-active --quiet amneziawg-quick@awg0.service 2>/dev/null || ip link show awg0 &>/dev/null; then
    info "AWG interface awg0 is UP."
else
    warn "AWG interface awg0 is NOT up. Check: awg-quick up ${AWG_CONF_FILE}"
fi

echo ""
banner "Use 'systemctl status zephyr-tunnel' to monitor the service."
banner "Use 'journalctl -u zephyr-tunnel -f' to follow logs."
echo ""
