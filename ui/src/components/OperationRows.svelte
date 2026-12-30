<script lang="ts">
  import type { Income, Transaction } from "../lib/api";
  import type { Entry } from "../lib/entry";
  import {
    formatMoney,
    formatPrice,
    formatQuantity,
    isSome,
  } from "../lib/format";
  import { language } from "../lib/settings.svelte";
  import {
    accountName,
    assetName,
    isCost,
    momentText,
    t,
  } from "../lib/state.svelte";
  import RowLabels from "./RowLabels.svelte";

  /** Operations where a table does not fit: two lines each, and a press opens the form. */
  interface Props {
    entries: Entry[];
    /** Whether a title already says their day. */
    ofOneDay?: boolean;
    /** Whether the page already says their asset. */
    ofOneAsset?: boolean;
    onopen: (entry: Entry) => void;
  }

  let {
    entries,
    ofOneDay = false,
    ofOneAsset = false,
    onopen,
  }: Props = $props();

  const moment = (date: string, time: string | null) =>
    ofOneDay ? time : momentText(date, time);

  /** The kind is the name of what has no other one. */
  const names = (asset: string | null, kind: string) =>
    asset === null || ofOneAsset
      ? { name: kind, kindName: null }
      : { name: assetName(asset), kindName: kind };

  function detailsOfTrade(trade: Transaction) {
    const { total, quantity, unitPrice, priceCurrency, fee, feeCurrency } =
      trade;
    const units = formatQuantity(quantity, language());
    const price = formatPrice(unitPrice, priceCurrency, language());
    const paid = formatPrice(fee, feeCurrency, language());
    return {
      ...trade,
      ...names(trade.asset, t().transactions.kinds[trade.kind]),
      moment: moment(trade.date, trade.time),
      amount:
        total == null
          ? t().transactions.noTotal
          : formatMoney(total, priceCurrency, language()),
      how: `${units} × ${price}`,
      fee: isSome(fee) ? t().actions.of(t().fields.fee, paid) : null,
    };
  }

  function detailsOfIncome(income: Income) {
    const { asset, kind, gross, tax, currency } = income;
    const money = (value: string) => formatPrice(value, currency, language());
    const isPaid = isCost(kind);
    return {
      ...income,
      ...names(asset, t().income.kinds[kind]),
      moment: moment(income.date, null),
      amount: money(isPaid ? `-${gross}` : gross),
      how: isPaid ? "" : t().income.withheld(isSome(tax) ? money(tax) : null),
      fee: null,
    };
  }

  const rows = $derived(
    entries.map((entry) => ({
      entry,
      shown: entry.income
        ? detailsOfIncome(entry.income)
        : detailsOfTrade(entry.transaction),
    })),
  );
</script>

<ul class="operations">
  {#each rows as { entry, shown } (shown.id)}
    <li>
      <button
        type="button"
        onclick={() => {
          onopen(entry);
        }}
      >
        <span class="spoken">{t().actions.edit}</span>
        <span class="what">
          <strong><bdi>{shown.name}</bdi></strong>
          <small>
            {#if shown.kindName}{shown.kindName},{/if}
            {#if shown.moment}{shown.moment},{/if}
            <bdi>{accountName(shown.account)}</bdi>
          </small>
        </span>
        <span class="worth">
          <strong>{shown.amount}</strong>
          <small>{shown.how}</small>
        </span>
        <span class="more">
          {#if shown.fee}<small>{shown.fee}</small>{/if}
          {#if shown.note}<small><bdi>{shown.note}</bdi></small>{/if}
          <RowLabels
            kind={entry.income ? "income" : "transaction"}
            id={shown.id}
          />
        </span>
      </button>
    </li>
  {/each}
</ul>
