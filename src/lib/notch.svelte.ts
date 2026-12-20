import { untrack } from 'svelte';
import { reportRect, reportFade, onHover, onLyricHover, on, cmd, windowKind } from './bridge';
import { ticker } from './store.svelte';
import { ui } from './ui.svelte';
import { lyrics } from './lyrics.svelte';
import { news } from './news.svelte';
import { load, save } from './store.svelte';
import { device, features } from './system.svelte';
import { pomodoro, clockTools } from './state.svelte';
import { agenda } from './agenda.svelte';
import { tools } from './tools.svelte';
import { clock } from './store.svelte';
import { relativeShort } from './relative';
import { anchors, hideOffset, hotZone, pillCenter, pillLimits, place, type AnchorX, type AnchorY, type Edge } from './geometry';
import { EDGE_MARGIN, snapCenter } from './ui.svelte';

// Ukuran tiap bentuk (piksel CSS). Jendela Tauri lebarnya 720 dan tingginya 300.
export const WINDOW = { w: 720, h: 300 };
export interface LiveItem { icon: 'download' | 'brain' | 'coffee' | 'hourglass' | 'bell' | 'stopwatch' | 'mic' | 'muted' | 'camera' | 'awake'; tint: string; title?: string; text: string; laps?: number; paused?: boolean }

export const SIZES = {
  idle: { w: 190, h: 36, r: 12 },
  news: { w: 400, h: 46, r: 18 },
  media: { w: 270, h: 36, r: 14 },
  open: { w: 620, h: 244, r: 28 },
} as const;

export const HEAD = 42;
export const LYRIC_W = 216;
export const LYRIC_ROW = { w: 300, h: 26 };

class Notch {
  open = $state(false);
  page = $state(Math.max(0, Math.min(load('page', 0), ui.pages.length - 1)));
  private openTimer = 0;
  forward = $state(true); // arah pindah halaman terakhir, untuk arah geser animasinya
  pinned = $state(false);
  private closeTimer = 0;
  private hovering = false;
  /** Sama dengan `hovering`, tetapi reaktif (dipakai logika sembunyi otomatis). */
  hoverState = $state(false);
  /** Sembunyi otomatis: bentuk sedang disembunyikan di tepi layar. */
  autoHidden = $state(false);
  private hideTimer = 0;
  private revealTimer = 0;
  private openedByAlert = false;
  /** Lebar jendela yang sebenarnya (piksel CSS). Biasanya 720, tetapi bisa berbeda bila layar berubah. */
  viewport = $state(typeof window === 'undefined' ? WINDOW.w : window.innerWidth || WINDOW.w);
  viewportH = $state(typeof window === 'undefined' ? WINDOW.h : window.innerHeight || WINDOW.h);

