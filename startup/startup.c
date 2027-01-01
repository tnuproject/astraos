// The choice of the system, on a computer that has several: the firmware
// starts this, and this starts one of them. It is on our own startup partition
// (\EFI\astraOS\startup.efi) next to
//   systems   what there is to choose, written by astrad (astrad/src/start.rs)
//   art       tiles, icons and letters (crates/gfx/examples/bootart.rs)
// With nothing to choose it asks nothing. The one that was used last starts by
// itself after a few seconds: Windows restarts a few times when it updates.
//
// Windows' BitLocker looks at how the computer was started, and asks for the
// recovery key when something came before it. If there is such a disk, Windows
// is not started from here: the firmware is told to do it, and the computer
// restarts.
#include "efi.h"
static u16 low(u16 c) { return c >= 'A' && c <= 'Z' ? c + 32 : c; }

// ------------------------------------------------------------------ files

/// A whole file; its end is followed by zeros.
static u8 *load(File *root, const u16 *name, u64 *size) {
    File *f = NULL; if (ERR(root->open(root, &f, name, 1, 0))) return NULL;
    u64 cap = 1 << 16, n = 0; u8 *b = room(cap);
    while (b) { u64 k = cap - n; if (ERR(f->read(f, &k, b + n))) { bs->free(b); b = NULL; break; } if (!k) break; n += k; if (n == cap) { u8 *c = cap < 1 << 26 ? room(cap * 2) : NULL; if (c) memcpy(c, b, n); bs->free(b); b = c; cap *= 2; } }
    f->close(f); if (size) *size = n; return b;
}
/// The GUID of the partition a handle is, or nothing.
static const u8 *part_of(const Node *n) { for (int i = 0; i < 64 && n && n->type != 0x7f && length(n) >= 4; i++, n = (const Node *)((const u8 *)n + length(n))) if (n->type == 4 && n->sub == 1 && length(n) >= 42 && ((const u8 *)n)[41] == 2) return (const u8 *)n + 24; return NULL; }

// ------------------------------------------------------------------ what there is

typedef struct { u16 name[48]; u32 icon; u16 path[160]; u8 part[16]; u8 own; Handle dev; const Node *way; } System;
static System all[8]; static int many; static u64 seconds = 5;
static int hexed(u8 c) { return c >= '0' && c <= '9' ? c - '0' : (c | 32) >= 'a' && (c | 32) <= 'f' ? (c | 32) - 'a' + 10 : -1; }
/// As it is written (8-4-4-4-12) into the order it has on the disk.
static int guid(const u8 *s, u8 *o) { static const u8 AT[16] = {3, 2, 1, 0, 5, 4, 7, 6, 8, 9, 10, 11, 12, 13, 14, 15}; for (int i = 0; i < 16; i++) { while (*s == '-') s++; int a = hexed(s[0]), b = a < 0 ? -1 : hexed(s[1]); if (b < 0) return 0; o[AT[i]] = (u8)(a << 4 | b); s += 2; } return 1; }
/// Lines of  icon TAB partition (or "-": this one) TAB path TAB name;  and  wait TAB seconds
static void parse(const u8 *s, Handle own) {
    while (*s) {
        const u8 *f[4] = {s, NULL, NULL, NULL}; u32 n[4] = {0}; int k = 0;
        for (; *s && *s != '\n'; s++) { if (*s == '\t' && k < 3) { f[++k] = s + 1; continue; } if (*s != '\r') n[k]++; }
        if (*s) s++;
        if (k == 1 && n[0] == 4 && !memcmp(f[0], "wait", 4)) { seconds = 0; for (u32 i = 0; i < n[1] && f[1][i] >= '0' && f[1][i] <= '9' && seconds < 1000; i++) seconds = seconds * 10 + f[1][i] - '0'; continue; }
        if (k != 3 || many == 8) continue;
        System *y = &all[many]; memset(y, 0, sizeof *y);
        y->icon = n[0] == 5 && !memcmp(f[0], "astra", 5) ? 2 : n[0] == 7 && !memcmp(f[0], "windows", 7) ? 3 : n[0] == 5 && !memcmp(f[0], "linux", 5) ? 4 : 5;
        if (n[1] == 1 && *f[1] == '-') { y->own = 1; y->dev = own; } else if (!guid(f[1], y->part)) continue;
        for (u32 i = 0; i < n[2] && i < 159; i++) y->path[i] = f[2][i] == '/' ? '\\' : f[2][i];
        int o = 0; for (u32 i = 0; i < n[3] && o < 47; i++) { u8 c = f[3][i]; if (c < 0x80) y->name[o++] = c; else if ((c & 0xe0) == 0xc0 && i + 1 < n[3]) y->name[o++] = (c & 31) << 6 | (f[3][++i] & 63); }
        many++;
    }
}
/// Those whose disk is there now.
static void look(void) {
    u64 n = 0; Handle *h = NULL; bs->all(2, &FILES, NULL, &n, &h);
    int k = 0;
    for (int i = 0; i < many; i++) {
        System *y = &all[i];
        for (u64 j = 0; j < n && !y->dev; j++) { const Node *w = NULL; if (ERR(bs->handle(h[j], &PATH, (void **)&w))) continue; const u8 *p = part_of(w); if (p && !memcmp(p, y->part, 16)) y->dev = h[j]; }
        if (!y->dev || ERR(bs->handle(y->dev, &PATH, (void **)&y->way))) continue;
        File *r = volume(y->dev), *f = NULL; if (!r) continue; Status s = r->open(r, &f, y->path, 1, 0); if (!ERR(s)) f->close(f); r->close(r); if (ERR(s)) continue;
        const u8 *p = part_of(y->way); if (p) memcpy(y->part, p, 16);
        if (k != i) memcpy(&all[k], y, sizeof *y); k++;
    }
    many = k;
}

