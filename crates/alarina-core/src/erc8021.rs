//! ERC-8021 Schema-0 attribution suffix encoder & decoder.
//! Matches `@altananetwork/sdk` `attributionTag` / `parseAttribution` byte-for-byte:
//! `<ascii_comma_joined_codes><len:u8><schema:0x00><magic:0x8021 * 8>`

pub const ERC8021_MAGIC: [u8; 16] = [
    0x80, 0x21, 0x80, 0x21, 0x80, 0x21, 0x80, 0x21,
    0x80, 0x21, 0x80, 0x21, 0x80, 0x21, 0x80, 0x21,
];

/// Encodes one or more ERC-8021 attribution codes (schema 0) into suffix bytes.
pub fn encode_erc8021_suffix(codes: &[&str]) -> Vec<u8> {
    let joined = codes
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(",");
    assert!(
        !joined.is_empty() && joined.len() <= 255,
        "ERC-8021 codes joined length must be 1..=255 bytes"
    );
    let mut out = Vec::with_capacity(joined.len() + 18);
    out.extend_from_slice(joined.as_bytes());
    out.push(joined.len() as u8);
    out.push(0x00); // schema 0
    out.extend_from_slice(&ERC8021_MAGIC);
    out
}

/// Appends the ERC-8021 suffix to raw ABI calldata.
pub fn append_erc8021(calldata: &[u8], codes: &[&str]) -> Vec<u8> {
    let suffix = encode_erc8021_suffix(codes);
    let mut out = Vec::with_capacity(calldata.len() + suffix.len());
    out.extend_from_slice(calldata);
    out.extend_from_slice(&suffix);
    out
}

/// Decodes ERC-8021 schema-0 codes from the end of a transaction's input calldata.
pub fn parse_erc8021(calldata: &[u8]) -> Option<Vec<String>> {
    if calldata.len() < 19 {
        return None;
    }
    let magic_start = calldata.len() - 16;
    if calldata[magic_start..] != ERC8021_MAGIC {
        return None;
    }
    let schema = calldata[magic_start - 1];
    if schema != 0x00 {
        return None;
    }
    let len = calldata[magic_start - 2] as usize;
    if len == 0 || magic_start - 2 < len {
        return None;
    }
    let start = magic_start - 2 - len;
    let ascii = std::str::from_utf8(&calldata[start..start + len]).ok()?;
    Some(ascii.split(',').map(|s| s.to_string()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_altana_golden_vectors_byte_for_byte() {
        let raw = include_str!("../../../tests/vectors/permit2-b402.json");
        let v: serde_json::Value = serde_json::from_str(raw).unwrap();

        let single_expected = v["erc8021"]["singleHex"].as_str().unwrap();
        let single_got = format!("0x{}", hex::encode(encode_erc8021_suffix(&["alarina"])));
        assert_eq!(single_got, single_expected);

        let multi_expected = v["erc8021"]["multiHex"].as_str().unwrap();
        let multi_got = format!(
            "0x{}",
            hex::encode(encode_erc8021_suffix(&["lh_code_1", "alarina"]))
        );
        assert_eq!(multi_got, multi_expected);

        let calldata = append_erc8021(&[0xde, 0xad, 0xbe, 0xef], &["lh_code_1", "alarina"]);
        assert_eq!(
            parse_erc8021(&calldata),
            Some(vec!["lh_code_1".to_string(), "alarina".to_string()])
        );
    }
}