  constructor() {
    // Jendela Pengaturan ikut memuat modul ini, tetapi tidak boleh mengatur jendela notch.
    if (windowKind !== 'notch') return;
    window.addEventListener('resize', () => { this.viewport = window.innerWidth || WINDOW.w; this.viewportH = window.innerHeight || WINDOW.h; });
    onHover((inside) => (inside ? this.enter() : this.leave()));
    on('hotkey', () => this.togglePinned());
    // Pengingat membuka notch sendiri dan menutupnya lagi setelah selesai, kecuali kursor sedang di atasnya.
    $effect.root(() => {
      $effect(() => {
        const a = news.alert;
        untrack(() => {
        if (a) {
          if (a.page) {
            const i = ui.pages.findIndex((p) => p.id === a.page);
            if (i >= 0) this.select(i);
          }
          if (!this.open) this.openedByAlert = true;
          clearTimeout(this.closeTimer);
          this.open = true;
        } else if (this.openedByAlert) {
          this.openedByAlert = false;
          if (!this.hovering && !this.pinned) this.open = false;
        }
        });
      });
    });
    // Tab awal pilihan pengguna dipasang saat notch tertutup, jadi sudah siap ketika dibuka lagi (seperti di Mac).
    $effect.root(() => {
      $effect(() => {
        const open = this.open, id = ui.startTab;
        untrack(() => {
          const i = ui.pages.findIndex((p) => p.id === id);
          if (!open && i >= 0 && i !== this.page) this.select(i);
        });
      });
    });
    // Sembunyi otomatis: bentuk menghilang setelah tidak dipakai sebentar, dan muncul lagi bila ada kabar atau pengingat.
    $effect.root(() => {
      $effect(() => {
        const busy = this.open || this.hoverState || !!news.current || !!news.level || !!news.alert || this.pinned;
        const on = ui.autoHide && ui.style !== 'pill';
        untrack(() => {
          clearTimeout(this.hideTimer);
          if (!on || busy) { if (!on || this.open || news.current || news.level || news.alert) this.autoHidden = false; return; }
          this.hideTimer = window.setTimeout(() => (this.autoHidden = true), ui.closeDelay + 700);
        });
      });
    });
    // Baris lirik tidak lagi menghilang saat kursor di atasnya (sama dengan Mac).
    onLyricHover(() => { this.lyricHidden = false; });
    // Area sentuh mengikuti bentuk yang sedang dituju.
    $effect.root(() => {
      $effect(() => ticker.setActive(this.open || this.lives.length > 0 || (this.wings && features.lyrics && features.lyricsWing)));
      $effect(() => {
        const g = this.geo;
        if (this.autoHidden) {
          // Tersembunyi: hanya garis tipis di tepi layar yang peka terhadap kursor.
          const z = hotZone(g, this.hideEdge, this.viewport, this.viewportH);
          return reportRect(z.x, z.y, z.w, z.h);
        }
        // Saat diam, area sambutan sedikit lebih lebar dari pil supaya mudah dikenai kursor.
        const pad = this.open ? 0 : 28;
        if (this.lyricRow) {
          const bar = this.closed.media.h;
          const above = this.lyricAbove;
          reportRect(g.x - 8, this.pill ? g.y - (above ? 0 : 8) : 0, g.w + 16, bar + (this.pill ? 8 : 0));
          return reportFade(g.x, above ? g.y - LYRIC_ROW.h - 8 : g.y + bar, g.w, LYRIC_ROW.h + (this.pill ? 8 : 0));
        }
        reportFade(0, 0, 0, 0);
        if (!this.pill) return reportRect(g.x - pad, 0, g.w + pad * 2, g.h + (this.open ? 0 : 10));
        reportRect(g.x - pad, g.y - pad, g.w + this.lyricGroup + pad * 2, g.h + pad * 2);
      });
    });
  }

  /** Musik sedang diputar: pil melebar, sampul di kiri dan equalizer di kanan. */
  get wings() {
    return features.media && !!device.media?.playing;
  }

