use rand::Rng;

fn random_range(min: u32, max: u32) -> String {
    let mut rng = rand::thread_rng();
    let start: u32 = rng.gen_range(min..max - 1000);
    let end: u32 = start + rng.gen_range(500..2000).min(max - start);
    format!("{start}-{end}")
}

fn random_s_value(min: u16, max: u16) -> u16 {
    let mut rng = rand::thread_rng();
    rng.gen_range(min..=max)
}

pub struct AwgParams {
    pub jc: u8,
    pub jmin: u16,
    pub jmax: u16,
    pub s1: u16,
    pub s2: u16,
    pub s3: u16,
    pub s4: u16,
    pub h1: String,
    pub h2: String,
    pub h3: String,
    pub h4: String,
}

pub fn generate_params() -> AwgParams {
    let mut rng = rand::thread_rng();

    let jc = rng.gen_range(4..=12);
    let jmin = rng.gen_range(40..=200);
    let jmax = rng.gen_range(jmin + 1..=1280);

    let s1 = random_s_value(15, 150);
    let s2 = loop {
        let v = random_s_value(15, 150);
        if (s1 as u32 + 56) != v as u32 {
            break v;
        }
    };
    let s3 = random_s_value(0, 200);
    let s4 = random_s_value(0, 32);

    let h1 = random_range(100000, 300000);
    let h2 = random_range(300001, 500000);
    let h3 = random_range(500001, 700000);
    let h4 = random_range(700001, 900000);

    AwgParams {
        jc,
        jmin,
        jmax,
        s1,
        s2,
        s3,
        s4,
        h1,
        h2,
        h3,
        h4,
    }
}

pub fn generate_awg_config(
    private_key: &str,
    listen_port: u16,
    peer_public_key: Option<&str>,
    peer_endpoint: Option<&str>,
    allowed_ip: &str,
    tun_address: &str,
) -> String {
    let params = generate_params();

    let mut config = String::new();
    config.push_str("[Interface]\n");
    config.push_str(&format!("PrivateKey = {private_key}\n"));
    config.push_str(&format!("Address = {tun_address}\n"));
    config.push_str(&format!("ListenPort = {listen_port}\n"));
    config.push_str("\n");
    config.push_str(&format!("Jc = {}\n", params.jc));
    config.push_str(&format!("Jmin = {}\n", params.jmin));
    config.push_str(&format!("Jmax = {}\n", params.jmax));
    config.push_str(&format!("S1 = {}\n", params.s1));
    config.push_str(&format!("S2 = {}\n", params.s2));
    config.push_str(&format!("S3 = {}\n", params.s3));
    config.push_str(&format!("S4 = {}\n", params.s4));
    config.push_str(&format!("H1 = {}\n", params.h1));
    config.push_str(&format!("H2 = {}\n", params.h2));
    config.push_str(&format!("H3 = {}\n", params.h3));
    config.push_str(&format!("H4 = {}\n", params.h4));

    if let (Some(pub_key), Some(endpoint)) = (peer_public_key, peer_endpoint) {
        config.push_str("\n[Peer]\n");
        config.push_str(&format!("PublicKey = {pub_key}\n"));
        config.push_str(&format!("Endpoint = {endpoint}\n"));
        config.push_str(&format!("AllowedIPs = {allowed_ip}\n"));
        config.push_str("PersistentKeepalive = 25\n");
    }

    config
}

