<script lang="ts">
  import { untrack } from "svelte";

  import { api, type Currency, type Proposal } from "../lib/api";
  import { formatPrice, formatQuantity } from "../lib/exact";
  import { editDecimal } from "../lib/format";
  import { language, settings } from "../lib/settings.svelte";
  import {
    dateText,
    entities,
    errorText,
    momentText,
    t,
  } from "../lib/state.svelte";
  import { isAppError } from "../lib/errors";
  import { update } from "../lib/update.svelte";
  import AmountField from "./AmountField.svelte";

  /** Unit price of a transaction, which the source of the asset can propose. */
  interface Props {
    value: string;
    currency: Currency;
    asset: string;
    date: string;
    time: string | null;
    /** Proposes without being asked, if the user allows requests that nobody asked for. */
    automatic: boolean;
  }

  let {
    value = $bindable(),
    currency = $bindable(),
    asset,
    date,
    time,
    automatic,
  }: Props = $props();

  /** So that a date typed digit by digit is one request. */
  const DELAY_MS = 600;

  type Status =
    | { kind: "asking" }
    /** `text` is what the field got: anything else was typed since. */
    | { kind: "proposed"; proposal: Proposal; text: string }
    | { kind: "failed"; error: unknown };
  let status = $state.raw<Status | null>(null);

  const texts = $derived(t().proposal);
  const linked = $derived(asset in entities.links);
  const canAsk = $derived(update.available && linked && date !== "");

  const question = $derived({ asset, date, time, currency });
  /** Number of the last question: only its answer counts. */
  let last = 0;
  function forget() {
    last += 1;
    status = null;
  }

  async function ask({ asset, date, time, currency }: typeof question) {
    forget();
    const number = last;
    status = { kind: "asking" };
    let answer: Status;
    try {
      const proposal = await api.proposePrice(asset, date, time, currency);
      const text = editDecimal(proposal.price, language());
      answer = { kind: "proposed", proposal, text };
    } catch (error) {
      answer = { kind: "failed", error };
    }
    if (number !== last) return;
    status = answer;
    if (answer.kind === "proposed") value = answer.text;
  }

  $effect(() => {
    // What a proposal answers: with another asset, moment or currency, it is wrong.
    const moment = question;
    const timer = untrack(() => {
      if (status?.kind === "proposed" && status.text === value) value = "";
      forget();
      const wanted = automatic && settings.automatic === "on" && canAsk;
      return wanted && value.trim() === ""
        ? setTimeout(() => void ask(moment), DELAY_MS)
        : undefined;
    });
    return () => {
      clearTimeout(timer);
      last += 1;
    };
  });

  function describe({ date, time, precision, ...rest }: Proposal): string {
    const { converted, beforeSplit } = rest;
    const parts = [texts.proposed(texts[precision](momentText(date, time)))];
    if (converted) {
      const original = formatPrice(
        converted.price,
        converted.currency,
        language(),
      );
      const rate = formatQuantity(converted.usdPerEur, language());
      parts.push(texts.converted(original, rate, dateText(converted.rateDate)));
    }
    if (beforeSplit) parts.push(texts.beforeSplit);
    return [...parts, texts.prefer].join(" ");
  }

  const statusText = $derived.by(() => {
    if (!status) return "";
    if (status.kind === "asking") return texts.asking;
    if (status.kind === "proposed") return describe(status.proposal);
    const { error } = status;
    const isMissing = isAppError(error) && error.code === "no_prices";
    return texts.failed(isMissing ? texts.noPrice : errorText(error));
  });
</script>

<div class="price">
  <AmountField
    label={t().fields.unit_price}
    bind:value
    bind:currency
    ontype={forget}
  />
  {#if update.available}
    {#if linked}
      <button
        type="button"
        disabled={!canAsk}
        onclick={() => void ask(question)}
      >
        {texts.ask}
      </button>
    {/if}
    <p class="hint" role="status">{linked ? statusText : texts.unlinked}</p>
  {/if}
</div>
