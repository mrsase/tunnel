use serde::Deserialize;

#[derive(Debug, Deserialize, Clone)]
pub struct DomesticConfig {
    pub listen_port: u16,
    pub foreign_public_ip: String,
    pub foreign_awg_port: u16,
    pub awg_interface: Option<String>,
    pub obfuscated_packet_count: Option<usize>,
    pub awg_tun_ip: Option<String>,
    pub awg_allowed_ip: Option<String>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct ForeignConfig {
    pub vless_backend_port: u16,
    pub awg_interface: Option<String>,
    pub obfuscated_packet_count: Option<usize>,
    pub awg_tun_ip: Option<String>,
    pub domestic_public_key: Option<String>,
    pub awg_allowed_ip: Option<String>,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(tag = "role")]
pub enum ZephyrConfig {
    Domestic(DomesticConfig),
    Foreign(ForeignConfig),
}

impl ZephyrConfig {
    pub fn obfuscated_packet_count(&self) -> usize {
        match self {
            ZephyrConfig::Domestic(c) => c.obfuscated_packet_count.unwrap_or(5),
            ZephyrConfig::Foreign(c) => c.obfuscated_packet_count.unwrap_or(5),
        }
    }

    pub fn awg_interface(&self) -> String {
        match self {
            ZephyrConfig::Domestic(c) => c.awg_interface.clone().unwrap_or_else(|| "awg0".into()),
            ZephyrConfig::Foreign(c) => c.awg_interface.clone().unwrap_or_else(|| "awg0".into()),
        }
    }

    pub fn load(path: &str) -> Result<Self, crate::error::ZephyrError> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| crate::error::ZephyrError::Config(format!("Failed to read config: {e}")))?;
        toml::from_str(&content)
            .map_err(|e| crate::error::ZephyrError::Config(format!("Failed to parse config: {e}")))
    }
}
