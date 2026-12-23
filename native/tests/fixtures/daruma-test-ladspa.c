/* A tiny stereo gain LADSPA effect used by the host tests. It is not built by
 * Cargo and not shipped; build it with:
 *   cc -shared -fPIC -o /tmp/libdaruma-test-ladspa.so native/tests/fixtures/daruma-test-ladspa.c
 */
#include <stdlib.h>

typedef void *LADSPA_Handle;

typedef struct {
  int HintDescriptor;
  float LowerBound;
  float UpperBound;
} LADSPA_PortRangeHint;

typedef struct LADSPA_Descriptor {
  unsigned long UniqueID;
  const char *Label;
  int Properties;
  const char *Name;
  const char *Maker;
  const char *Copyright;
  unsigned long PortCount;
  const int *PortDescriptors;
  const LADSPA_PortRangeHint *PortRangeHints;
  void *ImplementationData;
  LADSPA_Handle (*instantiate)(const struct LADSPA_Descriptor *Descriptor,
                               unsigned long SampleRate);
  void (*connect_port)(LADSPA_Handle Instance, unsigned long Port,
                       float *DataLocation);
  void (*activate)(LADSPA_Handle Instance);
  void (*run)(LADSPA_Handle Instance, unsigned long SampleCount);
  void (*run_adding)(LADSPA_Handle Instance, unsigned long SampleCount);
  void (*set_run_adding_gain)(LADSPA_Handle Instance, float Gain);
  void (*deactivate)(LADSPA_Handle Instance);
  void (*cleanup)(LADSPA_Handle Instance);
} LADSPA_Descriptor;

enum { PORT_INPUT = 0x1, PORT_OUTPUT = 0x2, PORT_CONTROL = 0x4, PORT_AUDIO = 0x8 };
enum {
  HINT_BOUNDED_BELOW = 0x1,
  HINT_BOUNDED_ABOVE = 0x2,
  HINT_DEFAULT_1 = 0x240
};

typedef struct {
  float gain;
  float *in_l;
  float *in_r;
  float *out_l;
  float *out_r;
  float *gain_port;
} Gain;

static const int ports[5] = {
  PORT_INPUT | PORT_AUDIO,
  PORT_INPUT | PORT_AUDIO,
  PORT_OUTPUT | PORT_AUDIO,
  PORT_OUTPUT | PORT_AUDIO,
  PORT_INPUT | PORT_CONTROL
};

static const LADSPA_PortRangeHint hints[5] = {
  { 0, 0.0f, 0.0f },
  { 0, 0.0f, 0.0f },
  { 0, 0.0f, 0.0f },
  { 0, 0.0f, 0.0f },
  { HINT_BOUNDED_BELOW | HINT_BOUNDED_ABOVE | HINT_DEFAULT_1, 0.0f, 2.0f }
};

static LADSPA_Handle instantiate(const struct LADSPA_Descriptor *d, unsigned long sr) {
  (void)d;
  (void)sr;
  Gain *g = (Gain *)calloc(1, sizeof(Gain));
  if (g) g->gain = 1.0f;
  return g;
}

static void connect_port(LADSPA_Handle h, unsigned long port, float *data) {
  Gain *g = (Gain *)h;
  switch (port) {
    case 0: g->in_l = data; break;
    case 1: g->in_r = data; break;
    case 2: g->out_l = data; break;
    case 3: g->out_r = data; break;
    case 4: g->gain_port = data; break;
    default: break;
  }
}

static void run(LADSPA_Handle h, unsigned long n) {
  Gain *g = (Gain *)h;
  float gain = g->gain_port ? *g->gain_port : g->gain;
  for (unsigned long i = 0; i < n; i++) {
    g->out_l[i] = g->in_l[i] * gain;
    g->out_r[i] = g->in_r[i] * gain;
  }
}

static void cleanup(LADSPA_Handle h) { free(h); }

static const LADSPA_Descriptor descriptor = {
  90001, "daruma-test-gain", 0, "Daruma Test Gain", "Daruma", "GPL",
  5, ports, hints, 0,
  instantiate, connect_port, 0, run, 0, 0, 0, cleanup
};

const LADSPA_Descriptor *ladspa_descriptor(unsigned long index) {
  return index == 0 ? &descriptor : 0;
}
