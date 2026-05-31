use tokio::io::copy_bidirectional;

use crate::config::ForeignConfig;
use crate::mux::MuxSession;

pub async fn run(config: ForeignConfig) -> Result<(), crate::error::ZephyrError> {
    let obfuscated_count = config.obfuscated_packet_count.unwrap_or(5);

    let mut mux = MuxSession::bind(&config.listen, obfuscated_count).await?;
    tracing::info!("Foreign server listening on {}", config.listen);
    tracing::info!("Proxying to VLESS backend at {}", config.backend);

    loop {
        match mux.accept_stream().await? {
            Some(mut mux_stream) => {
                let backend = config.backend.clone();
                tokio::spawn(async move {
                    let mut vless_stream = match tokio::net::TcpStream::connect(&backend).await {
                        Ok(s) => s,
                        Err(e) => {
                            tracing::error!("Failed to connect to VLESS backend: {e}");
                            return;
                        }
                    };

                    tracing::debug!("Proxying tunnel stream to VLESS backend");
                    match copy_bidirectional(&mut mux_stream, &mut vless_stream).await {
                        Ok((a, b)) => tracing::debug!("Tunnel stream done: {a}→{b} bytes"),
                        Err(e) => tracing::warn!("Tunnel stream error: {e}"),
                    }
                });
            }
            None => {
                tracing::debug!("Mux stream closed");
                break;
            }
        }
    }

    Ok(())
}
