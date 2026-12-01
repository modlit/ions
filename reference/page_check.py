"""Checks the ions page in headless Chromium against a local server of public/.

Run (from the repository root): nice uv run --with playwright python reference/page_check.py
"""

import http.server
import json
import socketserver
import sys
import threading
from functools import partial
from pathlib import Path

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[3]
PUBLIC = ROOT / "public"
PORT = 4193
FAILS = []


def check(cond, msg):
    print(("ok   " if cond else "FAIL ") + msg, flush=True)
    if not cond:
        FAILS.append(msg)


def serve():
    handler = partial(http.server.SimpleHTTPRequestHandler, directory=str(PUBLIC))
    handler.log_message = lambda *a: None
    socketserver.TCPServer.allow_reuse_address = True
    httpd = socketserver.ThreadingTCPServer(("127.0.0.1", PORT), handler)
    threading.Thread(target=httpd.serve_forever, daemon=True).start()
    return httpd


def done(pg, timeout=60_000):
    pg.wait_for_function("document.getElementById('status').textContent.startsWith('Done')", timeout=timeout)


def waited(pg, cond, timeout):
    """True if the JS condition holds within timeout ms (no exception)."""
    try:
        pg.wait_for_function(cond, timeout=timeout)
        return True
    except Exception:
        return False


def status_has(text):
    return f"document.getElementById('status').textContent.includes({json.dumps(text)})"


def b_gate_passed():
    return "## B in Si: the stopping gate (passed)" in (ROOT / "data/sources.md").read_text()


