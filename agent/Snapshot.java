package veincast;

import android.graphics.Point;
import android.graphics.Rect;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.accessibility.AccessibilityWindowInfo;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/** The windows of the device as an outline, with refs for what one can act on. */
final class Snapshot {
    private static final int MOST_TEXT = 200;
    private static final int LEAST_SIDE = 8;

    /** What a ref stood for. Lists reuse their views, so the same view may be about something else later. */
    static final class Target {
        final AccessibilityNodeInfo node;
        final String meaning;
        final Rect bounds = new Rect();

        Target(AccessibilityNodeInfo node, String meaning) {
            this.node = node;
            this.meaning = meaning;
            node.getBoundsInScreen(bounds);
        }

        /** A clock or a counter that stays where it was is still the same thing. */
        boolean isStill(AccessibilityNodeInfo now) {
            String m = meaning(now);
            if (m.equals(meaning)) {
                return true;
            }
            Rect place = new Rect();
            now.getBoundsInScreen(place);
            return place.equals(bounds) && m.replaceAll("[0-9]+", "0").equals(meaning.replaceAll("[0-9]+", "0"));
        }
    }

    private static final class Item {
        final AccessibilityNodeInfo node;
        final Rect bounds;
        final String label;
        final List<Item> children = new ArrayList<>();

        Item(AccessibilityNodeInfo node, Rect bounds, String label) {
            this.node = node;
            this.bounds = bounds;
            this.label = label;
        }
    }

    private final Screen screen;
    private Map<String, Target> targets = new HashMap<>();
    private Map<AccessibilityNodeInfo, String> refs = new HashMap<>();
    private int last;
    /** The last one had an app that showed nothing, as in the middle of a transition. */
    private boolean unfinished;

    Snapshot(Screen screen) {
        this.screen = screen;
    }

    String take(boolean all, boolean places) throws ReflectiveOperationException {
        screen.host.forget();
        Map<String, Target> before = targets;
        Map<AccessibilityNodeInfo, String> named = refs;
        targets = new HashMap<>();
        refs = new HashMap<>();
        Point size = screen.size();
        float scale = screen.scale();
        StringBuilder out = new StringBuilder();
        out.append(screen.isPhone() ? "phone " : "background ").append(Math.round(size.x * scale)).append('x').append(Math.round(size.y * scale));
        if (!screen.isPhone()) {
            out.append(" display=").append(screen.id);
        }
        if (!screen.isOn()) {
            out.append(" off (wake it with: key wakeup)");
        }
        out.append('\n');
        boolean any = false;
        unfinished = false;
        for (AccessibilityWindowInfo w : screen.windows()) {
            if (w.getType() == AccessibilityWindowInfo.TYPE_INPUT_METHOD && !all) {
                out.append("keyboard open\n");
                continue;
            }
            if (!all && !matters(w)) {
                continue;
            }
            AccessibilityNodeInfo root = w.getRoot();
            if (root == null) {
                continue;
            }
            any = true;
            out.append("window ").append(root.getPackageName());
            if (w.getTitle() != null) {
                out.append(' ').append(quote(w.getTitle().toString()));
            }
            out.append('\n');
            int start = out.length();
            Item top = read(root, new Rect(0, 0, size.x, size.y));
            if (top != null) {
                write(top, 1, out, places ? scale : 0, before, named);
            }
            unfinished |= out.length() == start;
        }
        if (!any) {
            unfinished = true;
            out.append("no window can be read: use a screenshot\n");
        }
        return out.toString();
    }

    boolean isUnfinished() {
        return unfinished;
    }

    private static boolean matters(AccessibilityWindowInfo w) {
        return w.getType() == AccessibilityWindowInfo.TYPE_APPLICATION || w.isFocused() || w.isActive();
    }

    /** The node of a ref, as it is now. */
    AccessibilityNodeInfo find(String ref) throws Agent.Trouble {
        Target t = targets.get(ref);
        if (t == null) {
            throw new Agent.Trouble("unknown ref " + ref + ": take a new snapshot");
        }
        screen.host.forget();
        if (!t.node.refresh() || !t.node.isVisibleToUser() || !t.isStill(t.node)) {
            throw new Agent.Trouble(ref + " is gone or has changed: take a new snapshot");
        }
        return t.node;
    }

    boolean isInFront(String app) {
        screen.host.forget();
        for (AccessibilityWindowInfo w : screen.windows()) {
            AccessibilityNodeInfo root = w.isActive() || !screen.isPhone() ? w.getRoot() : null;
            if (root != null && app.contentEquals(root.getPackageName())) {
                return true;
            }
        }
        return false;
    }

    /** Whether any window shows `text`, in any case. */
    boolean shows(String text) {
        screen.host.forget();
        String wanted = text.toLowerCase();
        for (AccessibilityWindowInfo w : screen.windows()) {
            if (matters(w) && w.getRoot() != null && shows(w.getRoot(), wanted)) {
                return true;
            }
        }
        return false;
    }

    private static boolean shows(AccessibilityNodeInfo n, String wanted) {
        if (!n.isVisibleToUser()) {
            return false;
        }
        if (label(n).toLowerCase().contains(wanted)) {
            return true;
        }
        for (int i = 0; i < n.getChildCount(); i++) {
            AccessibilityNodeInfo child = n.getChild(i);
            if (child != null && shows(child, wanted)) {
                return true;
            }
        }
        return false;
    }

