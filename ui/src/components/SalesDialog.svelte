<script lang="ts">
  import {
    api,
    type BlockedSale,
    type Change,
    type NewQuantity,
  } from "../lib/api";
  import { blockedTexts, excessOf } from "../lib/blocked";
  import { FormError, isAppError } from "../lib/errors";
  import { formatPrice, formatQuantity } from "../lib/exact";
  import { editDecimal, isSome, parseDecimal } from "../lib/format";
  import { language } from "../lib/settings.svelte";
  import {
    accountName,
    assetName,
    errorText,
    momentText,
    readDecimal,
    t,
  } from "../lib/state.svelte";
  import FormDialog from "./FormDialog.svelte";
  import Pages from "./Pages.svelte";

  /** Shows the sales or buy backs that block a change, with quantities that do not, and saves everything. */
  interface Props {
    change: Change;
    /** What blocks it, without any new quantity. */
    sales: BlockedSale[];
    /** Called once everything is saved. If it fails, trying again only calls this again. */
    onsaved: () => Promise<void>;
    /** Whether everything was saved: then the form behind it has nothing left to do. */
    onclose: (saved: boolean) => void;
  }

  let { change, sales, onsaved, onclose }: Props = $props();

  interface Row {
    sale: BlockedSale["sale"];
    quantity: string;
    /** Why the quantity cannot be read. */
    error: unknown;
    /** What is held, if the quantity is still above. */
    held: string | null;
  }

  const id = $props.id();
  const rowsOf = (sales: BlockedSale[]): Row[] =>
    sales.map(({ sale, held }) => {
      const quantity = editDecimal(held, language());
      return { sale, quantity, error: null, held: null };
    });

  // The dialog is created anew for each change.
  // svelte-ignore state_referenced_locally
  let shown = $state.raw(sales);
  // svelte-ignore state_referenced_locally
  let rows = $state(rowsOf(sales));
  /** Whether the portfolio changed since the first proposal. */
  let renewed = $state(false);
  let saved = false;
  let lastCheck = 0;
  /** Time to notice a proposal, longer than between the two presses of a double click. */
  const NOTICED_MS = 700;
  let shownAt = performance.now();

  function isDeleted({ quantity }: Row): boolean {
    const read = parseDecimal(quantity, language());
    return read.ok && !isSome(read.value);
  }

  /** Reads all quantities, or throws the first error. */
  function read(): NewQuantity[] {
    for (const row of rows) {
      row.error = null;
      try {
        readDecimal(row.quantity, "quantity");
      } catch (error) {
        row.error = error;
      }
    }
    const wrong = rows.find((row) => row.error !== null);
    if (wrong) throw wrong.error;
    return rows.map(({ sale, quantity }) => {
      return { id: sale.id, quantity: readDecimal(quantity, "quantity") };
    });
  }

  /** Tells which quantities are still too large, or throws. */
  async function check(quantities: NewQuantity[]) {
    const turn = (lastCheck += 1);
    const { own, sales } = await api.blockers(change, quantities);
    if (turn !== lastCheck) return;
    const held = new Map(sales.map(({ sale, held }) => [sale.id, held]));
    const known = new Set(rows.map(({ sale }) => sale.id));
    // Something else than these quantities blocks the change by now.
    if (own !== null || sales.some(({ sale }) => !known.has(sale.id)))
      throw new FormError("outdated");
    for (const row of rows) row.held = held.get(row.sale.id) ?? null;
    const [first] = sales;
    if (first) throw excessOf(first.sale);
  }

  /** While typing goes on elsewhere: saving checks again, and says what fails. */
  async function onchange() {
    try {
      await check(read());
    } catch {
      // Shown with its sale.
    }
  }

  /** Replaces the proposal by one for what the portfolio is now. */
  async function renew() {
    lastCheck += 1;
    const { own, sales } = await api.blockers(change, []);
    // Only the form behind this dialog can correct it.
    if (own !== null && change.kind === "save")
      throw excessOf(change.transaction);
    shown = sales;
    rows = rowsOf(sales);
    renewed = true;
    shownAt = performance.now();
  }

  /** One kind, except for a split of an asset held in an account and sold short in another. */
  const texts = $derived([
    ...new Set(rows.map(({ sale }) => blockedTexts(sale.kind))),
  ]);
  const [firstTexts] = $derived(texts);

  /** It can be above the visible part of a long list. */
  function reveal(message: HTMLElement) {
    message.scrollIntoView({ block: "nearest" });
  }

  async function submit() {
    if (!saved) {
      // The button can be where the one that led here was, and this press meant for that one.
      if (performance.now() - shownAt < NOTICED_MS) return;
      renewed = false;
      const quantities = read();
      try {
        await check(quantities);
        await api.saveWithSales(change, shown, quantities);
      } catch (error) {
        if (!isAppError(error) || error.code !== "outdated") throw error;
        await renew();
        return;
      }
      saved = true;
    }
    await onsaved();
  }
</script>

<FormDialog
  title={(firstTexts ?? t().blocked).title}
  submitLabel={t().blocked.save}
  cancelLabel={t().actions.back}
  committed
  {submit}
  onclose={() => {
    onclose(saved);
  }}
>
  {#each texts as { title, text, correctText } (title)}
    <p>{change.kind === "correct" ? correctText : text}</p>
  {/each}
  {#if renewed}
    <p class="error" role="alert" {@attach reveal}>
      {rows.length > 0 ? t().blocked.renewed : t().blocked.unblocked}
    </p>
  {/if}
  <Pages items={rows}>
    {#snippet children(page: Row[])}
      <ul class="blocked">
        {#each page as row (row.sale.id)}
          {const { sale } = $derived(row)}
          {const name = $derived(`${id}-${sale.id}`)}
          <li>
            <p id="{name}-sale">
              <strong>{momentText(sale.date, sale.time)}</strong>
              <span>{assetName(sale.asset)}, {accountName(sale.account)}</span>
              <span>
                {blockedTexts(sale.kind).sale(
                  formatQuantity(sale.quantity, language()),
                  formatPrice(sale.unitPrice, sale.priceCurrency, language()),
                )}
              </span>
            </p>
            <label>
              {t().blocked.quantity}
              <input
                bind:value={row.quantity}
                {onchange}
                inputmode="decimal"
                autocomplete="off"
                aria-describedby="{name}-sale {name}-outcome"
                aria-invalid={row.error !== null || row.held !== null}
              />
            </label>
            <p id="{name}-outcome" class="hint" role="status">
              {#if row.error !== null}
                {errorText(row.error)}
              {:else if row.held !== null}
                {blockedTexts(sale.kind).tooMuch(
                  formatQuantity(row.held, language()),
                )}
              {:else if isDeleted(row)}
                {blockedTexts(sale.kind).deleted}
              {/if}
            </p>
          </li>
        {/each}
      </ul>
    {/snippet}
  </Pages>
  {#if rows.length > 0}<p class="hint">{t().blocked.hint}</p>{/if}
</FormDialog>