def main():
    httpd = serve()
    url = f"http://127.0.0.1:{PORT}/ions/?test=1"
    with sync_playwright() as p:
        b = p.chromium.launch()
        for width in (1400, 390):
            pg = b.new_page(viewport={"width": width, "height": 900})
            errors = []
            pg.on("pageerror", lambda e: errors.append(str(e)))
            pg.goto(url)
            done(pg, 30_000)
            s = pg.evaluate("__ions.summary")
            check(abs(s["y"] - 1.051) <= 0.06, f"[{width}] Ar on W 1 keV on load: Y {s['y']:.4f} +- {s['y_se']:.4f}")
            check(abs(s["r_n"] - 0.334) <= 0.03, f"[{width}] R_N {s['r_n']:.4f}")
            check(pg.evaluate("__ions.tracks.length") > 0, f"[{width}] trajectories returned")
            ink = pg.evaluate("__ions.ink('cascade')")
            check(ink > 500, f"[{width}] cascade canvas has {ink} non-background pixels")
            if width == 1400:
                text = pg.evaluate("document.body.textContent")  # includes the How it works drawer
                for word in ("RustBCA", "GPL-3.0", "10.21105/joss.03298", "channelling", "51bee889"):
                    check(word in text, f"page text has '{word}'")
                # A cancelled run leaves the previous run's header and drawing input in place.
                y_before = pg.inner_text("#y")
                pg.click("#ion [data-sym='Xe']")
                pg.click("#target [data-sym='Au']")
                pg.fill("#energy", "50")
                pg.select_option("#eunit", "keV")
                pg.fill("#angle", "60")
                pg.click("#run")
                pg.wait_for_timeout(50)
                pg.set_viewport_size({"width": 1300, "height": 900})  # a redraw during the run
                pg.wait_for_timeout(300)
                drawn_during = pg.evaluate("__ions.drawn")
                pg.click("#cancel")
                waited(pg, status_has("Cancelled"), 10_000)
                pg.set_viewport_size({"width": 1400, "height": 900})
                pg.wait_for_timeout(300)
                title = pg.inner_text("#title") + " " + pg.inner_text("#subtitle")
                check(title.startswith("Ar on W 1 keV"), f"cancelled run keeps the shown run's header: '{title}'")
                check(pg.inner_text("#y") == y_before, "cancelled run keeps the yield tile")
                drawn = pg.evaluate("__ions.drawn")
                check(drawn_during == {"target": "W", "angle": 0} and drawn == {"target": "W", "angle": 0},
                      f"redraws use the shown run's input: during {drawn_during}, after {drawn}")
                # As in Si.
                pg.click("#presets button:has-text('As in Si')")
                done(pg)
                m = pg.evaluate("__ions.moments")
                rp_um = m["rp"] / 1e4
                check(0.060 <= rp_um <= 0.075, f"As in Si 100 keV: Rp {rp_um:.4f} um")
                shown = pg.inner_text("#rp")
                check("nm" in shown or "µm" in shown, f"Rp shown with units: {shown}")
                check(pg.evaluate("__ions.ink('depth')") > 300, "depth histogram drawn")
                # A sweep from As in Si (sputtering off) skips the sputtering pass.
                pg.select_option("#sweepkind", "angle")
                pg.fill("#sweepn", "3")
                pg.fill("#sweepions", "200")
                pg.click("#sweep")
                fin = waited(pg, "document.getElementById('status').textContent.startsWith('Done')", 20_000)
                pts = pg.evaluate("__ions.sweepData")
                check(fin and len(pts) == 3 and all(p["nS"] == 0 and p["y"] is None for p in pts),
                      f"As in Si sweep, sputtering off: 3 points without the sputtering pass ({fin}, {pts[:1]})")
                if not fin:
                    pg.click("#cancel")
                    waited(pg, status_has("Cancelled"), 60_000)
                # With sputtering on, a long sweep warns and gives a time.
                pg.check("#sputter")
                pg.fill("#sweepn", "12")
                pg.fill("#sweepions", "2000")
                pg.click("#sweep")
                warned = waited(pg, status_has("Cancel stops it"), 30_000)
                st = pg.inner_text("#status")
                check(warned and "min" in st, f"long sweep warns with a time: '{st}'")
                pg.click("#cancel")
                waited(pg, status_has("Cancelled"), 60_000)
                # Energy sweep to the top of the range: the last point stays inside it.
                vals = pg.evaluate("__ions.sweepValues('energy', 3, {ion: {m: 39.948}, E: 1e5})")
                check(max(vals) <= 25e3 * 39.948, f"Ar energy sweep from 100 keV stays in range: {vals}")
                pg.click("#ion [data-sym='H']")
                pg.click("#target [data-sym='W']")
                pg.fill("#energy", "5")
                pg.select_option("#eunit", "keV")
                pg.fill("#angle", "0")
                pg.select_option("#sweepkind", "energy")
                pg.fill("#sweepn", "3")
                pg.fill("#sweepions", "100")
                pg.click("#sweep")
                fin = waited(pg, "document.getElementById('status').textContent.startsWith('Done')", 60_000)
                check(fin and pg.evaluate("__ions.sweepPoints") == 3,
                      f"H on W 5 keV energy sweep finishes 3 points: '{pg.inner_text('#status')}'")
                pg.select_option("#sweepkind", "angle")
                # Out-of-range energy.
                pg.click("#presets button:has-text('Ar on W')")
                done(pg)
                runs = pg.evaluate("__ions.runs")
                pg.fill("#energy", "5")
                pg.select_option("#eunit", "eV")
                pg.click("#run")
                pg.wait_for_timeout(500)
                st = pg.inner_text("#status")
                check("10 eV" in st and pg.evaluate("__ions.runs") == runs, f"5 eV refused with a range message, no run: '{st}'")
                # Ar on W at 20 eV: nothing sputtered.
                pg.fill("#energy", "20")
                pg.click("#run")
                done(pg)
                tiles = pg.inner_text("#tiles")
                check("0 sputtered" in tiles, "Ar on W at 20 eV shows '0 sputtered'")
                check("NaN" not in pg.inner_text("main"), "no NaN anywhere on the page")
                # Grazing: no NaN when few ions stop.
                pg.fill("#energy", "1")
                pg.select_option("#eunit", "keV")
                pg.fill("#angle", "89")
                pg.fill("#nions", "200")
                pg.click("#run")
                done(pg)
                check("NaN" not in pg.inner_text("main"), "89 deg: no NaN")
                pg.fill("#angle", "0")
                pg.fill("#nions", "5000")
                # B by hand into Si: the note.
                pg.click("#ion [data-sym='B']")
                pg.click("#target [data-sym='Si']")
                pg.fill("#energy", "30")
                pg.select_option("#eunit", "keV")
                pg.uncheck("#sputter")
                pg.fill("#nions", "500")
                pg.click("#run")
                done(pg)
                check("overshoot" in pg.inner_text("#notes"), "B in Si with ck 1 carries the overshoot note")
                has_b = pg.locator("#presets button:has-text('B in Si')").count() > 0
                check(has_b == b_gate_passed(), f"B preset present={has_b}, gate passed={b_gate_passed()}")
                # A 12-point angle sweep, cancelled.
                pg.click("#presets button:has-text('Ar on W')")
                done(pg)
                pg.select_option("#sweepkind", "angle")
                pg.fill("#sweepn", "12")
                pg.fill("#sweepions", "1000")
                pg.click("#sweep")
                pg.wait_for_function("__ions.sweepPoints >= 1", timeout=60_000)
                pg.click("#cancel")
                pg.wait_for_function("document.getElementById('status').textContent.includes('Cancelled')", timeout=10_000)
                n = pg.evaluate("__ions.sweepPoints")
                pg.wait_for_timeout(4000)
                n2 = pg.evaluate("__ions.sweepPoints")
                check(n2 == n and n < 12, f"sweep cancelled after {n} of 12 points; none arrived after ({n2})")
                # A short energy sweep runs to the end, with the Yamamura-Tawara curve.
                pg.select_option("#sweepkind", "energy")
                pg.fill("#sweepn", "4")
                pg.fill("#sweepions", "300")
                pg.click("#sweep")
                pg.wait_for_function("document.getElementById('status').textContent.startsWith('Done')", timeout=120_000)
                check(pg.evaluate("__ions.sweepPoints") == 4, "energy sweep finished 4 points")
                check(pg.evaluate("__ions.yamamuraShown") is True, "Yamamura-Tawara curve drawn on the energy sweep")
                check(pg.evaluate("__ions.ink('sweepplot')") > 300, "sweep plot drawn")
                csv = pg.evaluate("__ions.csv('sweep')")
                check(csv.count("\n") >= 5, "sweep CSV has a header and 4 rows")
            sw = pg.evaluate("document.documentElement.scrollWidth")
            check(sw <= width, f"[{width}] no horizontal scroll ({sw})")
            check(not errors, f"[{width}] no page errors {errors[:2]}")
            pg.close()
        # Engine missing: a message, not a blank page.
        pg = b.new_page(viewport={"width": 1400, "height": 900})
        pg.route("**/ions.wasm*", lambda r: r.abort())
        pg.goto(url)
        pg.wait_for_function("document.getElementById('status').classList.contains('err')", timeout=30_000)
        check("engine" in pg.inner_text("#status").lower(), f"wasm blocked: '{pg.inner_text('#status')}'")
        b.close()
    httpd.shutdown()
    print(f"{len(FAILS)} failed" if FAILS else "all passed")
    sys.exit(1 if FAILS else 0)


if __name__ == "__main__":
    main()
