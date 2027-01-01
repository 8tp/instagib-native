/* What the app takes of SDL: controllers, their sensors and rumble. No
   window, sound, picture or camera of SDL's is built. */
#ifndef AIM_SDL_BUILD_CONFIG_H
#define AIM_SDL_BUILD_CONFIG_H

#include <SDL3/SDL_platform_defines.h>

#if defined(SDL_PLATFORM_WIN32)
#include "build_config/SDL_build_config_windows.h"
#elif defined(SDL_PLATFORM_MACOS)
#include "build_config/SDL_build_config_macos.h"
#else
#include "config_linux.h"
#endif

/* Linked in for good: no table that a newer SDL could replace. */
#define SDL_dynapi_h_
#define SDL_DYNAMIC_API 0

#define SDL_LEAN_AND_MEAN 1
#define SDL_AUDIO_DISABLED 1
#define SDL_VIDEO_DISABLED 1
#define SDL_CAMERA_DISABLED 1
#define SDL_RENDER_DISABLED 1
#define SDL_GPU_DISABLED 1
#define SDL_HAPTIC_DISABLED 1

#undef SDL_HAPTIC_IOKIT
#undef SDL_HAPTIC_DINPUT
/* Controllers made of code: tests, walks and pictures have no others. */
#undef SDL_JOYSTICK_VIRTUAL
#define SDL_JOYSTICK_VIRTUAL 1
/* C++ and a header that not every compiler has; the other four Windows
   readers cover the same controllers. */
#undef SDL_JOYSTICK_GAMEINPUT
/* Sensors of the machine itself; those of a controller come with it. */
#undef SDL_SENSOR_WINDOWS
#undef SDL_SENSOR_DUMMY
#define SDL_SENSOR_DUMMY 1

#endif
