package veincast;

import android.accessibilityservice.AccessibilityServiceInfo;
import android.app.UiAutomation;
import android.content.AttributionSource;
import android.content.Context;
import android.content.ContextWrapper;
import android.os.Build;
import android.os.HandlerThread;
import android.os.Looper;
import android.os.Process;
import android.os.SystemClock;
import android.view.Display;
import android.view.accessibility.AccessibilityWindowInfo;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;

/** What all screens of the device share. */
final class Host {
    /** The system only lets the adb user through under the name of its own package. */
    private static final class ShellContext extends ContextWrapper {
        ShellContext(Context base) {
            super(base);
        }

        @Override
        public String getPackageName() {
            return "com.android.shell";
        }

        @Override
        public String getOpPackageName() {
            return "com.android.shell";
        }

        @Override
        public AttributionSource getAttributionSource() {
            return new AttributionSource.Builder(Process.myUid()).setPackageName("com.android.shell").build();
        }

        @Override
        public Context getApplicationContext() {
            return this;
        }
    }

    final UiAutomation ui;
    final Context context;
    private final Object displays;
    /** When something last changed, by the id of the window. */
    private final Map<Integer, Long> changes = new ConcurrentHashMap<>();

    /** For the main thread, after its looper is ready. */
    Host() throws ReflectiveOperationException {
        Class<?> activityThread = Class.forName("android.app.ActivityThread");
        Constructor<?> make = activityThread.getDeclaredConstructor();
        make.setAccessible(true);
        Object process = make.newInstance();
        Field current = activityThread.getDeclaredField("sCurrentActivityThread");
        current.setAccessible(true);
        current.set(null, process);
        Field system = activityThread.getDeclaredField("mSystemThread");
        system.setAccessible(true);
        system.setBoolean(process, true);
        if (Build.VERSION.SDK_INT >= 31) {
            // Samsung's displays ask for it.
            Constructor<?> configure = Class.forName("android.app.ConfigurationController")
                    .getDeclaredConstructor(Class.forName("android.app.ActivityThreadInternal"));
            configure.setAccessible(true);
            Field configuration = activityThread.getDeclaredField("mConfigurationController");
            configuration.setAccessible(true);
            configuration.set(process, configure.newInstance(process));
        }
        context = new ShellContext((Context) activityThread.getDeclaredMethod("getSystemContext").invoke(process));

        HandlerThread thread = new HandlerThread("ui");
        thread.start();
        Object connection = Class.forName("android.app.UiAutomationConnection").getDeclaredConstructor().newInstance();
        ui = UiAutomation.class
                .getDeclaredConstructor(Looper.class, Class.forName("android.app.IUiAutomationConnection"))
                .newInstance(thread.getLooper(), connection);
        UiAutomation.class.getMethod("connect", int.class)
                .invoke(ui, UiAutomation.FLAG_DONT_SUPPRESS_ACCESSIBILITY_SERVICES);
        AccessibilityServiceInfo info = ui.getServiceInfo();
        info.flags |= AccessibilityServiceInfo.FLAG_RETRIEVE_INTERACTIVE_WINDOWS
                | AccessibilityServiceInfo.FLAG_REPORT_VIEW_IDS;
        ui.setServiceInfo(info);
        ui.setOnAccessibilityEventListener(e -> changes.put(e.getWindowId(), SystemClock.uptimeMillis()));
        displays = Class.forName("android.hardware.display.DisplayManagerGlobal").getMethod("getInstance").invoke(null);
    }

    Display display(int id) throws ReflectiveOperationException {
        return (Display) displays.getClass().getMethod("getRealDisplay", int.class).invoke(displays, id);
    }

    List<AccessibilityWindowInfo> windows(int display) {
        List<AccessibilityWindowInfo> found = ui.getWindowsOnAllDisplays().get(display);
        return found == null ? new ArrayList<>() : found;
    }

    /** Some apps change without telling, so what was read before may be out of date. */
    void forget() {
        if (Build.VERSION.SDK_INT >= 34) {
            ui.clearCache();
        }
    }

    /**
     * Waits until no window of a display has changed for `quiet` ms. False if that took longer than `most`.
     * The user may be busy on another display, which is why `UiAutomation.waitForIdle` does not do.
     */
    boolean settle(int display, long quiet, long most) {
        long end = SystemClock.uptimeMillis() + most;
        while (true) {
            Set<Integer> here = new HashSet<>();
            for (AccessibilityWindowInfo w : windows(display)) {
                here.add(w.getId());
            }
            long last = 0;
            for (Map.Entry<Integer, Long> e : changes.entrySet()) {
                if (here.contains(e.getKey())) {
                    last = Math.max(last, e.getValue());
                }
            }
            long now = SystemClock.uptimeMillis();
            if (now - last >= quiet) {
                return true;
            }
            if (now >= end) {
                return false;
            }
            SystemClock.sleep(Math.min(quiet - (now - last), end - now));
        }
    }
}
