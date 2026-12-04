// Jembatan ke sisi Rust. Di browser biasa (npm run dev) tidak ada Tauri, jadi semuanya
// dilewati dan hover memakai peristiwa pointer biasa; ini memudahkan merancang tampilan.
import { invoke } from '@tauri-apps/api/core';
import { emit, listen } from '@tauri-apps/api/event';
import { applyChanges, takeChanges } from './store.svelte';

export const inTauri = '__TAURI_INTERNALS__' in window;

/** Jendela yang menjalankan kode ini: 'notch' (jendela utama), 'settings', atau 'taskdock' (dock). Di browser: ?w=settings atau ?w=taskdock. */
export type WindowKind = 'notch' | 'settings' | 'taskdock' | 'cleaning';
export const windowKind: WindowKind = (() => {
  const raw = (window as unknown as { __CN_WINDOW__?: string }).__CN_WINDOW__ ?? new URLSearchParams(location.search).get('w');
  return raw === 'settings' || raw === 'taskdock' || raw === 'cleaning' ? raw : 'notch';
})();

/** Jendela Pengaturan terpisah. Di browser biasa dibuka sebagai tab baru. */
export function openSettings() {
  if (inTauri) void invoke('open_settings');
  else window.open('?w=settings', '_blank');
}

/** Bagian pengaturan yang berubah; jendela lain memuat ulang bagian itu setelah menerima nilai barunya. */
export type PrefScope = 'features' | 'weather' | 'agenda' | 'hotkey' | 'ui' | 'dock' | 'reload';
export async function emitPrefs(scope: PrefScope) {
  if (!inTauri) return;
  void emit('prefs-changed', { scope, from: windowKind, changes: takeChanges() });
}

/** Dengarkan perubahan pengaturan dari jendela lain; kiriman sendiri diabaikan. */
export function onPrefs(handler: (scope: PrefScope) => void) {
  on<{ scope: PrefScope; from: WindowKind; changes: Record<string, string> }>('prefs-changed', (e) => {
    if (e.from === windowKind) return;
    applyChanges(e.changes);
    handler(e.scope);
  });
}

export function reportRect(x: number, y: number, w: number, h: number) {
  if (inTauri) void invoke('set_hit_rect', { rect: { x, y, w, h } });
}

/** Baris lirik di bawah notch: Rust memberi tahu saat kursor ada di atasnya; area itu sendiri tembus klik. */
export function reportFade(x: number, y: number, w: number, h: number) {
  if (inTauri) void invoke('set_fade_rect', { rect: { x, y, w, h } });
}

export function onLyricHover(handler: (over: boolean) => void) {
  if (inTauri) void listen<boolean>('lyric-hover', (e) => handler(e.payload));
}

export function onHover(handler: (inside: boolean) => void) {
  if (inTauri) void listen<boolean>('notch-hover', (e) => handler(e.payload));
}

/** Panggil perintah Rust; di browser biasa mengembalikan undefined. */
export async function cmd<T = void>(name: string, args?: Record<string, unknown>): Promise<T | undefined> {
  if (!inTauri) return undefined;
  try {
    return await invoke<T>(name, args);
  } catch (e) {
    console.warn(name, e);
    return undefined;
  }
}

/** Seperti `cmd`, tetapi galatnya dikembalikan (bukan ditelan) supaya bisa ditampilkan dan dicoba lagi. */
export async function cmdTry<T = void>(name: string, args?: Record<string, unknown>): Promise<{ ok: true; value: T | undefined } | { ok: false; error: string }> {
  if (!inTauri) return { ok: true, value: undefined };
  try {
    return { ok: true, value: await invoke<T>(name, args) };
  } catch (e) {
    console.warn(name, e);
    return { ok: false, error: typeof e === 'string' ? e : (e as Error)?.message ?? String(e) };
  }
}

/** Kirim peristiwa ke jendela lain. */
export function send(event: string, payload?: unknown) {
  if (inTauri) void emit(event, payload);
}

/** Dengarkan peristiwa dari Rust. */
export function on<T>(event: string, handler: (payload: T) => void) {
  if (inTauri) void listen<T>(event, (e) => handler(e.payload));
}

/** Pilih file lewat jendela Windows (cadangan bila seret file tidak jalan). */
export async function pickFiles(): Promise<string[]> {
  if (!inTauri) return [];
  try {
    const { open } = await import('@tauri-apps/plugin-dialog');
    const r = await open({ multiple: true });
    return Array.isArray(r) ? r : r ? [r] : [];
  } catch (e) {
    console.warn('pickFiles', e);
    return [];
  }
}
