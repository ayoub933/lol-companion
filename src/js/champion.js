// Page d'un champion (recherche) : stats par poste, runes et compétences, build, duels, partenaires et
// meilleurs joueurs.

"use strict";

// ---------- Page d'un champion ----------

// Page d'un champion à la place de l'écran du moment (comme le profil d'un joueur cherché) : à `position` (un de
// ses onglets), sinon à son poste le plus joué. Lue sur OP.GG à la demande, gardée ensuite par l'app.
let champView = null;
async function openChampion(id, position = null) {
  const turn = ++searchTurn;
  const from = champView?.from ?? roleView?.from ?? viewing?.from ?? screenOf(lastState);
  const role = roleView ?? champView?.role ?? null;
  const name = championList.find((c) => c.id === id)?.name ?? "ce champion";
  $("search").classList.add("busy");
  searchMessage(`Page de ${name} : lecture d'OP.GG…`);
  try {
    const page = await invoke("champion_page", { championId: id, position });
    if (turn !== searchTurn) return;
    viewing = null;
    roleView = null;
    champView = { page, from, role };
    $("search-input").value = page.name;
    searchMessage("");
    closeMatch();
    if (lastState) render(lastState);
  } catch (error) {
    if (turn === searchTurn) searchMessage(String(error), true);
  } finally {
    if (turn === searchTurn) $("search").classList.remove("busy");
  }
}

// Comme sur DPM, d'après OP.GG : à gauche son illustration, ses stats à chacun de ses postes (un onglet chacun), sa
// page de runes et ses compétences niveau par niveau ; au milieu son build (avec le % de victoires de chaque choix)
// et ses duels ; à droite ses meilleurs partenaires et ses meilleurs joueurs. Un clic sur un champion ouvre sa page,
// un clic sur un joueur son profil.
const CHAMP_CARDS = ["champ-hero", "champ-stats", "champ-runes", "champ-build", "champ-duels", "champ-duos", "champ-players"];
const DIVISIONS = ["", "I", "II", "III", "IV"];
const percent = (rate) => [decimal(rate * 100), el("small", "", " %")];
// Arrondi par OP.GG au centième : en entier.
const rounded = (rate) => [opggRate(rate), el("small", "", " %")];
let shownChampion = "";
function renderChampion(page) {
  for (const id of CHAMP_CARDS) $(id).hidden = !page;
  if (!page) {
    shownChampion = "";
    return;
  }
  // Une page ne change plus une fois lue : refaite seulement pour un autre champion ou un autre poste.
  const key = `${page.id}|${page.position}`;
  if (key === shownChampion) return;
  shownChampion = key;
  const here = page.positions.find((p) => p.position === page.position);
  renderChampionHero(page, here);
  renderChampionStats(page, here);
  renderChampionRunes(page);
  renderChampionBuild(page);
  renderChampionDuels(page);
  renderChampionDuos(page);
  renderChampionPlayers(page);
}

function renderChampionHero(page, here) {
  setArt($("champ-art"), page.id * 1000);
  const title = upper(page.name);
  $("champ-name").textContent = title;
  $("champ-name").className = `name-box ${title.length > 12 ? "long" : title.length > 9 ? "mid" : ""}`;
  $("champ-tag").textContent = POSITIONS[page.position] ?? upper(page.position);
  $("champ-rank").hidden = !here?.tier;
  $("champ-tier").textContent = here?.tier ? `TIER ${here.tier}` : "";
  $("champ-place").textContent = here?.rank ? `${place(here.rank)} au classement` : "";
}

function renderChampionStats(page, here) {
  // Ses postes (au moins 1 % de ses parties), le plus joué d'abord.
  const tabs = page.positions
    .filter((p) => p.roleRate >= 0.01 || p.position === page.position)
    .map((p) => {
      const on = p.position === page.position;
      const label = POSITIONS[p.position] ?? upper(p.position);
      const tab = el("button", `champ-tab${on ? " on" : ""}`, [label, el("small", "", `${whole(p.roleRate * 100)} %`)]);
      tab.type = "button";
      tab.title = `${page.name} ${label} : ${whole(p.roleRate * 100)} % de ses parties (${whole(p.games)})`;
      if (!on) tab.addEventListener("click", () => openChampion(page.id, p.position));
      return tab;
    });
  $("champ-tabs").replaceChildren(...tabs);
  // Sans stats d'OP.GG à ce poste : des tirets.
  const value = (show) => (here ? show(here) : "–");
  $("champ-cells").replaceChildren(
    ...[
      ["VICTOIRES", value((s) => rounded(s.winRate)), here ? (here.winRate >= 0.5 ? "win" : "loss") : ""],
      ["CHOIX", value((s) => rounded(s.pickRate))],
      ["BANS", value((s) => rounded(s.banRate))],
      ["PARTIES", value((s) => whole(s.games))],
      ["KDA", value((s) => decimal(s.kda))],
      ["À CE POSTE", value((s) => [whole(s.roleRate * 100), el("small", "", " %")])],
    ].map(cell),
  );
}

