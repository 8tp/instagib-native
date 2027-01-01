/* The few things the app asks of SDL, in one flat shape, so that no layout of
   SDL's is written down a second time in Rust. */
#include <SDL3/SDL.h>
#define SDL_MAIN_HANDLED
#include <SDL3/SDL_main.h>
#include "joystick/SDL_gamepad_c.h"
#include "joystick/SDL_steam_virtual_gamepad.h"

enum { HERE = 1, GONE, BUTTON, AXIS, GYRO, TILT };

typedef struct
{
    Uint64 at; /* nanoseconds, aim_pads_now's clock */
    Uint32 pad;
    Uint8 kind;
    Uint8 which;
    Uint8 down;
    Uint8 spare;
    float v[3];
    float spare2;
} aim_pad_event;

typedef struct
{
    char name[64];
    Uint16 vendor;
    Uint16 product;
    Uint8 has_gyro;
    Uint8 has_rumble;
    Uint8 wireless;
    Uint8 steam;
    float gyro_rate; /* reports in a second, 0 unknown */
} aim_pad_about;

bool aim_pads_start(void)
{
    SDL_SetHint(SDL_HINT_NO_SIGNAL_HANDLERS, "1");
    /* Windows: a thread of SDL's own hears what is plugged in. */
    SDL_SetHint(SDL_HINT_JOYSTICK_THREAD, "1");
    SDL_SetHint(SDL_HINT_JOYSTICK_ALLOW_BACKGROUND_EVENTS, "1");
    SDL_SetMainReady();
    return SDL_InitSubSystem(SDL_INIT_GAMEPAD);
}

void aim_pads_stop(void)
{
    SDL_Quit();
}

const char *aim_pads_error(void)
{
    return SDL_GetError();
}

Uint64 aim_pads_now(void)
{
    return SDL_GetTicksNS();
}

/* The next thing that happened; false when there is none. */
bool aim_pads_next(aim_pad_event *out)
{
    SDL_Event e;
    while (SDL_PollEvent(&e)) {
        SDL_zerop(out);
        out->at = e.common.timestamp;
        switch (e.type) {
        case SDL_EVENT_GAMEPAD_ADDED:
            if (!SDL_OpenGamepad(e.gdevice.which)) {
                continue;
            }
            out->kind = HERE;
            out->pad = e.gdevice.which;
            return true;
        /* Steam has said which real one this is. */
        case SDL_EVENT_GAMEPAD_STEAM_HANDLE_UPDATED:
            out->kind = HERE;
            out->pad = e.gdevice.which;
            return true;
        case SDL_EVENT_GAMEPAD_REMOVED:
            SDL_CloseGamepad(SDL_GetGamepadFromID(e.gdevice.which));
            out->kind = GONE;
            out->pad = e.gdevice.which;
            return true;
        case SDL_EVENT_GAMEPAD_BUTTON_DOWN:
        case SDL_EVENT_GAMEPAD_BUTTON_UP:
            out->kind = BUTTON;
            out->pad = e.gbutton.which;
            out->which = e.gbutton.button;
            out->down = e.gbutton.down;
            return true;
        case SDL_EVENT_GAMEPAD_AXIS_MOTION:
            out->kind = AXIS;
            out->pad = e.gaxis.which;
            out->which = e.gaxis.axis;
            /* Both ends reach a whole 1. */
            out->v[0] = e.gaxis.value < 0 ? e.gaxis.value / 32768.0f : e.gaxis.value / 32767.0f;
            return true;
        case SDL_EVENT_GAMEPAD_SENSOR_UPDATE:
            if (e.gsensor.sensor != SDL_SENSOR_GYRO && e.gsensor.sensor != SDL_SENSOR_ACCEL) {
                continue;
            }
            out->kind = e.gsensor.sensor == SDL_SENSOR_GYRO ? GYRO : TILT;
            out->pad = e.gsensor.which;
            /* The controller's own clock where it has one: the way turned is
               speed times this, not times when it arrived. */
            if (e.gsensor.sensor_timestamp) {
                out->at = e.gsensor.sensor_timestamp;
            }
            SDL_memcpy(out->v, e.gsensor.data, sizeof(out->v));
            return true;
        default:
            continue;
        }
    }
    return false;
}

