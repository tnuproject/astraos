// What the programs of this folder know of UEFI, and the few functions every one of them needs.
#pragma once
typedef unsigned char u8; typedef unsigned short u16; typedef unsigned u32; typedef unsigned long long u64; typedef short i16; typedef int i32; typedef long long i64;
typedef u64 Status; typedef void *Handle; typedef struct { u32 a; u16 b, c; u8 d[8]; } Guid;
#define API __attribute__((ms_abi))
#define ERR(s) ((s) >> 63)
#define NULL ((void *)0)

typedef struct { u64 sig; u32 rev, size, crc, res; } Head;
typedef struct { u16 scan, ch; } Key;
typedef struct In { Status (API *reset)(struct In *, u8); Status (API *read)(struct In *, Key *); void *wait; } In;
typedef struct Out { void *reset, *print, *test, *query, *mode, *attr, *clear, *pos; Status (API *cursor)(struct Out *, u8); } Out;
typedef struct { u16 year; u8 mon, day, h, m, s, p; u32 ns; i16 zone; u8 dst, p2; } Time;
typedef struct { Head h; void *t[4], *map, *ptr;
    Status (API *get)(const u16 *, const Guid *, u32 *, u64 *, void *); void *next; Status (API *set)(const u16 *, const Guid *, u32, u64, const void *);
    void *mono; void (API *reset)(u32, Status, u64, void *); } Run;
typedef struct { Head h; void *tpl[2], *pages[3];
    Status (API *alloc)(u32, u64, void **); Status (API *free)(void *);
    Status (API *event)(u32, u64, void *, void *, void **); Status (API *timer)(void *, u32, u64); Status (API *wait)(u64, void **, u64 *); void *signal; Status (API *close)(void *); void *check;
    void *proto[3]; Status (API *handle)(Handle, const Guid *, void **); void *res, *notify; Status (API *locate)(u32, const Guid *, void *, u64 *, Handle *); void *devpath, *conf;
    Status (API *load)(u8, Handle, void *, void *, u64, Handle *); Status (API *start)(Handle, u64 *, u16 **); void *exit; Status (API *unload)(Handle); void *leave;
    void *count; Status (API *stall)(u64); Status (API *dog)(u64, u64, u64, u16 *);
    void *conn[2], *open[3], *per; Status (API *all)(u32, const Guid *, void *, u64 *, Handle **); Status (API *proto1)(const Guid *, void *, void **); } Boot;
typedef struct { Head h; u16 *vendor; u32 rev; Handle hin; In *in; Handle hout; Out *out; Handle herr; Out *err; Run *run; Boot *boot; } Sys;
typedef struct File { u64 rev; Status (API *open)(struct File *, struct File **, const u16 *, u64, u64); Status (API *close)(struct File *); void *del; Status (API *read)(struct File *, u64 *, void *); } File;
typedef struct Fs { u64 rev; Status (API *open)(struct Fs *, File **); } Fs;
typedef struct { u8 type, sub, len[2]; } Node;
typedef struct { u32 rev; Handle parent; Sys *sys; Handle dev; Node *file; } Image;
typedef struct { u32 ver, w, h, fmt, masks[4], line; } Info;
typedef struct { u32 max, mode; Info *info; u64 size; u64 base, bytes; } Mode;
typedef struct Gop { void *query, *set; Status (API *blt)(struct Gop *, u32 *, u32, u64, u64, u64, u64, u64, u64, u64); Mode *mode; } Gop;
typedef struct { u32 id; u8 removable, present, logical, ro, cache; u32 size, align; u64 last; } Media;
typedef struct Disk { u64 rev; Media *media; void *reset; Status (API *read)(struct Disk *, u32, u64, u64, void *); } Disk;

__attribute__((unused)) static const Guid LOADED = {0x5b1b31a1, 0x9562, 0x11d2, {0x8e, 0x3f, 0, 0xa0, 0xc9, 0x69, 0x72, 0x3b}}, FILES = {0x964e5b22, 0x6459, 0x11d2, {0x8e, 0x39, 0, 0xa0, 0xc9, 0x69, 0x72, 0x3b}},
    PATH = {0x09576e91, 0x6d3f, 0x11d2, {0x8e, 0x39, 0, 0xa0, 0xc9, 0x69, 0x72, 0x3b}}, GOP = {0x9042a9de, 0x23dc, 0x4a38, {0x96, 0xfb, 0x7a, 0xde, 0xd0, 0x80, 0x51, 0x6a}},
    BLOCKS = {0x964e5b21, 0x6459, 0x11d2, {0x8e, 0x39, 0, 0xa0, 0xc9, 0x69, 0x72, 0x3b}}, GLOBAL = {0x8be4df61, 0x93ca, 0x11d2, {0xaa, 0x0d, 0, 0xe0, 0x98, 0x03, 0x2b, 0x8c}},
    OURS = {0xa57a0500, 0x2705, 0x4b0b, {0x9a, 0x51, 0x61, 0x73, 0x74, 0x72, 0x61, 0x31}};

__attribute__((unused)) static Sys *sys; static Boot *bs; __attribute__((unused)) static Run *rs; static Handle me;

void *memset(void *d, int c, u64 n) { u8 *p = d; while (n--) *p++ = (u8)c; return d; }
void *memcpy(void *d, const void *s, u64 n) { u8 *p = d; const u8 *q = s; while (n--) *p++ = *q++; return d; }
int memcmp(const void *a, const void *b, u64 n) { const u8 *p = a, *q = b; for (; n; n--, p++, q++) if (*p != *q) return *p - *q; return 0; }
__attribute__((unused)) static void *room(u64 n) { void *p = NULL; if (ERR(bs->alloc(4, n + 16, &p))) return NULL; memset(p, 0, n + 16); return p; }
__attribute__((unused)) static File *volume(Handle h) { Fs *fs = NULL; File *r = NULL; if (ERR(bs->handle(h, &FILES, (void **)&fs)) || ERR(fs->open(fs, &r))) return NULL; return r; }
__attribute__((unused)) static u32 length(const Node *n) { return n->len[0] | n->len[1] << 8; }