pub fn generate_keypair() -> Result<(String, String), crate::error::ZephyrError> {
    use std::io::Write;
    use std::process::Command;

    let output = Command::new("awg")
        .arg("genkey")
        .output()
        .map_err(|e| {
            crate::error::ZephyrError::AwgConfig(format!(
                "Failed to execute awg genkey: {e}. Is amneziawg-tools installed?"
            ))
        })?;

    if !output.status.success() {
        return Err(crate::error::ZephyrError::AwgConfig(
            "awg genkey failed to generate private key".into(),
        ));
    }

    let private_key = String::from_utf8_lossy(&output.stdout).trim().to_string();

    let mut child = Command::new("awg")
        .arg("pubkey")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| {
            crate::error::ZephyrError::AwgConfig(format!("Failed to execute awg pubkey: {e}"))
        })?;

    if let Some(stdin) = child.stdin.as_mut() {
        stdin.write_all(private_key.as_bytes()).map_err(|e| {
            crate::error::ZephyrError::AwgConfig(format!("Failed to write to awg pubkey: {e}"))
        })?;
    }

    let output = child.wait_with_output().map_err(|e| {
        crate::error::ZephyrError::AwgConfig(format!("Failed to read awg pubkey: {e}"))
    })?;

    let public_key = String::from_utf8_lossy(&output.stdout).trim().to_string();

    Ok((private_key, public_key))
}

pub fn generate_config_file(
    role: &str,
    private_key: &str,
    listen_port: u16,
    peer_pub_key: Option<&str>,
    peer_endpoint: Option<&str>,
) -> String {
    match role {
        "domestic" => generate_awg_config(
            private_key,
            listen_port,
            peer_pub_key,
            peer_endpoint,
            "10.9.9.2/32",
            "10.9.9.1/24",
        ),
        "foreign" => generate_awg_config(
            private_key,
            listen_port,
            peer_pub_key,
            peer_endpoint,
            "10.9.9.1/32",
            "10.9.9.2/24",
        ),
        _ => panic!("Unknown role: {role}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_s_values_constraint() {
        for _ in 0..100 {
            let params = generate_params();
            assert_ne!(
                params.s1 as u32 + 56,
                params.s2 as u32,
                "S1 + 56 must not equal S2 (got S1={}, S2={})",
                params.s1,
                params.s2
            );
        }
    }

    #[test]
    fn test_generate_junk_params_valid() {
        for _ in 0..100 {
            let params = generate_params();
            assert!(
                (4..=12).contains(&params.jc),
                "Jc must be 4-12, got {}",
                params.jc
            );
            assert!(
                params.jmin < params.jmax,
                "Jmin {} must be < Jmax {}",
                params.jmin,
                params.jmax
            );
            assert!(
                params.jmax <= 1280,
                "Jmax must be <= 1280, got {}",
                params.jmax
            );
        }
    }

    #[test]
    fn test_generate_h_ranges_valid() {
        for _ in 0..50 {
            let params = generate_params();
            // Verify all 4 H values are valid ranges and non-overlapping
            let ranges = [
                &params.h1, &params.h2, &params.h3, &params.h4,
            ];
            for i in 0..ranges.len() {
                for j in (i + 1)..ranges.len() {
                    let parse_range = |r: &str| -> (u32, u32) {
                        let parts: Vec<&str> = r.split('-').collect();
                        (parts[0].parse().unwrap(), parts[1].parse().unwrap())
                    };
                    let (a_start, a_end) = parse_range(ranges[i]);
                    let (b_start, b_end) = parse_range(ranges[j]);
                    assert!(
                        a_end < b_start || b_end < a_start,
                        "Ranges overlap: {} vs {}",
                        ranges[i],
                        ranges[j]
                    );
                }
            }
        }
    }

    #[test]
    fn test_generate_awg_config_basic() {
        let config = generate_awg_config(
            "test_private_key",
            51820,
            Some("test_public_key"),
            Some("203.0.113.1:51820"),
            "10.9.9.2/32",
            "10.9.9.1/24",
        );
        assert!(config.contains("[Interface]"));
        assert!(config.contains("[Peer]"));
        assert!(config.contains("PrivateKey"));
        assert!(config.contains("ListenPort"));
        assert!(config.contains("Jc"));
        assert!(config.contains("S1"));
        assert!(config.contains("H1 ="));
    }

    #[test]
    fn test_config_no_peer() {
        let config = generate_awg_config(
            "test_private_key",
            51820,
            None,
            None,
            "10.9.9.2/32",
            "10.9.9.1/24",
        );
        assert!(config.contains("[Interface]"));
        assert!(!config.contains("[Peer]"));
    }
}
