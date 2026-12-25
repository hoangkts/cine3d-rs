#!/usr/bin/env python3
"""Opt-in, offline migration of trusted Cine3D v2 SDF exports only.

Use Python 3.10+ with this repository's watch.html. Never execute on a request
path or treat a matching template as proof of the embedded project's safety.
"""
import argparse
import hashlib
import html
import json
from pathlib import Path

WATCH = Path(__file__).resolve().parents[1] / 'crates/cine3d-engine/src/watch.html'
HEADER = '2a1dce73bb12fc93852e054ea0fea16def634620fb07072c51c0ffa133a37b1e'
ORIGINAL = 'ab66458fce465f6aaa5813f1f81a9f31d29dc29e5d0a9058a2c2778e17b0802f'
DATA_OPEN = '<script id="cine3d-data" type="application/json">'
BOUNDARY = '</script>\n  <script>\n'

SCHEDULER = r'''
    // Cine3D WebGL idle scheduler v1
    const periodMs = 1000 / fps;
    let pending = null, nextDue = 0, lastDraw = null;
    let pageAway = false, needsRedraw = true;
    const visible = () => !pageAway && !document.hidden;
    function enqueue() {
      if (pending === null && visible() && (playing || needsRedraw)) {
        pending = requestAnimationFrame(renderFrame);
      }
    }
    function refresh() {
      needsRedraw = true;
      enqueue();
    }
    function reconcilePlayback() {
      if (pending !== null) cancelAnimationFrame(pending);
      pending = null;
      nextDue = 0;
      lastDraw = null;
      const active = playing && visible();
      if (recorder) {
        if (!active && recorder.state === 'recording') recorder.pause();
        else if (active && recorder.state === 'paused') recorder.resume();
      }
      syncAudio(currentTime, active);
      enqueue();
    }
    document.addEventListener('visibilitychange', reconcilePlayback);
    window.addEventListener('pagehide', () => { pageAway = true; reconcilePlayback(); });
    window.addEventListener('pageshow', () => { pageAway = false; reconcilePlayback(); });
    canvas.addEventListener('webglcontextlost', (event) => {
      event.preventDefault();
      playing = false;
      needsRedraw = false;
      reconcilePlayback();
      if (recorder && recorder.state !== 'inactive') recorder.stop();
      updatePlayBtn();
      showError('Đã mất kết nối WebGL. Hãy tải lại trang hoặc xem bản MP4.');
    });
    function seekTo(sec) {
      currentTime = Math.min(Math.max(0, sec), Math.max(0, totalDuration - 1 / fps));
      needsRedraw = true;
      reconcilePlayback();
    }
    btnPlay.addEventListener('click', () => {
      playing = !playing;
      updatePlayBtn();
      reconcilePlayback();
    });
'''

TICK = r'''    function renderFrame(now) {
      pending = null;
      if (!visible() || (!playing && !needsRedraw)) return;
      if (playing && !needsRedraw && now + 0.01 < nextDue) {
        enqueue();
        return;
      }
      const dt = lastDraw === null ? 0 : Math.max(0, (now - lastDraw) / 1000);
      lastDraw = now;
      // Skip missed deadlines. Never issue catch-up draws in a burst.
      nextDue = (needsRedraw || !nextDue || now >= nextDue + periodMs)
        ? now + periodMs : nextDue + periodMs;
      needsRedraw = false;
      if (playing) {
        currentTime += dt;
        if (currentTime >= totalDuration) {
          if (recorder && recorder.state === 'recording') {
            recorder.stop();
            currentTime = Math.max(0, totalDuration - 1 / fps);
            playing = false;
            updatePlayBtn();
            syncAudio(currentTime, false);
          } else currentTime %= totalDuration;
        }
      }
      if (dt > 0) fpsSmoothed = fpsSmoothed * 0.92 + (1 / dt) * 0.08;
'''

