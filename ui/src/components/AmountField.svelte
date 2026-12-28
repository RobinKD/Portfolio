<script lang="ts">
  import { CURRENCIES, type Currency } from "../lib/api";
  import { t } from "../lib/state.svelte";

  interface Props {
    label: string;
    value: string;
    currency: Currency;
    /** Whether it can be below zero: many number keyboards of phones have no minus. */
    signed?: boolean;
    /** Called when the user types, not when the value changes otherwise. */
    ontype?: () => void;
  }

  let {
    label,
    value = $bindable(),
    currency = $bindable(),
    signed = false,
    ontype,
  }: Props = $props();
</script>

<div class="amount">
  <label>
    {label}
    <input
      bind:value
      oninput={ontype}
      inputmode={signed ? "text" : "decimal"}
      autocomplete="off"
    />
  </label>
  <select
    aria-label={t().actions.of(t().fields.currency, label)}
    bind:value={currency}
  >
    {#each CURRENCIES as code (code)}<option>{code}</option>{/each}
  </select>
</div>
