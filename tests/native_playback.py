"""Integration test with real MCP, CLI and FFmpeg, and a local mock of the LMS iframe route.

Build with cargo build --workspace --locked --release, then run
python3 tests/native_playback.py [--chromium /path/to/chromium].
Requirements: Python 3.10+, Playwright, H.264/AAC browser, ffmpeg and ffprobe.
No network, production project files or credentials are needed.
"""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[1]
BIN = ROOT / "target/release"
SITE = "https://cinema.test"
SLUG = "demo-film"
PLAYER = SITE + "/api/cine3d-player/" + SLUG
MP4 = SITE + "/api/cine3d-files/" + SLUG + "/cinema/final.mp4"


def render(root):
    folder = root / SLUG
    folder.mkdir()
    for src in (ROOT / "examples/dau-sun-cinema").glob("*.json"):
        shutil.copy(src, folder)
    cut = json.loads((folder / "cut.json").read_text())
    cut["title"] = 'Mầm & bạn • </script><script>window.injected = true</script>'
    cut["shots"] = cut["shots"][:1]
    cut["shots"][0]["frames"] = 24
    (folder / "cut.json").write_text(json.dumps(cut))
    env = dict(os.environ, CINE3D_PROJECTS_ROOT=str(root),
               CINE3D_PUBLIC_BASE_URL=SITE + "/api/cine3d-files",
               CINE3D_WEB_ORIGIN=SITE, CINE3D_CLI_BIN=str(BIN / "cine3d"))
    html = folder / "cinema-player.html"
    video = folder / "cinema/final.mp4"
    with subprocess.Popen([BIN / "cine3d-mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          text=True, env=env) as mcp:
        def call(name, **kwargs):
            msg = {"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                   "params": {"name": name, "arguments": {"project_dir": SLUG, **kwargs}}}
            mcp.stdin.write(json.dumps(msg) + "\n")
            mcp.stdin.flush()
            result = json.loads(mcp.stdout.readline())["result"]
            assert not result.get("isError"), result
            return json.loads(result["content"][0]["text"])

        report = call("export_web_cinema")
        assert report["mp4_url"] is None
        pending = html.read_text()
        assert 'data-ready="no"' in pending
        job = call("start_render_job", width=96)
        deadline = time.monotonic() + 180
        while time.monotonic() < deadline:
            state = call("get_render_job_status", job_id=job["job_id"])
            if state["status"] in ("completed", "failed"):
                break
            time.sleep(.1)
        assert state["status"] == "completed" and state["ffprobe_ok"], state
        assert state["mp4_url"] == MP4 and state["frames_done"] == 24
        ready = html.read_text()
        assert 'data-ready="yes"' in ready, "background render did not refresh player"
        assert call("read_project_files")["mp4_url"] == MP4
        assert call("export_web_cinema")["mp4_url"] == MP4
        data = video.read_bytes()
        assert 0 < data.index(b"moov") < data.index(b"mdat")
        cut["title"] = "Alternative cut"
        call("write_project_files", cut_json=cut)
        assert 'data-ready="no"' in html.read_text()
        assert call("export_web_cinema")["mp4_url"] is None
        assert video.read_bytes() == data
        mcp.stdin.close()
    print("MCP: background render, 24 frames, faststart, URL and stale movie checks passed")
    return pending, ready, data


def check(browser, width, pending, ready, data):
    page = browser.new_page(viewport={"width": width, "height": 380 if width == 390 else 660})
    page.set_default_timeout(8000)
    page.add_init_script("""window.glCalls = 0;
        const ctx = HTMLCanvasElement.prototype.getContext;
        HTMLCanvasElement.prototype.getContext = function(type, ...args) {
          if(type.startsWith("webgl")) window.glCalls++;
          return ctx.call(this, type, ...args);
        };""")
    events, errors = [], []
    page.on("pageerror", lambda err: errors.append(str(err)))
    content = pending
    broken = False

    def serve(route):
        url = route.request.url
        events.append(url)
        if url == PLAYER:
            route.fulfill(content_type="text/html; charset=utf-8", body=content)
        elif url == MP4 and not broken:
            route.fulfill(content_type="video/mp4", body=data)
        else:
            route.fulfill(status=404, body="missing")

    page.route("**/*", serve)
    page.goto(PLAYER)
    assert page.locator("#open3d").is_visible() and page.locator("#play-mp4").is_hidden()
    content = ready
    page.reload()
    assert page.locator("#play-mp4").is_visible()
    assert events == [PLAYER, PLAYER], events
    assert page.locator("iframe,canvas,video").count() == 0
    assert page.evaluate("!window.injected && glCalls === 0 && document.body.scrollWidth <= innerWidth")
    assert page.locator("#save-mp4").get_attribute("href") == MP4
    broken = True
    page.locator("#play-mp4").click()
    page.get_by_text("Thử lại", exact=True).wait_for()
    assert page.evaluate("glCalls === 0")
    broken = False
    page.locator("#play-mp4").click()
    page.wait_for_function("document.querySelector('video')?.currentTime > 0.03")
    page.evaluate("""() => {
        Object.defineProperty(document, 'hidden', {value:true, configurable:true});
        document.dispatchEvent(new Event('visibilitychange'));
    }""")
    assert page.evaluate("document.querySelector('video').paused && glCalls === 0")
    assert not errors, errors
    page.close()
    print(f"Native: {width}px, no eager playback/WebGL, 404, retry, playback and hidden pause passed")


if __name__ == "__main__":
    args = argparse.ArgumentParser()
    args.add_argument("--chromium")
    options = args.parse_args()
    with tempfile.TemporaryDirectory() as work:
        fixture = render(Path(work))
    with sync_playwright() as pw:
        chrom = pw.chromium.launch(executable_path=options.chromium)
        for w in [390, 1280]:
            check(chrom, w, *fixture)
        chrom.close()