REC = r'''    btnRecord.addEventListener('click', () => {
      if (recorder) {
        if (recorder.state !== 'inactive') recorder.stop();
        return;
      }
      if (!canvas.captureStream || typeof MediaRecorder === 'undefined') {
        alert('Trình duyệt chưa hỗ trợ ghi trực tiếp từ Canvas.');
        return;
      }
      let stream;
      function release() {
        if (mediaDestNode && audioSrc) { try { audioSrc.disconnect(mediaDestNode); } catch {} }
        if (stream) stream.getTracks().forEach(track => track.stop());
        mediaDestNode = null;
        recorder = null;
        recordedChunks = [];
        selRes.disabled = false;
        btnRecord.classList.remove('recording');
        btnRecord.textContent = '⏺ Ghi Video (GPU)';
      }
      try {
        stream = canvas.captureStream(fps);
        if (audioOn && audioCtx) {
          mediaDestNode = audioCtx.createMediaStreamDestination();
          for (const tr of mediaDestNode.stream.getAudioTracks()) stream.addTrack(tr);
        }
        const mime = ['video/mp4','video/webm;codecs=vp9,opus','video/webm']
          .find(t => MediaRecorder.isTypeSupported(t));
        if (!mime) throw Error('Không có codec ghi hình tương thích');
        recordedChunks = [];
        recorder = new MediaRecorder(stream, {mimeType: mime, videoBitsPerSecond: 6000000});
        recorder.ondataavailable = e => { if (e.data?.size) recordedChunks.push(e.data); };
        recorder.onstop = () => {
          const blob = new Blob(recordedChunks, {type: mime});
          release();
          if (!blob.size) return;
          const a = document.createElement('a');
          a.href = URL.createObjectURL(blob);
          a.download = 'cine3d-gpu-render.' + (mime.includes('mp4') ? 'mp4' : 'webm');
          a.click();
          setTimeout(() => URL.revokeObjectURL(a.href), 15000);
        };
        recorder.start();
        playing = true;
        seekTo(0);
        updatePlayBtn();
        selRes.disabled = true;
        btnRecord.classList.add('recording');
        btnRecord.textContent = '⏹ Đang ghi... Bấm dừng';
      } catch (err) {
        release();
        alert('Không khởi động được ghi hình. ' + err.message);
      }
    });
'''


def once(text, old, new):
    if text.count(old) != 1:
        raise ValueError(f"Unexpected template near {old[:48]!r}")
    return text.replace(old, new)


def patch_js(js):
    """Replace only known scheduler/recorder blocks, leaving SDF shaders intact."""
    if hashlib.sha256(js.encode()).hexdigest() != ORIGINAL:
        raise ValueError("Unknown JavaScript. Expected the original v2 SDF export.")

    def block(start, end, new):
        nonlocal js
        left = js.index(start)
        js = js[:left] + new + js[js.index(end, left):]

    js = once(js, "const gl = canvas.getContext", """const handheld = matchMedia('(pointer: coarse), (max-width: 768px)').matches;
    const gl = canvas.getContext""")
    js = once(js, "powerPreference: 'high-performance'",
              "powerPreference: handheld ? 'low-power' : 'default'")
    js = once(js, "let targetHeight = 540;", "let targetHeight = handheld ? 216 : 540;")
    js = once(js, "let playing = true;", "let playing = false;")
    js = once(js, "let lastNow = performance.now();", "")
    js = once(js, "let fpsSmoothed = 30;", "let fpsSmoothed = fps;")
    js = once(js, "const scrubber = document.getElementById('scrubber');", """selRes.add(new Option('216p (Điện thoại)', '216'));
    selRes.value = String(targetHeight);
    const scrubber = document.getElementById('scrubber');""")
    js = once(js, "if (!audioOn || !audioCtx || !audioBuf) return;", "")
    js = once(js, "if (!shouldPlay) return;",
              "if (!shouldPlay || !audioOn || !audioCtx || !audioBuf || document.hidden || pageAway) return;")
    block("    function seekTo(sec) {", "    btnRestart.addEventListener('click'", SCHEDULER)
    for button, flag in [('btnRain', 'rainEnabled'), ('btnBloom', 'bloomEnabled'), ('btnGrain', 'grainEnabled')]:
        toggle = f"{button}.classList.toggle('active', {flag});"
        js = once(js, toggle, toggle + "\n      refresh();")
    js = once(js, "      resizeTargets(targetHeight);\n    });",
              "      resizeTargets(targetHeight);\n      refresh();\n    });")
    block("    btnDownload.addEventListener('click'", "    window.addEventListener('keydown'",
          "    btnDownload.addEventListener('click', downloadCinemaHtml);\n" + REC)
    block("    function renderFrame(now) {", "      if ((frameCounter & 7) === 0)", TICK)
    js = once(js, "        requestAnimationFrame(renderFrame);\n        return;",
              "        showError('Thiếu dữ liệu cảnh.');\n        return;")
    js = once(js, "      gl.useProgram(blurProg);", "      if (bloomEnabled) {\n      gl.useProgram(blurProg);")
    js = once(js, "      // Pass 4: ACES", "      }\n      // Pass 4: ACES")
    js = once(js, "      requestAnimationFrame(renderFrame);\n    }", "      enqueue();\n    }")
    js = once(js, "    requestAnimationFrame(renderFrame);\n  })();",
              "    updatePlayBtn();\n    enqueue();\n  })();")
    return once(js, "  })();\n  </script>", "  })();\n  }\n  </script>")


