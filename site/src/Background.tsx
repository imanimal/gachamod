import { ShaderGradient, ShaderGradientCanvas } from "@shadergradient/react";
import type { Look } from "./games";

// The slow moving colour behind the top of the page, in the current look's colours, with film grain over it. "3d"
// lighting needs no HDR files, so nothing is downloaded at run time.
export default function Background({ look }: { look: Look }) {
  const [c1, c2, c3] = look.shader;
  return (
    <ShaderGradientCanvas style={{ position: "absolute", inset: 0 }} pixelDensity={1} fov={45} pointerEvents="none">
      <ShaderGradient control="props" type="waterPlane" animate="on" uSpeed={0.12} uStrength={2.2} uDensity={1.3}
        uFrequency={5.5} uAmplitude={1} positionX={-0.6} positionY={0} positionZ={0} rotationX={0} rotationY={10}
        rotationZ={50} color1={c1} color2={c2} color3={c3} reflection={0.1} cAzimuthAngle={180} cPolarAngle={90}
        cDistance={3.4} cameraZoom={1} lightType="3d" brightness={1.1} grain="on" grainBlending={0.4} />
    </ShaderGradientCanvas>
  );
}
