mod config;
mod domestic;
mod error;
mod foreign;
mod mux;
mod popcount;
mod tunnel;

use clap::{Parser, Subcommand};
use tracing_subscriber::EnvFilter;

#[derive(Parser)]
#[command(name = "zephyr-tunnel", about = "Obfuscated port forwarding pipeline with AmneziaWG 2.0 transport")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Run as Domestic relay server
    Domestic {
        /// Path to configuration file
        #[arg(short, long)]
        config: String,
    },
    /// Run as Foreign destination server
    Foreign {
        /// Path to configuration file
        #[arg(short, long)]
        config: String,
    },
    /// Generate an AWG configuration file
    GenAwgConfig {
        /// Path to write the configuration
        #[arg(short, long)]
        output: String,
        /// Role: "domestic" or "foreign"
        #[arg(short, long)]
        role: String,
    },
}

#[tokio::main]
async fn main() -> Result<(), error::ZephyrError> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let cli = Cli::parse();

    match cli.command {
        Commands::Domestic { config } => {
            let cfg = config::ZephyrConfig::load(&config)?;
            match cfg {
                config::ZephyrConfig::Domestic(d) => domestic::run(d).await,
                _ => Err(error::ZephyrError::Config(
                    "Config must be for 'domestic' role".into(),
                )),
            }
        }
        Commands::Foreign { config } => {
            let cfg = config::ZephyrConfig::load(&config)?;
            match cfg {
                config::ZephyrConfig::Foreign(f) => foreign::run(f).await,
                _ => Err(error::ZephyrError::Config(
                    "Config must be for 'foreign' role".into(),
                )),
            }
        }
        Commands::GenAwgConfig { output, role } => {
            let (priv_key, pub_key) = tunnel::generate_keypair()?;

            let (tun_addr, peer_pub_key, peer_endpoint, allowed_ip, listen_port) = match role.as_str()
            {
                "domestic" => {
                    println!("Domestic public key: {pub_key}");
                    println!("Enter the Foreign server's public key:");
                    let mut input = String::new();
                    std::io::stdin().read_line(&mut input).unwrap();
                    let foreign_pub = input.trim().to_string();
                    println!("Enter Foreign server endpoint (ip:port):");
                    let mut input = String::new();
                    std::io::stdin().read_line(&mut input).unwrap();
                    let endpoint = input.trim().to_string();
                    println!("Enter listen port for AWG [51820]:");
                    let mut input = String::new();
                    std::io::stdin().read_line(&mut input).unwrap();
                    let port: u16 = input.trim().parse().unwrap_or(51820);
                    ("10.9.9.1/24", Some(foreign_pub), Some(endpoint), "10.9.9.2/32", port)
                }
                "foreign" => {
                    println!("Foreign public key: {pub_key}");
                    println!("Enter Domestic server's public key:");
                    let mut input = String::new();
                    std::io::stdin().read_line(&mut input).unwrap();
                    let domestic_pub = input.trim().to_string();
                    println!("Enter Domestic server endpoint (ip:port):");
                    let mut input = String::new();
                    std::io::stdin().read_line(&mut input).unwrap();
                    let endpoint = input.trim().to_string();
                    println!("Enter listen port for AWG [51820]:");
                    let mut input = String::new();
                    std::io::stdin().read_line(&mut input).unwrap();
                    let port: u16 = input.trim().parse().unwrap_or(51820);
                    ("10.9.9.2/24", Some(domestic_pub), Some(endpoint), "10.9.9.1/32", port)
                }
                _ => {
                    return Err(error::ZephyrError::Config(
                        "Role must be 'domestic' or 'foreign'".into(),
                    ))
                }
            };

            let config_content = tunnel::generate_awg_config(
                &priv_key,
                listen_port,
                peer_pub_key.as_deref(),
                peer_endpoint.as_deref(),
                allowed_ip,
                tun_addr,
            );

            std::fs::write(&output, &config_content)
                .map_err(|e| error::ZephyrError::Config(format!("Failed to write config: {e}")))?;

            println!("AWG configuration written to {output}");
            println!("Private key: {priv_key}");
            println!("Public key: {pub_key}");
            Ok(())
        }
    }
}