// ------------------------------------------------------------------ to start one

/// Does a disk here belong to BitLocker?
static int locked(void) {
    u64 n = 0; Handle *h = NULL; if (ERR(bs->all(2, &BLOCKS, NULL, &n, &h))) return 0; int yes = 0;
    for (u64 i = 0; i < n && !yes; i++) { Disk *d = NULL; if (ERR(bs->handle(h[i], &BLOCKS, (void **)&d)) || !d->media->present || !d->media->logical || d->media->size > 65536) continue; u8 *b = room(d->media->size + 4096); if (!b) break; u8 *a = (u8 *)(((u64)b + 4095) & ~4095ull); if (!ERR(d->read(d, d->media->id, 0, d->media->size, a))) yes = !memcmp(a + 3, "-FVE-FS-", 8); bs->free(b); }
    return yes;
}
/// The firmware starts this one next, by itself. Comes back if it does not know it.
static void by_firmware(System *y) {
    static u8 v[4096]; static u16 order[512]; u64 n = sizeof order; u32 at; if (ERR(rs->get(L"BootOrder", &GLOBAL, &at, &n, order))) return; n /= 2;
    // (the name of the file is what the path ends with)
    const u16 *f = y->path; for (const u16 *p = f; *p; p++) if (*p == '\\') f = p + 1; u32 fl = 0; while (f[fl]) fl++;
    for (u64 i = 0; i < n; i++) {
        u16 name[9] = L"Boot0000"; for (int k = 0; k < 4; k++) name[7 - k] = L"0123456789ABCDEF"[order[i] >> k * 4 & 15];
        u64 l = sizeof v; if (ERR(rs->get(name, &GLOBAL, &at, &l, v))) continue; int part = 0, file = 0;
        for (u64 a = 6; a + 16 <= l && !part; a++) part = !memcmp(v + a, y->part, 16);
        for (u64 a = 6; a + fl * 2 <= l && !file; a++) { u32 k = 0; while (k < fl && low(v[a + k * 2] | v[a + k * 2 + 1] << 8) == low(f[k])) k++; file = k == fl; }
        if (!part || !file) continue;
        if (ERR(rs->set(L"BootNext", &GLOBAL, 7, 2, &order[i]))) return; rs->reset(0, 0, 0, NULL);
    }
}
static void go(System *y) {
    if (y->icon == 3 && locked()) by_firmware(y);
    u32 a = 0, c = 0; for (const Node *n = y->way; n->type != 0x7f && length(n) >= 4; n = (const Node *)((const u8 *)n + length(n))) a += length(n); while (y->path[c]) c++;
    u8 *w = room(a + c * 2 + 16); if (!w) return; memcpy(w, y->way, a); u32 l = 4 + c * 2 + 2; u8 *p = w + a; p[0] = 4; p[1] = 4; p[2] = (u8)l; p[3] = (u8)(l >> 8); memcpy(p + 4, y->path, c * 2 + 2); p += l; p[0] = 0x7f; p[1] = 0xff; p[2] = 4; p[3] = 0;
    Handle h = NULL; Status s = bs->load(0, me, w, NULL, 0, &h); bs->free(w); if (ERR(s)) { if (h) bs->unload(h); return; }
    bs->dog(300, 0, 0, NULL); bs->start(h, NULL, NULL); bs->dog(0, 0, 0, NULL);
}

