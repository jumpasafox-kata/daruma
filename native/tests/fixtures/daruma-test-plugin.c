// A minimal CLAP instrument with an X11 editor.
//
// It exists for the Linux host test: it loads like a real CLAP, reports an
// `x11` GUI, creates a child window inside the host frame, and renders silence.
// Build it with scripts/clap-fixture.sh, which pins the official CLAP headers
// (release 1.2.10) and checks the download:
//   sh scripts/clap-fixture.sh /tmp/plugins

#include <clap/clap.h>
#include <X11/Xlib.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
    clap_plugin_t plugin;
    Display *display;
    Window parent;
    Window child;
    uint32_t width;
    uint32_t height;
} test_plugin;

static bool plugin_init(const clap_plugin_t *p) { (void)p; return true; }
static void plugin_destroy(const clap_plugin_t *p) { free((void *)p); }
static bool plugin_activate(const clap_plugin_t *p, double sr, uint32_t min, uint32_t max) {
    (void)p; (void)sr; (void)min; (void)max; return true;
}
static void plugin_deactivate(const clap_plugin_t *p) { (void)p; }
static bool plugin_start(const clap_plugin_t *p) { (void)p; return true; }
static void plugin_stop(const clap_plugin_t *p) { (void)p; }
static void plugin_reset(const clap_plugin_t *p) { (void)p; }

static clap_process_status plugin_process(const clap_plugin_t *p, const clap_process_t *process) {
    (void)p;
    for (uint32_t i = 0; i < process->audio_outputs_count; i++) {
        clap_audio_buffer_t *buf = &process->audio_outputs[i];
        if (buf->data32) {
            for (uint32_t ch = 0; ch < buf->channel_count; ch++) {
                if (buf->data32[ch]) memset(buf->data32[ch], 0, process->frames_count * sizeof(float));
            }
        }
    }
    return CLAP_PROCESS_CONTINUE;
}

static bool gui_is_api_supported(const clap_plugin_t *p, const char *api, bool floating) {
    (void)p;
    return !floating && strcmp(api, CLAP_WINDOW_API_X11) == 0;
}
static bool gui_get_preferred_api(const clap_plugin_t *p, const char **api, bool *floating) {
    (void)p;
    *api = CLAP_WINDOW_API_X11;
    *floating = false;
    return true;
}
static bool gui_create(const clap_plugin_t *p, const char *api, bool floating) {
    (void)p;
    return !floating && strcmp(api, CLAP_WINDOW_API_X11) == 0;
}
static void gui_destroy(const clap_plugin_t *p) {
    test_plugin *self = (test_plugin *)p->plugin_data;
    if (self->child) {
        XDestroyWindow(self->display, self->child);
        XFlush(self->display);
        self->child = 0;
    }
    if (self->display) {
        XCloseDisplay(self->display);
        self->display = NULL;
    }
}
static bool gui_set_scale(const clap_plugin_t *p, double scale) { (void)p; (void)scale; return true; }
static bool gui_get_size(const clap_plugin_t *p, uint32_t *w, uint32_t *h) {
    test_plugin *self = (test_plugin *)p->plugin_data;
    *w = self->width;
    *h = self->height;
    return true;
}
static bool gui_can_resize(const clap_plugin_t *p) { (void)p; return false; }
static bool gui_get_resize_hints(const clap_plugin_t *p, clap_gui_resize_hints_t *hints) {
    (void)p; (void)hints; return false;
}
static bool gui_adjust_size(const clap_plugin_t *p, uint32_t *w, uint32_t *h) {
    (void)p; (void)w; (void)h; return true;
}
static bool gui_set_size(const clap_plugin_t *p, uint32_t w, uint32_t h) {
    test_plugin *self = (test_plugin *)p->plugin_data;
    self->width = w;
    self->height = h;
    if (self->child) {
        XResizeWindow(self->display, self->child, w, h);
        XFlush(self->display);
    }
    return true;
}
static bool gui_set_parent(const clap_plugin_t *p, const clap_window_t *window) {
    test_plugin *self = (test_plugin *)p->plugin_data;
    if (!window || strcmp(window->api, CLAP_WINDOW_API_X11) != 0) return false;
    self->display = XOpenDisplay(NULL);
    if (!self->display) return false;
    self->parent = (Window)window->x11;
    self->child = XCreateSimpleWindow(
        self->display, self->parent, 0, 0, self->width, self->height, 0,
        BlackPixel(self->display, DefaultScreen(self->display)),
        BlackPixel(self->display, DefaultScreen(self->display)));
    if (!self->child) return false;
    XStoreName(self->display, self->child, "Daruma Linux Test GUI");
    XSelectInput(self->display, self->child, ExposureMask | ButtonPressMask);
    XMapWindow(self->display, self->child);
    XFlush(self->display);
    return true;
}
static bool gui_set_transient(const clap_plugin_t *p, const clap_window_t *window) {
    (void)p; (void)window; return true;
}
static void gui_suggest_title(const clap_plugin_t *p, const char *title) {
    (void)p; (void)title;
}
static bool gui_show(const clap_plugin_t *p) {
    test_plugin *self = (test_plugin *)p->plugin_data;
    if (!self->child) return false;
    XMapWindow(self->display, self->child);
    XFlush(self->display);
    return true;
}
static bool gui_hide(const clap_plugin_t *p) {
    test_plugin *self = (test_plugin *)p->plugin_data;
    if (!self->child) return false;
    XUnmapWindow(self->display, self->child);
    XFlush(self->display);
    return true;
}

