use thiserror::Error;

#[derive(Error, Debug)]
pub enum ZephyrError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Config error: {0}")]
    Config(String),

    #[error("Yamux error: {0}")]
    Yamux(#[from] yamux::ConnectionError),

    #[error("AWG config error: {0}")]
    AwgConfig(String),

    #[error("Tunnel error: {0}")]
    Tunnel(String),
}
