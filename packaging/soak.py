"""Linux release soak on a disposable display. No interaction with the caller's desktop."""

from Xlib import display, X
import os, subprocess, time, tempfile, json
from Xlib.ext import xtest
import atexit, sys, statistics, argparse
from pathlib import Path

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--binary", default="target/release/momo-app")
parser.add_argument(
    "--idle", type=int, default=120, help="compact measurement, in seconds"
)
parser.add_argument("--cycles", type=int, default=45, help="Settings open/close cycles")
parser.add_argument("--saver", action="store_true")
args = parser.parse_args()
if not __debug__ or args.idle < 1 or args.cycles < 1:
    parser.error("Use positive durations and enable assertions")
if os.environ.get("MOMO_SOAK_CHILD") != "1":
    env = dict(os.environ, MOMO_SOAK_CHILD="1")
    for key in [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "DBUS_SESSION_BUS_ADDRESS",
        "XAUTHORITY",
        "SESSION_MANAGER",
    ]:
        env.pop(key, None)
    sys.exit(
        subprocess.call(["dbus-run-session", "--", sys.executable, *sys.argv], env=env)
    )
assert not os.environ.get("DISPLAY") and not os.environ.get("WAYLAND_DISPLAY")
server = subprocess.Popen(
    ["Xvfb", "-displayfd", "1", "-screen", "0", "1280x800x24", "-nolisten", "tcp"],
    stdout=subprocess.PIPE,
)
atexit.register(lambda: (server.terminate(), server.wait()))
num = server.stdout.readline().decode().strip()
assert num.isdigit() and server.poll() is None
os.environ["DISPLAY"] = ":" + num
os.environ.pop("WAYLAND_DISPLAY", None)
D = display.Display()
root = D.screen().root
with tempfile.TemporaryDirectory() as tmp:
    assert os.environ.get("DBUS_SESSION_BUS_ADDRESS") and not os.environ[
        "DBUS_SESSION_BUS_ADDRESS"
    ].startswith("unix:path=/run/user/")
    env = dict(
        os.environ,
        XDG_RUNTIME_DIR=tmp,
        XDG_CONFIG_HOME=tmp,
        HOME=tmp,
        XDG_CACHE_HOME=tmp,
        PULSE_SERVER="unix:" + tmp + "/unused",
        LIBGL_ALWAYS_SOFTWARE="1",
        WINIT_X11_SCALE_FACTOR="1.0",
    )
    exe = args.binary
    mode = "battery_saver" if args.saver else "default"
    duration = args.idle
    cycles = args.cycles
    cfg = Path(tmp) / "momo/config.json"
    cfg.parent.mkdir()
    # The stress loop clicks fixed positions on the full pill, not the peek tab.
    cfg.write_text(json.dumps({"hide_behavior": "always", "battery_saver": args.saver}))
    start = time.monotonic()
    p = subprocess.Popen([exe], env=env)
    try:
        while True:
            assert p.poll() is None and time.monotonic() - start < 10
            w = next(
                (
                    v
                    for v in root.query_tree().children
                    if v.get_wm_name() == "Momo"
                    and v.get_attributes().map_state == X.IsViewable
                ),
                None,
            )
            if w:
                break
            time.sleep(0.01)
        mapped = round(1000 * (time.monotonic() - start))
        time.sleep(4)
        w.set_input_focus(X.RevertToParent, X.CurrentTime)
        D.sync()

        def click(x, y, button=1):
            xy = root.translate_coords(w, 0, 0)
            xtest.fake_input(D, X.MotionNotify, x=x + xy.x, y=y + xy.y)
            D.sync()
            time.sleep(0.15)
            for event in [X.ButtonPress, X.ButtonRelease]:
                xtest.fake_input(D, event, button)
                D.sync()
                time.sleep(0.1)
            time.sleep(0.85)

        proc = Path("/proc") / str(p.pid)
        hz = os.sysconf("SC_CLK_TCK")

        def sample():
            stat = (proc / "stat").read_text().split()
            return (
                time.monotonic(),
                sum(map(int, stat[13:15])) / hz,
                int(stat[23]) * os.sysconf("SC_PAGE_SIZE") / 2**20,
                len(list((proc / "fd").iterdir())),
                int(stat[19]),
            )

        def measure(n):
            points = [sample()]
            for _ in range(n):
                time.sleep(1)
                points.append(sample())
            a, b = points[0], points[-1]
            return dict(
                cpu_one_core_pct=round(100 * (b[1] - a[1]) / (b[0] - a[0]), 2),
                rss_MiB=round(statistics.median(v[2] for v in points), 2),
                fds=b[3],
                threads=b[4],
            )

        def move():
            xtest.fake_input(D, X.MotionNotify, x=5, y=720)
            D.sync()
            time.sleep(0.4)

        move()
        idle = measure(duration)
        click(76, 20)
        move()
        assert w.get_geometry().height > 120
        opened = measure(max(4, duration // 2))
        click(33, 30)
        move()
        assert w.get_geometry().height == 44
        samples = []
        for i in range(cycles):
            click(75, 20, 3)
            assert w.get_geometry().height > 180
            click(467, 30)
            move()
            assert w.get_geometry().height == 44
            samples.append(sample()[2:])
        final = measure(4)
        print(
            json.dumps(
                dict(
                    binary=exe,
                    mode=mode,
                    map_ms=mapped,
                    idle=idle,
                    expanded=opened,
                    cycles=samples,
                    after=final,
                )
            ),
            flush=True,
        )
    finally:
        p.terminate()
        try:
            p.wait(timeout=5)
        except subprocess.TimeoutExpired:
            p.kill()
            p.wait()
        D.close()
