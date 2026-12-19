// SPDX-License-Identifier: GPL-2.0-or-later

package org.dolphinemu.dolphinemu.utils;

import android.os.SystemClock;
import android.util.SparseArray;
import android.view.InputDevice;
import android.view.InputEvent;
import android.view.KeyEvent;
import android.view.MotionEvent;

import java.util.ArrayList;
import java.util.List;

/**
 * Brawl Online: how fast each controller talks to the phone, from the events the emulation screen gets
 * (EmulationActivity's dispatchKeyEvent and dispatchGenericMotionEvent; touch is not counted). Per controller: the gap
 * between two stick reports while the stick moves (its report rate: a Bluetooth controller is often 8-16 ms, a USB
 * or 2.4 GHz one 1-4 ms) and how long an event waited between the controller's report reaching Android and the game
 * getting it. Taken by the app when the game ends (net.brawlonline.emissary.dolphin.ControllerReport), for the logs
 * and a tip. Main thread only; a few array writes per event.
 */
public final class ControllerTiming {
    /** Gaps and waits up to this many ms are counted (longer: the stick was still, or the phone stalled). */
    private static final int MAX_MS = 100;

    public static final class Device {
        public final String name;
        public final int vendorId;
        public final int productId;
        public final boolean external;
        private final int[] gaps = new int[MAX_MS + 1];
        private final int[] waits = new int[MAX_MS + 1];
        private int gapCount;
        private int waitCount;
        private long lastMoveMs = -1;

        Device(InputDevice d) {
            name = d.getName();
            vendorId = d.getVendorId();
            productId = d.getProductId();
            external = d.isExternal();
        }

        /** Stick reports timed (gaps between two while it moved). */
        public int gapCount() {
            return gapCount;
        }

        public int waitCount() {
            return waitCount;
        }

        /** The gap at `fraction` (0.5: the median) in ms; -1 with none. */
        public int gapMs(double fraction) {
            return percentile(gaps, gapCount, fraction);
        }

        public int waitMs(double fraction) {
            return percentile(waits, waitCount, fraction);
        }

        private static int percentile(int[] histogram, int count, double fraction) {
            if (count == 0) return -1;
            final long target = Math.max(1, (long) Math.ceil(count * fraction));
            long seen = 0;
            for (int ms = 0; ms < histogram.length; ms++) {
                seen += histogram[ms];
                if (seen >= target) return ms;
            }
            return MAX_MS;
        }
    }

    private static final SparseArray<Device> devices = new SparseArray<>();

    private ControllerTiming() {}

    /** An event the emulation screen got: counted if it is a controller's. */
    public static void note(InputEvent event) {
        final int source = event.getSource();
        if ((source & (InputDevice.SOURCE_GAMEPAD | InputDevice.SOURCE_JOYSTICK)) == 0) return;
        final int id = event.getDeviceId();
        Device device = devices.get(id);
        if (device == null) {
            final InputDevice d = InputDevice.getDevice(id);
            if (d == null) return;
            device = new Device(d);
            devices.put(id, device);
        }
        final long eventMs = event.getEventTime();
        final long wait = SystemClock.uptimeMillis() - eventMs;
        if (event instanceof MotionEvent) {
            if (((MotionEvent) event).getActionMasked() != MotionEvent.ACTION_MOVE) return;
            if (device.lastMoveMs >= 0) {
                final long gap = eventMs - device.lastMoveMs;
                if (gap > 0 && gap <= MAX_MS) {
                    device.gaps[(int) gap]++;
                    device.gapCount++;
                }
            }
            device.lastMoveMs = eventMs;
        } else if (!(event instanceof KeyEvent) || ((KeyEvent) event).getAction() != KeyEvent.ACTION_DOWN) {
            return;
        }
        if (wait >= 0 && wait <= MAX_MS) {
            device.waits[(int) wait]++;
            device.waitCount++;
        }
    }

    /** The controllers seen since the last call, and a fresh start. */
    public static List<Device> takeAll() {
        final List<Device> all = new ArrayList<>(devices.size());
        for (int i = 0; i < devices.size(); i++) all.add(devices.valueAt(i));
        devices.clear();
        return all;
    }
}
