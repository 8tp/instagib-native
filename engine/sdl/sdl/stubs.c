/* SDL's event code asks these about windows, keys and pictures. There are
   none of SDL's here: the app has its own window, and only controllers are
   read through SDL. */
#include "SDL_internal.h"

#include "events/SDL_events_c.h"
#include "events/SDL_keymap_c.h"
#include "filesystem/SDL_filesystem_c.h"
#include "io/SDL_asyncio_c.h"
#include "tray/SDL_tray_utils.h"
#include "video/SDL_pixels_c.h"
#include "video/SDL_surface_c.h"
#include "video/SDL_sysvideo.h"
#ifdef SDL_PLATFORM_LINUX
#include "core/linux/SDL_evdev.h"
#include "core/unix/SDL_gtk.h"
#include <linux/input.h>
#ifndef input_event_sec
#define input_event_sec time.tv_sec
#define input_event_usec time.tv_usec
#endif
#endif

SDL_VideoDevice *SDL_GetVideoDevice(void) { return NULL; }
bool SDL_HasWindows(void) { return false; }
SDL_Window *SDL_GetKeyboardFocus(void) { return NULL; }
SDL_Window *SDL_GetToplevelForKeyboardFocus(void) { return NULL; }
bool SDL_MinimizeWindow(SDL_Window *window) { return false; }
bool SDL_RestoreWindow(SDL_Window *window) { return false; }
void SDL_ToggleDragAndDropSupport(void) {}
SDL_DisplayID SDL_GetPrimaryDisplay(void) { return 0; }
SDL_DisplayOrientation SDL_GetNaturalDisplayOrientation(SDL_DisplayID id) { return SDL_ORIENTATION_UNKNOWN; }
void SDL_InitWindowEventWatch(void) {}
void SDL_QuitWindowEventWatch(void) {}

void SDL_AddKeyboard(SDL_KeyboardID id, const char *name) {}
void SDL_RemoveKeyboard(SDL_KeyboardID id) {}
bool SDL_SendKeyboardKey(Uint64 at, SDL_KeyboardID id, int raw, SDL_Scancode code, bool down) { return false; }
void SDL_SendKeyboardText(const char *text) {}
void SDL_ReleaseAutoReleaseKeys(void) {}
SDL_Keycode SDL_GetKeymapKeycode(SDL_Keymap *map, SDL_Scancode code, SDL_Keymod mod) { return SDLK_UNKNOWN; }
void SDL_UpdateCursorAnimation(void) {}
void SDL_SendPendingPenProximity(void) {}

/* Ending the program stays with the app. */
bool SDL_InitQuit(void) { return true; }
void SDL_QuitQuit(void) {}
void SDL_SendPendingSignalEvents(void) {}

void SDL_DestroySurface(SDL_Surface *surface) {}
void SDL_QuitPixelFormatDetails(void) {}
void SDL_CleanupTrays(void) {}
void SDL_UpdateTrays(void) {}
void SDL_QuitAsyncIO(void) {}
bool SDL_ShowMessageBox(const SDL_MessageBoxData *data, int *button) { return false; }

/* Windows has the real ones: SDL looks there for a controller driver that
   crashes the programs that load it. */
#ifndef SDL_PLATFORM_WINDOWS
void SDL_InitFilesystem(void) {}
void SDL_QuitFilesystem(void) {}
const char *SDL_GetExeName(void) { return NULL; }
#endif

#ifdef SDL_PLATFORM_WINDOWS
SDL_SystemTheme SDL_GetSystemTheme(void) { return SDL_SYSTEM_THEME_UNKNOWN; }
SDL_Surface *SDL_ConvertSurface(SDL_Surface *surface, SDL_PixelFormat format) { return NULL; }
void WIN_CheckKeyboardAndMouseHotplug(bool hid_loaded) {}
#endif

#ifdef SDL_PLATFORM_LINUX
bool SDL_HasActiveTrays(void) { return false; }
void SDL_Gtk_Quit(void) {}

/* The kernel's clock onto SDL's, never later than now. */
Uint64 SDL_EVDEV_GetEventTimestamp(struct input_event *event)
{
    static Uint64 ahead;
    const Uint64 now = SDL_GetTicksNS();
    Uint64 at = (Uint64)event->input_event_sec * SDL_NS_PER_SECOND + SDL_US_TO_NS(event->input_event_usec);
    if (!ahead) {
        ahead = now - at;
    }
    at += ahead;
    if (at > now) {
        ahead -= at - now;
        at = now;
    }
    return at;
}
#endif

#ifdef SDL_PLATFORM_APPLE
void SDL_NSLog(const char *prefix, const char *text) {}
#endif
