/* Before everything else on Linux. The app is built where glibc is 2.38 or newer and runs from 2.35 on
   (tools/pack-linux.sh). For whoever asks for GNU's extras, as SDL does, the new headers put functions
   only the new library has in the place of strtol, sscanf and the like: they read 0b11 too, which
   nothing here needs. So ask for the extras now, and take that one back. */
#define _GNU_SOURCE
#include <features.h>
#undef __GLIBC_USE_C23_STRTOL
#define __GLIBC_USE_C23_STRTOL 0
/* Its name in 2.38 and 2.39. */
#undef __GLIBC_USE_C2X_STRTOL
#define __GLIBC_USE_C2X_STRTOL 0