// ------------------------------------------------------------------ the picture

typedef struct { u32 id; u16 w, h; i16 x, y; u16 adv, pad; u32 off; } Art; // id: scale << 24 | kind << 16 | which
static u8 *art; static Gop *gop; static u32 *px; static i32 W, H, k = 1;
static const Art *piece(u32 kind, u32 which) { u32 n = *(u32 *)(art + 8); const Art *a = (const Art *)(art + 12); for (u32 i = 0; i < n; i++) if (a[i].id == ((u32)k << 24 | kind << 16 | which)) return a + i; return NULL; }
static u32 over(u32 d, u32 r, u32 g, u32 b, u32 a) { u32 n = 255 - a; return (r + ((d >> 16 & 255) * n + 127) / 255) << 16 | (g + ((d >> 8 & 255) * n + 127) / 255) << 8 | (b + ((d & 255) * n + 127) / 255); }
/// A picture (its colours have their alpha in them), or a letter in one colour.
static void put(const Art *a, i32 x, i32 y, u32 ink) {
    if (!a) return; const u8 *s = art + a->off;
    for (i32 j = 0; j < a->h; j++) for (i32 i = 0; i < a->w; i++) { i32 X = x + i, Y = y + j; if (X < 0 || Y < 0 || X >= W || Y >= H) continue; u32 *d = &px[(u64)Y * W + X];
        if (ink) { u32 v = s[(u64)j * a->w + i]; if (v) *d = over(*d, (ink >> 16 & 255) * v / 255, (ink >> 8 & 255) * v / 255, (ink & 255) * v / 255, v); } else { const u8 *p = s + ((u64)j * a->w + i) * 4; if (p[3]) *d = over(*d, p[2], p[1], p[0], p[3]); } }
}
static i32 wide(const u16 *t) { i32 w = 0; for (; *t; t++) { const Art *a = piece(1, *t); if (a) w += a->adv; } return w / 16; }
static void letters(const u16 *t, i32 x, i32 y, u32 ink) { i32 at = x * 16; for (; *t; t++) { const Art *a = piece(1, *t); if (!a) continue; put(a, (at + 8) / 16 + a->x, y + a->y, ink); at += a->adv; } }
static void bar(i32 x, i32 y, i32 w, i32 h, u32 c) { for (i32 j = y; j < y + h; j++) for (i32 i = x; i < x + w; i++) if (i >= 0 && j >= 0 && i < W && j < H) px[(u64)j * W + i] = c; }
static i32 bx, by; // where the time is shown
static void draw(int on) {
    memset(px, 0, (u64)W * H * 4); const Art *t = piece(0, 0); if (!t) return; i32 gap = 28 * k, row = many * t->w + (many - 1) * gap, x = (W - row) / 2, y = (H - t->h) / 2 - 20 * k;
    for (int i = 0; i < many; i++, x += t->w + gap) {
        put(piece(0, i == on), x, y, 0); const Art *c = piece(0, all[i].icon); if (c) put(c, x + (t->w - c->w) / 2, y + (t->h - c->h) / 2, 0);
        u16 n[48]; memcpy(n, all[i].name, sizeof n); u32 l = 0; while (n[l]) l++; while (l > 4 && wide(n) > t->w + gap - 8 * k) { n[--l] = 0; n[l - 1] = 0x2026; }
        letters(n, x + (t->w - wide(n)) / 2, y + t->h + 16 * k, i == on ? 0xffffff : 0x9a9aa2);
        if (i == on) { bx = x + (t->w - 64 * k) / 2; by = y + t->h + 50 * k; }
    }
}
static void show(void) { gop->blt(gop, px, 2, 0, 0, 0, 0, W, H, (u64)W * 4); }
/// How much of the time is still there, of 1000; below 0: nobody waits any more.
static void line(i32 left) { if (!px || by <= 0 || by + 3 * k > H) return; bar(bx, by, 64 * k, 3 * k, left < 0 ? 0 : 0x2a2a30); if (left > 0) bar(bx, by, 64 * k * left / 1000, 3 * k, 0xff0084); gop->blt(gop, px, 2, bx, by, bx, by, 64 * k, 3 * k, (u64)W * 4); }

