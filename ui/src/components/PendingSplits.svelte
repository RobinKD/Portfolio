<script lang="ts">
  import { tick } from "svelte";

  import { api, type PendingSplit } from "../lib/api";
  import { formatHeld } from "../lib/exact";
  import { isSome } from "../lib/format";
  import { language } from "../lib/settings.svelte";
  import { assetName, dateText, errorText, t } from "../lib/state.svelte";
  import FormDialog from "./FormDialog.svelte";

  interface Props {
    splits: PendingSplit[];
    /** Whether a single account is shown, while a split is about all of them. */
    ofAccount: boolean;
    onsaved: () => void;
    onclose: () => void;
  }

  let { splits, ofAccount, onsaved, onclose }: Props = $props();

  const texts = $derived(t().reportedSplit);
  let error = $state.raw<unknown>(null);
  /** Answering one of them again would fail, until it leaves the list. The others can be answered. */
  let answered = $state.raw<string[]>([]);

  /** Gone if the dialog was closed before the answer was saved. */
  let box = $state<HTMLElement | null>(null);

  const keyOf = (split: PendingSplit) => `${split.asset} ${split.date}`;

  const describe = (split: PendingSplit) =>
    texts.found(
      assetName(split.asset),
      t().market.ratio(split.numerator, split.denominator),
      dateText(split.date),
    );

  async function answer(split: PendingSplit, apply: boolean) {
    answered = [...answered, keyOf(split)];
    error = null;
    try {
      await api.answerSplit(split, apply);
      // The button that was used goes away with its row: the keyboard stays in the list.
      await tick();
      box?.focus({ preventScroll: true });
      onsaved();
    } catch (cause) {
      error = cause;
      answered = answered.filter((key) => key !== keyOf(split));
    }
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
    {#if error !== null}<p class="error" role="alert">
        {errorText(error)}
      </p>{/if}
    <ul>
      {#each splits as split (keyOf(split))}
        <li>
          <span>
            {describe(split)}
            {#if isSome(split.heldBefore) || !isSome(split.owedBefore)}
              {texts.effect(
                formatHeld(split.heldBefore, language()),
                formatHeld(split.heldAfter, language()),
              )}
            {/if}
            {#if isSome(split.owedBefore)}
              {texts.owedEffect(
                formatHeld(split.owedBefore, language()),
                formatHeld(split.owedAfter, language()),
              )}
            {/if}
          </span>
          <span>
            {#each [true, false] as apply (apply)}
              {const label = $derived(apply ? texts.apply : texts.ignore)}
              <button
                type="button"
                aria-label={t().actions.of(label, describe(split))}
                disabled={answered.includes(keyOf(split))}
                onclick={() => answer(split, apply)}
              >
                {label}
              </button>
            {/each}
          </span>
        </li>
      {/each}
    </ul>
    {#if ofAccount}<p class="hint">{texts.everywhere}</p>{/if}
    <p class="hint">{texts.hint}</p>
  </div>
</FormDialog>
