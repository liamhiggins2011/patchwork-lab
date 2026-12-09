/* clap-smoke: a tiny CLAP host that checks a Patchwork Lab build the way a DAW
 * uses it. Loads the .clap, plays a chord with sample-accurate note events,
 * checks the audio, saves the state, restores it into a second instance and
 * checks that instance sounds the same.
 *
 *   cc -O2 -I<clap>/include tools/clap-smoke.c -ldl -lm -o clap-smoke
 *   ./clap-smoke "$HOME/.clap/Patchwork Lab.clap"
 */
#include <clap/clap.h>
#include <dlfcn.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define SR 48000.0
#define BLOCK 512
#define BLOCKS 200 /* about 2.1 s */

static const void *host_ext(const clap_host_t *h, const char *id) { (void)h; (void)id; return NULL; }
static void host_noop(const clap_host_t *h) { (void)h; }
static const clap_host_t HOST = {
    CLAP_VERSION_INIT, NULL, "clap-smoke", "patchwork-lab", "", "1.0",
    host_ext, host_noop, host_noop, host_noop};

/* ---- input events: one list per block ---- */
typedef struct { clap_event_note_t ev[16]; int n; } evlist;
static uint32_t ev_size(const clap_input_events_t *l) { return ((evlist *)l->ctx)->n; }
static const clap_event_header_t *ev_get(const clap_input_events_t *l, uint32_t i) { return &((evlist *)l->ctx)->ev[i].header; }
static bool out_push(const clap_output_events_t *l, const clap_event_header_t *e) { (void)l; (void)e; return true; }

static void note(evlist *l, uint16_t type, uint32_t t, int16_t key, double vel) {
    clap_event_note_t *e = &l->ev[l->n++];
    memset(e, 0, sizeof *e);
    e->header.size = sizeof *e; e->header.time = t; e->header.space_id = CLAP_CORE_EVENT_SPACE_ID; e->header.type = type;
    e->note_id = -1; e->port_index = 0; e->channel = 0; e->key = key; e->velocity = vel;
}

/* ---- state streams ---- */
typedef struct { char *buf; size_t len, cap, pos; } mem;
static int64_t ow(const clap_ostream_t *s, const void *b, uint64_t n) {
    mem *m = s->ctx;
    if (m->len + n > m->cap) { m->cap = (m->len + n) * 2; m->buf = realloc(m->buf, m->cap); }
    memcpy(m->buf + m->len, b, n); m->len += n; return (int64_t)n;
}
static int64_t ir(const clap_istream_t *s, void *b, uint64_t n) {
    mem *m = s->ctx; size_t left = m->len - m->pos; if (n > left) n = left;
    memcpy(b, m->buf + m->pos, n); m->pos += n; return (int64_t)n;
}

static const clap_plugin_t *make(const clap_plugin_factory_t *f, const char *id) {
    const clap_plugin_t *p = f->create_plugin(f, &HOST, id);
    if (!p || !p->init(p)) { fprintf(stderr, "FAIL: create/init\n"); exit(1); }
    if (!p->activate(p, SR, 1, BLOCK)) { fprintf(stderr, "FAIL: activate\n"); exit(1); }
    p->start_processing(p);
    return p;
}

/* Play C major for 1.5 s; return the audio (stereo, BLOCKS*BLOCK frames). */
static float *play(const clap_plugin_t *p) {
    float *out = calloc(2 * BLOCKS * BLOCK, sizeof(float));
    float l[BLOCK], r[BLOCK];
    float *chans[2] = {l, r};
    clap_audio_buffer_t ob = {0}; ob.data32 = chans; ob.channel_count = 2;
    evlist evs; clap_input_events_t in = {&evs, ev_size, ev_get};
    clap_output_events_t oe = {NULL, out_push};
    for (int b = 0; b < BLOCKS; b++) {
        evs.n = 0;
        if (b == 3) { note(&evs, CLAP_EVENT_NOTE_ON, 100, 60, 0.8); note(&evs, CLAP_EVENT_NOTE_ON, 101, 64, 0.8); note(&evs, CLAP_EVENT_NOTE_ON, 377, 67, 0.8); }
        if (b == 140) { note(&evs, CLAP_EVENT_NOTE_OFF, 7, 60, 0); note(&evs, CLAP_EVENT_NOTE_OFF, 7, 64, 0); note(&evs, CLAP_EVENT_NOTE_OFF, 7, 67, 0); }
        clap_process_t pr = {0};
        pr.steady_time = (int64_t)b * BLOCK; pr.frames_count = BLOCK;
        pr.audio_outputs = &ob; pr.audio_outputs_count = 1; pr.in_events = &in; pr.out_events = &oe;
        if (p->process(p, &pr) == CLAP_PROCESS_ERROR) { fprintf(stderr, "FAIL: process error\n"); exit(1); }
        for (int i = 0; i < BLOCK; i++) { out[2 * (b * BLOCK + i)] = l[i]; out[2 * (b * BLOCK + i) + 1] = r[i]; }
    }
    return out;
}

