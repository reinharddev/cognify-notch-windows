<script lang="ts">
  import { Mic, MicOff, Pipette, QrCode, ScanText, Sparkles } from '@lucide/svelte';
  import { tools } from '../tools.svelte';
  import { onMount } from 'svelte';

  // EyeDropper bawaan WebView2; tombolnya disembunyikan bila tidak ada.
  const canPick = 'EyeDropper' in window;
  const until = $derived(tools.awake ? new Date(tools.awake).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' }) : '');
  onMount(() => void tools.refreshMic());
</script>

<div class="tools">
  <div>
    <span class="lb">Keep awake</span>
    <div class="row">
      {#if tools.awake !== null}
        <span class="state">{until ? `Awake until ${until}` : 'Awake until you stop it'}</span>
        <button class="btn on" onclick={() => tools.keepAwake(null)}>Stop</button>
      {:else}
        <button class="btn" onclick={() => tools.keepAwake(30)}>30 min</button>
        <button class="btn" onclick={() => tools.keepAwake(60)}>1 hour</button>
        <button class="btn" onclick={() => tools.keepAwake(0)}>Until I stop</button>
      {/if}
    </div>
    <span class="lb">Screen</span>
    <div class="row">
      <button class="btn" title="Drag over any area; its text is copied" onclick={() => tools.grab(false)}><ScanText size={13} />Copy text</button>
      <button class="btn" title="Drag over a QR code; its content is copied" onclick={() => tools.grab(true)}><QrCode size={13} />Scan QR</button>
      {#if canPick}<button class="btn" title="Click any pixel; its hex code is copied" onclick={() => tools.pickColor()}><Pipette size={13} />Pick color</button>{/if}
    </div>
  </div>
  <div>
    <span class="lb">Microphone</span>
    <div class="row">
      <button class="btn" class:on={tools.capture.muted} title="Mutes the default input device for every app" onclick={() => tools.toggleMic()}>
        {#if tools.capture.muted}<MicOff size={13} />Unmute{:else}<Mic size={13} />Mute{/if}
      </button>
    </div>
    <span class="lb">PC</span>
    <div class="row">
      <button class="btn" title="Locks the keyboard and blacks out the screen for wiping" onclick={() => tools.clean()}><Sparkles size={13} />Clean keyboard</button>
    </div>
  </div>
</div>

<style>
  .tools { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; height: 164px; align-content: start; }
  .lb { display: block; }
  .row { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; padding: 0 4px 8px; }
  .state { font-size: 11px; font-weight: 600; color: var(--accent); }
</style>
