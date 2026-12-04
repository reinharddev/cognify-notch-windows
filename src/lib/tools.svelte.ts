// Alat sekali klik di halaman Tools. Sisi Windows ada di src-tauri/src/tools.rs.
import { cmd, cmdTry, on, windowKind } from './bridge';
import { news } from './news.svelte';
import { notch } from './notch.svelte';
import { tray } from './shelf.svelte';
import { TINT } from './icons';

class Tools {
  /** Jaga tetap menyala: null mati, 0 sampai dimatikan, selain itu waktu berakhir (ms). */
  awake = $state<number | null>(null);
  capture = $state({ mic: false, camera: false, muted: false });
  private awakeTimer = 0;

  constructor() {
    if (windowKind !== 'notch') return;
    on<{ mic: boolean; camera: boolean; muted: boolean }>('capture', (c) => (this.capture = c));
    on<string>('screenshot', (path) => tray.add([path]));
  }

  keepAwake(minutes: number | null) {
    clearTimeout(this.awakeTimer);
    this.awake = minutes === null ? null : minutes ? Date.now() + minutes * 60_000 : 0;
    if (minutes) this.awakeTimer = window.setTimeout(() => this.keepAwake(null), minutes * 60_000);
    void cmd('set_keep_awake', { on: minutes !== null });
  }

  async refreshMic() {
    const muted = await cmd<boolean | null>('mic_muted');
    this.capture.muted = !!muted;
  }

  async toggleMic() {
    const muted = !this.capture.muted;
    const r = await cmdTry('set_mic_muted', { muted });
    if (r.ok) this.capture.muted = muted;
    else say('Couldn\'t change the microphone', r.error, false);
  }

  /** Potong area layar, lalu salin teksnya atau isi QR-nya. Isi QR tidak dibuka: tautannya bisa menipu. */
  async grab(code: boolean) {
    notch.unpin();
    const r = await cmdTry<{ content: string | null } | null>('snip', { code });
    if (!r.ok) return say('Couldn\'t read the screen', r.error, false);
    if (!r.value) return; // dibatalkan
    const text = r.value.content;
    if (!text) return say(code ? 'No QR code found' : 'No text found', code ? 'Select the whole code with a little margin.' : 'Try selecting a larger area.', false);
    await cmd('clip_set_text', { text });
    say(code ? 'QR copied' : 'Text copied', code ? text : undefined, true);
  }

  async pickColor() {
    const Dropper = (window as unknown as { EyeDropper: new () => { open(): Promise<{ sRGBHex: string }> } }).EyeDropper;
    try {
      const hex = (await new Dropper().open()).sRGBHex.toUpperCase();
      await cmd('clip_set_text', { text: hex });
      say('Color copied', hex, true);
    } catch {} // Esc
  }

  async clean() {
    notch.unpin();
    const r = await cmdTry('cleaning_start');
    if (!r.ok) say('Couldn\'t start keyboard cleaning', r.error, false);
  }
}

const say = (title: string, sub: string | undefined, ok: boolean) =>
  news.device(title, sub, ok ? 'circle-check' : 'triangle-alert', ok ? TINT.green : TINT.orange, { seconds: ok ? 3 : 5 });

export const tools = new Tools();