def mp4_ready(folder, confirmed):
    movie = folder / "cinema/final.mp4"
    if movie.parent.is_symlink() or movie.is_symlink() or not movie.is_file() or not movie.stat().st_size:
        return False
    sources = [folder / part for part in ("cut.json", "scene.json", "score.json")]
    if not any(path.exists() or path.is_symlink() for path in sources):
        return confirmed
    if not sources[0].is_file() or not sources[1].is_file():
        return False
    modified = movie.stat().st_mtime_ns
    return all(not path.is_symlink() and
               (not path.exists() or (path.is_file() and path.stat().st_mtime_ns <= modified))
               for path in sources)


def migrate(raw, ready):
    head, payload_and_code = raw.decode("utf-8").split(DATA_OPEN)
    payload, js = payload_and_code.split(BOUNDARY)
    if "</script" in payload.lower() or "<!--" in payload:
        raise ValueError("Unsafe JSON script boundary")
    data = json.loads(payload)
    cut = data["cut"]
    title = html.escape(cut["title"], quote=False).replace('"', '&quot;')
    # Normalize only the two title slots of the original layout.
    normalized = head
    for tag in ("<title>", "text-overflow:ellipsis;\">"):
        normalized = once(normalized, tag + title, tag + "__CINE3D_TITLE__")
    if hashlib.sha256(normalized.encode()).hexdigest() != HEADER:
        raise ValueError("Unknown layout. Expected an unmodified v2 SDF export.")
    js = patch_js(js)
    fps = int(cut["fps"])
    frames = sum(int(shot["frames"]) for shot in cut["shots"])
    if fps <= 0 or frames <= 0 or not data["scenes"] or "score" not in data:
        raise ValueError("Invalid Cine3D project")
    seconds = (frames + fps - 1) // fps
    watch = WATCH.read_text(encoding="utf-8")
    watch = once(watch, "__CINE3D_READY__", "yes" if ready else "no")
    watch = once(watch, "__CINE3D_DURATION__", f"{seconds // 60}:{seconds % 60:02} · {fps} fps")
    watch = once(watch, "__CINE3D_TITLE__", title)
    head = once(head, '<button id="btn-fs"',
                '<button id="close3d" type="button">Đóng 3D</button>\n          <button id="btn-fs"')
    head = once(head, "<body>", '<body>\n  ' + watch + '\n  <template id="controls-template">')
    return (head + "</template>\n  " + DATA_OPEN + payload + BOUNDARY +
            "  function startWebGL() {\n" + js).encode("utf-8")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("src", type=Path, help="Original cinema-player.html")
    p.add_argument("dst", type=Path, help="New, unused output path")
    p.add_argument("--mp4-ready", action="store_true",
                   help="Attest that the adjacent MP4 is current when there are no project JSON files")
    args = p.parse_args()
    try:
        if args.src.resolve() == args.dst.resolve():
            p.error("Choose a different output file.")
        ready = mp4_ready(args.src.parent, args.mp4_ready)
        if args.mp4_ready and not ready:
            p.error("MP4 missing, empty, linked, stale or project incomplete. No file written.")
        result = migrate(args.src.read_bytes(), ready)
        with args.dst.open("xb") as out:
            out.write(result)
    except (OSError, ValueError, KeyError, TypeError) as exc:
        p.error(str(exc))
    print(f"Saved {args.dst}  mp4_ready={ready}  sha256={hashlib.sha256(result).hexdigest()}")


if __name__ == "__main__":
    main()
