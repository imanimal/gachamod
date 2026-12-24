// The film grain on the cards (--grain in styles.css) is noise the browser works out from a formula, anew wherever it shows. On
// a first visit that stopped a scroll for a fifth of a second. Drawn once while the page loads, it's a picture like any other.
export async function drawGrain() {
  const root = document.documentElement, noise = new Image(), c = document.createElement("canvas");
  noise.src = /url\("(.*)"\)/.exec(getComputedStyle(root).getPropertyValue("--grain"))![1];
  await noise.decode();
  c.width = c.height = Math.round(noise.width * Math.min(2, devicePixelRatio));
  c.getContext("2d", { willReadFrequently: true })!.drawImage(noise, 0, 0, c.width, c.height);
  c.toBlob((b) => { if (b) root.style.setProperty("--grain", `url("${URL.createObjectURL(b)}")`); });
}
