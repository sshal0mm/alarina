/**
 * Client-side ERC-8021 Schema-0 attribution suffix decoder.
 * Suffix layout: `<ascii_comma_joined_codes><len:u8><schema:0x00><magic:0x8021 * 8>`
 */
const MAGIC_HEX = "80218021802180218021802180218021";

export function decodeErc8021(inputHex: string): string[] | null {
  if (!inputHex) return null;
  const clean = (inputHex.startsWith("0x") ? inputHex.slice(2) : inputHex).toLowerCase();
  // Minimum: 1 char (2 hex) + len (2) + schema (2) + magic (32) = 38 hex chars
  if (clean.length < 38 || clean.length % 2 !== 0) return null;
  if (!clean.endsWith(MAGIC_HEX)) return null;

  const schemaPos = clean.length - 32 - 2;
  const schema = parseInt(clean.slice(schemaPos, schemaPos + 2), 16);
  if (schema !== 0) return null;

  const lenPos = schemaPos - 2;
  const byteLen = parseInt(clean.slice(lenPos, lenPos + 2), 16);
  if (!Number.isFinite(byteLen) || byteLen <= 0) return null;

  const dataHexLen = byteLen * 2;
  const dataStart = lenPos - dataHexLen;
  if (dataStart < 0) return null;

  const asciiHex = clean.slice(dataStart, lenPos);
  let ascii = "";
  for (let i = 0; i < asciiHex.length; i += 2) {
    const code = parseInt(asciiHex.slice(i, i + 2), 16);
    if (code < 0x20 || code > 0x7e) return null;
    ascii += String.fromCharCode(code);
  }
  const codes = ascii
    .split(",")
    .map((s) => s.trim())
    .filter(Boolean);
  return codes.length ? codes : null;
}
