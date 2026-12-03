import { describe, it, expect } from "vitest";
import { decodeErc8021 } from "./erc8021";

describe("decodeErc8021", () => {
  it("decodes the single-code golden vector to ['alarina']", () => {
    expect(decodeErc8021("0x616c6172696e61070080218021802180218021802180218021")).toEqual(["alarina"]);
  });

  it("decodes multi-code suffix appended to calldata", () => {
    const calldata = "0xdeadbeef6c685f746573745f636f64652c616c6172696e61140080218021802180218021802180218021";
    expect(decodeErc8021(calldata)).toEqual(["lh_test_code", "alarina"]);
  });

  it("returns null for untagged calldata", () => {
    expect(decodeErc8021("0xdeadbeef")).toBeNull();
  });
});
