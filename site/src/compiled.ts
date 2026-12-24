/** A graphics driver that restarts, or a laptop that wakes up, takes every WebGL drawing away, and usually gives it back a
 *  moment later. `gone` runs when it doesn't. */
export function watchLoss(el: HTMLElement, gone: () => void): () => void {
  let wait = 0;
  const lost = (e: Event) => { e.preventDefault(); clearTimeout(wait); wait = window.setTimeout(gone, 3000); }, back = () => clearTimeout(wait);
  el.addEventListener("webglcontextlost", lost, true);
  el.addEventListener("webglcontextrestored", back, true);
  return () => { clearTimeout(wait); el.removeEventListener("webglcontextlost", lost, true); el.removeEventListener("webglcontextrestored", back, true); };
}

/** Waits until everything sent to `gl` so far has been done, shaders and all, without stopping the page: asking a shader
 *  whether it's ready blocks until it is (up to a second in Firefox), a fence can be looked at. */
export const compiled = (gl: WebGL2RenderingContext) => new Promise<void>((done) => {
  const fence = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0);
  gl.flush();
  const look = () => {
    if (!fence || gl.isContextLost() || gl.getSyncParameter(fence, gl.SYNC_STATUS) === gl.SIGNALED) { gl.deleteSync(fence); done(); } else setTimeout(look, 8);
  };
  look();
});
