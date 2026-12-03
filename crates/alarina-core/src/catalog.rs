use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorefrontOffer {
    pub id: String,
    pub merchant: String,
    pub name: String,
    pub duration_days: u32,
    pub description: String,
    /// Standard / Altana price in micro-USD (30% off NullBot retail, no passport required)
    pub standard_price_micro: u64,
    /// Configurable Self-verified launch price in micro-USD (50% off retail, once per human across ALL plans)
    pub launch_price_micro: u64,
    pub available: bool,
    pub code_prefix: String,
    pub highlights: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct LaunchPricingConfig {
    pub campaign_id: String,
    pub pro_3d_micro: u64,
    pub pro_micro: u64,
    pub max_micro: u64,
    pub elite_micro: u64,
    pub prime_micro: u64,
}

impl Default for LaunchPricingConfig {
    fn default() -> Self {
        Self {
            campaign_id: "launch-2026-12".to_string(),
            pro_3d_micro: 500_000,    // $0.50 Self-verified (50% off $1.00 Standard)
            pro_micro: 5_000_000,     // $5.00 Self-verified (50% off $10.00 NullBot retail; Standard $7.00)
            max_micro: 12_500_000,    // $12.50 Self-verified (50% off $25.00 NullBot retail; Standard $17.50)
            elite_micro: 20_000_000,  // $20.00 Self-verified (50% off $40.00 NullBot retail; Standard $28.00)
            prime_micro: 30_000_000,  // $30.00 Self-verified (50% off $60.00 NullBot retail; Standard $42.00)
        }
    }
}

impl LaunchPricingConfig {
    pub fn from_env() -> Self {
        let def = Self::default();
        let read_u64 = |k: &str, fallback: u64| -> u64 {
            std::env::var(k)
                .ok()
                .and_then(|v| v.trim().parse::<u64>().ok())
                .unwrap_or(fallback)
        };
        Self {
            campaign_id: std::env::var("LAUNCH_CAMPAIGN_ID")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(def.campaign_id),
            pro_3d_micro: read_u64("PRICE_LAUNCH_PRO_3D_MICRO", def.pro_3d_micro),
            pro_micro: read_u64("PRICE_LAUNCH_PRO_MICRO", def.pro_micro),
            max_micro: read_u64("PRICE_LAUNCH_MAX_MICRO", def.max_micro),
            elite_micro: read_u64("PRICE_LAUNCH_ELITE_MICRO", def.elite_micro),
            prime_micro: read_u64("PRICE_LAUNCH_PRIME_MICRO", def.prime_micro),
        }
    }
}

pub fn build_catalog(cfg: &LaunchPricingConfig) -> Vec<StorefrontOffer> {
    vec![
        StorefrontOffer {
            id: "nullbot-pro-3d".into(),
            merchant: "NullBot".into(),
            name: "NullBot Pro (3-Day Launch Pass)".into(),
            duration_days: 3,
            description: "3-day redeemable NullBot Pro pass built for fast mainnet onboarding and optional autonomous Permit2 renewals.".into(),
            standard_price_micro: 1_000_000,
            launch_price_micro: cfg.pro_3d_micro,
            available: true,
            code_prefix: "NULL-PRO-3D".into(),
            highlights: vec![
                "Full NullBot Pro access (3 days)".into(),
                "Optional autonomous Permit2 renewal".into(),
                "Instant redeemable gift code".into(),
            ],
        },
        StorefrontOffer {
            id: "nullbot-pro-30d".into(),
            merchant: "NullBot".into(),
            name: "NullBot Pro (30 Days)".into(),
            duration_days: 30,
            description: "30-day redeemable NullBot Pro voucher code. Instant activation on the NullBot dashboard.".into(),
            standard_price_micro: 7_000_000,
            launch_price_micro: cfg.pro_micro,
            available: true,
            code_prefix: "NULL-PRO-30D".into(),
            highlights: vec![
                "Schedule Mints".into(),
                "Higher mirror & tracker caps".into(),
                "Instant redeemable gift code".into(),
            ],
        },
        StorefrontOffer {
            id: "nullbot-max-30d".into(),
            merchant: "NullBot".into(),
            name: "NullBot Max (30 Days)".into(),
            duration_days: 30,
            description: "30-day redeemable NullBot Max voucher code for high-frequency minting and copy-trading.".into(),
            standard_price_micro: 17_500_000,
            launch_price_micro: cfg.max_micro,
            available: true,
            code_prefix: "NULL-MAX-30D".into(),
            highlights: vec![
                "Expanded wallet slots".into(),
                "Private-node fast path".into(),
                "Priority alerts".into(),
            ],
        },
        StorefrontOffer {
            id: "nullbot-elite-30d".into(),
            merchant: "NullBot".into(),
            name: "NullBot Elite (30 Days)".into(),
            duration_days: 30,
            description: "30-day redeemable NullBot Elite voucher code for power users and alpha teams.".into(),
            standard_price_micro: 28_000_000,
            launch_price_micro: cfg.elite_micro,
            available: false,
            code_prefix: "NULL-ELITE-30D".into(),
            highlights: vec![
                "Full marketplace tools".into(),
                "High concurrency caps".into(),
                "Dedicated execution lane".into(),
            ],
        },
        StorefrontOffer {
            id: "nullbot-prime-30d".into(),
            merchant: "NullBot".into(),
            name: "NullBot Prime (30 Days)".into(),
            duration_days: 30,
            description: "30-day redeemable NullBot Prime voucher code — highest monthly tier.".into(),
            standard_price_micro: 42_000_000,
            launch_price_micro: cfg.prime_micro,
            available: false,
            code_prefix: "NULL-PRIME-30D".into(),
            highlights: vec![
                "Maximum wallet & mint limits".into(),
                "Fastest private RPC path".into(),
                "Top-tier support".into(),
            ],
        },
    ]
}

pub fn find_offer(catalog: &[StorefrontOffer], id: &str) -> Option<StorefrontOffer> {
    catalog.iter().find(|o| o.id == id).cloned()
}
