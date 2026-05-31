use serde::Deserialize;

#[derive(Debug, Deserialize, Clone)]
pub struct DomesticConfig {
    /// Address to listen for incoming user traffic (e.g. "0.0.0.0:443")
    pub listen: String,
    /// Address of the Foreign zephyr-tunnel on the AWG interface (e.g. "10.9.9.2:443")
    pub peer: String,
    /// How many initial packets to obfuscate with pop-count skew
    pub obfuscated_packet_count: Option<usize>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct ForeignConfig {
    /// Address for zephyr-tunnel to listen on the AWG interface (e.g. "10.9.9.2:443")
    pub listen: String,
    /// Address of the VLESS backend (e.g. "127.0.0.1:443")
    pub backend: String,
    /// How many initial packets to de-obfuscate
    pub obfuscated_packet_count: Option<usize>,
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

    pub fn load(path: &str) -> Result<Self, crate::error::ZephyrError> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| crate::error::ZephyrError::Config(format!("Failed to read config: {e}")))?;
        toml::from_str(&content)
            .map_err(|e| crate::error::ZephyrError::Config(format!("Failed to parse config: {e}")))
    }
}
