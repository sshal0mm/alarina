//! Atomic SQLite WAL store implementing the exact S1/S2/S3 reservation state machine:
//! reserve(voucher + launch_claim + nonce) -> simulate -> settling -> confirmed(sold) | failed(release).

use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Mutex;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderRecord {
    pub order_id: String,
    pub tx_hash: Option<String>,
    pub offer_id: String,
    pub tier: String,
    pub status: String,
    pub payer: String,
    pub recipient_ref: String,
    pub amount_micro: String,
    pub token: String,
    pub rail: String,
    pub voucher_code: Option<String>,
    pub self_agent_id: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone)]
pub struct Reservation {
    pub order_id: String,
    pub voucher_id: i64,
    pub voucher_code: String,
    pub nullifier: Option<String>,
    pub campaign_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct McpSessionRow {
    pub session_token: String,
    pub wallet_address: String,
    pub agent_address: String,
    pub encrypted_key_blob: Vec<u8>,
    pub expiry: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenewalScheduleRow {
    pub id: String,
    #[serde(skip_serializing)]
    pub session_token: String,
    pub wallet_address: String,
    pub offer_id: String,
    pub recipient_ref: String,
    pub interval_secs: i64,
    pub next_run_at: i64,
    pub max_renewals: i64,
    pub completed_renewals: i64,
    pub status: String,
    pub last_tx_hash: Option<String>,
    pub last_error: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ReserveError {
    OutOfStock,
    LaunchAlreadyClaimed,
    NonceReplayed,
}

pub struct AlarinaDb {
    conn: Mutex<Connection>,
}

impl AlarinaDb {
    pub fn open(db_path: &str) -> Result<Self> {
        if db_path != ":memory:" {
            if let Some(parent) = Path::new(db_path).parent() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let conn = Connection::open(db_path)?;
        conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;")?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS vouchers (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                offer_id TEXT NOT NULL,
                code TEXT NOT NULL UNIQUE,
                status TEXT NOT NULL DEFAULT 'available',
                reserved_order_id TEXT,
                reserved_until INTEGER,
                sold_tx_hash TEXT UNIQUE
            );
            CREATE INDEX IF NOT EXISTS idx_vouchers_status ON vouchers(offer_id, status);

            CREATE TABLE IF NOT EXISTS launch_claims (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                nullifier TEXT NOT NULL,
                campaign_id TEXT NOT NULL,
                offer_id TEXT NOT NULL,
                agent_id TEXT NOT NULL,
                payer TEXT NOT NULL,
                order_id TEXT NOT NULL UNIQUE,
                status TEXT NOT NULL DEFAULT 'pending',
                claimed_at INTEGER NOT NULL,
                UNIQUE(nullifier, campaign_id)
            );

            CREATE TABLE IF NOT EXISTS used_nonces (
                payer TEXT NOT NULL,
                rail TEXT NOT NULL,
                nonce TEXT NOT NULL,
                order_id TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                PRIMARY KEY (payer, rail, nonce)
            );

            CREATE TABLE IF NOT EXISTS self_replays (
                replay_key TEXT PRIMARY KEY,
                created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS orders (
                order_id TEXT PRIMARY KEY,
                tx_hash TEXT UNIQUE,
                offer_id TEXT NOT NULL,
                tier TEXT NOT NULL,
                status TEXT NOT NULL,
                payer TEXT NOT NULL,
                recipient_ref TEXT NOT NULL,
                amount_micro TEXT NOT NULL,
                token TEXT NOT NULL,
                rail TEXT NOT NULL,
                voucher_code TEXT,
                self_agent_id TEXT,
                created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS mcp_sessions (
                session_token TEXT PRIMARY KEY,
                wallet_address TEXT NOT NULL,
                agent_address TEXT NOT NULL,
                encrypted_key_blob BLOB NOT NULL,
                expiry INTEGER NOT NULL,
                created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS renewal_schedules (
                id TEXT PRIMARY KEY,
                session_token TEXT NOT NULL,
                wallet_address TEXT NOT NULL,
                offer_id TEXT NOT NULL,
                recipient_ref TEXT NOT NULL,
                interval_secs INTEGER NOT NULL,
                next_run_at INTEGER NOT NULL,
                max_renewals INTEGER NOT NULL DEFAULT 3,
                completed_renewals INTEGER NOT NULL DEFAULT 0,
                status TEXT NOT NULL DEFAULT 'active',
                last_tx_hash TEXT,
                last_error TEXT,
                created_at INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_renewals_due ON renewal_schedules(status, next_run_at);
            ",
        )?;
        Ok(())
    }

    pub fn seed_vouchers(&self, offer_id: &str, codes: &[String]) -> Result<usize> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        let mut inserted = 0usize;
        {
            let mut stmt = tx.prepare(
                "INSERT OR IGNORE INTO vouchers (offer_id, code, status) VALUES (?1, ?2, 'available')",
            )?;
            for code in codes {
                inserted += stmt.execute(params![offer_id, code])?;
            }
        }
        tx.commit()?;
        Ok(inserted)
    }

    pub fn available_stock(&self, offer_id: &str, now_sec: i64) -> usize {
        let conn = self.conn.lock().unwrap();
        let cnt: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM vouchers
                 WHERE offer_id = ?1
                   AND (status = 'available' OR (status = 'reserved' AND reserved_until < ?2))",
                params![offer_id, now_sec],
                |r| r.get(0),
            )
            .unwrap_or(0);
        cnt as usize
    }

    /// Persists a Self request replay key; returns `false` if already seen.
    pub fn check_and_record_self_replay(&self, replay_key: &str, now_sec: i64) -> bool {
        let conn = self.conn.lock().unwrap();
        match conn.execute(
            "INSERT INTO self_replays (replay_key, created_at) VALUES (?1, ?2)",
            params![replay_key, now_sec],
        ) {
            Ok(_) => true,
            Err(_) => false,
        }
    }

    /// S1/S2/S3: Atomically reserves 1 voucher, inserts UNIQUE(nullifier, campaign_id) launch claim,
    /// inserts used_nonces, and creates order row in `reserved` state BEFORE any on-chain broadcast.
    #[allow(clippy::too_many_arguments)]
    pub fn reserve_for_checkout(
        &self,
        order_id: &str,
        offer_id: &str,
        tier: &str,
        payer: &str,
        recipient_ref: &str,
        amount_micro: &str,
        token: &str,
        rail: &str,
        nonce_key: &str,
        launch_ctx: Option<(&str, &str, &str)>, // (nullifier, campaign_id, agent_id)
        now_sec: i64,
    ) -> Result<Reservation, ReserveError> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|_| ReserveError::OutOfStock)?;

        // 1. Check & lock nonce replay
        if tx
            .execute(
                "INSERT INTO used_nonces (payer, rail, nonce, order_id, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![payer.to_lowercase(), rail, nonce_key, order_id, now_sec],
            )
            .is_err()
        {
            return Err(ReserveError::NonceReplayed);
        }

        // 2. For launch tier, enforce UNIQUE(nullifier, campaign_id) across ALL plans
        if let Some((nullifier, campaign_id, agent_id)) = launch_ctx {
            if tx
                .execute(
                    "INSERT INTO launch_claims (nullifier, campaign_id, offer_id, agent_id, payer, order_id, status, claimed_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'pending', ?7)",
                    params![nullifier, campaign_id, offer_id, agent_id, payer, order_id, now_sec],
                )
                .is_err()
            {
                return Err(ReserveError::LaunchAlreadyClaimed);
            }
        }

        // 3. Reclaim expired reservations and grab 1 available voucher atomically
        let voucher: Option<(i64, String)> = tx
            .query_row(
                "SELECT id, code FROM vouchers
                 WHERE offer_id = ?1
                   AND (status = 'available' OR (status = 'reserved' AND reserved_until < ?2))
                 ORDER BY id ASC LIMIT 1",
                params![offer_id, now_sec],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .unwrap_or(None);

        let (voucher_id, voucher_code) = match voucher {
            Some(v) => v,
            None => return Err(ReserveError::OutOfStock),
        };

        let reserved_until = now_sec + 180; // 3-min reservation window
        tx.execute(
            "UPDATE vouchers SET status = 'reserved', reserved_order_id = ?1, reserved_until = ?2 WHERE id = ?3",
            params![order_id, reserved_until, voucher_id],
        )
        .map_err(|_| ReserveError::OutOfStock)?;

        let self_agent_id = launch_ctx.map(|(_, _, a)| a);
        tx.execute(
            "INSERT INTO orders (order_id, offer_id, tier, status, payer, recipient_ref, amount_micro, token, rail, self_agent_id, created_at)
             VALUES (?1, ?2, ?3, 'settling', ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                order_id,
                offer_id,
                tier,
                payer,
                recipient_ref,
                amount_micro,
                token,
                rail,
                self_agent_id,
                now_sec
            ],
        )
        .map_err(|_| ReserveError::OutOfStock)?;

        tx.commit().map_err(|_| ReserveError::OutOfStock)?;

        Ok(Reservation {
            order_id: order_id.to_string(),
            voucher_id,
            voucher_code,
            nullifier: launch_ctx.map(|(n, _, _)| n.to_string()),
            campaign_id: launch_ctx.map(|(_, c, _)| c.to_string()),
        })
    }

    pub fn confirm_order(&self, res: &Reservation, tx_hash: &str) -> Result<OrderRecord> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute(
            "UPDATE vouchers SET status = 'sold', sold_tx_hash = ?1, reserved_until = NULL WHERE id = ?2",
            params![tx_hash, res.voucher_id],
        )?;
        tx.execute(
            "UPDATE launch_claims SET status = 'confirmed' WHERE order_id = ?1",
            params![res.order_id],
        )?;
        tx.execute(
            "UPDATE orders SET status = 'confirmed', tx_hash = ?1, voucher_code = ?2 WHERE order_id = ?3",
            params![tx_hash, res.voucher_code, res.order_id],
        )?;
        tx.commit()?;
        drop(conn);
        self.get_order_by_id(&res.order_id)
            .ok_or_else(|| anyhow::anyhow!("order missing after confirm"))
    }

    /// Marks a broadcast-but-unconfirmed order `pending` and extends its voucher lock to 1 hour.
    pub fn mark_order_pending(
        &self,
        res: &Reservation,
        tx_hash: &str,
        now_sec: i64,
    ) -> Result<OrderRecord> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        let extended_until = now_sec + 3600;
        tx.execute(
            "UPDATE vouchers SET reserved_until = ?1 WHERE id = ?2 AND status = 'reserved'",
            params![extended_until, res.voucher_id],
        )?;
        tx.execute(
            "UPDATE orders SET status = 'pending', tx_hash = ?1 WHERE order_id = ?2",
            params![tx_hash, res.order_id],
        )?;
        tx.commit()?;
        drop(conn);
        self.get_order_by_id(&res.order_id)
            .ok_or_else(|| anyhow::anyhow!("order missing after pending mark"))
    }

    pub fn list_pending_orders(&self) -> Vec<(String, String)> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare("SELECT order_id, tx_hash FROM orders WHERE status = 'pending' AND tx_hash IS NOT NULL")
            .unwrap();
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .filter_map(|x| x.ok())
            .collect()
    }