  /**
   * Semua aktivitas yang sedang berjalan, urut prioritas (sama dengan `steadyLives` di Mac): unduhan, Pomodoro, hitung
   * mundur terdekat, stopwatch (berjalan atau berhenti sementara), lalu acara yang mulai dalam satu jam. Lagu (`wings`)
   * dan mata di luar daftar ini. Satu aktivitas tampil sendiri; bersama lagu atau aktivitas lain, tampil berdampingan.
   */
  get lives(): LiveItem[] {
    const out: LiveItem[] = [];
    const { mic, camera, muted } = tools.capture;
    // Cermin kamera dan tes mikrofon milik notch sendiri tidak dihitung.
    if (features.captureAlert && !(this.open && ui.pages[this.page]?.id === 'mirror') && (mic || camera || muted)) {
      out.push(muted ? { icon: 'muted', tint: '#ff9f0a', text: 'Muted' } : camera ? { icon: 'camera', tint: '#30d158', text: 'Camera on' } : { icon: 'mic', tint: '#ff9f0a', text: 'Mic on' });
    }
    if (features.downloads && device.download) {
      const n = device.download.bytes;
      const text = n >= 1e9 ? `${(n / 1e9).toFixed(1)} GB` : n >= 1e6 ? `${Math.round(n / 1e6)} MB` : n >= 1e3 ? `${Math.round(n / 1e3)} KB` : '…';
      out.push({ icon: 'download', tint: 'var(--accent)', title: device.download.name, text });
    }
    if (pomodoro.running) out.push({ icon: pomodoro.mode === 'focus' ? 'brain' : 'coffee', tint: pomodoro.mode === 'focus' ? 'var(--accent)' : '#30d158', text: clock(pomodoro.remaining) });
    if (features.clockTools && clockTools.nearest) out.push({ icon: 'hourglass', tint: '#ff9f0a', text: clock((clockTools.nearest.end - ticker.now) / 1000) });
    if (features.clockTools && clockTools.elapsed > 0) out.push({ icon: 'stopwatch', tint: '#ff9f0a', text: clock(clockTools.elapsed), laps: clockTools.laps.length, paused: !clockTools.running });
    const next = agenda.events.find((e) => !e.allDay && e.start > ticker.now && e.start - ticker.now <= 3600_000);
    if (next) out.push({ icon: 'bell', tint: '#ff9f0a', text: relativeShort(next.start, ticker.now) });
    if (tools.awake !== null) out.push({ icon: 'awake', tint: '#ffd60a', text: tools.awake ? clock(Math.max(0, tools.awake - ticker.now) / 1000) : 'Awake' });
    return out;
  }

  get live(): LiveItem | null { return this.lives[0] ?? null; }

  /** Dua aktivitas atau lebih (atau lagu ditambah satu aktivitas) berjalan bersamaan: tampil berdampingan di sayap. */
  get paired() { return this.lives.length >= (this.wings ? 1 : 2); }

  /** Yang tampil di sayap kanan saat berdampingan; lebih dari satu bergantian tiap 4 detik. */
  get pairRight(): LiveItem[] { return this.wings ? this.lives : this.lives.slice(1); }

  get pill() { return ui.style === 'pill'; }

  /** Ukuran saat tertutup: lebar mengikuti pilihan di Pengaturan, sayap musik selalu 80 lebih lebar. Pill: sudut bulat penuh. */
  get closed() {
    const w = this.pill ? ui.pillWidth : ui.closedWidth;
    // Tinggi hanya bisa diatur di gaya notch; pill tetap 36. Kartu dan sayap ikut bergeser sebesar selisihnya.
    const h = this.pill ? SIZES.idle.h : ui.closedHeight;
    const d = h - SIZES.idle.h;
    const full = (hh: number, r: number) => (this.pill ? hh / 2 : r);
    return {
      idle: { w, h, r: full(h, SIZES.idle.r) },
      media: { w: w + 80, h: SIZES.media.h + d, r: full(h, SIZES.media.r) },
      // Berdampingan (lagu + stopwatch, dan sebagainya): sayap kanan butuh ruang untuk lencana lap dan waktu.
      pair: { w: w + 150, h: SIZES.media.h + d, r: full(h, SIZES.media.r) },
      // Sama dengan Mac: HUD = notch + sayap 76 di kiri dan kanan; kartu = 56 tinggi (Windows tanpa poni, jadi tanpa pita kosong di atas), lebar minimal 380.
      hud: { w: w + 152, h, r: full(h, SIZES.idle.r) },
      card: { w: Math.max(w + 220, 380), h: 56 + d, r: full(56, 22) },
    };
  }

