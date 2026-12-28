<script lang="ts">
  import { canBeOurs } from "../lib/sync.svelte";
  import { scan } from "../lib/camera";
  import { t } from "../lib/state.svelte";
  import FormDialog from "./FormDialog.svelte";

  /** The camera works as long as this dialog is open, and no longer. */
  interface Props {
    onread: (code: string) => void;
    /** Closed, with the error if the camera does not work. */
    onclose: (error: unknown) => void;
  }

  let { onread, onclose }: Props = $props();

  /** Whether the last code seen comes from something else. */
  let foreign = $state(false);

  const texts = $derived(t().sync);

  const watch = (video: HTMLVideoElement) =>
    scan(video, {
      onread: (text) => {
        foreign = !canBeOurs(text);
        if (!foreign) onread(text);
        return !foreign;
      },
      onstop: onclose,
    });
</script>

<FormDialog
  title={texts.scan}
  submitLabel={null}
  informative
  submit={() => undefined}
  onclose={() => {
    onclose(null);
  }}
>
  <p>{texts.scanHint}</p>
  <video {@attach watch} aria-label={texts.camera} muted playsinline></video>
  {#if foreign}
    <p class="error" role="alert">{texts.foreignCode}</p>
  {/if}
</FormDialog>
