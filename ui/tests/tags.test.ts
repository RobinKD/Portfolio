/** Tags and notes in the forms, and the place that renames, joins and deletes tags. */
import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import App from "../src/App.svelte";
import type { Notes, RecordTags, Tag } from "../src/lib/api";
import { settings } from "../src/lib/settings.svelte";
import { entities, reload } from "../src/lib/state.svelte";
import {
  folded,
  isBlank,
  keyOf,
  nameOf,
  sameNamed,
  tagNamed,
} from "../src/lib/tags";
import { openSettings } from "./asset";

const user = userEvent.setup();

const ASSET = { id: "s1", name: "World", symbol: null, kind: "etf" };
const TRADE = {
  ...{ id: "t1", account: "a1", asset: "s1", kind: "buy", note: null },
  ...{ date: "2024-01-02", time: null, quantity: "2", unitPrice: "10" },
  ...{ priceCurrency: "EUR", fee: "0", feeCurrency: "EUR" },
};
const INCOME = {
  ...{ id: "i1", account: "a1", asset: "s1", kind: "dividend", note: null },
  ...{ date: "2024-02-05", gross: "12", tax: "0", currency: "EUR" },
};
const DIVIDEND = {
  ...{ account: "a1", asset: "s1", exDate: "2024-03-05", incomeId: "i9" },
  ...{ quantity: "2", owed: false, adjusted: false, amount: "1", gross: "2" },
  ...{ currency: "EUR", usualTax: null, entered: null },
};

/** What the application holds. */
let tags: Tag[];
let tagged: RecordTags;
let notes: Notes;
let trades: (typeof TRADE)[];
/** What changed it, in order. */
let sent: [string, Record<string, unknown>][];
/** What the next save waits for. */
let waiting: Promise<void> | null;
/** Commands that are refused, with the error. */
let refused: Record<string, unknown>;

const isUsed = (kind: keyof RecordTags, id: string) =>
  Object.values(tagged[kind]).filter((tags) => tags.includes(id)).length;
const rename = (from: string, into?: string) => {
  for (const records of Object.values(tagged))
    for (const [id, own] of Object.entries(records))
      records[id] = own.flatMap((tag) =>
        tag === from ? (into ? [into] : []) : [tag],
      );
  tags = tags.filter(({ id }) => id !== from);
};

const READS: Record<string, () => unknown> = {
  app_info: () => ({ name: "Test build", demo: true }),
  accounts: () => [{ id: "a1", name: "Broker", currency: "EUR" }],
  assets: () => [{ ...ASSET, currency: "EUR" }],
  links: () => ({}),
  transactions: () => trades,
  incomes: () => [INCOME],
  overview: () => new Promise(() => undefined),
  tags: () =>
    tags.map((tag) => ({
      ...tag,
      assets: isUsed("assets", tag.id),
      transactions: isUsed("transactions", tag.id),
      incomes: isUsed("incomes", tag.id),
    })),
  record_tags: () => structuredClone(tagged),
  notes: () => structuredClone(notes),
};
const CHANGES: Record<string, (args: never) => void> = {
  save_transaction: ({ transaction }: { transaction: typeof TRADE }) => {
    trades = [...trades.filter(({ id }) => id !== transaction.id), transaction];
  },
  save_tag: ({ tag }: { tag: Tag }) => {
    tags = [...tags.filter(({ id }) => id !== tag.id), tag];
  },
  set_tags: (args: { kind: "asset"; id: string; tags: string[] }) => {
    tagged[`${args.kind}s`][args.id] = args.tags;
  },
  set_note: (args: { kind: "asset"; id: string; note: string }) => {
    notes[`${args.kind}s`][args.id] = args.note;
  },
  join_tags: ({ from, into }: { from: string; into: string }) => {
    rename(from, into);
  },
  delete_tag: ({ id }: { id: string }) => {
    rename(id);
  },
};

async function open(section: string) {
  mockIPC(async (command, args) => {
    if (command in READS) return READS[command]?.();
    if (!/^(save|set|join|delete|confirm)_/.test(command)) return [];
    sent.push([command, args as Record<string, unknown>]);
    await waiting;
    if (command in refused) throw refused[command];
    CHANGES[command]?.(args as never);
    return null;
  });
  render(App);
  await screen.findByRole("navigation");
  await click(section);
}

