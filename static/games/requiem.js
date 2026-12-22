// Requiem's frame boot. The game is vendored from npm by scripts/vendor.mjs, as Dino Blink is, and like it is built on
// journey-engine 1.1.2, which has no WebGL fallback: without a WebGPU adapter, say so instead of showing a black canvas.
import init from "/vendor/requiem@1.0.1/requiem.js";

function noGpu() {
  const box = document.createElement("div");
  box.className = "no-gpu";
  box.innerHTML = "<p class=\"no-gpu-k\">no webgpu adapter found</p><p>Requiem runs on WebGPU only. Open it in a browser with WebGPU to play.</p>";
  document.body.replaceChildren(box);
}
const adapter = navigator.gpu ? await navigator.gpu.requestAdapter().catch(() => null) : null;
if (!adapter) noGpu();
else await init().catch(noGpu);
