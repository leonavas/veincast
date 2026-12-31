package veincast;

import android.graphics.Bitmap;
import android.graphics.PixelFormat;
import android.graphics.Point;
import android.hardware.display.DisplayManager;
import android.hardware.display.VirtualDisplay;
import android.media.Image;
import android.media.ImageReader;
import android.os.Build;
import android.os.Handler;
import android.os.HandlerThread;
import android.util.DisplayMetrics;
import java.lang.reflect.Constructor;

/** A display that nobody sees, of the size of the phone's own, for apps that should not disturb the user. */
final class Background {
    // `VIRTUAL_DISPLAY_FLAG_*`, most of them hidden.
    private static final int SUPPORTS_TOUCH = 1 << 6;
    private static final int DESTROY_CONTENT_ON_REMOVAL = 1 << 8;
    private static final int TRUSTED = 1 << 10;
    private static final int OWN_DISPLAY_GROUP = 1 << 11;
    private static final int ALWAYS_UNLOCKED = 1 << 12;
    private static final int TOUCH_FEEDBACK_DISABLED = 1 << 13;
    private static final int OWN_FOCUS = 1 << 14;
    private static final int KEYBOARD_HIDDEN = 2;

    final int id;
    private final ImageReader reader;
    private final VirtualDisplay display;
    private final HandlerThread thread = new HandlerThread("background");
    private Image latest;

    Background(Host host) throws ReflectiveOperationException, Agent.Trouble {
        DisplayMetrics m = new DisplayMetrics();
        host.display(0).getRealMetrics(m);
        Point size = new Point(Math.min(m.widthPixels, m.heightPixels), Math.max(m.widthPixels, m.heightPixels));
        thread.start();
        reader = ImageReader.newInstance(size.x, size.y, PixelFormat.RGBA_8888, 3);
        reader.setOnImageAvailableListener(this::keep, new Handler(thread.getLooper()));
        int flags = DisplayManager.VIRTUAL_DISPLAY_FLAG_PUBLIC | DisplayManager.VIRTUAL_DISPLAY_FLAG_PRESENTATION
                | DisplayManager.VIRTUAL_DISPLAY_FLAG_OWN_CONTENT_ONLY | SUPPORTS_TOUCH | DESTROY_CONTENT_ON_REMOVAL;
        if (Build.VERSION.SDK_INT >= 33) {
            flags |= TRUSTED | OWN_DISPLAY_GROUP | ALWAYS_UNLOCKED | TOUCH_FEEDBACK_DISABLED;
        }
        if (Build.VERSION.SDK_INT >= 34) {
            flags |= OWN_FOCUS;
        }
        Constructor<DisplayManager> make = DisplayManager.class.getDeclaredConstructor(android.content.Context.class);
        make.setAccessible(true);
        try {
            display = make.newInstance(host.context)
                    .createVirtualDisplay("veincast-agent", size.x, size.y, m.densityDpi, reader.getSurface(), flags);
        } catch (SecurityException e) {
            throw new Agent.Trouble("this device allows no background screen, use --phone: " + e.getMessage());
        }
        id = display.getDisplay().getDisplayId();
        hideKeyboard();
    }

    /** Otherwise it opens on the phone's own screen. */
    private void hideKeyboard() {
        try {
            Class<?> global = Class.forName("android.view.WindowManagerGlobal");
            Object windows = global.getMethod("getWindowManagerService").invoke(null);
            windows.getClass().getMethod("setDisplayImePolicy", int.class, int.class)
                    .invoke(windows, id, KEYBOARD_HIDDEN);
        } catch (ReflectiveOperationException e) {
            System.err.println("the keyboard stays: " + e);
        }
    }

    private synchronized void keep(ImageReader from) {
        Image next = from.acquireLatestImage();
        if (next != null) {
            if (latest != null) {
                latest.close();
            }
            latest = next;
        }
    }

    synchronized Bitmap picture() throws Agent.Trouble {
        if (latest == null) {
            throw new Agent.Trouble("the background screen has shown nothing yet");
        }
        Image.Plane p = latest.getPlanes()[0];
        Bitmap wide = Bitmap.createBitmap(
                p.getRowStride() / p.getPixelStride(), latest.getHeight(), Bitmap.Config.ARGB_8888);
        wide.copyPixelsFromBuffer(p.getBuffer().rewind());
        return Bitmap.createBitmap(wide, 0, 0, latest.getWidth(), latest.getHeight());
    }

    /** Ends the apps on it too. */
    synchronized void close() {
        display.release();
        if (latest != null) {
            latest.close();
            latest = null;
        }
        reader.close();
        thread.quitSafely();
    }
}