const click = (name: string | RegExp) =>
  user.click(screen.getByRole("button", { name }));
const box = () => screen.getByRole("combobox", { name: "Tags (optional)" });
const options = () =>
  screen.queryAllByRole("option", { hidden: false }).flatMap((option) =>
    // Not those of the lists of the form.
    option.closest("[role=listbox]") ? [plain(option.textContent)] : [],
  );
/** Without what isolates the direction of a name. */
const plain = (text: string) => text.replace(/[\u2068\u2069]/g, "").trim();
const chips = () =>
  screen
    .queryAllByRole("button", { name: /^Remove the tag/ })
    .map((button) => plain(button.ariaLabel ?? "").slice(15));
const commands = () => sent.map(([command]) => command);
const closed = () =>
  waitFor(() => {
    expect(screen.queryByRole("dialog")).toBeNull();
  });
const message = async () =>
  plain((await screen.findByRole("alert")).textContent);

beforeEach(() => {
  localStorage.clear();
  Object.assign(settings, {
    ...{ language: "en", automatic: "off", transactions: "list" },
  });
  tags = [
    { id: "g1", name: "Énergie" },
    { id: "g2", name: "Long term" },
    { id: "g3", name: "Risk" },
  ];
  tagged = {
    assets: { s1: ["g2"] },
    transactions: { t1: ["g1", "g3"] },
    incomes: {},
  };
  notes = { accounts: {}, assets: { s1: "Cheap" } };
  trades = [TRADE];
  [sent, refused, waiting] = [[], {}, null];
});

describe("names", () => {
  it("are compared like in the core, and searched without accents", () => {
    entities.tags = [
      { id: "b", name: "Énergie" },
      { id: "c", name: "Risk" },
      { id: "a", name: "e\u0301nergie" },
    ].map((tag) => ({ ...tag, assets: 0, transactions: 0, incomes: 0 }));
    expect(tagNamed("  RISK\u200b ")?.id).toBe("c");
    expect(tagNamed("Rişk")).toBeUndefined();
    expect(sameNamed().map((same) => same.map(({ id }) => id))).toEqual([
      ["a", "b"],
    ]);
    expect(folded("ÉNERGIE")).toBe("energie");
    // As copied from the screen.
    expect(folded("\u2068World\u2069")).toBe("world");
    // Unicode has this letter in lower case only.
    expect(keyOf("J\u030c")).toBe(keyOf("\u01f0"));
    expect(nameOf(" a\t\u200b b\u202e ")).toBe("a b");
    expect(isBlank("\u200d \u200b")).toBe(true);
  });
});

