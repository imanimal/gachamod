import { useEffect } from "react";
import { useThree } from "@react-three/fiber";
import { compiled } from "./compiled";

export type Loop = "always" | "never";

/** Inside a Canvas whose `frameloop` starts as "never": compiles its shaders without stopping the page, then says with
 *  `onLoop` when to draw: while one of the screens `near` names is in view or about to be. The scene itself stays:
 *  building one again on the way back would stop the page. The Canvas has to get the answer as its `frameloop` prop: it
 *  sets itself up again now and then (a new size, a new parent), and goes back to what the prop says. */
export default function Rest({ near, onLoop }: { near: string; onLoop: (loop: Loop) => void }) {
  const get = useThree((s) => s.get);
  useEffect(() => {
    let io: IntersectionObserver | undefined, over = false;
    const seen = new Set<Element>(), { gl, scene, camera } = get();
    gl.debug.checkShaderErrors = false; // asking about a shader waits for it
    gl.compile(scene, camera);
    void compiled(gl.getContext() as WebGL2RenderingContext).then(() => {
      if (over) return;
      io = new IntersectionObserver((es) => {
        es.forEach((e) => { if (e.isIntersecting) seen.add(e.target); else seen.delete(e.target); });
        onLoop(seen.size ? "always" : "never");
      }, { rootMargin: "25% 0px" });
      document.querySelectorAll(near).forEach((el) => io!.observe(el));
    });
    return () => { over = true; io?.disconnect(); };
  }, [near, get, onLoop]);
  return null;
}
