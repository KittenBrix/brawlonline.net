/* ios_usb.c - libusb backend stub for iOS.
 *
 * libusb has no iOS backend upstream: raw USB device access isn't available to sandboxed iOS apps the way
 * darwin_usb.c's IOKit calls need (macOS-only), so there is nothing a real backend could do here anyway. This
 * stub exists purely so libusb/libusbi.h's unconditional `extern const struct usbi_os_backend usbi_backend` and
 * `usbi_get_monotonic_time`/`usbi_get_real_time` (declared extern for any non-Linux-with-clock_gettime,
 * non-Windows platform - see the `#if defined(HAVE_CLOCK_GETTIME) && !defined(__APPLE__)` in libusbi.h, which
 * excludes ALL Apple platforms including iOS) have a definition to link against.
 *
 * `init` fails with LIBUSB_ERROR_NOT_SUPPORTED, so libusb_init() returns an error immediately and nothing else
 * in this struct is ever called (see hidapi's libusb/hid.c: hid_init() checks libusb_init()'s return value and
 * bails before calling any other libusb function). Hidapi falls back to reporting no HID devices, same as it
 * would on a Linux system with neither udev nor libusb available.
 */

#include <time.h>

#include "libusbi.h"

static int ios_init(struct libusb_context *ctx)
{
  return LIBUSB_ERROR_NOT_SUPPORTED;
}

void usbi_get_monotonic_time(struct timespec *tp)
{
  clock_gettime(CLOCK_MONOTONIC, tp);
}

void usbi_get_real_time(struct timespec *tp)
{
  clock_gettime(CLOCK_REALTIME, tp);
}

const struct usbi_os_backend usbi_backend = {
    .name = "iOS (unsupported)",
    .init = ios_init,
};
