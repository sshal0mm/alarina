//! AES-256-GCM encryption for MCP buyer session keys stored at rest.
use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use anyhow::{anyhow, Result};
use rand::RngCore;

pub fn encrypt_secret(key_32: &[u8; 32], plaintext: &[u8]) -> Result<Vec<u8>> {
    let cipher = Aes256Gcm::new_from_slice(key_32).map_err(|e| anyhow!("cipher init: {e}"))?;
    let mut nonce_bytes = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut nonce_bytes);
    let ct = cipher
        .encrypt(Nonce::from_slice(&nonce_bytes), plaintext)
        .map_err(|e| anyhow!("encrypt: {e}"))?;
    let mut out = Vec::with_capacity(12 + ct.len());
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ct);
    Ok(out)
}

pub fn decrypt_secret(key_32: &[u8; 32], blob: &[u8]) -> Result<Vec<u8>> {
    if blob.len() < 13 {
        return Err(anyhow!("ciphertext too short"));
    }
    let cipher = Aes256Gcm::new_from_slice(key_32).map_err(|e| anyhow!("cipher init: {e}"))?;
    let (nonce_bytes, ct) = blob.split_at(12);
    cipher
        .decrypt(Nonce::from_slice(nonce_bytes), ct)
        .map_err(|e| anyhow!("decrypt: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_aes256_gcm() {
        let key = [0x42u8; 32];
        let pt = b"0xdeadbeefcafebabe";
        let ct = encrypt_secret(&key, pt).unwrap();
        assert_ne!(&ct[12..], pt);
        assert_eq!(decrypt_secret(&key, &ct).unwrap(), pt);
    }
}
