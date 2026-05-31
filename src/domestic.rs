use tokio::io::copy_bidirectional;

use crate::config::DomesticConfig;
use crate::mux::MuxSession;

pub async fn run(config: DomesticConfig) -> Result<(), crate::error::ZephyrError> {
    let obfuscated_count = config.obfuscated_packet_count.unwrap_or(5);

    let mux = MuxSession::connect(&config.peer, obfuscated_count).await?;

    let listener = tokio::net::TcpListener::bind(&config.listen).await?;
    tracing::info!("Domestic relay listening on {}", config.listen);
    tracing::info!("Connected to foreign peer at {}", config.peer);

    loop {
        let (mut inbound, peer_addr) = listener.accept().await?;
        tracing::debug!("Accepted connection from {peer_addr}");

        let mut stream = match mux.open_stream().await {
            Ok(s) => s,
            Err(e) => {
                tracing::error!("Failed to open mux stream: {e}");
                continue;
            }
        };

        tokio::spawn(async move {
            tracing::debug!("Proxying {peer_addr} through tunnel");
            match copy_bidirectional(&mut inbound, &mut stream).await {
                Ok((a, b)) => tracing::debug!("Connection {peer_addr} done: {a}→{b} bytes"),
                Err(e) => tracing::warn!("Connection {peer_addr} error: {e}"),
            }
        });
    }
}