static const clap_plugin_gui_t test_gui = {
    .is_api_supported = gui_is_api_supported,
    .get_preferred_api = gui_get_preferred_api,
    .create = gui_create,
    .destroy = gui_destroy,
    .set_scale = gui_set_scale,
    .get_size = gui_get_size,
    .can_resize = gui_can_resize,
    .get_resize_hints = gui_get_resize_hints,
    .adjust_size = gui_adjust_size,
    .set_size = gui_set_size,
    .set_parent = gui_set_parent,
    .set_transient = gui_set_transient,
    .suggest_title = gui_suggest_title,
    .show = gui_show,
    .hide = gui_hide,
};

static const void *plugin_get_extension(const clap_plugin_t *p, const char *id) {
    (void)p;
    if (strcmp(id, CLAP_EXT_GUI) == 0) return &test_gui;
    return NULL;
}
static void plugin_on_main_thread(const clap_plugin_t *p) { (void)p; }

static const char *test_features[] = { "instrument", NULL };

static const clap_plugin_descriptor_t descriptor = {
    .clap_version = CLAP_VERSION_INIT,
    .id = "com.example.daruma-test",
    .name = "Daruma Linux Test",
    .vendor = "Daruma",
    .url = "https://example.com",
    .manual_url = "",
    .support_url = "",
    .version = "0.0.1",
    .description = "Minimal X11 editor test plugin",
    .features = test_features,
};

static uint32_t factory_count(const clap_plugin_factory_t *f) {
    (void)f;
    return 1;
}
static const clap_plugin_descriptor_t *factory_desc(const clap_plugin_factory_t *f, uint32_t index) {
    (void)f;
    return index == 0 ? &descriptor : NULL;
}
static const clap_plugin_t *factory_create(const clap_plugin_factory_t *f, const clap_host_t *host, const char *id) {
    (void)f; (void)host;
    if (strcmp(id, descriptor.id) != 0) return NULL;
    test_plugin *self = calloc(1, sizeof(*self));
    if (!self) return NULL;
    self->width = 420;
    self->height = 280;
    self->plugin = (clap_plugin_t){
        .desc = &descriptor,
        .plugin_data = self,
        .init = plugin_init,
        .destroy = plugin_destroy,
        .activate = plugin_activate,
        .deactivate = plugin_deactivate,
        .start_processing = plugin_start,
        .stop_processing = plugin_stop,
        .reset = plugin_reset,
        .process = plugin_process,
        .get_extension = plugin_get_extension,
        .on_main_thread = plugin_on_main_thread,
    };
    return &self->plugin;
}

static const clap_plugin_factory_t factory = {
    .get_plugin_count = factory_count,
    .get_plugin_descriptor = factory_desc,
    .create_plugin = factory_create,
};

static bool entry_init(const char *plugin_path) { (void)plugin_path; return true; }
static void entry_deinit(void) {}
static const void *entry_get_factory(const char *factory_id) {
    return strcmp(factory_id, CLAP_PLUGIN_FACTORY_ID) == 0 ? &factory : NULL;
}

CLAP_EXPORT const clap_plugin_entry_t clap_entry = {
    .clap_version = CLAP_VERSION_INIT,
    .init = entry_init,
    .deinit = entry_deinit,
    .get_factory = entry_get_factory,
};