describe("a form", () => {
  it("sends nothing about tags and notes that were not touched", async () => {
    await open("Operations");
    await click(/^Edit: Purchase/);
    expect(chips()).toEqual(["Énergie", "Risk"]);
    await click("Save");
    await closed();
    await click("Assets");
    await openSettings(/^World/);
    await click("Edit: World");
    await click("Save");
    await closed();
    expect(commands()).toEqual(["save_transaction", "save_asset"]);
  });

  it("chooses among the tags with the keyboard, without accents or case", async () => {
    await open("Operations");
    await click("Add");
    await click("A purchase");
    await user.type(box(), "ENER");
    expect(options()).toEqual(["Énergie", "Create “ENER”"]);
    await user.keyboard("{ArrowDown}");
    const active = box().getAttribute("aria-activedescendant") ?? "";
    expect(document.getElementById(active)?.ariaSelected).toBe("true");
    await user.keyboard("{Enter}");
    expect(chips()).toEqual(["Énergie"]);
    expect(box().ariaExpanded).toBe("false");
    await user.keyboard("{ArrowDown}");
    expect(options()).toEqual(["Long term", "Risk"]);
    await user.keyboard("{ArrowUp}{Enter}");
    expect(chips()).toEqual(["Énergie", "Risk"]);
    // The same name, written in another way, is not another tag.
    await user.type(box(), " risk {Enter}");
    expect(chips()).toEqual(["Énergie", "Risk"]);
    expect(sent).toEqual([]);
  });

  it("creates a new tag only once the record is saved", async () => {
    refused = { save_transaction: { code: "not_positive", field: "quantity" } };
    await open("Operations");
    await click("Add");
    await click("A purchase");
    await user.type(screen.getByLabelText("Quantity"), "0");
    await user.type(screen.getByLabelText(/^Unit price/), "5");
    await user.type(box(), "Later{Enter}");
    // Typed without choosing it.
    await user.type(box(), "Fun  money");
    await click("Save");
    await screen.findByRole("alert");
    expect(commands()).toEqual(["save_transaction"]);
    refused = {};
    sent = [];
    await click("Save");
    await closed();
    expect(commands()).toEqual([
      ...["save_transaction", "save_tag", "save_tag", "set_tags"],
    ]);
    const [transaction, later, fun, set] = sent.map(([, args]) => args);
    expect(later).toMatchObject({ tag: { name: "Later" }, isNew: true });
    expect(fun).toMatchObject({ tag: { name: "Fun money" }, isNew: true });
    expect(set).toEqual({
      known: [],
      kind: "transaction",
      id: (transaction as { transaction: { id: string } }).transaction.id,
      tags: [later, fun].map((args) => (args as { tag: Tag }).tag.id),
    });
    expect(screen.getByText(/^Tags: .*Later/)).toBeTruthy();
  });

  it("creates nothing when it is left, after a question", async () => {
    await open("Operations");
    await click(/^Edit: Purchase/);
    await click(/^Remove the tag .*Risk/);
    expect(chips()).toEqual(["Énergie"]);
    expect(document.activeElement?.ariaLabel).toMatch(/Énergie/);
    await click("Cancel");
    await click("Discard");
    await closed();
    await click(/^Edit: Purchase/);
    // Taken away and given back: nothing changed.
    await click(/^Remove the tag .*Risk/);
    await user.type(box(), "risk{Enter}");
    await click("Cancel");
    await closed();
    expect(sent).toEqual([]);
  });

  it("tells what was not saved, and never adds the record twice", async () => {
    refused = { set_tags: { code: "too_many_tags" } };
    await open("Operations");
    await click("Add");
    await click("A purchase");
    await user.type(screen.getByLabelText("Quantity"), "1");
    await user.type(screen.getByLabelText(/^Unit price/), "5");
    await user.type(box(), "Later{Enter}");
    await click("Save");
    expect(await message()).toBe(
      "The transaction is saved, but not its tags. You can save again. There are too many tags: at most 1,000, and 100 on one entry.",
    );
    expect(trades).toHaveLength(2);
    refused = { set_tags: { code: "database" } };
    await click("Save");
    await waitFor(async () => {
      expect(await message()).toBe(
        "The transaction is saved, but not its tags. You can save again.",
      );
    });
    refused = {};
    sent = [];
    await click("Save");
    await closed();
    expect(trades).toHaveLength(2);
    // The tag is there since the first try.
    expect(commands()).toEqual(["save_transaction", "set_tags"]);
    expect(sent[0]?.[1]).toMatchObject({ isNew: false });
  });

  it("saves the tags after a change together with the sales that block it", async () => {
    const sale = { ...TRADE, id: "t2", kind: "sell", date: "2024-01-09" };
    trades = [TRADE, sale];
    READS["blockers"] = () => ({
      own: null,
      sales: [{ sale, held: "2" }],
    });
    const excess = { account: "a1", asset: "s1", date: sale.date };
    refused = {
      save_transaction: { code: "oversell", ...excess },
      set_tags: { code: "too_many_tags" },
    };
    await open("Operations");
    await click(/^Edit: Purchase/);
    await user.type(box(), "Long term{Enter}");
    await click("Save");
    await screen.findByRole("dialog", { name: "Sales to change as well" });
    expect(commands()).toEqual(["save_transaction"]);
    READS["blockers"] = () => ({ own: null, sales: [] });
    const now = performance.now();
    vi.spyOn(performance, "now").mockReturnValue(now + 10_000);
    await click("Save everything");
    expect(await message()).toMatch(/^The transaction is saved, but not its/);
    refused = {};
    await click("Save everything");
    await closed();
    vi.restoreAllMocks();
    expect(commands()).toEqual([
      ...["save_transaction", "save_with_sales", "set_tags", "set_tags"],
    ]);
    expect(tagged.transactions["t1"]).toEqual(["g1", "g3", "g2"]);
  });

  it("sends the tags it started from, and those that are gone since", async () => {
    await open("Operations");
    await click(/^Edit: Purchase/);
    await user.type(box(), "Long term{Enter}");
    // A synchronisation joins one of its tags into another one, and adds one.
    rename("g1", "g4");
    tags.push({ id: "g4", name: "Power" });
    tagged.transactions["t1"]?.push("g5");
    await reload();
    refused = { set_tags: { code: "not_found", entity: "tag" } };
    await click("Save");
    expect(await message()).toBe(
      "The transaction is saved, but not its tags. You can save again. One of the tags you chose was deleted meanwhile: remove it, then type its name if you want to create it again.",
    );
    refused = {};
    await click("Save");
    await closed();
    expect(sent.at(-1)).toEqual([
      "set_tags",
      {
        ...{ kind: "transaction", id: "t1" },
        ...{ known: ["g1", "g3"], tags: ["g1", "g3", "g2"] },
      },
    ]);
  });

  it("cannot be left while it is being saved", async () => {
    let finish: () => void = () => undefined;
    const saved = new Promise<void>((resolve) => (finish = resolve));
    refused = { set_tags: { code: "too_many_tags" } };
    await open("Operations");
    await click(/^Edit: Purchase/);
    await user.type(box(), "Long term{Enter}");
    waiting = saved;
    await click("Save");
    await click("Cancel");
    expect(screen.getAllByRole("dialog")).toHaveLength(1);
    finish();
    expect(await message()).toMatch(/^The transaction is saved, but not its/);
  });

  it("closes only the list with Escape, also from its buttons", async () => {
    await open("Operations");
    await click(/^Edit: Purchase/);
    const opener = screen.getByRole("button", { name: "Choose a tag" });
    for (const button of [
      opener,
      screen.getByRole("button", { name: /^Remove the tag .*Risk/ }),
    ]) {
      await user.click(opener);
      expect(options()).toEqual(["Long term"]);
      button.focus();
      const event = new KeyboardEvent("keydown", {
        ...{ key: "Escape", bubbles: true, cancelable: true },
      });
      button.dispatchEvent(event);
      expect(event.defaultPrevented).toBe(true);
      await waitFor(() => {
        expect(options()).toEqual([]);
      });
    }
    await user.click(opener);
    await user.keyboard("{ArrowDown}{Enter}");
    expect(chips()).toEqual(["Énergie", "Risk", "Long term"]);
    expect(document.activeElement).toBe(box());
  });

  it("refuses a name or a note that is too long before saving anything", async () => {
    await open("Assets");
    await openSettings(/^World/);
    await click("Edit: World");
    const note = screen.getByLabelText<HTMLTextAreaElement>("Note (optional)");
    expect(note.value).toBe("Cheap");
    await user.click(box());
    await user.paste("x".repeat(61));
    await click("Save");
    expect(await message()).toMatch(/at most 60 characters/);
    await user.clear(box());
    await user.clear(note);
    await user.click(note);
    await user.paste("😀".repeat(2_001));
    expect(screen.getByText("2,001 of 2,000 characters")).toBeTruthy();
    expect(note.ariaInvalid ?? note.getAttribute("aria-invalid")).toBe("true");
    await click("Save");
    await screen.findByText("This note is longer than 2,000 characters.");
    expect(sent).toEqual([]);
    await user.clear(note);
    await click("Save");
    await closed();
    expect(sent.at(-1)).toEqual([
      "set_note",
      { kind: "asset", id: "s1", note: "" },
    ]);
  });

  it("saves the note of an account, and asks before losing it", async () => {
    await open("Accounts");
    await click("Edit: Broker");
    await user.type(screen.getByLabelText("Note (optional)"), "Low fees");
    await click("Cancel");
    await click("Keep editing");
    await click("Save");
    await closed();
    expect(sent.at(-1)).toEqual([
      "set_note",
      { kind: "account", id: "a1", note: "Low fees" },
    ]);
    expect(screen.getByText("Low fees")).toBeTruthy();
  });

  it("gives tags to a proposed dividend once it is confirmed", async () => {
    const { default: IncomeForm } =
      await import("../src/components/IncomeForm.svelte");
    await open("Operations");
    const onclose = vi.fn();
    render(IncomeForm, { props: { proposed: DIVIDEND as never, onclose } });
    refused = { set_tags: { code: "too_many_tags" } };
    await user.type(box(), "risk{Enter}");
    await click("Confirm");
    expect(await message()).toMatch(/^The income is saved, but not its tags/);
    refused = {};
    await click("Confirm");
    await waitFor(() => {
      expect(onclose).toHaveBeenCalledWith(true);
    });
    expect(commands()).toEqual([
      ...["confirm_dividends", "set_tags", "save_income", "set_tags"],
    ]);
    expect(tagged.incomes).toEqual({ i9: ["g3"] });
  });
});