  /**
   * Kotak bentuk yang sedang dituju di dalam jendela, termasuk sisi tempat ia menempel pada pill.
   * Mode notch: tengah atas. Mode pill: menempel pada pill di posisi pilihan pengguna.
   */
  get geo(): { x: number; y: number; w: number; h: number; r: number; ax: AnchorX; ay: AnchorY } {
    const s = this.size, vw = this.viewport, vh = this.viewportH;
    if (!this.pill) return { x: (vw - s.w) / 2, y: 0, w: s.w, h: s.h, r: s.r, ax: 'center', ay: 'top' };
    const w0 = ui.pillWidth, h0 = SIZES.idle.h;
    const { cx, cy } = pillCenter(ui.pillX, ui.pillY, vw, vh, w0, h0, EDGE_MARGIN);
    const a = anchors(cx, cy, vw, vh, SIZES.open.w * ui.scale, EDGE_MARGIN);
    const box = place(cx, cy, w0, h0, s.w, s.h, vw, vh, a, EDGE_MARGIN);
    // Wajah dan gelembung liriknya dipusatkan sebagai satu grup, dan grupnya tidak boleh keluar layar.
    const group = this.lyricGroup;
    const x = group ? Math.max(EDGE_MARGIN, Math.min(box.x - group / 2, vw - EDGE_MARGIN - box.w - group)) : box.x;
    return { ...box, x, r: s.r, ...a };
  }

  /** Tepi layar tempat bentuk bersembunyi (yang terdekat). */
  get hideEdge(): Edge { return hideOffset(this.geo, this.viewport, this.viewportH).edge; }

  /** Kotak tujuan sebenarnya: letak `geo`, atau di luar layar bila sedang tersembunyi. */
  get pos() {
    const g = this.geo;
    if (!this.autoHidden) return g;
    const o = hideOffset(g, this.viewport, this.viewportH);
    return { ...g, x: g.x + o.dx, y: g.y + o.dy };
  }

  /**
   * Gaya Floating face, sama dengan Mac: saat tertutup tetap wajah bulat. Aktivitas, volume, dan charging tampil
   * sebagai cincin dan lencana di sekelilingnya (lihat FaceExtras.svelte). Kabar lain tetap tampil sebagai kartu.
   */
  get headMode() {
    return this.pill && ui.face && features.companion && !this.open && (!news.current || this.charging !== null);
  }

  /** Persen baterai selama kabar "mengisi daya" tampil. */
  get charging(): number | null {
    const c = news.current;
    return c?.icon === 'zap' && c.value ? parseInt(c.value, 10) : null;
  }

  /** Kursor ada di baris lirik: disembunyikan supaya tidak menghalangi (area itu tembus klik). */
  lyricHidden = $state(false);
  /** Lirik di bawah notch atau kapsul (Pengaturan > Appearance). Wajah melayang tetap memakai gelembung di samping. */
  get lyricRow() {
    return ui.lyricsBelow && !this.open && !this.headMode && !news.level && !news.current && features.lyrics && features.lyricsWing && this.wings && lyrics.state.kind === 'synced';
  }

  /** Kapsul di bagian bawah layar: baris lirik pindah ke atasnya supaya tidak keluar layar. */
  get lyricAbove() { return this.pill && this.geo.ay === 'bottom'; }

  /** Baris lirik di samping wajah. Wajah dan gelembungnya satu grup yang dipusatkan di posisi pilihan pengguna. */
  get faceLyric() {
    return this.headMode && features.lyrics && features.lyricsWing && this.wings && lyrics.state.kind === 'synced';
  }
  get lyricGroup() { return this.faceLyric ? 12 + LYRIC_W : 0; }

  get size() {
    if (this.headMode) return { w: HEAD, h: HEAD, r: HEAD / 2 };
    if (this.lyricRow && !this.pill) {
      // Baris lirik menambah tinggi bentuk, dan lebarnya dibuat cukup untuk lirik.
      const base = this.paired ? this.closed.pair : this.closed.media;
      return { w: Math.max(base.w, LYRIC_ROW.w), h: base.h + (this.lyricHidden ? 0 : LYRIC_ROW.h), r: base.r };
    }
    return this.open ? { w: SIZES.open.w * ui.scale, h: SIZES.open.h * ui.scale, r: ui.roundness * ui.scale } : news.level ? this.closed.hud : news.current ? this.closed.card : this.paired ? this.closed.pair : this.live || this.wings ? this.closed.media : this.closed.idle;
  }

