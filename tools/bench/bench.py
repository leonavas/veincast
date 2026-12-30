#!/usr/bin/env python3
"""Compares Veincast with the original scrcpy client on this PC. See README.md."""
import argparse, fcntl, json, os, random, re, shutil, signal, socket, statistics, struct, subprocess, sys, threading, time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument("--runs", type=int, default=5, help="runs of each client (default: 5)")
ap.add_argument("--phone-runs", type=int, default=2, help="of these, how many use the phone (default: 2)")
ap.add_argument("--clients", default="veincast,scrcpy-sw,scrcpy-hw", help="which to compare")
ap.add_argument("--no-phone", action="store_true", help="only the replayed clip")
ap.add_argument("--no-replay", action="store_true", help="only the phone")
ap.add_argument("--repo", type=Path, default=HERE.parents[1], help="the Veincast tree to build")
ap.add_argument("--scrcpy", default="/work/veincast-ref/scrcpy", help="scrcpy clone, or a URL")
ap.add_argument("--work", type=Path, default=Path("/tmp/veincast-bench"), help="builds and logs")
ap.add_argument("--lock", type=Path, default=Path("/tmp/vc/phone.lock"), help="held while the phone is in use")
ap.add_argument("--json", type=Path, help="write the raw samples here")
o = ap.parse_args()

SCRCPY = "v5.2"
SIZE = (576, 1280)
BIG = 60000
# How long the pretended phone takes to start its server, in seconds. A real one takes longer.
WAIT = 0.7
# Each session is a new virtual display, and many in a row can hang the phone's interface. So: few and long, with a rest.
TICKS = 30
REST = 5
CALM = 5
W = o.work
ADB = os.environ.get("ADB") or shutil.which("adb") or str(Path.home() / "Android/Sdk/platform-tools/adb")
BLOOD = shutil.which("blood") or str(Path.home() / ".blood/bin/blood")
JAR = o.repo / "server/scrcpy-server-v5.2"
us = lambda: time.monotonic_ns() // 1000


def sh(*cmd, **kw):
    r = subprocess.run([str(c) for c in cmd], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, **kw)
    if r.returncode:
        sys.exit(f"bench: {' '.join(map(str, cmd))}\n{r.stdout[-3000:]}")
    return r.stdout


# Builds

def build_scrcpy(kind):
    exe = W / f"scrcpy-{kind}/build/app/scrcpy"
    patch = HERE / "scrcpy.patch"
    if exe.exists() and exe.stat().st_mtime > patch.stat().st_mtime:
        return
    src = W / f"scrcpy-{kind}"
    shutil.rmtree(src, ignore_errors=True)
    sh("git", "-c", "advice.detachedHead=false", "clone", "-q", "--branch", SCRCPY, o.scrcpy, src)
    if kind == "trace":
        sh("git", "apply", patch, cwd=src)
    meson = ["meson"] if shutil.which("meson") else ["uv", "tool", "run", "meson"]
    sh(*meson, "setup", "build", "--buildtype=release", "-Db_lto=true", "-Dcompile_server=false", cwd=src)
    sh("ninja", "-C", "build", cwd=src)


# Where Veincast gets the trace lines that scrcpy.patch gives scrcpy: a file, a line, what to put in its place.
# Anchors and not a patch, because app/ changes with every optimisation.
STDIO = r"needs { std.sys.Stdio, "
TRACE = '\n'.join(('/// Prints "T <tag> <now> <arrived> <value>", all times in microseconds.',
                   'pub fn trace(tag: str, arrived: u64, value: u64) needs { std.sys.Stdio } {',
                   '    std.sys.Stdio.eprintln("T $tag ${std.perf.now_ns() / 1000} ${arrived / 1000} $value")', '}', '', ''))
