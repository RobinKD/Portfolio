<script lang="ts">
  import {
    api,
    CURRENCIES,
    type ImportRow,
    MEANINGS,
    type RowStatus,
  } from "../lib/api";
  import { formatPrice, formatQuantity } from "../lib/format";
  import { latest } from "../lib/latest.svelte";
  import { language } from "../lib/settings.svelte";
  import { dateText, t } from "../lib/state.svelte";

  /** Rows of the plan of an import, read by page. */
  interface Props {
    /** Number of the plan. */
    plan: number;
    /** `null` for all of them. */
    status: RowStatus | null;
    total: number;
    onchoose: (row: number, add: boolean) => void;
  }

  let { plan, status, total, onchoose }: Props = $props();

  const SIZE = 50;
  /** Longer texts of the file are cut: they are only there to recognise the row. */
  const MAX_TEXT = 200;

  let chosen = $state(0);
  // Another plan can have fewer rows.
  const last = $derived(Math.max(0, Math.ceil(total / SIZE) - 1));
  const page = $derived(Math.min(chosen, last));
  const start = $derived(page * SIZE);
  const asked = $derived(api.importRows(plan, status, start, SIZE));
  const rows = latest(() => asked);

  const texts = $derived(t().exchange);

  function money(amount: string, currency = ""): string {
    const known = CURRENCIES.find((code) => code === currency);
    return known
      ? formatPrice(amount, known, language())
      : formatQuantity(amount, language());
  }

  /** What is taken off, unless it is zero. */
  function charge(field: "fee" | "tax", amount = "", currency = ""): string {
    return /[1-9]/.test(amount)
      ? `${texts.fields[field]} ${money(amount, currency)}`
      : "";
  }

  function describe({ isRead, texts: row }: ImportRow): string[] {
    if (!isRead) {
      const all = Object.values(row).join(" · ");
      return [all.length > MAX_TEXT ? `${all.slice(0, MAX_TEXT)}…` : all];
    }
    const kind = MEANINGS.find((meaning) => meaning === row.type);
    const { quantity, price, amount, asset, account } = row;
    const split = row.split_from && `${row.split_from} → ${row.split_to ?? ""}`;
    const what = [
      quantity && `${formatQuantity(quantity, language())} ×`,
      asset,
      split,
    ];
    const paid = price ?? amount;
    return [
      kind ? texts.meanings[kind] : "",
      row.date ? dateText(row.date) : "",
      what.filter(Boolean).join(" "),
      paid ? money(paid, row.currency) : "",
      charge("fee", row.fee, row.fee_currency),
      charge("tax", row.tax, row.currency),
      account ?? "",
    ].filter((text) => text !== "");
  }

  function result({ status, refusal }: ImportRow): string {
    if (refusal) {
      const { cause, field } = refusal;
      return texts.causes[cause](field ? texts.fields[field] : "");
    }
    return status === "duplicate" || status === "different"
      ? texts.explanations[status]
      : texts.statuses[status];
  }
</script>

{#if rows.value}
  <table aria-label={texts.rows}>
    <thead>
      <tr>
        <th scope="col">{texts.line}</th>
        <th scope="col">{texts.content}</th>
        <th scope="col">{texts.result}</th>
      </tr>
    </thead>
    <tbody>
      {#each rows.value as row (row.number)}
        <tr>
          <th scope="row">
            {#if row.isOptional}
              <label class="check">
                <input
                  type="checkbox"
                  aria-label={texts.addLine(row.number)}
                  bind:checked={
                    () => row.status === "add",
                    (add) => {
                      onchoose(row.number, add);
                    }
                  }
                />
                {row.number}
              </label>
            {:else}
              {row.number}
            {/if}
          </th>
          <td data-label={texts.content}>{describe(row).join(" · ")}</td>
          <td data-label={texts.result} class={{ muted: row.status !== "add" }}>
            {result(row)}
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
{/if}
{#if last > 0}
  <div class="pages">
    <button
      type="button"
      disabled={page === 0}
      onclick={() => (chosen = page - 1)}
    >
      {t().pages.previous}
    </button>
    <span role="status">
      {t().pages.range(start + 1, Math.min(start + SIZE, total), total)}
    </span>
    <button
      type="button"
      disabled={page === last}
      onclick={() => (chosen = page + 1)}
    >
      {t().pages.next}
    </button>
  </div>
{/if}