function renderChampionRunes(page) {
  const runes = page.runes;
  const icon = (id, name, className) => {
    const img = el("img", className);
    img.alt = "";
    img.title = name ?? "";
    setImage(img, iconUrl(`perk-${id}`));
    return img;
  };
  if (!runes) {
    $("champ-page").replaceChildren(el("p", "muted small", "Pas de page de runes sur OP.GG à ce poste."));
  } else {
    // Ses 3 autres runes principales | ses 2 secondaires | ses 3 fragments.
    const others = runes.perks.slice(1).flatMap((id, i) => [
      i === 3 || i === 5 ? el("span", "rsep") : null,
      icon(id, runes.runeNames[i + 1], i >= 5 ? "ricon shard" : "ricon"),
    ]);
    $("champ-page").replaceChildren(
      el("div", "cp-rune-head", [
        icon(runes.perks[0], runes.keystone, "cp-keystone"),
        el("span", "cp-rune-text", [el("span", "cp-rune-name", runes.keystone), el("span", "muted small", `${runes.primary} · ${runes.secondary}`)]),
        el("span", "rstat", [
          el("span", "rpct", runes.games ? percent(runes.wins / runes.games) : "–"),
          el("span", "rgames", `${whole(runes.games)} parties`),
        ]),
      ]),
      el("div", "ricons cp-rune-icons", others.filter(Boolean)),
    );
  }
  // Sa montée (Q › E › W), puis la compétence prise à chaque niveau.
  const ability = (key) => keyIcon(iconUrl(`ability-${page.id}-${key.toLowerCase()}`), key, key);
  const order = page.skillOrder;
  const blocks = [];
  if (page.skillMax.length) {
    const keys = page.skillMax.flatMap((key, i) => (i ? [el("span", "gb-arrow", "›"), ability(key)] : [ability(key)]));
    blocks.push(el("div", "sg-max", [el("span", "gb-k", "MONTÉE"), ...keys]));
  }
  if (order.length) {
    for (const key of ["Q", "W", "E", "R"]) {
      const cells = order.map((k, i) => el("span", `sg-cell${k === key ? " on" : ""}`, k === key ? String(i + 1) : ""));
      blocks.push(el("div", `sg-row${key === "R" ? " ult" : ""}`, [ability(key), ...cells]));
    }
  }
  $("champ-skills").replaceChildren(...blocks);
}

function renderChampionBuild(page) {
  // % de victoires et parties d'un choix, à droite de sa ligne.
  const rate = (games, wins) =>
    el("span", "cp-rate", [...(games ? percent(wins / games) : ["–"]), el("span", "cp-games", ` · ${whole(games)}`)]);
  const together = (items) => (items.length ? rate(items[0].games, items[0].wins) : null);
  // 4e, 5e et 6e objet, côte à côte : les choix les plus joués, le % de victoires de chacun dessous.
  const choices = (items) =>
    items.length
      ? el(
          "div",
          "gb-icons",
          items.map((it) => {
            const node = buildIcon(it, "mid", it.games ? `${Math.round((it.wins / it.games) * 100)} %` : "");
            node.firstChild.title = `${it.name} : ${whole(it.games)} parties`;
            return node;
          }),
        )
      : null;
  const spells = page.spells.length
    ? el("span", "bicons", page.spells.map((id, i) => keyIcon(iconUrl(`spell-${id}`), "", page.spellNames[i] ?? "")))
    : null;
  const core = page.core;
  const slots = [
    ["4E OBJET", page.fourth],
    ["5E OBJET", page.fifth],
    ["6E OBJET", page.sixth],
  ].filter(([, items]) => items.length);
  const later = slots.length
    ? el("div", "cp-later", slots.map(([label, items]) => el("div", "cp-slot", [el("span", "gb-k", label), choices(items)])))
    : null;
  const rows = [
    ["SORTS", spells, spells && rate(page.spellGames, page.spellWins)],
    ["DÉPART", page.starter.length ? itemIcons(page.starter) : null, together(page.starter)],
    ["BOTTES", page.boots.length ? itemIcons(page.boots) : null, together(page.boots)],
    ["CŒUR", core ? itemIcons(core.items, "→") : null, core && rate(core.games, core.wins)],
    ["ENSUITE", later],
  ].filter(([, value]) => value);
  $("champ-build-empty").hidden = rows.length > 0;
  $("champ-build-list").replaceChildren(
    ...rows.map(([label, value, stat]) => el("div", "lrow", [el("span", "k", label), el("div", "", [value]), stat ?? el("span")])),
  );
}