POINTS = [
    ("the trace function", "main", r"^pub fn main\(", TRACE + r"\g<0>"),
    ("R, packet received", "video", r"^( *)let arrived = std\.perf\.now_ns\(\)\n", r'\g<0>\1veincast.trace("R", arrived, data.len())\n'),
    ("D, picture decoded", "video", r"^( *)next\.decoding = .*\n", r'\g<0>\1veincast.trace("D", arrived, 0)\n'),
    ("U, texture updated", "main", r"^( *)s\.update\(frame\)\?\n", r'\g<0>\1trace("U", frame.arrived, 0)\n'),
    ("P, picture presented", "main", r"^( *)if shown && o\.print_fps", r'\1if shown { trace("P", frame.arrived, 0) }\n\g<0>'),
    ("E, input received", "main", r"^( *)match e\.kind\(\) \{",
     r'\1if e.kind() == sdl.MOUSE_DOWN || e.kind() == sdl.MOUSE_WHEEL { trace("E", 0, 0) }\n\g<0>'),
    ("S, message sent", "link", r"std\.sys\.Net\.send\(to, \w+\)\?", r'\g<0>; veincast.trace("S", 0, 0)'),
    ("the service of S", "link", r"^(pub fn send_all\(.*?)needs \{ (?!.*Stdio)", r"\1" + STDIO),
    ("the service of R and D", "video", r"^(priv fn decode\(.*?)needs \{ (?!.*Stdio)", r"\1" + STDIO),
    ("the service of D", "video", r"^(priv fn Frame\.hand_over\(.*?)needs \{ (?!.*Stdio)", r"\1" + STDIO),
]


def build_veincast(kind):
    src = W / f"veincast-{kind}"
    shutil.rmtree(src, ignore_errors=True)
    src.mkdir(parents=True)
    for d in ("app", "pkg", "server", "tools"):
        shutil.copytree(o.repo / d, src / d)
    shutil.copy(o.repo / "workspace.blood", src)
    for what, name, line, new in POINTS if kind == "trace" else []:
        f = src / f"app/{name}.blood"
        text, n = re.subn(line, new, f.read_text(), count=1, flags=re.M)
        if n == 0 and "service" not in what:
            sys.exit(f"bench: no place in app/{name}.blood for {what}: update POINTS in {__file__}")
        f.write_text(text)
    sh(BLOOD, "build", "veincast.main", "--release", "-o", "out/veincast", cwd=src)


def build_finish():
    flags = sh("pkg-config", "--cflags", "--libs", "sdl3").split()
    sh("cc", "-O2", "-shared", "-fPIC", "-o", W / "finish.so", HERE / "finish.c", *flags)


def make_clip():
    """Text that scrolls at 60 fps, coded like the phone does: High, CABAC, 8x8, one reference, about 8 Mbit/s."""
    clip = W / "clip.h264"
    if not clip.exists():
        text = W / "text.txt"
        text.write_text((o.repo / "server/LICENSE").read_text())
        sh("ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i",
           f"color=0xf6f6f8:s=1080x2400:r=60:d=4,drawtext=expansion=none:font=Sans:textfile={text}:fontsize=34:"
           "line_spacing=26:fontcolor=0x202020:x=30:y='-1500-1200*abs(mod(t\\,2)-1)'",
           "-c:v", "libx264", "-preset", "veryfast", "-tune", "zerolatency", "-x264-params",
           "aud=1:sliced-threads=0:slices=1:ref=1:bframes=0:keyint=600:weightp=0:crf=4:subme=1", clip)
    return clip.read_bytes()


def packets(annexb):
    """The clip as the server would send it: the headers, then one packet for each picture."""
    config, pictures = b"", []
    for au in annexb.split(b"\0\0\0\1\x09")[1:]:
        nals = [n for n in au[1:].replace(b"\0\0\0\1", b"\0\0\1").split(b"\0\0\1") if n]
        head = [n for n in nals if n[0] & 31 in (7, 8)]
        if head and not config:
            config = b"".join(b"\0\0\0\1" + n for n in head)
        pictures.append(b"".join(b"\0\0\0\1" + n for n in nals if n[0] & 31 in (1, 5)))
    return config, pictures


# A compositor without a monitor, and a mouse in it

