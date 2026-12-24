// The opening waits for everything it needs to draw: a shader that compiles in the middle of the pour, or as the lid pops,
// stops the page (Firefox takes up to a second for one, and a driver some more when it first draws with it). Each WebGL scene
// says when its first frame is really done.
const waiting = new Set<string>();
/** A scene that has to be ready before the ball pours. */
export const expect = (scene: string) => { waiting.add(scene); };
export const ready = (scene: string) => { waiting.delete(scene); };
export const allReady = () => waiting.size === 0;
