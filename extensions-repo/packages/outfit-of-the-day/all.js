let picks = [];

async function draw() {
  const game = gachamod.context.game.id;
  const [mods, characters, counts] = await Promise.all([gachamod.mods(), gachamod.characters(), rolls()]);
  const withMods = characters.filter((c) => c.mods > 0).sort((a, b) => a.name.localeCompare(b.name));
  picks = withMods.map((c) => ({ character: c, mod: pickFor(game, c.name, mods, counts) })).filter((p) => p.mod);
  const off = picks.filter((p) => !p.mod.enabled).length;
  $("wear").disabled = !off;
  $("say").textContent = !picks.length ? "No skins yet. Install some and come back." : off ? "" : "Everyone wears their pick.";
  $("list").replaceChildren(...picks.map(row));
}

function row({ character, mod }) {
  const li = document.createElement("li");
  if (character.icon && character.icon.startsWith("https:")) {
    const img = document.createElement("img");
    img.src = character.icon;
    img.alt = "";
    li.append(img);
  }
  const text = document.createElement("span");
  text.append(Object.assign(document.createElement("b"), { textContent: character.name }), mod.name);
  const again = Object.assign(document.createElement("button"), { textContent: "Another", ariaLabel: `Another one for ${character.name}` });
  again.addEventListener("click", async () => {
    await rollAgain(`${gachamod.context.game.id}:${character.name}`);
    await draw();
  });
  li.append(text, mod.enabled ? Object.assign(document.createElement("i"), { textContent: "On" }) : "", again);
  return li;
}

$("wear").addEventListener("click", async () => {
  $("wear").disabled = true;
  try {
    const ids = picks.filter((p) => !p.mod.enabled).map((p) => p.mod.id);
    for (let i = 0; i < ids.length; i += 50) await gachamod.setMods(ids.slice(i, i + 50), true);
    await draw();
  } catch (e) {
    $("say").textContent = e.message;
    $("wear").disabled = false;
  }
});

$("again").addEventListener("click", async () => {
  await rollAgain(`${gachamod.context.game.id}:`);
  await draw();
});

gachamod.ready.then(draw);
gachamod.on("context", draw);
gachamod.on("mods", draw);
