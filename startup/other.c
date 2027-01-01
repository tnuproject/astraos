// Only to try something out (tools/tryiso.py --elsewhere): a program on another
// disk that starts what is beside it out of memory and does not say where it
// came from, as OpenCore does on a Mac. The boot loader alone then looks for its
// configuration on the wrong disk; startup/find.c has to find the drive.
#include "efi.h"
Status API EfiMain(Handle image, Sys *s) {
    static const Node END = {0x7f, 0xff, {4, 0}}; sys = s; bs = s->boot; me = image; Image *im = NULL, *to = NULL; File *r, *f = NULL; Handle h = NULL; u64 n = 4 << 20; u8 *b = room(n);
    if (!b || ERR(bs->handle(image, &LOADED, (void **)&im)) || !(r = volume(im->dev)) || ERR(r->open(r, &f, L"\\started.efi", 1, 0)) || ERR(f->read(f, &n, b))) return 1ull << 63 | 14;
    Status e = bs->load(0, me, (void *)&END, b, n, &h); if (ERR(e)) return e;
    if (!ERR(bs->handle(h, &LOADED, (void **)&to)) && to) to->dev = NULL;
    return bs->start(h, NULL, NULL);
}
