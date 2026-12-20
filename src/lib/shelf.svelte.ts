import { load, save } from './store.svelte';
import { cmd, cmdTry, on } from './bridge';
import { features } from './system.svelte';
import type { ClipItem } from './system.svelte';
import { news } from './news.svelte';

const uid = () => crypto.randomUUID();

// ---------- Riwayat clipboard ----------
// Isi disimpan di PC ini; gambar hanya di memori selama app berjalan.
// Isi yang ditandai rahasia oleh pengelola kata sandi tidak pernah dikirim Rust.
class Clipboard {
  items = $state<ClipItem[]>(load<ClipItem[]>('clip', []));

  constructor() {
    on<{ kind: 'text' | 'link' | 'image'; text: string; image?: string; app: string | null }>('clip', (c) => {
      if (!features.clipboard) return;
      const same = this.items.find((i) => i.kind === c.kind && i.text === c.text && (c.kind !== 'image' || i.image === c.image));
      const rest = this.items.filter((i) => i !== same);
      this.items = this.sort([{ id: same?.id ?? uid(), ...c, t: Date.now(), pinned: same?.pinned ?? false }, ...rest]);
      this.persist();
    });
  }
  applyLimit() { this.items = this.sort(this.items); this.persist(); }
  private sort(list: ClipItem[]) {
    const pinned = list.filter((i) => i.pinned);
    const recent = list.filter((i) => !i.pinned).sort((a, b) => b.t - a.t);
    const limit = Math.max(1, Math.min(100_000, Math.trunc(features.clipboardLimit) || 1));
    return [...pinned, ...(features.unlimitedClipboard ? recent : recent.slice(0, limit))];
  }
  private persist() { save('clip', this.items.filter((i) => i.kind !== 'image')); }
  pin(id: string) { this.items = this.sort(this.items.map((i) => (i.id === id ? { ...i, pinned: !i.pinned } : i))); this.persist(); }
  remove(id: string) { this.items = this.items.filter((i) => i.id !== id); this.persist(); }
  clear() { this.items = this.items.filter((i) => i.pinned); this.persist(); }
  copy(i: ClipItem) { void cmd(i.kind === 'image' ? 'clip_set_image' : 'clip_set_text', i.kind === 'image' ? { data: i.image } : { text: i.text }); }
}
export const clipboard = new Clipboard();

// ---------- Tray: tempat parkir file ----------
// Yang disimpan hanya letak file aslinya, bukan salinan, jadi file tetap di tempat asal.
export interface TrayItem { id: string; path: string; name: string }
export type FileAction = 'compress' | 'jpg' | 'merge' | 'text';
const EXT = (name: string) => name.split('.').pop()?.toLowerCase() ?? '';
const IMAGE = ['png', 'jpg', 'jpeg', 'gif', 'bmp', 'tiff', 'tif', 'webp', 'heic', 'heif'];
export const isImage = (name: string) => IMAGE.includes(EXT(name));
export const isPdf = (name: string) => EXT(name) === 'pdf';
/** Aksi cepat yang cocok untuk satu file (sama dengan Mac). Gabung PDF muncul bila ada 2 PDF atau lebih di rak. */
export function actionsFor(name: string, pdfCount: number): FileAction[] {
  if (isPdf(name)) return [...(pdfCount >= 2 ? ['merge' as const] : []), 'text'];
  if (!isImage(name)) return [];
  const ext = EXT(name);
  return ['compress', ...(ext === 'jpg' || ext === 'jpeg' ? [] : ['jpg' as const]), 'text'];
}
interface ActionResult { output: string | null; message: string; text: string | null }

class Tray {
  items = $state<TrayItem[]>(load<TrayItem[]>('tray', []));
  constructor() {
    on<string[]>('files-dropped', (paths) => this.add(paths));
    void this.prune();
  }
  private persist() { save('tray', this.items); }
  private async prune() {
    const alive = await cmd<string[]>('existing_paths', { paths: this.items.map((i) => i.path) });
    if (alive) { this.items = this.items.filter((i) => alive.includes(i.path)); this.persist(); }
  }
  add(paths: string[]) {
    const fresh = paths.filter(Boolean).map((p) => ({ id: uid(), path: p, name: p.split(/[\\/]/).pop() || p }));
    this.items = [...fresh, ...this.items.filter((i) => !paths.includes(i.path))].slice(0, 30);
    this.persist();
  }
  remove(id: string) { this.items = this.items.filter((i) => i.id !== id); this.persist(); }
  clear() { this.items = []; this.persist(); }
  open(i: TrayItem) { void cmd('open_target', { target: i.path }); }
  reveal(i: TrayItem) { void cmd('reveal', { path: i.path }); }
  get pdfCount() { return this.items.filter((i) => isPdf(i.name)).length; }
  busy = $state(false);
  /** Jalankan aksi cepat. Hasil (file baru) masuk ke rak; teks disalin ke clipboard. File asli tidak diubah. */
  async run(action: FileAction, i: TrayItem) {
    if (this.busy) return;
    this.busy = true;
    try {
      // Urutan gabung = urutan ditambahkan (yang paling lama dulu); rak menyimpan yang terbaru di depan.
      const pdfs = this.items.filter((t) => isPdf(t.name)).reverse().map((t) => t.path);
      const base = action === 'merge' ? pdfs[0] : i.path;
      const res = await cmdTry<ActionResult>('file_action', { action, path: base, paths: pdfs });
      if (!res.ok) return news.confirm(res.error, { ok: false });
      const r = res.value;
      if (!r) return;
      if (r.text) await cmd('clip_set_text', { text: r.text });
      if (r.output) this.add([r.output]);
      news.confirm(r.message, { file: r.output ?? undefined });
    } finally {
      this.busy = false;
    }
  }
}
export const tray = new Tray();

// ---------- Pintasan ----------
// Windows tidak punya Siri Shortcuts, jadi pintasan dibuat sendiri: tautan, folder, atau app.
export interface Shortcut { id: string; name: string; target: string }

class Shortcuts {
  items = $state<Shortcut[]>(load<Shortcut[]>('shortcuts', []));
  add(name: string, target: string) {
    if (!name.trim() || !target.trim()) return;
    this.items = [...this.items, { id: uid(), name: name.trim(), target: target.trim() }];
    save('shortcuts', this.items);
  }
  remove(id: string) { this.items = this.items.filter((s) => s.id !== id); save('shortcuts', this.items); }
  run(s: Shortcut) { void cmd('open_target', { target: s.target }); }
}
export const shortcuts = new Shortcuts();
