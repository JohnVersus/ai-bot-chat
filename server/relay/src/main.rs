//! abc-relay: blind iroh relay server with QUIC address discovery.

#![forbid(unsafe_code)]

use std::net::SocketAddr;
use std::sync::Arc;

use iroh_relay::server::{QuicConfig, RelayConfig, Server, ServerConfig};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use tracing::{error, info};

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| default.to_string())
}

fn build_quic_tls_config(hostnames: Vec<String>) -> Result<rustls::ServerConfig, String> {
    let cert = rcgen::generate_simple_self_signed(hostnames)
        .map_err(|e| format!("failed to generate self-signed cert for QUIC: {e}"))?;
    let cert_der = CertificateDer::from(cert.cert.der().to_vec());
    let key_der = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(cert.signing_key.serialize_der()));

    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let mut tls = rustls::ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|e| format!("failed to configure TLS 1.3: {e}"))?
        .with_no_client_auth()
        .with_single_cert(vec![cert_der], key_der)
        .map_err(|e| format!("failed to load QUIC cert: {e}"))?;
    tls.alpn_protocols = vec![iroh_relay::quic::ALPN_QUIC_ADDR_DISC.to_vec()];
    Ok(tls)
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let http_addr_str = env_or("ABC_RELAY_HTTP_ADDR", "0.0.0.0:8080");
    let http_addr: SocketAddr = match http_addr_str.parse() {
        Ok(a) => a,
        Err(e) => {
            error!("invalid ABC_RELAY_HTTP_ADDR '{http_addr_str}': {e}");
            std::process::exit(1);
        }
    };

    let enable_quic = env_or("ABC_RELAY_ENABLE_QUIC", "true") != "false";
    let quic_addr_str = env_or("ABC_RELAY_QUIC_ADDR", "0.0.0.0:7842");
    let hostnames: Vec<String> = env_or("ABC_RELAY_HOSTNAMES", "localhost")
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    let mut cfg = ServerConfig::default();
    cfg.relay = Some(RelayConfig::new(http_addr));

    if enable_quic {
        let quic_addr: SocketAddr = match quic_addr_str.parse() {
            Ok(a) => a,
            Err(e) => {
                error!("invalid ABC_RELAY_QUIC_ADDR '{quic_addr_str}': {e}");
                std::process::exit(1);
            }
        };
        match build_quic_tls_config(hostnames) {
            Ok(tls_cfg) => {
                let mut qc = QuicConfig::new(quic_addr);
                qc.server_config = Some(tls_cfg);
                cfg.quic = Some(qc);
            }
            Err(e) => {
                error!("{e}");
                std::process::exit(1);
            }
        }
    }

    let server = match Server::spawn(cfg).await {
        Ok(s) => s,
        Err(e) => {
            error!("failed to start abc-relay: {e}");
            std::process::exit(1);
        }
    };

    info!(
        http_addr = %http_addr,
        quic_enabled = enable_quic,
        quic_addr = %quic_addr_str,
        "abc-relay listening"
    );

    if let Err(e) = tokio::signal::ctrl_c().await {
        error!("signal handler error: {e}");
    }
    info!("shutting down abc-relay");
    if let Err(e) = server.shutdown().await {
        error!("shutdown error: {e}");
    }
}
