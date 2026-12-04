<script lang="ts">
  // Layar hitam selama keyboard dibersihkan. Keyboard dikunci setelah halaman ini tampil, dan
  // hanya terbuka dengan menahan tombol (tanpa batas waktu). Ctrl+Alt+Del tetap milik Windows.
  import { onMount } from 'svelte';
  import { cmd } from './lib/bridge';

  let locked = $state(true);
  let holding = $state(false);
  let timer = 0;
  onMount(() => {
    // Dua frame: tombolnya sudah benar-benar tergambar sebelum keyboard dikunci.
    requestAnimationFrame(() => requestAnimationFrame(async () => (locked = !!(await cmd<boolean>('cleaning_lock')))));
  });
  const press = () => {
    holding = true;
    timer = window.setTimeout(() => void cmd('cleaning_stop'), 1000);
  };
  const release = () => {
    holding = false;
    clearTimeout(timer);
  };
</script>

<main>
  <b>{locked ? 'Keyboard locked' : 'The keyboard could not be locked'}</b>
  <button class:holding onpointerdown={press} onpointerup={release} onpointerleave={release} onpointercancel={release}>Hold to unlock</button>
</main>

<style>
  main { position: fixed; inset: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 21px; background: #000; color: rgba(255, 255, 255, .6); font-size: 13px; user-select: none; }
  button { border: 0; border-radius: 99px; padding: 13px 34px; font: inherit; font-weight: 600; color: #fff; background: linear-gradient(var(--accent), var(--accent)) no-repeat rgba(255, 255, 255, .14); background-size: 0% 100%; cursor: pointer; }
  button.holding { background-size: 100% 100%; transition: background-size 1s linear; }
</style>
