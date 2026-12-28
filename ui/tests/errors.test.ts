import { describe, expect, it } from "vitest";

import { type AppError, describeError, isUnopened } from "../src/lib/errors";
import { en } from "../src/lib/messages/en";
import { fr } from "../src/lib/messages/fr";

const names = { account: () => "Broker", asset: () => "World" };
const english = (error: unknown) => describeError(error, en, "en", names);
const french = (error: unknown) => describeError(error, fr, "fr", names);

describe("describeError", () => {
  it("translates the data of an error", () => {
    const date = "2024-01-02";
    const oversell: AppError = {
      code: "oversell",
      account: "a",
      asset: "b",
      date,
    };
    expect(english(oversell)).toBe(
      "On Jan 2, 2024, more World would be sold than “Broker” holds. Add the purchase or split that is missing, or correct or delete a sale.",
    );
    expect(french(oversell)).toBe(
      "Le 2 janv. 2024, la vente de World dépasserait la quantité détenue dans « Broker ». Ajoutez l’achat ou le fractionnement qui manque, ou corrigez ou supprimez une vente.",
    );
    expect(french({ code: "date_taken", date })).toContain("2 janv. 2024");
    expect(french({ code: "not_positive", field: "quantity" })).toBe(
      "Quantité : saisissez une valeur supérieure à zéro.",
    );
    expect(english({ code: "in_use", entity: "account" })).toContain("account");
    expect(english({ code: "in_use", entity: "asset" })).toContain("asset");
  });

  it("has a text for every simple code", () => {
    for (const code of Object.keys(en.errors.simple)) {
      expect(english({ code })).not.toBe(en.errors.unexpected);
      expect(french({ code })).not.toBe(english({ code }));
    }
  });

  it("does not show what it does not know", () => {
    for (const error of [new Error("/home/x"), "text", null, { code: "new" }]) {
      expect(english(error)).toBe(en.errors.unexpected);
    }
  });
});

describe("isUnopened", () => {
  it("tells a file that cannot be opened from other errors", () => {
    expect(isUnopened({ code: "corrupt" })).toBe(true);
    expect(isUnopened({ code: "newer_schema" })).toBe(true);
    expect(isUnopened({ code: "database" })).toBe(false);
  });
});
