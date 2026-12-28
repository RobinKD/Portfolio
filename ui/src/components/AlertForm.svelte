<script lang="ts">
  import { tick } from "svelte";

  import { checkAlerts } from "../lib/alerts.svelte";
  import {
    ALERT_KINDS,
    ALERT_SIDES,
    type AlertRead,
    type AlertRule,
    type AlertStatus,
    api,
    newId,
  } from "../lib/api";
  import { offerBackground } from "../lib/background.svelte";
  import { editDecimal } from "../lib/format";
  import { currentRule, uncheckedText, valueText } from "../lib/rules";
  import { language, settings } from "../lib/settings.svelte";
  import { entities, readDecimal, t } from "../lib/state.svelte";
  import AmountField from "./AmountField.svelte";
  import Choice from "./Choice.svelte";
  import FormDialog from "./FormDialog.svelte";

  interface Props {
    /** `null` for a new one. */
    status: AlertStatus | null;
    /** The asset of a new one. */
    asset?: string;
    onsaved?: () => void;
    onclose: () => void;
  }

  let { status, asset, onsaved, onclose }: Props = $props();

  // The dialog is created anew for each alert.
  // svelte-ignore state_referenced_locally
  const old = status && { ...status.alert, ...currentRule(status) };
  const isOtherCurrency =
    old?.kind === "price" &&
    entities.assets.some(
      ({ id, currency }) => id === old.asset && currency !== old.currency,
    );
  // svelte-ignore state_referenced_locally
  const draft = $state({
    kind: old?.kind ?? (entities.assets.length > 0 ? "price" : "value"),
    side: old?.side ?? "above",
    asset: old?.asset ?? asset ?? entities.assets[0]?.id ?? "",
    // 100 euros must not become 100 dollars when only the note is edited.
    threshold: editDecimal(
      isOtherCurrency ? "" : (old?.threshold ?? ""),
      language(),
    ),
    currency: old?.currency ?? settings.currency,
    note: old?.note ?? "",
  });
  const id = old?.id ?? newId();
  let isNew = old === null;

  const texts = $derived(t().alerts);
  /** Without an asset, only the portfolio can have an alert. */
  const kinds = $derived(
    ALERT_KINDS.filter(
      (kind) => kind === "value" || entities.assets.length > 0,
    ),
  );
  const currency = $derived(
    entities.assets.find(({ id }) => id === draft.asset)?.currency ?? "EUR",
  );
  const isShortGain = $derived(
    draft.kind === "gain" &&
      entities.transactions.some(
        ({ kind, asset }) => kind === "short_sell" && asset === draft.asset,
      ),
  );
  const field = $derived(
    draft.kind === "price" || draft.kind === "value" ? draft.kind : "percent",
  );

  function ruleWith(threshold: string): AlertRule {
    const { kind, side } = draft;
    return {
      kind,
      side,
      asset: kind === "value" ? null : draft.asset,
      threshold,
      currency:
        kind === "value" ? draft.currency : kind === "price" ? currency : null,
    };
  }

  /** What the alert would look at now, and whether the threshold is one yet. */
  let read = $state.raw<{ found: AlertRead; isTyped: boolean } | null>(null);

  $effect(() => {
    let isTyped = true;
    let threshold = "1";
    try {
      threshold = readDecimal(draft.threshold, field);
    } catch {
      isTyped = false;
    }
    let isCurrent = true;
    api.readAlert(ruleWith(threshold)).then(
      (found) => {
        if (isCurrent) read = { found, isTyped };
      },
      () => {
        if (isCurrent) read = null;
      },
    );
    return () => (isCurrent = false);
  });

  const now = $derived.by(() => {
    if (!read) return "";
    const { found, isTyped } = read;
    if ("unchecked" in found)
      return texts.notChecked(uncheckedText(found.unchecked));
    const { value, reached } = found.reading;
    const shown = t().actions.of(texts.now, valueText(ruleWith(""), value));
    return isTyped && reached ? `${shown}. ${texts.already}` : shown;
  });

  async function submit() {
    const rule = ruleWith(readDecimal(draft.threshold, field));
    const { note } = draft;
    const paused = old?.paused ?? false;
    await api.saveAlert({ id, ...rule, paused, note }, isNew);
    isNew = false;
    await checkAlerts();
    onsaved?.();
    onclose();
    if (old) return;
    // One after the other, so that the focus ends on what opened this dialog.
    await tick();
    offerBackground();
  }
</script>

<FormDialog title={old ? texts.edit : texts.add} {submit} {onclose}>
  <Choice
    label={t().fields.kind}
    bind:value={draft.kind}
    options={kinds.map((kind) => ({ value: kind, label: texts.kinds[kind] }))}
  />
  {#if draft.kind !== "value"}
    <Choice
      label={t().fields.asset}
      bind:value={draft.asset}
      options={entities.assets.map(({ id, name }) => ({
        value: id,
        label: name,
      }))}
    />
  {/if}
  <Choice
    label={t().fields.condition}
    bind:value={draft.side}
    options={ALERT_SIDES.map((side) => ({
      value: side,
      label: texts.sides[draft.kind][side],
    }))}
  />
  {#if draft.kind === "value"}
    <AmountField
      label={t().fields.value}
      bind:value={draft.threshold}
      bind:currency={draft.currency}
    />
  {:else}
    <label>
      {t().withUnit(t().fields[field], field === "price" ? currency : "%")}
      <input
        bind:value={draft.threshold}
        inputmode="decimal"
        autocomplete="off"
      />
    </label>
  {/if}
  <label>
    {t().optional(t().fields.note)}
    <input bind:value={draft.note} autocomplete="off" />
  </label>
  <p class="hint" role="status">{now}</p>
  <p class="hint">{texts.hints[draft.kind]}</p>
  {#if isShortGain}<p class="hint">{texts.shortHint}</p>{/if}
</FormDialog>
