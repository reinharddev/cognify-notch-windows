import { L } from './i18n';
import type { IconName } from './icons';
import { TINT } from './icons';
import { cmd } from './bridge';
import { ui } from './ui.svelte';

// Kabar singkat di notch, sama dengan versi Mac: kartu (ikon, judul, keterangan, nilai) untuk charger, perangkat,
// unduhan, Caps Lock, bahasa keyboard, internet, dan pengingat; serta HUD volume dan kecerahan (ikon di kiri,
// garis level di kanan). Saat HUD tampil, kartu menunggu.
export interface News { id: number; icon: IconName; tint: string; title: string; sub?: string; value?: string }
export interface Level { kind: 'volume' | 'brightness'; value: number; muted?: boolean }
/** Pengingat besar: notch membuka sendiri, berbunyi, dan menawarkan satu tombol aksi (seperti `.alert` di Mac). */
export interface Alert { id: number; title: string; detail: string; icon: IconName; action?: { label: string; run: () => void }; page?: string }

/** Pil konfirmasi kecil di panel yang terbuka (satu baris, tanpa kartu besar); `file` memunculkan tombol Show. */
export interface Pill { id: number; text: string; ok: boolean; file?: string }

export interface Opts { icon?: IconName; tint?: string; value?: string; seconds?: number; toast?: boolean }

class Newsroom {
  current = $state<News | null>(null);
  level = $state<Level | null>(null);
  alert = $state<Alert | null>(null);
  pill = $state<Pill | null>(null);
  private pillTimer = 0;
  private n = 0;
  private alertTimer = 0;
  private timer = 0;
  private levelTimer = 0;

  /** Kartu kabar. `toast`: ikut mengirim notifikasi Windows (untuk pengingat; kabar perangkat tidak). */
  announce(title: string, sub?: string, o: Opts = {}) {
    this.current = { id: ++this.n, icon: o.icon ?? 'bell', tint: o.tint ?? TINT.accent, title, sub, value: o.value };
    clearTimeout(this.timer);
    this.timer = window.setTimeout(() => (this.current = null), (o.seconds ?? 5) * 1000);
    if (o.toast === false) return;
    try {
      if (typeof Notification !== 'undefined' && Notification.permission === 'granted') new Notification(title, { body: sub, silent: true });
      else if (typeof Notification !== 'undefined' && Notification.permission === 'default') void Notification.requestPermission();
    } catch {}
  }

  /** Pengingat yang harus terlihat dan terdengar: timer selesai, tugas jatuh tempo, rapat, waktunya minum. */
  ring(title: string, detail: string, o: { soft?: boolean; icon?: IconName; action?: Alert['action']; page?: string } = {}) {
    this.alert = { id: ++this.n, title, detail, icon: o.icon ?? 'bell', action: o.action, page: o.page };
    this.current = null;
    void cmd('play_chime', { soft: !!o.soft });
    clearTimeout(this.alertTimer);
    this.alertTimer = window.setTimeout(() => this.clearAlert(), 7000);
  }

  /** Konfirmasi singkat ("Saved", "Text copied") selama `ui.noticeSeconds`; gagal tampil sedikit lebih lama. */
  confirm(text: string, o: { ok?: boolean; file?: string } = {}) {
    const ok = o.ok ?? true;
    this.pill = { id: ++this.n, text, ok, file: o.file };
    clearTimeout(this.pillTimer);
    this.pillTimer = window.setTimeout(() => (this.pill = null), (ok ? ui.noticeSeconds : ui.noticeSeconds + 1.5) * 1000);
  }

  clearAlert() {
    clearTimeout(this.alertTimer);
    this.alert = null;
  }

  /** Kabar dari perangkat: tanpa notifikasi Windows, durasi 3 detik kecuali disebut lain (seperti di Mac). */
  device(title: string, sub: string | undefined, icon: IconName, tint: string, o: { value?: string; seconds?: number } = {}) {
    this.announce(title, sub, { icon, tint, value: o.value, seconds: o.seconds ?? 3, toast: false });
  }

  /** HUD volume atau kecerahan, tampil 1,6 detik. */
  showLevel(level: Level) {
    this.level = level;
    clearTimeout(this.levelTimer);
    this.levelTimer = window.setTimeout(() => (this.level = null), 1600);
  }

  dismiss() { this.current = null; }
}

export const news = new Newsroom();
export const doneText = (what: string) => L(`${what} selesai`, `${what} finished`);

if (import.meta.env.DEV) (window as unknown as { __news: typeof news }).__news = news;