static double rms(const float *x, int from, int to) {
    double s = 0; for (int i = from; i < to; i++) s += (double)x[i] * x[i]; return sqrt(s / (to - from));
}

int main(int argc, char **argv) {
    if (argc < 2) { fprintf(stderr, "usage: clap-smoke <plugin.clap>\n"); return 2; }
    void *so = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
    if (!so) { fprintf(stderr, "FAIL: dlopen: %s\n", dlerror()); return 1; }
    const clap_plugin_entry_t *entry = dlsym(so, "clap_entry");
    if (!entry || !entry->init(argv[1])) { fprintf(stderr, "FAIL: clap_entry\n"); return 1; }
    const clap_plugin_factory_t *f = entry->get_factory(CLAP_PLUGIN_FACTORY_ID);
    const clap_plugin_descriptor_t *d = f->get_plugin_descriptor(f, 0);
    printf("plugin: %s (%s) v%s, %u in factory\n", d->name, d->id, d->version, f->get_plugin_count(f));

    const clap_plugin_t *a = make(f, d->id);
    const clap_plugin_gui_t *gui = a->get_extension(a, CLAP_EXT_GUI);
    const clap_plugin_note_ports_t *np = a->get_extension(a, CLAP_EXT_NOTE_PORTS);
    printf("gui extension: %s, x11 window api: %s, note input ports: %u\n", gui ? "yes" : "no",
           gui && gui->is_api_supported(a, CLAP_WINDOW_API_X11, false) ? "yes" : "no", np ? np->count(a, true) : 0);

    float *x = play(a);
    int n = 2 * BLOCKS * BLOCK, before = 2 * 3 * BLOCK;
    double pre = rms(x, 0, before), held = rms(x, 2 * 10 * BLOCK, 2 * 130 * BLOCK);
    float peak = 0; int finite = 1;
    for (int i = 0; i < n; i++) { if (!isfinite(x[i])) finite = 0; if (fabsf(x[i]) > peak) peak = fabsf(x[i]); }
    printf("silence before notes: rms %.6f | chord: rms %.4f peak %.3f | finite: %s\n", pre, held, peak, finite ? "yes" : "NO");
    int ok = finite && pre < 1e-6 && held > 0.005 && peak < 1.0;

    /* save state, restore into a fresh instance, compare */
    const clap_plugin_state_t *st = a->get_extension(a, CLAP_EXT_STATE);
    mem m = {0};
    clap_ostream_t os = {&m, ow};
    if (!st || !st->save(a, &os)) { fprintf(stderr, "FAIL: state save\n"); return 1; }
    printf("state saved: %zu bytes\n", m.len);
    const clap_plugin_t *b = make(f, d->id);
    const clap_plugin_state_t *st2 = b->get_extension(b, CLAP_EXT_STATE);
    clap_istream_t is = {&m, ir};
    if (!st2->load(b, &is)) { fprintf(stderr, "FAIL: state load\n"); return 1; }
    /* fresh `a` as reference: reload its own state so both start from a load */
    m.pos = 0;
    const clap_plugin_t *a2 = make(f, d->id);
    st2 = a2->get_extension(a2, CLAP_EXT_STATE);
    st2->load(a2, &is);
    float *y = play(b), *z = play(a2);
    double diff = 0; for (int i = 0; i < n; i++) diff = fmax(diff, fabs((double)y[i] - z[i]));
    printf("restored instance vs reference: max difference %.2g\n", diff);
    ok = ok && diff < 1e-6;

    const clap_plugin_t *ps[3] = {a, b, a2};
    for (int i = 0; i < 3; i++) { ps[i]->stop_processing(ps[i]); ps[i]->deactivate(ps[i]); ps[i]->destroy(ps[i]); }
    entry->deinit();
    printf(ok ? "PASS\n" : "FAIL\n");
    return ok ? 0 : 1;
}
