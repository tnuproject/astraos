// What the firmware starts from our USB drive (\EFI\BOOT\BOOTX64.EFI there).
//
// The boot loader (Limine) asks the firmware which partition it came from, and
// looks for its configuration on that disk. Not every firmware has an answer it
// understands: a Mac starts it from the part of the drive that is HFS+, or
// OpenCore does, and then it looks on the disk in the computer and says
// "config file not found", or waits behind a black screen. So this looks for
// the drive by what is on it, and starts the boot loader, which lies in this
// program, as if it had come from there.
//
// Where somebody has copied the files onto a drive of their own, there is no
// such drive: then it is started the way it always was.
#include "efi.h"

__asm__(".section .rdata,\"dr\"\n.globl inside\n.balign 16\ninside:\n.incbin \"" LOADER "\"\n.globl inside_end\ninside_end:\n.byte 0\n.text\n");
extern const u8 inside[], inside_end[];

static int ended(const Node *n) { return n->type == 0x7f || length(n) < 4; }
/// The bytes of a way without its end.
static u32 whole(const Node *w) { u32 n = 0; while (n < 4096 && !ended((const Node *)((const u8 *)w + n))) n += length((const Node *)((const u8 *)w + n)); return n; }
/// Is this a whole drive with our disc on it? (The name of a disc is at byte 32808, filled up with spaces.)
static int ours(Handle h) {
    Disk *d = NULL; if (ERR(bs->handle(h, &BLOCKS, (void **)&d)) || !d || !d->media || d->media->logical || !d->media->present || d->media->size < 512 || d->media->size > 4096) return 0;
    u64 z = d->media->size, at = 32768 / z; u8 *b = room(8192 + 4096); if (!b) return 0; u8 *p = (u8 *)(((u64)b + 4095) & ~4095ull);
    int ok = d->media->last > at + 8 && !ERR(d->read(d, d->media->id, at, 4096, p)) && p[0] == 1 && !memcmp(p + 1, "CD001", 5) && !memcmp(p + 40, "ASTRAOS ", 8);
    bs->free(b); return ok;
}
/// Does our own volume have what the boot loader needs, in a form that it reads too?
static int here(Handle h) {
    Disk *d = NULL; if (!h || ERR(bs->handle(h, &BLOCKS, (void **)&d)) || !d || !d->media || d->media->size < 512 || d->media->size > 4096) return 0;
    u8 *b = room(8192); if (!b) return 0; u8 *p = (u8 *)(((u64)b + 4095) & ~4095ull); int fat = !ERR(d->read(d, d->media->id, 0, 4096, p)) && (!memcmp(p + 54, "FAT", 3) || !memcmp(p + 82, "FAT", 3)); bs->free(b); if (!fat) return 0;
    File *r = volume(h), *f = NULL; if (!r) return 0; int ok = !ERR(r->open(r, &f, L"\\boot\\limine\\limine.conf", 1, 0)); if (ok) f->close(f); r->close(r); return ok;
}

Status API EfiMain(Handle image, Sys *s) {
    sys = s; bs = s->boot; me = image; Image *im = NULL; if (ERR(bs->handle(image, &LOADED, (void **)&im))) im = NULL;
    Handle own = im ? im->dev : NULL, from = own; const Node *mine = NULL; if (own) bs->handle(own, &PATH, (void **)&mine);
    if (!here(own)) {
        Handle *l = NULL; u64 n = 0; if (ERR(bs->all(2, &BLOCKS, NULL, &n, &l))) n = 0;
        // (with two such drives: the one that this was started from, if that can be told)
        for (u64 i = 0, found = 0; i < n; i++) { if (!ours(l[i])) continue; const Node *w = NULL; bs->handle(l[i], &PATH, (void **)&w); u32 k = w ? whole(w) : 0; int same = k && mine && whole(mine) >= k && !memcmp(w, mine, k); if (same || !found) from = l[i]; found = 1; if (same) break; }
    }
    const Node *w = NULL; if (from) bs->handle(from, &PATH, (void **)&w);
    static const u16 NAME[] = L"\\EFI\\BOOT\\LIMINE.EFI"; u32 k = w ? whole(w) : 0; u8 *way = room(k + sizeof NAME + 8); if (!way) return 1ull << 63 | 9;
    if (k) memcpy(way, w, k); way[k] = 4; way[k + 1] = 4; way[k + 2] = (sizeof NAME + 4) & 255; way[k + 3] = (sizeof NAME + 4) >> 8; memcpy(way + k + 4, NAME, sizeof NAME); u8 *e = way + k + 4 + sizeof NAME; e[0] = 0x7f; e[1] = 0xff; e[2] = 4; e[3] = 0;
    Handle h = NULL; Status r = bs->load(0, me, way, (void *)inside, (u64)(inside_end - inside), &h); if (ERR(r)) { if (h) bs->unload(h); return r; }
    // (some say that what came out of memory came from nowhere)
    Image *to = NULL; if (!ERR(bs->handle(h, &LOADED, (void **)&to)) && to) { to->dev = from; if (!to->file || !k) to->file = (Node *)(way + k); }
    return bs->start(h, NULL, NULL);
}
