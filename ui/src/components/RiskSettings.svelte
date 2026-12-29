<script lang="ts">
  import { api } from "../lib/api";
  import { type Field, isAppError } from "../lib/errors";
  import { editDecimal } from "../lib/format";
  import {
    type RiskCheck,
    type RiskEntries,
    type RiskFinding,
    risks,
    saveRisks,
  } from "../lib/risks.svelte";
  import { language, settings } from "../lib/settings.svelte";
  import { readDecimal, t } from "../lib/state.svelte";
  import FormDialog from "./FormDialog.svelte";

  interface Props {
    findings: RiskFinding[];
    onclose: () => void;
  }

  let { findings, onclose }: Props = $props();

  const texts = $derived(t().risks);
  const edited = (limit: string) => editDecimal(limit, language());
  const { currency } = settings;
  // What was saved last: the findings can still be those of before. The dialog is created anew
  // each time.
  // svelte-ignore state_referenced_locally
  const rows = $state(
    findings.map(({ check, defaultLimit, minimum }) => ({
      ...{ check, defaultLimit, minimum },
      limit: edited(risks.limits[check] ?? defaultLimit),
      isOn: !risks.off.includes(check),
    })),
  );
  let expenses = $state(edited(risks.expenses[currency]));
  let isRestored = $state(false);
  let wrong = $state<Field | null>(null);

  function restore() {
    for (const row of rows) {
      row.limit = edited(row.defaultLimit);
      row.isOn = true;
    }
    isRestored = true;
  }

  function read(): RiskEntries {
    const limits: Partial<Record<RiskCheck, string>> = {};
    for (const { check, limit, defaultLimit } of rows) {
      const value = readDecimal(limit, check);
      if (value !== defaultLimit) limits[check] = value;
    }
    return {
      limits,
      off: rows.filter(({ isOn }) => !isOn).map(({ check }) => check),
      excluded: isRestored ? [] : [...risks.excluded],
      monthlyExpenses:
        expenses.trim() === ""
          ? null
          : readDecimal(expenses, "monthly_expenses"),
    };
  }

  async function submit() {
    wrong = null;
    try {
      const entries = read();
      await api.checkRiskEntries(entries);
      const { monthlyExpenses, ...others } = entries;
      saveRisks({
        ...others,
        expenses: { ...risks.expenses, [currency]: monthlyExpenses ?? "" },
      });
    } catch (error) {
      if (isAppError(error) && "field" in error) wrong = error.field;
      throw error;
    }
    onclose();
  }
</script>

<FormDialog title={texts.settings} {submit} {onclose}>
  <label>
    {t().withUnit(t().optional(t().fields.monthly_expenses), currency)}
    <input
      bind:value={expenses}
      inputmode="decimal"
      autocomplete="off"
      aria-invalid={wrong === "monthly_expenses"}
    />
  </label>
  <p class="hint">{texts.expensesHint}</p>
  <p class="hint">{texts.ranges}</p>
  {#each rows as row (row.check)}
    {const name = $derived(t().fields[row.check])}
    <div class="risk-limit">
      <label>
        {texts.limitOf(name, row.minimum ? texts.monthsUnit : "%")}
        <input
          bind:value={row.limit}
          inputmode="decimal"
          autocomplete="off"
          aria-invalid={wrong === row.check}
        />
      </label>
      <label class="check">
        <input type="checkbox" bind:checked={row.isOn} />
        <span>{texts.check(name)}</span>
      </label>
    </div>
  {/each}
  <button type="button" onclick={restore}>{texts.restore}</button>
  <p class="hint" role="status">{isRestored ? texts.restored : ""}</p>
</FormDialog>