Status API EfiMain(Handle image, Sys *s) {
    sys = s; bs = s->boot; rs = s->run; me = image; bs->dog(0, 0, 0, NULL);
    Image *im = NULL; if (ERR(bs->handle(image, &LOADED, (void **)&im))) return 1ull << 63 | 1; File *root = volume(im->dev); if (!root) return 1ull << 63 | 14;
    u8 *t = load(root, L"\\EFI\\astraOS\\systems", NULL); if (t) parse(t, im->dev); art = load(root, L"\\EFI\\astraOS\\art", NULL); root->close(root); look();
    if (!many) return 1ull << 63 | 14; // (the firmware goes on with the next in its list)
    if (many == 1) { go(&all[0]); return 1ull << 63 | 14; }
    // the one of last time, by its partition
    u8 last[16]; u64 n = 16; u32 at; int on = 0; if (!ERR(rs->get(L"AstraLast", &OURS, &at, &n, last)) && n == 16) for (int i = 0; i < many; i++) if (!memcmp(last, all[i].part, 16)) on = i;
    if (!art || memcmp(art, "ASTART1\n", 8) || ERR(bs->proto1(&GOP, NULL, (void **)&gop))) gop = NULL;
    if (gop) { W = gop->mode->info->w; H = gop->mode->info->h; k = H >= 1300 && W >= 2000 ? 2 : 1; px = room((u64)W * H * 4); if (!px) gop = NULL; }
    if (sys->out) sys->out->cursor(sys->out, 0);
    In *in = sys->in; Key key; while (!ERR(in->read(in, &key))) {}
    // steps of a fiftieth of a second; without a picture nobody can choose
    i64 full = gop ? (i64)seconds * 50 : 0, left = full; void *ev[2] = {in->wait, NULL}; bs->event(0x80000000u, 0, NULL, NULL, &ev[1]); bs->timer(ev[1], 1, 200000);
    for (int seen = -1;;) {
        int start = 0;
        if (gop) { if (seen != on) { draw(on); show(); seen = on; } line(left < 0 || !full ? -1 : (i32)(left * 1000 / full)); }
        if (full && left == 0) start = 1; else if (!gop) start = 1; else {
            u64 i = 0; if (ERR(bs->wait(2, ev, &i))) { bs->stall(20000); i = 1; }
            if (i == 1) { if (left > 0) left--; }
            while (!ERR(in->read(in, &key))) { left = -1;
                if (key.scan == 3) on = (on + 1) % many; else if (key.scan == 4) on = (on + many - 1) % many; else if (key.ch == 9) on = (on + 1) % many; else if (key.ch == 13 || key.ch == ' ') start = 1;
                else if (key.ch >= '1' && key.ch < '1' + many) { on = key.ch - '1'; start = 1; }
                // Esc is for our Recovery Tool, which looks at the key itself
                else if (key.scan == 23) for (int j = 0; j < many; j++) if (all[j].icon == 2) { on = j; start = 1; break; } }
        }
        if (!start) continue;
        if (n != 16 || memcmp(last, all[on].part, 16)) { rs->set(L"AstraLast", &OURS, 7, 16, all[on].part); memcpy(last, all[on].part, 16); n = 16; }
        if (gop) { memset(px, 0, (u64)W * H * 4); show(); }
        go(&all[on]);
        // it came back: what else is there?
        left = -1; seen = -1; if (!gop) return 1ull << 63 | 14;
    }
}