    /// Finalizes or releases a `pending` order once its on-chain receipt resolves.
    pub fn reconcile_pending_order(&self, order_id: &str, tx_hash: &str, succeeded: bool) -> Result<()> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        let voucher: Option<(i64, String)> = tx
            .query_row(
                "SELECT id, code FROM vouchers WHERE reserved_order_id = ?1 LIMIT 1",
                params![order_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;

        if succeeded {
            if let Some((vid, code)) = voucher {
                tx.execute(
                    "UPDATE vouchers SET status = 'sold', sold_tx_hash = ?1, reserved_until = NULL WHERE id = ?2",
                    params![tx_hash, vid],
                )?;
                tx.execute(
                    "UPDATE orders SET status = 'confirmed', tx_hash = ?1, voucher_code = ?2 WHERE order_id = ?3",
                    params![tx_hash, code, order_id],
                )?;
            } else {
                tx.execute(
                    "UPDATE orders SET status = 'confirmed', tx_hash = ?1 WHERE order_id = ?2",
                    params![tx_hash, order_id],
                )?;
            }
            tx.execute(
                "UPDATE launch_claims SET status = 'confirmed' WHERE order_id = ?1",
                params![order_id],
            )?;
        } else {
            if let Some((vid, _)) = voucher {
                tx.execute(
                    "UPDATE vouchers SET status = 'available', reserved_order_id = NULL, reserved_until = NULL WHERE id = ?1 AND status = 'reserved'",
                    params![vid],
                )?;
            }
            tx.execute(
                "DELETE FROM launch_claims WHERE order_id = ?1 AND status = 'pending'",
                params![order_id],
            )?;
            tx.execute(
                "DELETE FROM used_nonces WHERE order_id = ?1",
                params![order_id],
            )?;
            tx.execute(
                "UPDATE orders SET status = 'failed' WHERE order_id = ?1",
                params![order_id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Releases voucher, pending launch claim, and unused nonce when simulation/broadcast fails cleanly.
    pub fn release_reservation(&self, res: &Reservation) {
        let mut conn = self.conn.lock().unwrap();
        if let Ok(tx) = conn.transaction() {
            let _ = tx.execute(
                "UPDATE vouchers SET status = 'available', reserved_order_id = NULL, reserved_until = NULL
                 WHERE id = ?1 AND status = 'reserved'",
                params![res.voucher_id],
            );
            let _ = tx.execute(
                "DELETE FROM launch_claims WHERE order_id = ?1 AND status = 'pending'",
                params![res.order_id],
            );
            let _ = tx.execute(
                "DELETE FROM used_nonces WHERE order_id = ?1",
                params![res.order_id],
            );
            let _ = tx.execute(
                "UPDATE orders SET status = 'failed' WHERE order_id = ?1",
                params![res.order_id],
            );
            let _ = tx.commit();
        };
    }

    pub fn get_order_by_id(&self, order_id: &str) -> Option<OrderRecord> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT order_id, tx_hash, offer_id, tier, status, payer, recipient_ref, amount_micro, token, rail, voucher_code, self_agent_id, created_at
             FROM orders WHERE order_id = ?1",
            params![order_id],
            |r| {
                Ok(OrderRecord {
                    order_id: r.get(0)?,
                    tx_hash: r.get(1)?,
                    offer_id: r.get(2)?,
                    tier: r.get(3)?,
                    status: r.get(4)?,
                    payer: r.get(5)?,
                    recipient_ref: r.get(6)?,
                    amount_micro: r.get(7)?,
                    token: r.get(8)?,
                    rail: r.get(9)?,
                    voucher_code: r.get(10)?,
                    self_agent_id: r.get(11)?,
                    created_at: r.get(12)?,
                })
            },
        )
        .optional()
        .unwrap_or(None)
    }

    pub fn get_order_by_tx_redacted(&self, tx_hash: &str) -> Option<OrderRecord> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT order_id, tx_hash, offer_id, tier, status, payer, recipient_ref, amount_micro, token, rail, self_agent_id, created_at
             FROM orders WHERE tx_hash = ?1",
            params![tx_hash],
            |r| {
                Ok(OrderRecord {
                    order_id: r.get(0)?,
                    tx_hash: r.get(1)?,
                    offer_id: r.get(2)?,
                    tier: r.get(3)?,
                    status: r.get(4)?,
                    payer: r.get(5)?,
                    recipient_ref: r.get(6)?,
                    amount_micro: r.get(7)?,
                    token: r.get(8)?,
                    rail: r.get(9)?,
                    voucher_code: None,
                    self_agent_id: r.get(10)?,
                    created_at: r.get(11)?,
                })
            },
        )
        .optional()
        .unwrap_or(None)
    }

    pub fn list_public_orders(&self, limit: i64) -> Vec<OrderRecord> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT order_id, tx_hash, offer_id, tier, status, payer, recipient_ref, amount_micro, token, rail, self_agent_id, created_at
                 FROM orders WHERE status = 'confirmed' ORDER BY created_at DESC LIMIT ?1",
            )
            .unwrap();
        stmt.query_map(params![limit], |r| {
            Ok(OrderRecord {
                order_id: r.get(0)?,
                tx_hash: r.get(1)?,
                offer_id: r.get(2)?,
                tier: r.get(3)?,
                status: r.get(4)?,
                payer: r.get(5)?,
                recipient_ref: r.get(6)?,
                amount_micro: r.get(7)?,
                token: r.get(8)?,
                rail: r.get(9)?,
                voucher_code: None, // Never leak bearer voucher codes in public ledger
                self_agent_id: r.get(10)?,
                created_at: r.get(11)?,
            })
        })
        .unwrap()
        .filter_map(|x| x.ok())
        .collect()
    }

    pub fn save_mcp_session(&self, row: &McpSessionRow, now_sec: i64) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO mcp_sessions (session_token, wallet_address, agent_address, encrypted_key_blob, expiry, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                row.session_token,
                row.wallet_address,
                row.agent_address,
                row.encrypted_key_blob,
                row.expiry,
                now_sec
            ],
        )?;
        Ok(())
    }

    pub fn get_mcp_session(&self, session_token: &str) -> Option<McpSessionRow> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT session_token, wallet_address, agent_address, encrypted_key_blob, expiry
             FROM mcp_sessions WHERE session_token = ?1",
            params![session_token],
            |r| {
                Ok(McpSessionRow {
                    session_token: r.get(0)?,
                    wallet_address: r.get(1)?,
                    agent_address: r.get(2)?,
                    encrypted_key_blob: r.get(3)?,
                    expiry: r.get(4)?,
                })
            },
        )
        .optional()
        .unwrap_or(None)
    }

    pub fn create_renewal_schedule(&self, row: &RenewalScheduleRow) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO renewal_schedules
             (id, session_token, wallet_address, offer_id, recipient_ref, interval_secs, next_run_at, max_renewals, completed_renewals, status, last_tx_hash, last_error, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                row.id,
                row.session_token,
                row.wallet_address,
                row.offer_id,
                row.recipient_ref,
                row.interval_secs,
                row.next_run_at,
                row.max_renewals,
                row.completed_renewals,
                row.status,
                row.last_tx_hash,
                row.last_error,
                row.created_at,
            ],
        )?;
        Ok(())
    }

    pub fn list_public_renewals(&self, limit: i64) -> Vec<RenewalScheduleRow> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT id, wallet_address, offer_id, recipient_ref, interval_secs, next_run_at, max_renewals, completed_renewals, status, last_tx_hash, last_error, created_at
                 FROM renewal_schedules ORDER BY created_at DESC LIMIT ?1",
            )
            .unwrap();
        stmt.query_map(params![limit], |r| {
            Ok(RenewalScheduleRow {
                id: r.get(0)?,
                session_token: String::new(),
                wallet_address: r.get(1)?,
                offer_id: r.get(2)?,
                recipient_ref: r.get(3)?,
                interval_secs: r.get(4)?,
                next_run_at: r.get(5)?,
                max_renewals: r.get(6)?,
                completed_renewals: r.get(7)?,
                status: r.get(8)?,
                last_tx_hash: r.get(9)?,
                last_error: r.get(10)?,
                created_at: r.get(11)?,
            })
        })
        .unwrap()
        .filter_map(|x| x.ok())
        .collect()
    }

    pub fn list_due_renewals(&self, now_sec: i64) -> Vec<RenewalScheduleRow> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT id, session_token, wallet_address, offer_id, recipient_ref, interval_secs, next_run_at, max_renewals, completed_renewals, status, last_tx_hash, last_error, created_at
                 FROM renewal_schedules
                 WHERE status = 'active' AND next_run_at <= ?1 AND completed_renewals < max_renewals
                 ORDER BY next_run_at ASC",
            )
            .unwrap();
        stmt.query_map(params![now_sec], |r| {
            Ok(RenewalScheduleRow {
                id: r.get(0)?,
                session_token: r.get(1)?,
                wallet_address: r.get(2)?,
                offer_id: r.get(3)?,
                recipient_ref: r.get(4)?,
                interval_secs: r.get(5)?,
                next_run_at: r.get(6)?,
                max_renewals: r.get(7)?,
                completed_renewals: r.get(8)?,
                status: r.get(9)?,
                last_tx_hash: r.get(10)?,
                last_error: r.get(11)?,
                created_at: r.get(12)?,
            })
        })
        .unwrap()
        .filter_map(|x| x.ok())
        .collect()
    }

    pub fn record_renewal_success(&self, id: &str, tx_hash: &str, next_run_at: i64) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE renewal_schedules
             SET completed_renewals = completed_renewals + 1,
                 last_tx_hash = ?1,
                 last_error = NULL,
                 next_run_at = ?2,
                 status = CASE WHEN completed_renewals + 1 >= max_renewals THEN 'completed' ELSE 'active' END
             WHERE id = ?3",
            params![tx_hash, next_run_at, id],
        )?;
        Ok(())
    }

    pub fn record_renewal_pending(&self, id: &str, tx_hash: &str, next_run_at: i64) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE renewal_schedules SET last_tx_hash = ?1, next_run_at = ?2, last_error = 'pending confirmation' WHERE id = ?3",
            params![tx_hash, next_run_at, id],
        )?;
        Ok(())
    }

    pub fn record_renewal_halt(&self, id: &str, status: &str, err: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE renewal_schedules SET status = ?1, last_error = ?2 WHERE id = ?3",
            params![status, err, id],
        )?;
        Ok(())
    }

    pub fn cancel_renewal_schedule(&self, id: &str) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let rows = conn.execute(
            "UPDATE renewal_schedules SET status = 'cancelled' WHERE id = ?1 AND status = 'active'",
            params![id],
        )?;
        Ok(rows > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_reserve_prevents_double_sale_and_enforces_single_launch_across_all_plans() {
        let db = AlarinaDb::open(":memory:").unwrap();
        db.seed_vouchers("nullbot-pro-30d", &["NULL-PRO-30D-AAA1".into()]).unwrap();
        db.seed_vouchers("nullbot-max-30d", &["NULL-MAX-30D-BBB2".into()]).unwrap();
        let now = 1_750_000_000i64;

        // First buyer reserves the ONLY Pro code
        let r1 = db
            .reserve_for_checkout(
                "ord-1",
                "nullbot-pro-30d",
                "launch",
                "0x1111",
                "123456",
                "6000000",
                "0xusdc",
                "permit2-witness",
                "100",
                Some(("nullifier-A", "launch-2026-12", "42")),
                now,
            )
            .unwrap();
        assert_eq!(db.available_stock("nullbot-pro-30d", now), 0);

        // Second buyer trying to buy the last Pro code while ord-1 is settling -> OUT OF STOCK!
        let r2 = db.reserve_for_checkout(
            "ord-2",
            "nullbot-pro-30d",
            "standard",
            "0x2222",
            "654321",
            "10000000",
            "0xusdc",
            "permit2-witness",
            "200",
            None,
            now,
        );
        assert_eq!(r2.unwrap_err(), ReserveError::OutOfStock);

        // Same human (nullifier-A) trying to grab a 2nd launch discount on a DIFFERENT plan (Max) -> BLOCKED!
        let r3 = db.reserve_for_checkout(
            "ord-3",
            "nullbot-max-30d",
            "launch",
            "0x1111",
            "123456",
            "15000000",
            "0xusdc",
            "permit2-witness",
            "300",
            Some(("nullifier-A", "launch-2026-12", "43")),
            now,
        );
        assert_eq!(r3.unwrap_err(), ReserveError::LaunchAlreadyClaimed);
        // Max stock stays intact!
        assert_eq!(db.available_stock("nullbot-max-30d", now), 1);

        // If ord-1 fails settlement, releasing restores both stock and launch eligibility
        db.release_reservation(&r1);
        assert_eq!(db.available_stock("nullbot-pro-30d", now), 1);
    }

    #[test]
    fn pending_order_reconciles_to_confirmed_with_code() {
        let db = AlarinaDb::open(":memory:").unwrap();
        db.seed_vouchers("nullbot-pro-3d", &["NULL-PRO-3D-1111".into()]).unwrap();
        let now = 1_750_000_000i64;

        let res = db
            .reserve_for_checkout(
                "ord-pend-1",
                "nullbot-pro-3d",
                "launch",
                "0x1111",
                "@tunde",
                "1000000",
                "0xusdc",
                "eip3009",
                "nonce-1",
                Some(("null-1", "launch-2026-12", "7")),
                now,
            )
            .unwrap();

        let pending = db.mark_order_pending(&res, "0xabc123", now).unwrap();
        assert_eq!(pending.status, "pending");
        assert_eq!(pending.voucher_code, None);
        assert_eq!(db.list_pending_orders(), vec![("ord-pend-1".into(), "0xabc123".into())]);

        db.reconcile_pending_order("ord-pend-1", "0xabc123", true).unwrap();
        let confirmed = db.get_order_by_id("ord-pend-1").unwrap();
        assert_eq!(confirmed.status, "confirmed");
        assert_eq!(confirmed.voucher_code.as_deref(), Some("NULL-PRO-3D-1111"));
        assert!(db.list_pending_orders().is_empty());
    }

    #[test]
    fn renewal_schedule_lifecycle_tracks_due_success_and_halt() {
        let db = AlarinaDb::open(":memory:").unwrap();
        let now = 1_750_000_000i64;
        let row = RenewalScheduleRow {
            id: "ren-1".into(),
            session_token: "alr_secret".into(),
            wallet_address: "0x1111".into(),
            offer_id: "nullbot-pro-3d".into(),
            recipient_ref: "@tunde".into(),
            interval_secs: 60,
            next_run_at: now - 5,
            max_renewals: 2,
            completed_renewals: 0,
            status: "active".into(),
            last_tx_hash: None,
            last_error: None,
            created_at: now - 10,
        };
        db.create_renewal_schedule(&row).unwrap();
        assert_eq!(db.list_due_renewals(now).len(), 1);
        assert_eq!(db.list_public_renewals(10)[0].session_token, "");

        db.record_renewal_success("ren-1", "0xdeadbeef", now + 60).unwrap();
        assert_eq!(db.list_due_renewals(now).len(), 0);
        db.record_renewal_halt("ren-1", "cap_reached", "Permit2 allowance exhausted").unwrap();
        let list = db.list_public_renewals(10);
        assert_eq!(list[0].status, "cap_reached");
        assert_eq!(list[0].completed_renewals, 1);
    }
}