// Une ligne de champion : son icône, son nom, (son poste), son % de victoires et ses parties ; un clic ouvre sa page.
function duelRow(duel, title, position = null) {
  const row = el("button", "cd-row", [
    champIcon(duel.championId, duel.name),
    el("span", "cd-name", upper(duel.name)),
    position ? el("span", "cd-pos", SHORT_POSITIONS[position] ?? "") : null,
    el("span", "cd-stat", [
      el("span", `cd-pct ${duel.winRate >= 0.5 ? "win" : "loss"}`, percent(duel.winRate)),
      el("span", "cd-games", `${whole(duel.games)} parties`),
    ]),
  ]);
  row.type = "button";
  row.title = `${title} : ${decimal(duel.winRate * 100)} % de victoires (${whole(duel.games)} parties) · voir sa page`;
  row.addEventListener("click", () => openChampion(duel.championId, position));
  return row;
}

function renderChampionDuels(page) {
  $("champ-duels-aside").textContent = `victoires de ${page.name} contre eux`;
  const column = (title, list) =>
    el("div", "cd-col", [
      el("div", "sub-head", [el("span", "kicker", title)]),
      ...list.map((d) => duelRow(d, `${page.name} contre ${d.name}`)),
    ]);
  $("champ-duel-lists").replaceChildren(column("LES PLUS FACILES", page.good), column("LES PLUS DURS", page.bad));
}

function renderChampionDuos(page) {
  $("champ-duos-empty").hidden = page.synergies.length > 0;
  $("champ-duo-list").replaceChildren(...page.synergies.map((d) => duelRow(d, `${page.name} avec ${d.name}`, d.position)));
}

function renderChampionPlayers(page) {
  $("champ-players-aside").textContent = `${page.region} · OP.GG`;
  $("champ-players-empty").hidden = page.players.length > 0;
  const rows = page.players.map((p) => {
    const cut = p.riotId.lastIndexOf("#");
    const [name, tag] = cut >= 0 ? [p.riotId.slice(0, cut), p.riotId.slice(cut)] : [p.riotId, ""];
    const division = APEX.includes(p.tier) ? "" : ` ${DIVISIONS[p.division] ?? p.division}`;
    const rank = p.tier ? `${TIERS[p.tier] ?? p.tier}${division} · ${whole(p.lp)} LP` : "Non classé";
    const rate = p.games ? p.wins / p.games : 0;
    const row = el("button", "cd-row player-row", [
      el("span", "cd-rank", String(p.rank)),
      p.tier ? emblem(p.tier, "small", true) : el("span", "cd-noemblem"),
      el("span", "cd-who", [el("span", "cd-player", [name, el("small", "", tag)]), el("span", "cd-sub", rank)]),
      el("span", "cd-stat", [el("span", `cd-pct ${rate >= 0.5 ? "win" : "loss"}`, percent(rate)), el("span", "cd-games", `${whole(p.games)} parties`)]),
    ]);
    row.type = "button";
    row.title = `${p.riotId} : ${whole(p.games)} parties avec ${page.name}, KDA ${kda(p.kills, p.deaths, p.assists)} · voir son profil`;
    row.addEventListener("click", () => {
      $("search-input").value = p.riotId;
      searchPlayer(p.riotId, page.region);
    });
    return row;
  });
  $("champ-player-list").replaceChildren(...rows);
}