class Pointer:
    """A client of wlr-virtual-pointer, so that input comes in as from a real mouse."""

    def __init__(self, display):
        self.s = socket.socket(socket.AF_UNIX)
        self.s.connect(f"{os.environ['XDG_RUNTIME_DIR']}/{display}")
        self.send(1, 1, struct.pack("<I", 2))
        self.send(1, 0, struct.pack("<I", 3))
        data, name = b"", None
        while name is None:
            data += self.s.recv(65536)
            while len(data) >= 8:
                who, what = struct.unpack_from("<II", data)
                if len(data) < what >> 16:
                    break
                body, data = data[8:what >> 16], data[what >> 16:]
                if who == 2 and b"zwlr_virtual_pointer_manager_v1" in body:
                    name = struct.unpack_from("<I", body)[0]
        iface = b"zwlr_virtual_pointer_manager_v1\0"
        self.send(2, 0, struct.pack("<II", name, len(iface)) + iface + struct.pack("<II", 1, 4))
        self.send(4, 0, struct.pack("<II", 0, 5))

    def send(self, who, op, body):
        self.s.sendall(struct.pack("<II", who, (8 + len(body)) << 16 | op) + body)

    def ms(self):
        return time.monotonic_ns() // 1000000 & 0xffffffff

    def move(self, x, y):
        self.send(5, 1, struct.pack("<IIIII", self.ms(), x, y, *SIZE))
        self.send(5, 4, b"")

    def wheel(self, steps):
        self.send(5, 5, struct.pack("<I", 0))
        self.send(5, 7, struct.pack("<IIii", self.ms(), 0, steps * 15 * 256, steps))
        self.send(5, 4, b"")


def start_sway():
    env = {k: v for k, v in os.environ.items() if k not in ("DISPLAY", "WAYLAND_DISPLAY", "SWAYSOCK", "HYPRLAND_INSTANCE_SIGNATURE")}
    env |= {"WLR_BACKENDS": "headless", "WLR_LIBINPUT_NO_DEVICES": "1"}
    name = W / "display"
    name.unlink(missing_ok=True)
    (W / "sway.cfg").write_text(
        f"output HEADLESS-1 mode --custom {SIZE[0]}x{SIZE[1]}@165Hz scale 1\ndefault_border none\n"
        f"exec sh -c 'echo $WAYLAND_DISPLAY > {name}.new && mv {name}.new {name}'\n")
    p = subprocess.Popen(["sway", "-c", W / "sway.cfg"], env=env, stdout=open(W / "sway.log", "w"), stderr=subprocess.STDOUT, start_new_session=True)
    end = time.time() + 10
    while not name.exists():
        if p.poll() is not None or time.time() > end:
            sys.exit(f"bench: sway did not start, see {W}/sway.log")
        time.sleep(0.02)
    return p, name.read_text().strip()


# Sessions

