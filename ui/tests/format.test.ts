import { describe, expect, it } from "vitest";

import {
  editDecimal,
  formatDate,
  formatTime,
  formatGain,
  formatHeld,
  formatMoney,
  formatPercent,
  formatPrice,
  formatQuantity,
  formatUnitCost,
  parseDecimal,
  today,
} from "../src/lib/format";

/** `Intl` separates with no-break spaces, which are hard to read in a test. */
const plain = (text: string) => text.replace(/[\u00a0\u202f]/g, " ");

const LONG = "1234567890123456.123456789012";

describe("parseDecimal", () => {
  it.each([
    ["12", "12"],
    [" 1234.5 ", "1234.5"],
    ["1234,5", "1234.5"],
    ["0,125", "0.125"],
    ["0.125", "0.125"],
    [",5", "0.5"],
    ["-3", "-3"],
    ["1234,567", "1234.567"],
    [LONG, LONG],
    ["200 000", "200000"],
    ["1\u202f234\u202f567,89", "1234567.89"],
    [" -12\u00a0345.6 ", "-12345.6"],
  ])("reads %j as %s in both languages", (text, value) => {
    expect(parseDecimal(text, "en")).toEqual({ ok: true, value });
    expect(parseDecimal(text, "fr")).toEqual({ ok: true, value });
  });

  it("accepts three decimals only with the separator of the language", () => {
    const ambiguous = { ok: false, code: "ambiguous_number" };
    expect(parseDecimal("1,234", "fr")).toEqual({ ok: true, value: "1.234" });
    expect(parseDecimal("1,234", "en")).toEqual(ambiguous);
    expect(parseDecimal("1.234", "en")).toEqual({ ok: true, value: "1.234" });
    expect(parseDecimal("1.234", "fr")).toEqual(ambiguous);
    const value = "1234.567";
    expect(parseDecimal("1 234,567", "fr")).toEqual({ ok: true, value });
    expect(parseDecimal("1 234,567", "en")).toEqual(ambiguous);
  });

  it.each([
    ...["1,234.56", "1.234,56", "1,234,567", "1'234"],
    ...["1 23", "1 2345", "1234 567", "1 234 56", "0 123", "1 234,567 8"],
  ])("refuses other separators, and spaces elsewhere: %j", (text) => {
    for (const language of ["en", "fr"] as const) {
      expect(parseDecimal(text, language)).toEqual({
        ok: false,
        code: "ambiguous_number",
      });
    }
  });

  it.each([
    "",
    " ",
    ".",
    "5.",
    "1  234",
    "1 234.",
    "- 5",
    "abc",
    "1e5",
    "--1",
    "12€",
    "٣",
  ])("refuses what is not a number: %j", (text) => {
    expect(parseDecimal(text, "en")).toEqual({ ok: false, code: "invalid" });
  });

  it("reads back what it offers for editing", () => {
    for (const language of ["en", "fr"] as const) {
      for (const value of ["1.234", "0.5", "12", LONG]) {
        const text = editDecimal(value, language);
        expect(parseDecimal(text, language)).toEqual({ ok: true, value });
      }
    }
  });

  it("reads back what the application displays in French", () => {
    for (const value of ["1234", "200000", "-1234567.891", LONG]) {
      const text = formatQuantity(value, "fr");
      expect(parseDecimal(text, "fr")).toEqual({ ok: true, value });
    }
  });
});

describe("formatting", () => {
  it("keeps every digit", () => {
    expect(formatQuantity(LONG, "en")).toBe(
      "1,234,567,890,123,456.123456789012",
    );
    expect(plain(formatQuantity(LONG, "fr"))).toBe(
      "1 234 567 890 123 456,123456789012",
    );
  });

  it("formats prices", () => {
    expect(formatPrice("1234.5", "EUR", "en")).toBe("€1,234.50");
    expect(formatPrice("0.00001234", "USD", "en")).toBe("$0.00001234");
    expect(plain(formatPrice("1234.5", "EUR", "fr"))).toBe("1 234,50 €");
    expect(plain(formatPrice("1234.5", "USD", "fr"))).toBe("1 234,50 $");
  });

  it("rounds results without passing through a float", () => {
    expect(formatMoney("9007199254740993.125", "EUR", "en")).toBe(
      "€9,007,199,254,740,993.13",
    );
    expect(formatHeld("3.3333333333333333333333333333", "en")).toBe(
      "3.33333333",
    );
    expect(plain(formatUnitCost("0.0000123456", "EUR", "fr"))).toBe(
      "0,00001235 €",
    );
    // Above 1, a cost has at most four decimals.
    const cost = (value: string) => plain(formatUnitCost(value, "EUR", "fr"));
    expect(["84.52432432", "84.5", "1", "0.99999999"].map(cost)).toEqual([
      ...["84,5243 €", "84,50 €", "1,00 €", "0,99999999 €"],
    ]);
  });

  it("gives gains a sign, except when they round to zero", () => {
    expect(formatGain("12.5", "EUR", "en")).toBe("+€12.50");
    expect(plain(formatGain("-1234.567", "USD", "fr"))).toBe("-1 234,57 $");
    expect(formatGain("-0.001", "EUR", "en")).toBe("€0.00");
    expect(formatPercent("-3.456", "en")).toBe("-3.46%");
    expect(plain(formatPercent("12.5", "fr"))).toBe("+12,50 %");
  });

  it("formats dates without shifting the day", () => {
    expect(formatDate("2024-01-02", "en")).toBe("Jan 2, 2024");
    expect(formatDate("2024-01-02", "fr")).toBe("2 janv. 2024");
    expect(formatDate("not a date", "fr")).toBe("not a date");
  });

  it("gives the local day", () => {
    expect(today(new Date(2024, 2, 5, 23, 59))).toBe("2024-03-05");
  });
});

describe("formatTime", () => {
  it("shows the local time, and what it cannot read as it is", () => {
    // Without a time zone, this is a local time.
    const time = new Date("2024-01-31T14:05:00").toISOString();
    expect(formatTime(time, "fr")).toMatch(/^31 janv\. 2024.* 14:05:00$/);
    expect(formatTime(time, "en")).toMatch(/^Jan 31, 2024.* 2:05:00\sPM$/);
    expect(formatTime("?", "en")).toBe("?");
  });
});
