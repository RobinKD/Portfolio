<script lang="ts">
  import { tick } from "svelte";

  import { api, type ProposedDividend } from "../lib/api";
  import { formatHeld, formatMoney, formatPrice } from "../lib/exact";
  import { language } from "../lib/settings.svelte";
  import {
    accountName,
    assetName,
    dateText,
    errorText,
    reload,
    t,
  } from "../lib/state.svelte";
  import FormDialog from "./FormDialog.svelte";
  import IncomeForm from "./IncomeForm.svelte";
  import Pages from "./Pages.svelte";

  interface Props {
    dividends: ProposedDividend[];
    onsaved: () => void;
    onclose: () => void;
  }

  /** In a dialog, whose questions open above it rather than inside its form. */
  let { dividends, onsaved, onclose }: Props = $props();

  /** Years of dividends can be found at once. */
  const SHOWN = 3;

  const texts = $derived(t().reportedDividend);
  let error = $state.raw<unknown>(null);
  /** A second click would answer again. */
  let busy = $state(false);
  let confirming = $state.raw<ProposedDividend | null>(null);
  /** The dividends of the dialog, which an update that ends must not change. */
  let all = $state.raw<{
    answer: "confirm" | "ignore";
    chosen: ProposedDividend[];
    left: number;
  } | null>(null);
  /** Gone if the dialog was closed before the answer was saved. */
  let box = $state<HTMLElement | null>(null);

  // The last to pay first: it is the one to compare with a recent statement.
  const newestFirst = $derived(dividends.toReversed());
  /** The others would probably count twice. */
  const sure = $derived(newestFirst.filter(({ entered }) => entered === null));

  const describe = ({ asset, account, exDate }: ProposedDividend) =>
    texts.found(assetName(asset), accountName(account), dateText(exDate));
  const hasOwed = (some: ProposedDividend[]) => some.some(({ owed }) => owed);

  function amounts(dividend: ProposedDividend): string {
    const { gross, quantity, amount, currency, adjusted } = dividend;
    const text = texts.amounts(
      formatMoney(gross, currency, language()),
      formatHeld(quantity, language()),
      formatPrice(amount, currency, language()),
    );
    return adjusted ? t().withUnit(text, texts.adjusted) : text;
  }

  /** The button that was used goes away with its row: the keyboard stays in the list. */
  async function answered() {
    // After a dialog gave the focus back, and before the old results are hidden.
    await tick();
    box?.focus({ preventScroll: true });
    onsaved();
  }

  async function ignore(dividend: ProposedDividend) {
    busy = true;
    error = null;
    try {
      await api.ignoreDividends([dividend]);
      await answered();
    } catch (cause) {
      error = cause;
    } finally {
      busy = false;
    }
  }

  async function answerAll() {
    if (!all) return;
    const { answer, chosen } = all;
    await (answer === "ignore"
      ? api.ignoreDividends(chosen)
      : api.confirmDividends(
          chosen.map(({ account, asset, exDate, owed, gross, currency }) => ({
            account,
            asset,
            exDate,
            owed,
            date: exDate,
            gross,
            tax: "0",
            currency,
            note: null,
          })),
        ));
    await reload();
    all = null;
    await answered();
  }
</script>

<FormDialog
  title={texts.title}
  cancelLabel={t().actions.close}
  submitLabel={null}
  informative
  submit={() => undefined}
  {onclose}
>
  <div class="missing" tabindex="-1" bind:this={box}>
    <p class="hint">{texts.hint}</p>
    {#if error !== null}<p class="error" role="alert">
        {errorText(error)}
      </p>{/if}
    <Pages items={newestFirst} size={SHOWN}>
      {#snippet children(shown: ProposedDividend[])}
        <ul>
          {#each shown as dividend (`${dividend.account} ${dividend.asset} ${dividend.exDate}`)}
            <li>
              <span>
                {describe(dividend)}
                <small>{amounts(dividend)}</small>
                {#if dividend.owed}<small>{texts.owed}</small>{/if}
                {#if dividend.entered !== null}
                  <small>{texts.entered(dateText(dividend.entered))}</small>
                {/if}
              </span>
              <span>
                <button
                  type="button"
                  aria-label={t().actions.of(texts.confirm, describe(dividend))}
                  disabled={busy}
                  onclick={() => (confirming = dividend)}
                >
                  {texts.confirm}
                </button>
                <button
                  type="button"
                  aria-label={t().actions.of(texts.ignore, describe(dividend))}
                  disabled={busy}
                  onclick={() => ignore(dividend)}
                >
                  {texts.ignore}
                </button>
              </span>
            </li>
          {/each}
        </ul>
      {/snippet}
    </Pages>
    {#if dividends.length > 1}
      <div class="actions">
        {#if sure.length > 0}
          <button
            type="button"
            onclick={() =>
              (all = {
                answer: "confirm",
                chosen: sure,
                left: dividends.length - sure.length,
              })}
          >
            {texts.all(sure.length)}
          </button>
        {/if}
        <button
          type="button"
          onclick={() =>
            (all = { answer: "ignore", chosen: dividends, left: 0 })}
        >
          {texts.ignoreAll(dividends.length)}
        </button>
      </div>
    {/if}
  </div>
</FormDialog>

{#if confirming}
  <IncomeForm
    proposed={confirming}
    onclose={(saved: boolean) => {
      confirming = null;
      if (saved) void answered();
    }}
  />
{/if}
{#if all}
  {const isConfirming = $derived(all.answer === "confirm")}
  <FormDialog
    title={isConfirming ? texts.allTitle : texts.ignoreAllTitle}
    submitLabel={isConfirming ? texts.save : texts.ignore}
    submit={answerAll}
    onclose={() => (all = null)}
  >
    <p>{isConfirming ? texts.allText(all.chosen.length) : texts.ignoreText}</p>
    {#if isConfirming && hasOwed(all.chosen)}<p>{texts.someOwed}</p>{/if}
    {#if all.left > 0}<p>{texts.left(all.left)}</p>{/if}
  </FormDialog>
{/if}