bool aim_pads_about(Uint32 id, aim_pad_about *out)
{
    SDL_Gamepad *pad = SDL_GetGamepadFromID(id);
    const char *name;
    SDL_zerop(out);
    if (!pad) {
        return false;
    }
    name = SDL_GetGamepadName(pad);
    SDL_utf8strlcpy(out->name, name ? name : "", sizeof(out->name));
    out->vendor = SDL_GetGamepadVendor(pad);
    out->product = SDL_GetGamepadProduct(pad);
    out->has_gyro = SDL_GamepadHasSensor(pad, SDL_SENSOR_GYRO);
    out->has_rumble = SDL_GetBooleanProperty(SDL_GetGamepadProperties(pad), SDL_PROP_GAMEPAD_CAP_RUMBLE_BOOLEAN, false);
    out->wireless = SDL_GetGamepadConnectionState(pad) == SDL_JOYSTICK_CONNECTION_WIRELESS;
    /* Steam gives every one of its own a handle, and its own numbers until it has. */
    out->steam = SDL_GetGamepadSteamHandle(pad) != 0 || (out->vendor == 0x28de && out->product == 0x11ff);
    out->gyro_rate = SDL_GetGamepadSensorDataRate(pad, SDL_SENSOR_GYRO);
    return true;
}

/* Its sensors send only while somebody aims with them. */
bool aim_pads_sensors(Uint32 id, bool on)
{
    SDL_Gamepad *pad = SDL_GetGamepadFromID(id);
    const bool gyro = SDL_SetGamepadSensorEnabled(pad, SDL_SENSOR_GYRO, on);
    return SDL_SetGamepadSensorEnabled(pad, SDL_SENSOR_ACCEL, on) && gyro;
}

bool aim_pads_rumble(Uint32 id, Uint16 low, Uint16 high, Uint32 ms)
{
    return SDL_RumbleGamepad(SDL_GetGamepadFromID(id), low, high, ms);
}

/* For the tests: whether SDL leaves out a controller with these numbers, as
   every one of its readers asks. */
bool aim_pads_leaves_out(Uint16 vendor, Uint16 product)
{
    return SDL_ShouldIgnoreGamepad(vendor, product, 0, "A controller");
}

/* For the tests: the real controller behind the first one of Steam's. */
bool aim_pads_behind_steam(aim_pad_about *out)
{
    const SDL_SteamVirtualGamepadInfo *info;
    SDL_zerop(out);
    SDL_LockJoysticks();
    info = SDL_GetSteamVirtualGamepadInfo(0);
    if (info) {
        SDL_utf8strlcpy(out->name, info->name ? info->name : "", sizeof(out->name));
        out->vendor = info->vendor_id;
        out->product = info->product_id;
        out->steam = info->handle != 0;
    }
    SDL_UnlockJoysticks();
    return info != NULL;
}

/* A controller made of code, for tests, walks and pictures: SDL takes it for a
   real one. What it is told to shake with is kept to be read. */
static Uint16 made_shakes[2];

static bool SDLCALL made_rumble(void *user, Uint16 low, Uint16 high)
{
    made_shakes[0] = low;
    made_shakes[1] = high;
    return true;
}

static bool SDLCALL made_sensors(void *user, bool on)
{
    return true;
}

Uint32 aim_pads_make(const char *name, Uint16 vendor, Uint16 product, bool gyro)
{
    const SDL_VirtualJoystickSensorDesc sensors[2] = { { SDL_SENSOR_GYRO, 250.0f }, { SDL_SENSOR_ACCEL, 250.0f } };
    SDL_VirtualJoystickDesc desc;
    SDL_INIT_INTERFACE(&desc);
    desc.type = SDL_JOYSTICK_TYPE_GAMEPAD;
    desc.vendor_id = vendor;
    desc.product_id = product;
    desc.naxes = SDL_GAMEPAD_AXIS_COUNT;
    desc.nbuttons = SDL_GAMEPAD_BUTTON_COUNT;
    desc.name = name;
    desc.Rumble = made_rumble;
    if (gyro) {
        desc.nsensors = 2;
        desc.sensors = sensors;
        desc.SetSensorsEnabled = made_sensors;
    }
    return SDL_AttachVirtualJoystick(&desc);
}

bool aim_pads_unmake(Uint32 id)
{
    return SDL_DetachVirtualJoystick(id);
}

/* Any thread may call these, as soon as the controller was heard to be here. */
bool aim_pads_make_button(Uint32 id, int button, bool down)
{
    return SDL_SetJoystickVirtualButton(SDL_GetJoystickFromID(id), button, down);
}

bool aim_pads_make_axis(Uint32 id, int axis, Sint16 value)
{
    return SDL_SetJoystickVirtualAxis(SDL_GetJoystickFromID(id), axis, value);
}

bool aim_pads_make_sensor(Uint32 id, bool gyro, Uint64 at, const float *v)
{
    return SDL_SendJoystickVirtualSensorData(SDL_GetJoystickFromID(id), gyro ? SDL_SENSOR_GYRO : SDL_SENSOR_ACCEL, at, v, 3);
}

Uint32 aim_pads_made_shakes(void)
{
    return ((Uint32)made_shakes[0] << 16) | made_shakes[1];
}