class Client:
    """One run of a client, its output in a log."""

    def __init__(self, which, kind, display, fake, log, finish=False):
        name, _, mode = which.partition("-")
        self.log = log
        args = ["--no-audio", "--new-display=1080x2400/420", "--start-app=com.android.settings"]
        if name == "scrcpy":
            exe = W / f"scrcpy-{kind}/build/app/scrcpy"
            args += ["--video-codec=h264", "--video-bit-rate=8M", "--hwdec=" + ("vaapi" if mode == "hw" else "disabled")]
        else:
            exe = W / f"veincast-{kind}/out/veincast"
            args += ["-b", "8M"]
        env = {k: v for k, v in os.environ.items() if k not in ("DISPLAY", "HYPRLAND_INSTANCE_SIGNATURE")}
        env |= {"WAYLAND_DISPLAY": display, "SDL_AUDIODRIVER": "dummy", "ADB": str(fake or ADB), "FAKE": str(W / "fake"),
                "SCRCPY_SERVER_PATH": str(JAR), "VEINCAST_SERVER": str(JAR), "SCRCPY_ICON_DIR": str(W / "scrcpy-plain/app/data")}
        if finish:
            env["LD_PRELOAD"] = str(W / "finish.so")
        with open(log, "w") as f:
            self.start = us()
            self.p = subprocess.Popen([exe, *args], env=env, stdin=subprocess.DEVNULL, stdout=f, stderr=f, start_new_session=True)

    def trace(self):
        """{tag: [(time, arrival of its packet, value)]}"""
        out = {}
        for l in self.log.read_text(errors="replace").splitlines():
            p = l.split()
            if len(p) == 5 and p[0] == "T":
                out.setdefault(p[1], []).append(tuple(map(int, p[2:])))
        return out

    def wait_picture(self, patience=12):
        end = time.time() + patience
        while "\nT P " not in self.log.read_text(errors="replace"):
            if self.p.poll() is not None or time.time() > end:
                raise RuntimeError(f"no picture, see {self.log}")
            time.sleep(0.02)

    def cpu(self):
        """Seconds of CPU of the threads that are alive. `stat` only counts in steps of 10 ms."""
        n = 0
        for f in Path(f"/proc/{self.p.pid}/task").glob("*/schedstat"):
            try:
                n += int(f.read_text().split()[0])
            except OSError:
                pass
        return n / 1e9

    def memory(self):
        t = Path(f"/proc/{self.p.pid}/smaps_rollup").read_text().splitlines()
        return {l.split(":")[0]: int(l.split()[1]) / 1024 for l in t if l.startswith(("Rss:", "Pss:"))}

    def stop(self, device=None):
        Client.used = self.cpu()
        if self.p.poll() is None:
            self.p.send_signal(signal.SIGTERM)
            time.sleep(0.03)
        if device:
            device.close()
        if self.p.poll() is None:
            try:
                self.p.wait(4)
            except subprocess.TimeoutExpired:
                pass
        try:
            os.killpg(self.p.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        self.p.wait()


class Device:
    """Plays the part of the phone: a script answers as `adb`, and this sends the clip as the server would."""

    def __init__(self, clip):
        self.config, self.pictures = clip
        self.dir = W / "fake"
        shutil.rmtree(self.dir, ignore_errors=True)
        self.dir.mkdir()
        os.mkfifo(self.dir / "alive")
        self.adb = W / "adb"
        self.adb.write_text("""#!/bin/sh
case "$*" in
*app_process*) : > "$FAKE/up"; read -r _ < "$FAKE/alive";;
*--remove*) ;;
*reverse*) for a; do :; done; echo "${a#tcp:}" > "$FAKE/port";;
*devices*) printf 'List of devices attached\\nfake\\tdevice\\n';;
esac
""")
        self.adb.chmod(0o755)
        self.at = 0

    def connect(self, client):
        end = time.time() + 5
        while not ((self.dir / "up").exists() and (self.dir / "port").exists() and (self.dir / "port").stat().st_size):
            if client.p.poll() is not None or time.time() > end:
                raise RuntimeError(f"the client did not start the server, see {client.log}")
            time.sleep(0.0005)
        self.alive = os.open(self.dir / "alive", os.O_RDWR)
        port = int((self.dir / "port").read_text())
        time.sleep(WAIT)
        self.video = socket.create_connection(("127.0.0.1", port))
        self.video.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        self.control = socket.create_connection(("127.0.0.1", port))
        threading.Thread(target=self.drain, args=(self.control,), daemon=True).start()
        self.at = 0
        self.video.sendall(b"Fake".ljust(64, b"\0") + b"h264" + struct.pack(">III", 1 << 31, 1080, 2400)
                           + struct.pack(">QI", 1 << 62, len(self.config)) + self.config)

    def drain(self, s):
        try:
            while s.recv(4096):
                pass
        except OSError:
            pass

    def send(self):
        i = self.at % len(self.pictures)
        p = self.pictures[i]
        self.video.sendall(struct.pack(">QI", (1 << 61 if i == 0 else 0) | self.at * 16667, len(p)) + p)
        self.at += 1

    def play(self, seconds, fps):
        """Sends pictures at `fps`, or as fast as the client takes them if it is 0."""
        start = time.monotonic()
        n = 0
        while (now := time.monotonic()) < start + seconds:
            if fps and (wait := start + n / fps - now) > 0:
                time.sleep(wait)
                continue
            self.send()
            n += 1

    def close(self):
        for s in ("video", "control"):
            if hasattr(self, s):
                getattr(self, s).close()
        if hasattr(self, "alive"):
            os.write(self.alive, b"\n")
            time.sleep(0.01)
            os.close(self.alive)
            del self.alive
        for f in ("up", "port"):
            (self.dir / f).unlink(missing_ok=True)


def latency(t, since=0, until=1 << 62):
    """How long each picture took from its packet to the end of the present, in ms."""
    return [(now - came) / 1000 for now, came, _ in t.get("P", []) if since <= came < until]


def part(t, a, b, since=0, until=1 << 62):
    """The median time between two points of the same picture, in ms."""
    first = {came: now for now, came, _ in t.get(a, [])} if a != "R" else {came: came for _, came, _ in t.get("R", [])}
    d = [(now - first[came]) / 1000 for now, came, _ in t.get(b, []) if came in first and since <= came < until]
    return statistics.median(d) if d else None


def replay(which, display, device, log):
    r = {}
    c = Client(which, "trace", display, device.adb, log)
    try:
        device.connect(c)
        device.send()
        c.wait_picture()
        device.play(0.2, 60)
        a = us()
        device.play(1.0, 60)
        b = us()
        time.sleep(0.05)
        flood = us()
        device.play(0.5, 0)
        end = us()
        t = c.trace()
    finally:
        c.stop(device)
    r["start"] = [(t["P"][0][0] - c.start) / 1000 - 1000 * WAIT]
    r["latency"] = latency(t, a, b)
    r["decode"] = part(t, "R", "D", a, b)
    r["upload"] = part(t, "D", "U", a, b)
    r["present"] = part(t, "U", "P", a, b)
    sent = sum(1 for _, came, _ in t["R"] if a <= came < b)
    r["skipped"] = [100 * (sent - len(r["latency"])) / sent]
    rate = lambda tag: sum(1 for now, _, _ in t.get(tag, []) if flood <= now < end) / (end - flood) * 1e6
    r["fps_decoded"], r["fps_shown"] = [rate("D")], [rate("P")]
    return r


def finish(which, display, device, log):
    """Like the first part of `replay`, but up to when the card has drawn the picture."""
    c = Client(which, "trace", display, device.adb, log, finish=True)
    try:
        device.connect(c)
        device.send()
        c.wait_picture()
        device.play(0.2, 60)
        a = us()
        device.play(1.0, 60)
        b = us()
        time.sleep(0.05)
        t = c.trace()
    finally:
        c.stop(device)
    # The card's line comes just before that of the present it belongs to.
    done = sorted(now for now, _, _ in t["G"])
    r = [(max(d for d in done if d <= now) - came) / 1000 for now, came, _ in t["P"] if a <= came < b]
    return {"done": r}


def load(which, display, device, log):
    r = {}
    c = Client(which, "plain", display, device.adb, log)
    try:
        device.connect(c)
        device.play(0.4, 60)
        for name, seconds, fps in (("cpu_motion", 1.0, 60), ("cpu_idle", 0.8, 10)):
            a, t = c.cpu(), time.monotonic()
            device.play(seconds, fps)
            r[name] = [1000 * (c.cpu() - a) / (time.monotonic() - t)]
            if fps == 60:
                r |= {k.lower(): [v] for k, v in c.memory().items()}
    finally:
        c.stop(device)
    return r


def phone(which, display, pointer, log):
    r = {}
    c = Client(which, "trace", display, None, log)
    ticks = []
    try:
        c.wait_picture()
        time.sleep(0.8)
        for i in range(TICKS):
            time.sleep(0.24 + random.random() * 0.03)
            ticks.append(us())
            pointer.wheel(1 if i % 2 == 0 else -1)
        time.sleep(0.25)
        t = c.trace()
    finally:
        c.stop()
        time.sleep(REST)
        with open(log, "a") as f:
            f.writelines(f"T I {at} 0 0\n" for at in ticks)
    r["start"] = [(t["P"][0][0] - c.start) / 1000]
    r["latency"] = latency(t, ticks[0])
    came = sum(1 for _, came, _ in t["R"] if ticks[0] <= came <= t["P"][-1][1])
    r["skipped"] = [100 * (came - len(r["latency"])) / came]
    r["input"], r["to_client"], r["to_wire"], r["device"], r["picture"] = [], [], [], [], []
    arrivals = [(came, size) for _, came, size in t["R"]]
    # Down from the top of the list, then back up. Only the way down is measured: its first picture is several
    # times larger than any other, so it can be told from those of the animation that still runs.
    for i, at in list(enumerate(ticks))[::2]:
        until = ticks[i + 1] if i + 1 < len(ticks) else 1 << 62
        seen = next((now for now, _, _ in t.get("E", []) if at <= now < until), None)
        sent = next((now for now, _, _ in t.get("S", []) if seen and seen <= now < until), None)
        first = next((came for came, size in arrivals if sent and sent < came < until and size > BIG), None)
        shown = next((now for now, came, _ in t["P"] if first and came >= first), None)
        if shown is None:
            continue
        for k, v in (("input", shown - at), ("to_client", seen - at), ("to_wire", sent - seen), ("device", first - sent), ("picture", shown - first)):
            r[k].append(v / 1000)
    r["missed"] = [len(ticks[::2]) - len(r["input"])]
    return r


# The run

def busy():
    f = list(map(int, Path("/proc/stat").read_text().splitlines()[0].split()[1:]))
    return (sum(f[:3]) + sum(f[5:8])) / os.sysconf("SC_CLK_TCK")


def wait_for_calm():
    """Gives other programs up to 6 s to finish what they do."""
    for _ in range(40):
        b = busy()
        time.sleep(0.15)
        if (busy() - b) / 0.15 < CALM:
            return


def gpu():
    try:
        return float(sh("nvidia-smi", "--query-gpu=utilization.gpu", "--format=csv,noheader,nounits"))
    except (OSError, ValueError, SystemExit):
        return 0.0


def quantile(v, q):
    v = sorted(v)
    return v[min(len(v) - 1, int(q * len(v)))]


def main():
    clients = o.clients.split(",")
    W.mkdir(parents=True, exist_ok=True)
    jobs = [threading.Thread(target=f, args=(k,)) for k in ("plain", "trace")
            for f in (build_veincast, *([build_scrcpy] if any("scrcpy" in c for c in clients) else []))]
    if not o.no_replay:
        jobs.append(threading.Thread(target=build_finish))
    failed = []
    threading.excepthook = lambda a: failed.append(a.exc_value)
    for j in jobs: j.start()
    for j in jobs: j.join()
    if failed:
        sys.exit(str(failed[0]))
    clip = packets(make_clip())

    # {(client, session): [one dict of samples for each run]}
    got, again, sway, waited = {}, [], None, 0.0
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))
    lock = open(o.lock, "a") if not o.no_phone and o.lock.parent.is_dir() else None
    began = time.time()
    try:
        sway, display = start_sway()
        pointer, device = Pointer(display), Device(clip)
        pointer.move(SIZE[0] // 2, SIZE[1] // 2)

        def session(kind, f, which, *args):
            nonlocal waited
            key = (which, kind)
            log = W / f"{kind}-{which}.log"
            for attempt in range(1 if kind == "phone" else 3):
                t = time.time()
                wait_for_calm()
                waited += time.time() - t
                before = gpu()
                b, t = busy(), time.time()
                Client.used = 0
                try:
                    r = f(which, display, *args, log)
                except (RuntimeError, OSError, KeyError) as e:
                    print(f"bench: {kind} of {which} failed: {e!r}", file=sys.stderr)
                    continue
                r["others"] = [(busy() - b - Client.used) / (time.time() - t)]
                r["gpu"] = [before]
                if r["others"][0] > CALM and len(again) < 2 * o.runs and kind != "phone" and attempt < 2:
                    again.append(key)
                    continue
                got.setdefault(key, []).append(r)
                return

        def round_of(i, *kinds):
            order = clients[i % len(clients):] + clients[:i % len(clients)]
            for kind, f, *args in kinds:
                for which in order:
                    session(kind, f, which, *args)

        for i in range(o.runs):
            if not o.no_replay:
                round_of(i, ("replay", replay, device), ("finish", finish, device), ("load", load, device))
            if not o.no_phone and i < o.phone_runs:
                t = time.time()
                if lock: fcntl.flock(lock, fcntl.LOCK_EX)
                waited += time.time() - t
                try:
                    round_of(i, ("phone", phone, pointer))
                finally:
                    if lock: fcntl.flock(lock, fcntl.LOCK_UN)
            print(f"bench: round {i + 1} of {o.runs}, {time.time() - began:.0f} s, {waited:.0f} of them waiting for the phone or a calm machine", file=sys.stderr)
    finally:
        if sway:
            sway.terminate()
            sway.wait()
    report(clients, got, again)
    if o.json:
        o.json.write_text(json.dumps({f"{c} {k}": v for (c, k), v in got.items()}))


def report(clients, got, again):
    def samples(c, kind, name):
        v = [r[name] for r in got.get((c, kind), []) if r.get(name) is not None]
        return [x for r in v for x in (r if isinstance(r, list) else [r])]

    def per_run(c, kind, name, q):
        v = [r[name] for r in got.get((c, kind), []) if r.get(name)]
        return [quantile(r, q) if isinstance(r, list) else r for r in v]

    rows = []

    def row(title, kind, name, q=0.5, unit="ms", digits=1):
        cells = []
        for c in clients:
            v, runs = samples(c, kind, name), per_run(c, kind, name, q)
            cells.append(f"{quantile(v, q):.{digits}f} ({min(runs):.{digits}f}-{max(runs):.{digits}f})" if v and runs else "-")
        rows.append((title, unit, *cells))

    if any(k == "phone" for _, k in got):
        row("input to picture, median", "phone", "input")
        row("input to picture, p95", "phone", "input", 0.95)
        row("  mouse to client", "phone", "to_client", digits=2)
        row("  client to socket", "phone", "to_wire", digits=2)
        row("  phone and cable", "phone", "device")
        row("  packet to present", "phone", "picture")
        row("start to picture", "phone", "start", digits=0)
        row("packet to present, median", "phone", "latency", digits=2)
        row("packet to present, p95", "phone", "latency", 0.95, digits=2)
        row("packet to present, p99", "phone", "latency", 0.99, digits=2)
        row("skipped", "phone", "skipped", unit="%")
    if any(k == "replay" for _, k in got):
        rows.append(("replayed clip, no phone", "", *[""] * len(clients)))
        row("packet to present, median", "replay", "latency", digits=2)
        row("packet to present, p95", "replay", "latency", 0.95, digits=2)
        row("packet to present, p99", "replay", "latency", 0.99, digits=2)
        row("  packet to decoded", "replay", "decode", digits=2)
        row("  decoded to uploaded", "replay", "upload", digits=2)
        row("  uploaded to presented", "replay", "present", digits=2)
        row("packet to card done, median", "finish", "done", digits=2)
        row("packet to card done, p95", "finish", "done", 0.95, digits=2)
        row("packet to card done, p99", "finish", "done", 0.99, digits=2)
        row("start to picture, less the phone", "replay", "start", digits=0)
        row("skipped at 60 fps", "replay", "skipped", unit="%")
        row("most pictures decoded", "replay", "fps_decoded", unit="fps", digits=0)
        row("most pictures shown", "replay", "fps_shown", unit="fps", digits=0)
        row("CPU, 60 fps", "load", "cpu_motion", unit="ms/s", digits=0)
        row("CPU, still screen", "load", "cpu_idle", unit="ms/s", digits=0)
        row("memory, RSS", "load", "rss", unit="MB", digits=0)
        row("memory, PSS", "load", "pss", unit="MB", digits=0)
    head = ("", "unit", *clients)
    widths = [max(len(r[i]) for r in [head, *rows]) for i in range(len(head))]
    for r in [head, *rows]:
        print("  ".join(x.ljust(w) for x, w in zip(r, widths)).rstrip())
    for c in clients:
        n = {k: len(got.get((c, k), [])) for k in ("phone", "replay", "load")}
        print(f"{c}: runs {n}, input samples {len(samples(c, 'phone', 'input'))}, not seen {sum(samples(c, 'phone', 'missed'))}")
    busy, video = ([x for v in got.values() for r in v for x in r[k]] for k in ("others", "gpu"))
    if busy:
        print(f"machine: other programs used {statistics.median(busy):.1f} cores in the middle run and {max(busy):.1f} in the worst; "
              f"{len(again)} runs repeated because they used more than {CALM}. "
              f"GPU before a run: {statistics.median(video):.0f}% ({max(video):.0f}% at worst). Between brackets: the lowest and highest run.")


main()
