mod mcp;
mod renewals;
mod routes;

use std::sync::Arc;
use alloy::network::EthereumWallet;
use alloy::primitives::Address;
use alloy::signers::local::PrivateKeySigner;
use tracing_subscriber::EnvFilter;

use alarina_core::{
    catalog::{build_catalog, LaunchPricingConfig},
    db::AlarinaDb,
    x402::{usdc_celo, usdc_celo_sepolia, usdt_celo},
};
use alarina_verified_payer::SELF_MAINNET_REGISTRY;
use routes::{build_router, AppState};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let _ = dotenvy::dotenv();
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(4020);
    let public_base_url = std::env::var("PUBLIC_BASE_URL")
        .unwrap_or_else(|_| format!("http://127.0.0.1:{port}"));
    let db_path = std::env::var("DB_PATH").unwrap_or_else(|_| "./data/alarina.sqlite".into());
    let network_name = std::env::var("CELO_NETWORK").unwrap_or_else(|_| "celo".into());
    let is_mainnet = network_name == "celo";
    let chain_id: u64 = if is_mainnet { 42220 } else { 11142220 };
    let rpc_url = std::env::var("CELO_RPC_URL").unwrap_or_else(|_| {
        if is_mainnet {
            "https://forno.celo.org".into()
        } else {
            "https://forno.celo-sepolia.celo-testnet.org".into()
        }
    });

    let settler_signer: Option<PrivateKeySigner> = std::env::var("SETTLER_PRIVATE_KEY")
        .ok()
        .filter(|s| s.trim().len() >= 64)
        .and_then(|s| s.trim().parse().ok());
    let settler_address = settler_signer
        .as_ref()
        .map(|s| s.address())
        .unwrap_or(Address::ZERO);
    let settler_wallet = settler_signer.map(EthereumWallet::from);

    let pay_to: Address = std::env::var("MERCHANT_PAYTO_ADDRESS")
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(settler_address);
    let self_registry: Address = std::env::var("SELF_REGISTRY_ADDRESS")
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or_else(|| SELF_MAINNET_REGISTRY.parse().unwrap());

    let erc8004_agent_id = std::env::var("ERC8004_AGENT_ID")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let app_codes: Vec<String> = std::env::var("ERC8021_APP_CODES")
        .unwrap_or_else(|_| "celo_b4429cac0fa0".into())
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    let pricing = LaunchPricingConfig::from_env();
    let catalog = build_catalog(&pricing);
    let tokens = if is_mainnet {
        vec![usdc_celo(), usdt_celo()]
    } else {
        vec![usdc_celo_sepolia()]
    };

    let encryption_key: [u8; 32] = std::env::var("SESSION_ENCRYPTION_KEY_HEX")
        .ok()
        .and_then(|h| hex::decode(h.trim()).ok())
        .and_then(|b| b.try_into().ok())
        .unwrap_or_else(|| {
            tracing::warn!("SESSION_ENCRYPTION_KEY_HEX not set; generating ephemeral key");
            rand::random()
        });

    let db = AlarinaDb::open(&db_path)?;
    let state = Arc::new(AppState {
        db,
        catalog,
        public_base_url,
        network_name: network_name.clone(),
        chain_id,
        rpc_url,
        erc8004_agent_id,
        pay_to,
        settler_address,
        settler_wallet,
        self_registry,
        tokens,
        app_codes: app_codes.clone(),
        campaign_id: pricing.campaign_id,
        encryption_key,
    });

    let poll_secs: u64 = std::env::var("RENEWAL_POLL_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(30);
    renewals::spawn_background_worker(state.clone(), poll_secs);

    let app = build_router(state);
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
    tracing::info!(
        "Alárìnà Rust server listening on http://0.0.0.0:{port} (network={network_name}, chain={chain_id}, appCodes={app_codes:?})"
    );
    axum::serve(listener, app).await?;
    Ok(())
}
