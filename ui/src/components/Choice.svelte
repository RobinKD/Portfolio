<script lang="ts" generics="T extends string">
  interface Props {
    label: string;
    value: T;
    options: readonly { value: T; label: string }[];
    onchange?: () => void;
    disabled?: boolean;
  }

  let { label, value = $bindable(), options, ...rest }: Props = $props();
</script>

<label>
  {label}
  <select bind:value {...rest}>
    {#each options as option (option.value)}
      <option value={option.value}>{option.label}</option>
    {/each}
  </select>
</label>
