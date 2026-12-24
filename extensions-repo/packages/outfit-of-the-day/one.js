let mod = null;

async function draw() {
  const { game, character } = gachamod.context;
  if (!character) return;
  const [mods, counts] = await Promise.all([gachamod.mods({ character: character.name }), rolls()]);
  mod = pickFor(game.id, character.name, mods, counts);
  $("name").textContent = mod ? mod.name : `No skins for ${character.name} yet.`;
  $("wear").disabled = !mod || mod.enabled;
  $("again").disabled = mods.length < 2;
  $("say").textContent = mod && mod.enabled ? "On now." : "";
  const options = mod ? await gachamod.options(mod.id) : [];
  $("options").replaceChildren(...options.filter((o) => o.values.length > 1).map(option));
}

function option(o) {
  const label = document.createElement("label");
  const pick = document.createElement("select");
  for (const v of o.values) pick.append(new Option(o.names[v] || (o.kind === "switch" ? (v === "1" ? "On" : "Off") : v), v, false, v === o.value));
  pick.addEventListener("change", async () => {
    try { await gachamod.setOption(mod.id, o.id, pick.value); } catch (e) { $("say").textContent = e.message; pick.value = o.value; }
  });
  label.append(o.label, pick);
  return label;
}

$("wear").addEventListener("click", async () => {
  $("wear").disabled = true;
  try { await gachamod.setMods(mod.id, true); await draw(); } catch (e) { $("say").textContent = e.message; $("wear").disabled = false; }
});

$("again").addEventListener("click", async () => {
  await rollAgain(`${gachamod.context.game.id}:${gachamod.context.character.name}`);
  await draw();
});

gachamod.ready.then(draw);
gachamod.on("mods", draw);
