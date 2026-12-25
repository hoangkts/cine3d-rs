"""Check the 24 fps WebGL preview of a trusted local Cine3D export.

  cargo run --locked -p cine3d-cli -- export-web examples/night-ferry-demo --out /tmp/ferry.html
  python3 -m pip install playwright
  python3 -m playwright install chromium
  python3 tests/webgl_perf.py /tmp/ferry.html

Use --chromium PATH for an installed Chromium with SwiftShader.
"""

import argparse
import json
from pathlib import Path

from playwright.sync_api import sync_playwright


# Control the display clock without tying the tests to a particular GPU speed.
CLOCK = r"""
(() => {
  const queue = new Map();
  const a = window.audit = {frames:0, draws:0, contexts:0, sound:0, real:true};
  let id = 0, now = 0;
  window.requestAnimationFrame = fn => { queue.set(++id, fn); return id; };
  window.cancelAnimationFrame = key => queue.delete(key);
  a.pending = () => queue.size;
  a.tick = (n = 1) => {
    const start = a.frames;
    for (let i = 0; i < n; i++) {
      const callbacks = Array.from(queue.values());
      queue.clear();
      now += 1000 / 120;
      for (const fn of callbacks) fn(now);
    }
    return a.frames - start;
  };
  a.hide = hidden => {
    Object.defineProperty(document, 'hidden', {value:hidden, configurable:true});
    document.dispatchEvent(new Event('visibilitychange'));
  };

  const canvas = HTMLCanvasElement.prototype;
  const get = canvas.getContext;
  canvas.getContext = function(type, ...args) {
    if (type.startsWith('webgl')) a.contexts++;
    return get.call(this, type, ...args);
  };
  const gl = WebGL2RenderingContext.prototype;
  for (const method of ['drawArrays', 'drawElements']) {
    const original = gl[method];
    gl[method] = function(...args) {
      a.draws++;
      if (method === 'drawArrays' && this.getParameter(this.DRAW_FRAMEBUFFER_BINDING) === null)
        a.frames++;
      if (a.real) original.apply(this, args);
    };
  }
  for (const method of ['start', 'stop']) {
    const original = AudioBufferSourceNode.prototype[method];
    AudioBufferSourceNode.prototype[method] = function(...args) {
      if (this.loop) a.sound += method === 'start' ? 1 : -1;
      return original.apply(this, args);
    };
  }
})();
"""

CHECK = r"""
() => {
  const a = window.audit, el = id => document.getElementById(id);
  const check = (value, msg) => { if (!value) throw Error(msg); };
  check(!a.contexts && !el('gl-stage'), 'WebGL loaded before opt-in');
  el('open3d').click();
  const c = el('gl-stage'), res = el('sel-res');
  const initial = [c.width, c.height];
  check(a.contexts === 1 && c.height === 216, 'mobile resolution');

  // Run the real shader passes at 64p, including the night-ferry wet reflection.
  res.add(new Option('QA', '64', false, true));
  res.dispatchEvent(new Event('change'));
  check(a.tick() === 1 && !a.pending(), 'expected one static preview');
  const gl = c.getContext('webgl2');
  const rgba = new Uint8Array(c.width * c.height * 4);
  gl.readPixels(0, 0, c.width, c.height, gl.RGBA, gl.UNSIGNED_BYTE, rgba);
  const red = rgba.filter((_, i) => i % 4 === 0);
  check(Math.max(...red) > Math.min(...red) && !gl.getError(), 'blank or invalid preview');
  const first = a.draws;
  a.tick(120);
  check(a.draws === first && !a.pending(), 'idle work');
  for (const pos of [200, 250, 300]) {
    el('scrubber').value = pos;
    el('scrubber').dispatchEvent(new Event('input'));
  }
  check(a.tick(120) === 1 && !a.pending(), 'seeks not coalesced');
  const bloom = a.draws - first;
  el('btn-bloom').click();
  check(a.tick() === 1 && !a.pending(), 'paused update');
  const noBloom = a.draws - first - bloom;
  check(bloom - noBloom === 2 && !gl.getError(), 'bloom bypass');

  // Suppress draw calls only during the accelerated simulated display clock.
  a.real = false;
  el('btn-play').click();
  const fps = a.tick(120);
  check(fps === 24 && a.pending() === 1, 'wrong 120Hz cadence: ' + fps);
  a.hide(true);
  check(!a.pending() && a.tick(120) === 0, 'hidden rendering');
  a.hide(false);
  check(a.tick(120) === 24 && a.pending() === 1, 'resume');
  el('btn-play').click();
  check(!a.pending() && a.tick(120) === 0, 'paused rendering');
  res.value = '720';
  res.dispatchEvent(new Event('change'));
  check(a.tick() === 1 && c.height === 720 && !a.pending(), 'manual size');
  res.value = '64';
  res.dispatchEvent(new Event('change'));
  a.real = true;
  a.tick();
  return {initial, fps, bloom, noBloom};
}
"""


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("html", type=Path)
    parser.add_argument("--chromium")
    parser.add_argument("--skip-record", action="store_true")
    args = parser.parse_args()
    errors = []
    with sync_playwright() as pw:
        browser = pw.chromium.launch(
            executable_path=args.chromium,
            args=["--enable-unsafe-swiftshader", "--use-gl=angle", "--use-angle=swiftshader"],
        )
        page = browser.new_page(viewport={"width": 390, "height": 844}, offline=True)
        page.on("pageerror", lambda error: errors.append(str(error)))
        page.add_init_script(CLOCK)
        page.goto(args.html.resolve().as_uri())
        result = page.evaluate(CHECK)
        page.evaluate("document.getElementById('btn-audio').click()")
        page.wait_for_function("!document.getElementById('btn-record').disabled", polling=25)
        assert page.evaluate("""() => {
          const states = [];
          for (const action of [
            () => document.getElementById('btn-play').click(),
            () => audit.hide(true), () => audit.hide(false),
            () => document.getElementById('btn-audio').click(),
            () => document.getElementById('btn-play').click()
          ]) { action(); states.push(audit.sound); }
          return states;
        }""") == [1, 0, 1, 0, 0]

        if not args.skip_record:
            page.evaluate("""() => {
              const start = MediaRecorder.prototype.start;
              MediaRecorder.prototype.start = function(...args) {
                audit.recorder = this;
                return start.apply(this, args);
              };
              document.getElementById('btn-record').click();
              audit.tick();
            }""")
            page.wait_for_timeout(300)
            assert page.evaluate("""() => {
              const rec = audit.recorder, states = [rec.state];
              audit.hide(true); states.push(rec.state);
              audit.hide(false); states.push(rec.state);
              return states;
            }""") == ["recording", "paused", "recording"]
            for _ in range(3):
                page.evaluate("audit.tick(6)")
                page.wait_for_timeout(200)
            with page.expect_download(timeout=12000) as event:
                page.evaluate("document.getElementById('btn-record').click()")
            result["bytes_recorded"] = event.value.path().stat().st_size
            assert result["bytes_recorded"] > 0
            assert page.evaluate("audit.recorder.stream.getTracks().every(t => t.readyState === 'ended')")
        assert not errors, errors
        print(json.dumps(result))
        browser.close()


if __name__ == "__main__":
    main()
