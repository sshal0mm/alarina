use alloy::consensus::Transaction;
use alloy::network::AnyNetwork;
use alloy::primitives::B256;
use alloy::providers::{Provider, ProviderBuilder};
use clap::{Parser, Subcommand};
use rand::Rng;

use alarina_core::{
    catalog::{build_catalog, LaunchPricingConfig},
    db::AlarinaDb,
    erc8021::parse_erc8021,
};

#[derive(Parser)]
#[command(name = "alarina-cli", about = "Alárìnà voucher seeder & on-chain verifier")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Pre-generate redeemable NullBot voucher codes into SQLite and print CSV for NullBot import
    SeedVouchers {
        #[arg(long, default_value = "./data/alarina.sqlite")]
        db: String,
        #[arg(long, default_value_t = 10)]
        pro_3d: usize,
        #[arg(long, default_value_t = 3)]
        pro_30d: usize,
        #[arg(long, default_value_t = 1)]
        max_30d: usize,
    },
    /// Inspect any Celo tx (AnyNetwork — handles 0x7b/0x7e Celo txs) and decode its ERC-8021 tag
    CheckTx {
        #[arg(long)]
        tx: String,
        #[arg(long, default_value = "https://forno.celo.org")]
        rpc: String,
    },
    /// Zero-key judge verification against a running Alárìnà server (status, 402 quote, 401/402 Self gate, renewals)
    JudgeCheck {
        #[arg(long, default_value = "http://127.0.0.1:4020")]
        base_url: String,
    },
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let _ = dotenvy::dotenv();
    let cli = Cli::parse();

    match cli.command {
        Commands::SeedVouchers {
            db,
            pro_3d,
            pro_30d,
            max_30d,
        } => {
            let store = AlarinaDb::open(&db)?;
            let catalog = build_catalog(&LaunchPricingConfig::from_env());
            println!("offer_id,duration_days,code");
            let mut rng = rand::thread_rng();
            for offer in &catalog {
                if !offer.available {
                    continue;
                }
                let count = match offer.id.as_str() {
                    "nullbot-pro-3d" => pro_3d,
                    "nullbot-pro-30d" => pro_30d,
                    "nullbot-max-30d" => max_30d,
                    _ => 0,
                };
                if count == 0 {
                    continue;
                }
                let mut codes = Vec::with_capacity(count);
                for _ in 0..count {
                    let suffix: u32 = rng.gen();
                    codes.push(format!("{}-{:08X}", offer.code_prefix, suffix));
                }
                let inserted = store.seed_vouchers(&offer.id, &codes)?;
                for c in &codes {
                    println!("{},{},{}", offer.id, offer.duration_days, c);
                }
                eprintln!(
                    "  {}: +{} seeded (total available: {})",
                    offer.id,
                    inserted,
                    store.available_stock(&offer.id, 0)
                );
            }
        }
        Commands::CheckTx { tx, rpc } => {
            let hash: B256 = tx.parse()?;
            let provider = ProviderBuilder::new()
                .network::<AnyNetwork>()
                .connect_http(rpc.parse()?);
            let tx_obj = provider
                .get_transaction_by_hash(hash)
                .await?
                .ok_or_else(|| anyhow::anyhow!("tx not found"))?;
            let input = tx_obj.inner.input();
            let codes = parse_erc8021(input);
            println!("tx:    {:#x}", hash);
            println!("input: {} bytes", input.len());
            println!("erc8021 codes: {:?}", codes);
        }
        Commands::JudgeCheck { base_url } => {
            let base = base_url.trim_end_matches('/');
            let run_curl = |args: &[&str]| -> anyhow::Result<(u16, String)> {
                let out = std::process::Command::new("curl").args(args).output()?;
                let raw = String::from_utf8_lossy(&out.stdout).to_string();
                let mut lines = raw.rsplitn(2, '\n');
                let code_str = lines.next().unwrap_or("0").trim();
                let body = lines.next().unwrap_or("").to_string();
                let code: u16 = code_str.parse().unwrap_or(0);
                Ok((code, body))
            };

            let (s_code, s_body) = run_curl(&["-sS", "-w", "\n%{http_code}", &format!("{base}/api/status")])?;
            anyhow::ensure!(s_code == 200, "GET /api/status returned {s_code}: {s_body}");
            println!("[OK] GET /api/status -> 200 ({s_body})");

            let (c_code, _) = run_curl(&["-sS", "-w", "\n%{http_code}", &format!("{base}/api/catalog")])?;
            anyhow::ensure!(c_code == 200, "GET /api/catalog returned {c_code}");
            println!("[OK] GET /api/catalog -> 200");

            let (q_code, q_body) = run_curl(&[
                "-sS", "-w", "\n%{http_code}", "-X", "POST",
                "-H", "Content-Type: application/json",
                "-d", r#"{"offerId":"nullbot-pro-3d","recipientRef":"@judge_check"}"#,
                &format!("{base}/api/checkout/launch"),
            ])?;
            anyhow::ensure!(q_code == 402, "Unpaid POST /api/checkout/launch returned {q_code}: {q_body}");
            println!("[OK] Unpaid POST /api/checkout/launch -> 402 challenge");

            let (r_code, r_body) = run_curl(&["-sS", "-w", "\n%{http_code}", &format!("{base}/api/renewals")])?;
            anyhow::ensure!(r_code == 200, "GET /api/renewals returned {r_code}: {r_body}");
            println!("[OK] GET /api/renewals -> 200");
        }
    }
    Ok(())
}