describe("the settings", () => {
  const rows = () =>
    within(screen.getByRole("table", { name: "Tags" }))
      .getAllByRole("row")
      .map((row) =>
        [...row.children]
          .slice(0, 2)
          .map((cell) => plain(cell.textContent))
          .join(": "),
      );

  it("rename a tag, unless another one has the name", async () => {
    await open("Settings");
    expect(rows()).toEqual([
      ...["Énergie: 1 transaction", "Long term: 1 asset"],
      "Risk: 1 transaction",
    ]);
    await click(/^Rename: .*Risk/);
    const name = screen.getByLabelText("Name");
    await user.clear(name);
    await user.type(name, "Danger");
    refused = { save_tag: { code: "tag_name_taken" } };
    await click("Save");
    expect(await message()).toBe("Another tag already has this name.");
    refused = {};
    await click("Save");
    await closed();
    expect(sent.at(-1)).toEqual([
      "save_tag",
      { tag: { id: "g3", name: "Danger" }, isNew: false },
    ]);
  });

  it("delete a tag after telling what has it", async () => {
    await open("Settings");
    await click(/^Delete: .*Long term/);
    expect(plain(screen.getByRole("dialog").textContent)).toMatch(
      /Long term. 1 asset\. The tag is removed from them; they stay\./,
    );
    await click("Delete");
    await closed();
    expect(sent).toEqual([["delete_tag", { id: "g2" }]]);
    expect(rows()).toHaveLength(2);
    expect(document.activeElement).not.toBe(document.body);
  });

  it("join two tags, and those with the same name after asking", async () => {
    tags.push({ id: "g0", name: "risk" });
    await open("Settings");
    expect(plain(screen.getByText(/have the name/).textContent)).toMatch(
      /^2 tags have the name risk/,
    );
    expect(sent).toEqual([]);
    await click(/^Join: .*risk/);
    expect(plain(screen.getByRole("dialog").textContent)).toMatch(
      /^Join the tags risk.*gets a single one, risk\. The others are deleted/,
    );
    expect(sent).toEqual([]);
    await click("Join");
    await closed();
    expect(rows()).toHaveLength(3);
    expect(sent).toEqual([["join_tags", { from: "g3", into: "g0" }]]);
    await click(/^Join…: .*Énergie/);
    await user.selectOptions(screen.getByLabelText("Tag to keep"), "g0");
    await click("Join");
    await closed();
    expect(sent.at(-1)).toEqual(["join_tags", { from: "g1", into: "g0" }]);
    expect(rows()).toEqual(["Long term: 1 asset", "risk: 1 transaction"]);
  });

  it("goes on with a join that stopped halfway", async () => {
    tags.push({ id: "g0", name: "risk" }, { id: "g4", name: "RISK" });
    await open("Settings");
    await click(/^Join: .*risk/);
    CHANGES.join_tags = ({ from, into }: { from: string; into: string }) => {
      rename(from, into);
      refused = { join_tags: { code: "not_found", entity: "tag" } };
    };
    await click("Join");
    await message();
    refused = {};
    await click("Join");
    await closed();
    expect(sent.map(([, args]) => args.from)).toEqual(["g3", "g4", "g4"]);
    expect(rows()).toHaveLength(3);
  });

  it("tells what a synchronisation changed while a dialog is open", async () => {
    await open("Settings");
    await click(/^Delete: .*Long term/);
    tagged.assets = { s1: ["g2"], s2: ["g2"] };
    await reload();
    expect(plain(screen.getByRole("dialog").textContent)).toContain("2 assets");
    await click("Cancel");
    // A tag that another device deleted was not joined: it must not look so.
    await click(/^Join…: .*Risk/);
    rename("g3");
    await reload();
    refused = { join_tags: { code: "not_found", entity: "tag" } };
    await click("Join");
    expect(await message()).toBeTruthy();
    expect(screen.queryByRole("dialog")).toBeTruthy();
  });
});