  /** Kursor masuk: terbuka setelah jeda (lewat sekilas tidak membuka notch); dengan "buka dengan klik", hanya klik yang membuka. */
  enter() {
    this.hovering = true;
    this.hoverState = true;
    this.openedByAlert = false;
    clearTimeout(this.closeTimer);
    if (this.autoHidden) {
      // Kursor menyentuh tepi: muncul setelah tertahan sebentar, lalu terbuka seperti biasa bila kursor masih di sana.
      clearTimeout(this.revealTimer);
      this.revealTimer = window.setTimeout(() => {
        this.autoHidden = false;
        if (this.hovering && !ui.openOnClick) this.openTimer = window.setTimeout(() => this.show(), ui.hoverDelay);
      }, Math.max(ui.hoverDelay, 120));
      return;
    }
    if (this.open) return;
    if (ui.openOnClick) return;
    clearTimeout(this.openTimer);
    this.openTimer = window.setTimeout(() => this.show(), ui.hoverDelay);
  }

  /** Sedang diseret dengan Alt (mode pill). Klik yang menyusul seretan diabaikan. */
  dragging = $state(false);
  private dragMoved = false;

  /** Mulai seret: hanya mode pill yang tertutup, dengan Alt ditahan. Mengembalikan true bila seretan dimulai. */
  startDrag(): boolean {
    if (!this.pill || this.open || this.dragging) return false;
    clearTimeout(this.openTimer);
    this.dragging = true;
    this.dragMoved = false;
    return true;
  }

  /** Pindahkan pusat pill ke kursor (piksel jendela), dijepit ke batas aman layar. */
  moveDrag(px: number, py: number) {
    if (!this.dragging) return;
    this.dragMoved = true;
    const lim = pillLimits(this.viewport, this.viewportH, ui.pillWidth, SIZES.idle.h, EDGE_MARGIN);
    ui.pillX = Math.min(lim.maxX, Math.max(lim.minX, snapCenter(px / this.viewport, this.viewport)));
    ui.pillY = Math.min(lim.maxY, Math.max(lim.minY, py / this.viewportH));
  }

  /** Selesai seret; true bila pill benar-benar bergeser (posisi perlu disimpan). */
  endDrag(): boolean {
    const moved = this.dragMoved;
    this.dragging = false;
    return moved;
  }

  /** Klik pada notch yang tertutup (mode "buka dengan klik"). */
  click() {
    if (this.open || !ui.openOnClick || this.dragMoved) { this.dragMoved = false; return; }
    this.show();
  }

  private show() {
    this.autoHidden = false;
    this.open = true;
    news.dismiss();
  }

  /** Buka sebentar agar perubahan bentuk (mis. lengkung sudut) terlihat; menutup lagi bila kursor tidak di atasnya. */
  previewShape() {
    this.show();
    clearTimeout(this.closeTimer);
    this.closeTimer = window.setTimeout(() => { if (!this.hovering && !this.pinned) this.open = false; }, 1800);
  }

  togglePinned() {
    if (this.pinned) return this.unpin();
    this.pinned = true;
    this.hovering = true;
    clearTimeout(this.closeTimer);
    this.show();
    void cmd('set_pinned', { on: true });
  }

  unpin() {
    if (!this.pinned) return;
    this.pinned = false;
    void cmd('set_pinned', { on: false });
    this.leave();
  }

  leave() {
    this.hovering = false;
    this.hoverState = false;
    clearTimeout(this.revealTimer);
    clearTimeout(this.openTimer);
    if (this.pinned || news.alert) return;
    clearTimeout(this.closeTimer);
    this.closeTimer = window.setTimeout(() => {
      this.open = false;
    }, ui.closeDelay);
  }

  go(delta: number) { this.select((this.page + delta + ui.pages.length) % ui.pages.length, delta > 0); }

  select(i: number, forward = i > this.page) {
    this.forward = forward;
    this.page = i;
    save('page', i);
  }
}

export const notch = new Notch();