    private static Item read(AccessibilityNodeInfo n, Rect whole) {
        if (!n.isVisibleToUser()) {
            return null;
        }
        Rect bounds = new Rect();
        n.getBoundsInScreen(bounds);
        boolean inside = bounds.intersect(whole) && bounds.width() >= LEAST_SIDE && bounds.height() >= LEAST_SIDE;
        Item item = new Item(n, bounds, label(n));
        for (int i = 0; i < n.getChildCount(); i++) {
            AccessibilityNodeInfo child = n.getChild(i);
            Item c = child == null ? null : read(child, whole);
            if (c != null) {
                item.children.add(c);
            }
        }
        return inside || !item.children.isEmpty() ? item : null;
    }

    private void write(Item i, int depth, StringBuilder out, float scale, Map<String, Target> before,
            Map<AccessibilityNodeInfo, String> named) {
        boolean acts = acts(i.node);
        String text = i.label;
        boolean whole = false;
        if (acts && !i.node.isScrollable() && !i.children.isEmpty() && !hasActors(i)) {
            List<String> parts = new ArrayList<>();
            collect(i, parts);
            // At the edge of a list only the text may be cut off.
            text = parts.isEmpty() ? meaning(i.node) : String.join(" · ", parts);
            whole = true;
        }
        int next = depth;
        if (acts || !text.isEmpty()) {
            for (int d = 0; d < depth; d++) {
                out.append("  ");
            }
            out.append(role(i.node));
            if (!text.isEmpty()) {
                out.append(' ').append(quote(text));
            }
            state(i.node, out);
            if (acts) {
                out.append(" ref=").append(ref(i, before, named));
            }
            if (scale > 0) {
                out.append(" at=").append(Math.round(i.bounds.left * scale)).append(',')
                        .append(Math.round(i.bounds.top * scale)).append(',')
                        .append(Math.round(i.bounds.right * scale)).append(',')
                        .append(Math.round(i.bounds.bottom * scale));
            }
            out.append('\n');
            next++;
        }
        if (!whole) {
            for (Item c : i.children) {
                write(c, next, out, scale, before, named);
            }
        }
    }

    private String ref(Item i, Map<String, Target> before, Map<AccessibilityNodeInfo, String> named) {
        String ref = named.get(i.node);
        if (ref == null || !before.get(ref).isStill(i.node)) {
            ref = (screen.isPhone() ? "p" : "e") + ++last;
        }
        targets.put(ref, new Target(i.node, meaning(i.node)));
        refs.put(i.node, ref);
        return ref;
    }

    private static boolean acts(AccessibilityNodeInfo n) {
        return n.isClickable() || n.isLongClickable() || n.isEditable() || n.isCheckable() || n.isScrollable();
    }

    private static boolean hasActors(Item i) {
        for (Item c : i.children) {
            if (acts(c.node) || hasActors(c)) {
                return true;
            }
        }
        return false;
    }

    private static void collect(Item i, List<String> into) {
        if (!i.label.isEmpty() && !into.contains(i.label)) {
            into.add(i.label);
        }
        for (Item c : i.children) {
            collect(c, into);
        }
    }

    /** All the text in it, seen or not, except for what scrolls or can be written to. */
    private static String meaning(AccessibilityNodeInfo n) {
        if (n.isEditable()) {
            return "";
        }
        List<String> parts = new ArrayList<>();
        gather(n, parts);
        return String.join(" · ", parts);
    }

    private static void gather(AccessibilityNodeInfo n, List<String> into) {
        String own = label(n);
        if (!own.isEmpty() && !into.contains(own)) {
            into.add(own);
        }
        if (n.isScrollable()) {
            return;
        }
        for (int i = 0; i < n.getChildCount(); i++) {
            AccessibilityNodeInfo child = n.getChild(i);
            if (child != null) {
                gather(child, into);
            }
        }
    }

    private static void state(AccessibilityNodeInfo n, StringBuilder out) {
        if (n.isCheckable()) {
            out.append(n.isChecked() ? " checked" : " unchecked");
        }
        if (n.isSelected()) {
            out.append(" selected");
        }
        if (n.isFocused() && n.isEditable()) {
            out.append(" focused");
        }
        if (!n.isEnabled()) {
            out.append(" disabled");
        }
        if (n.isPassword()) {
            out.append(" password");
        }
        if (n.isScrollable()) {
            out.append(" scrollable");
        }
    }

    private static String role(AccessibilityNodeInfo n) {
        if (n.isEditable()) {
            return "input";
        }
        String c = n.getClassName() == null ? "" : n.getClassName().toString();
        c = c.substring(c.lastIndexOf('.') + 1);
        if (c.contains("Switch") || c.contains("Toggle")) {
            return "switch";
        }
        if (c.contains("CheckBox")) {
            return "checkbox";
        }
        if (c.contains("Radio")) {
            return "radio";
        }
        if (c.contains("Button")) {
            return "button";
        }
        if (n.isScrollable()) {
            return "list";
        }
        if (c.contains("Image")) {
            return "image";
        }
        if (c.contains("WebView")) {
            return "web";
        }
        return n.isClickable() || n.isLongClickable() ? "item" : "text";
    }

    /** What a screen reader would say, or the view's id if that is all there is. */
    private static String label(AccessibilityNodeInfo n) {
        for (CharSequence c : new CharSequence[] {n.getText(), n.getContentDescription(), n.getHintText()}) {
            if (c != null && !c.toString().trim().isEmpty()) {
                return c.toString().trim();
            }
        }
        String id = n.getViewIdResourceName();
        return id == null || !acts(n) || n.getChildCount() > 0 ? "" : "#" + id.substring(id.lastIndexOf('/') + 1);
    }

    private static String quote(String s) {
        String flat = s.replaceAll("\\s+", " ");
        if (flat.length() > MOST_TEXT) {
            flat = flat.substring(0, MOST_TEXT) + "…";
        }
        return '"' + flat.replace("\"", "\\\"") + '"';
    }
}
