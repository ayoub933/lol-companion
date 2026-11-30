// Page d'un poste (boutons à côté de la recherche) : tier list ou tableau, tes stats, le patch et les
// champions à surveiller.

"use strict";

// ---------- Page d'un poste ----------

// Ouverte par un bouton de poste (à côté de la recherche), à la place du salon ou de la sélection : à gauche la tier
// list d'OP.GG du poste (ou le même classement en tableau), à droite tes stats à ce poste, le patch et les champions
// à surveiller. Un clic sur un champion ouvre sa page à ce poste ; son « Retour » ramène ici.
let roleView = null;
const ROLE_TITLES = { top: "TOP", jungle: "JUNGLE", mid: "MID", adc: "ADC", support: "SUPPORT" };
const ROLE_ICONS = { top: "top", jungle: "jungle", mid: "middle", adc: "bottom", support: "utility" };
const TIER_NAMES = ["", "OP", "FORT", "BON", "MOYEN", "FAIBLE"];
// Au survol du titre et des tiers : les tiers ne suivent pas que le % de victoires.
const TIER_HELP =
  "Tiers d'OP.GG : d'après le % de victoires, le pick et les bans (classées solo/duo, tous rangs). " +
  "Un champion très joué et très banni peut passer devant un autre au % de victoires un peu plus haut. " +
  "Pour le classement au % de victoires seul : TABLEAU, puis VICTOIRES.";
// Places gagnées ou perdues depuis le patch précédent à partir desquelles la tier list le signale (▲ ▼).
const MOVE_SHOWN = 3;
// Mode « contres » : les partenaires montrés en ADC et en support (le poste d'à côté, en bas).
const ROLE_PARTNERS = { adc: "support", support: "adc" };

async function openRole(position) {
  const turn = ++searchTurn;
  const from = roleView?.from ?? champView?.from ?? viewing?.from ?? screenOf(lastState);
  $("search").classList.add("busy");
  searchMessage(`${ROLE_TITLES[position]} : lecture d'OP.GG…`);
  try {
    const meta = await invoke("role_meta", { position });
    if (turn !== searchTurn) return;
    meta.readAt = Date.now() - meta.ageMinutes * 60000;
    viewing = null;
    champView = null;
    roleView = {
      meta,
      from,
      mode: roleView?.mode ?? "tiers",
      sort: roleView?.sort ?? { key: "rank", down: false },
      // Contres et duos (mode « contres »), par champion, lus au fur et à mesure.
      help: {},
    };
    $("search-input").value = "";
    searchMessage("");
    closeMatch();
    if (lastState) render(lastState);
  } catch (error) {
    if (turn === searchTurn) searchMessage(String(error), true);
  } finally {
    if (turn === searchTurn) $("search").classList.remove("busy");
  }
}

// « Retour » : à la page du poste d'où vient la page d'un champion, sinon à l'écran du moment.
function goBack() {
  if (!champView?.role) return leaveSearch(true);
  searchTurn++;
  roleView = champView.role;
  champView = null;
  $("search-input").value = "";
  searchMessage("");
  if (lastState) render(lastState);
}

const moveOf = (c) => (c.rankPrevPatch > 0 ? c.rankPrevPatch - c.rank : 0);
// % qu'OP.GG arrondit au centième (pick, bans ; victoires quand il ne donne pas les parties gagnées) : en entier,
// « < 1 » sous 0,5 %. Les autres % de victoires sont calculés sur les parties, à la décimale près.
const opggRate = (rate) => (rate < 0.005 ? "< 1" : whole(rate * 100));
const rateClassOf = (rate) => (rate >= 0.52 ? "rate-hi" : rate <= 0.48 ? "rate-lo" : "");

function roleChampTitle(c) {
  const before = c.rankPrevPatch > 0 ? ` (${place(c.rankPrevPatch)} au patch précédent)` : "";
  return (
    `${c.name} : tier ${c.tier}, ${place(c.rank)}${before} · ${decimal(c.winRate * 100)} % de victoires · ` +
    `${opggRate(c.pickRate)} % de pick · ${opggRate(c.banRate)} % de bans · KDA ${decimal(c.kda)} · ` +
    `${whole(c.play)} parties · ${whole(c.roleRate * 100)} % de ses parties à ce poste · voir sa page`
  );
}

let shownRole = "";
function renderRole(view, state) {
  $("role-page").hidden = !view;
  // À chaque rendu : on ne touche au bouton que s'il change.
  for (const button of document.querySelectorAll(".role-btn")) {
    const pressed = String(view?.meta.position === button.dataset.role);
    if (button.getAttribute("aria-pressed") !== pressed) button.setAttribute("aria-pressed", pressed);
  }
  if (!view) return void (shownRole = "");
  const { meta } = view;
  $("rp-aside").textContent = `OP.GG · tous rangs · ${ago(meta.readAt)}`;
  const mine = (state.history?.roles ?? []).find((r) => r.position === meta.position);
  // Redessinée seulement si quelque chose change (pas à chaque nouvelle du client).
  const key = JSON.stringify([meta.position, meta.champions.length, view.mode, view.sort, mine ?? null]);
  if (key === shownRole) return;
  shownRole = key;
  const pool = new Set((mine?.champions ?? []).map((c) => c.championId));
  $("rp-icon").style.setProperty("--icon", `url("/roles/${ROLE_ICONS[meta.position]}.png")`);
  $("rp-title").textContent = `TIER LIST ${ROLE_TITLES[meta.position]}`;
  $("rp-title").title = TIER_HELP;
  for (const button of document.querySelectorAll(".rp-mode")) {
    button.setAttribute("aria-pressed", String(button.dataset.mode === view.mode));
  }
  const partner = ROLE_PARTNERS[meta.position];
  const helpButton = document.querySelector('.rp-mode[data-mode="help"]');
  helpButton.textContent = partner ? "CONTRES & DUOS" : "CONTRES";
  helpButton.title =
    "Chaque champion du poste, par tier : les 6 qui le battent le mieux à ce poste" +
    `${partner ? `, et ses 6 meilleurs ${partner === "support" ? "supports" : "ADC"}` : ""}. ` +
    "Chaque ligne est lue sur OP.GG quand elle apparaît à l'écran, puis gardée 3 h.";
  const body = view.mode === "table" ? roleTable(view, pool) : view.mode === "help" ? roleHelp(view, pool) : roleTiers(meta, pool);
  $("rp-body").replaceChildren(body);
  if (view.mode === "help") requestAnimationFrame(() => loadRoleHelp(view));
  renderRoleMe(mine, meta);
  renderRolePatch(meta);
  renderRoleWatch(meta);
}

// Une rangée par tier, du meilleur au plus faible : les champions dans l'ordre du classement, leur % de victoires
// dessous ; ▲ ▼ s'ils ont beaucoup bougé depuis le patch précédent ; un trait bleu sous les tiens à ce poste.
function roleTiers(meta, pool) {
  return el(
    "div",
    "rp-tiers",
    [1, 2, 3, 4, 5].map((tier) => {
      const champs = meta.champions.filter((c) => c.tier === tier);
      return el("div", `rp-tier t${tier}`, [
        Object.assign(el("div", "rp-tier-label", [el("b", "", `T${tier}`), el("span", "", TIER_NAMES[tier])]), {
          title: `T${tier} (${TIER_NAMES[tier].toLowerCase()}) · ${TIER_HELP}`,
        }),
        el("div", "rp-tier-champs", champs.length ? champs.map((c) => tierChamp(c, meta.position, pool)) : [el("span", "rp-none", "Aucun")]),
      ]);
    }),
  );
}

function tierChamp(c, position, pool) {
  const moved = moveOf(c);
  const button = el("button", `rp-champ${pool.has(c.championId) ? " mine" : ""}`, [
    champIcon(c.championId, c.name),
    Math.abs(moved) >= MOVE_SHOWN ? el("span", `rp-move ${moved > 0 ? "up" : "down"}`, moved > 0 ? "▲" : "▼") : null,
    el("span", `rp-wr ${rateClassOf(c.winRate)}`, `${decimal(c.winRate * 100)} %`),
  ]);
  button.type = "button";
  button.title = roleChampTitle(c);
  button.addEventListener("click", () => openChampion(c.championId, position));
  return button;
}

// Le même classement en tableau, trié par colonne (un clic sur son titre ; un autre l'inverse).
const ROLE_COLUMNS = [
  ["rank", "#", false],
  ["name", "CHAMPION", false],
  ["tier", "TIER", false],
  ["winRate", "VICTOIRES", true],
  ["pickRate", "PICK", true],
  ["banRate", "BANS", true],
  ["kda", "KDA", true],
  ["play", "PARTIES", true],
  ["move", "ÉVOLUTION", true],
];
function roleTable(view, pool) {
  const { key, down } = view.sort;
  const value = (c) => (key === "move" ? moveOf(c) : key === "pickRate" ? c.play : c[key]);
  const list = [...view.meta.champions].sort((a, b) => {
    const [x, y] = [value(a), value(b)];
    const order = typeof x === "string" ? x.localeCompare(y, "fr") : x - y;
    return (down ? -order : order) || a.rank - b.rank;
  });
  const head = el(
    "div",
    "rp-row rp-head",
    ROLE_COLUMNS.map(([column, label, numeric]) => {
      const button = el("button", `rp-sort${column === key ? (down ? " down" : " up") : ""}`, label);
      button.type = "button";
      button.addEventListener("click", () => {
        roleView.sort = { key: column, down: column === key ? !down : numeric };
        if (lastState) render(lastState);
      });
      return button;
    }),
  );
  const rows = list.map((c) => {
    const moved = moveOf(c);
    const row = el("button", `rp-row${pool.has(c.championId) ? " mine" : ""}`, [
      el("span", "rp-num", String(c.rank)),
      el("span", "rp-who", [champIcon(c.championId, c.name), el("span", "rp-name", upper(c.name))]),
      el("span", "", [el("span", `opgg-tier t${c.tier}`, `T${c.tier}`)]),
      el("span", `rp-num ${rateClassOf(c.winRate)}`, `${decimal(c.winRate * 100)} %`),
      el("span", "rp-num", `${opggRate(c.pickRate)} %`),
      el("span", "rp-num", `${opggRate(c.banRate)} %`),
      el("span", "rp-num", decimal(c.kda)),
      el("span", "rp-num", whole(c.play)),
      el("span", `rp-num ${moved > 0 ? "up" : moved < 0 ? "down" : ""}`, moved ? `${moved > 0 ? "▲" : "▼"} ${Math.abs(moved)}` : "–"),
    ]);
    row.type = "button";
    row.title = roleChampTitle(c);
    row.addEventListener("click", () => openChampion(c.championId, view.meta.position));
    return row;
  });
  return el("div", "rp-table", [head, el("div", "rp-rows", rows)]);
}

// Mode « contres » : tous les champions du poste, par tier puis place (comme le tableau), chacun avec les 6 qui le
// battent le mieux à ce poste et, en ADC et en support, ses 6 meilleurs partenaires du bas. Un clic sur un champion
// ouvre sa page, à son poste.
function roleHelp(view, pool) {
  const { meta } = view;
  const champs = [...meta.champions].sort((a, b) => a.tier - b.tier || a.rank - b.rank);
  view.helpRows = [];
  const items = [];
  let tier = 0;
  // Une ligne sur deux un peu plus claire : chaque champion se repère d'un coup d'œil.
  let index = 0;
  for (const c of champs) {
    if (c.tier !== tier) {
      tier = c.tier;
      items.push(el("div", `rp-help-tier t${tier}`, [el("b", "", `T${tier}`), el("span", "", TIER_NAMES[tier])]));
    }
    const head = el("button", "rp-help-head", [
      champIcon(c.championId, c.name),
      el("span", "rp-help-text", [
        el("span", "rp-name", upper(c.name)),
        el("span", "rp-help-sub", [
          el("span", `opgg-tier t${c.tier}`, `T${c.tier}`),
          el("span", `rp-num ${rateClassOf(c.winRate)}`, `${decimal(c.winRate * 100)} %`),
        ]),
      ]),
    ]);
    head.type = "button";
    head.title = roleChampTitle(c);
    head.addEventListener("click", () => openChampion(c.championId, meta.position));
    const row = el("div", `rp-help-row${index++ % 2 ? " alt" : ""}${pool.has(c.championId) ? " mine" : ""}`, [
      head,
      helpBody(view, c),
    ]);
    view.helpRows.push({ champ: c, row });
    items.push(row);
  }
  return el("div", "rp-help", items);
}

// À droite d'une ligne : ses contres dans un cadre rougeâtre (comme l'équipe d'en face au Ctrl+X) et, en ADC et en
// support, ses partenaires dans un cadre bleuté ; 6 champions chacun, leur % de victoires dessous.
function helpBody(view, c) {
  const help = view.help[c.championId];
  const partner = ROLE_PARTNERS[view.meta.position];
  // Sans partenaires (top, jungle, mid), le cadre des contres prend toute la ligne, en plus grand.
  const className = `rp-help-body${partner ? "" : " single"}`;
  if (!help) return el("div", className, [el("p", "rp-help-wait", "Lecture d'OP.GG…")]);
  if (help.error) {
    const message = el("p", "rp-help-wait", "OP.GG ne donne pas ses duels en ce moment.");
    message.title = help.error;
    return el("div", className, [message]);
  }
  const box = (kind, title, picks, position, tip) =>
    el("div", `rp-help-box ${kind}`, [
      el("span", "rp-help-label", title),
      el(
        "div",
        "rp-help-picks",
        picks.length ? picks.map((p) => helpPick(p, position, tip(p))) : [el("span", "rp-none", "Pas assez de parties")],
      ),
    ]);
  return el("div", className, [
    box("counters", "CONTRÉ PAR", help.counters, view.meta.position, (p) =>
      `${p.name} : ${decimal(p.winRate * 100)} % de victoires contre ${c.name} (${whole(p.games)} parties)`,
    ),
    partner &&
      box("duos", partner === "support" ? "MEILLEURS SUPPORTS" : "MEILLEURS ADC", help.duos, partner, (p) =>
        `${c.name} avec ${p.name} : ${decimal(p.winRate * 100)} % de victoires (${whole(p.games)} parties)`,
      ),
  ]);
}

function helpPick(p, position, title) {
  const button = el("button", "rp-help-pick", [
    champIcon(p.championId, p.name),
    el("span", `rp-wr ${rateClassOf(p.winRate)}`, `${decimal(p.winRate * 100)} %`),
  ]);
  button.type = "button";
  button.title = `${title} · voir sa page`;
  button.addEventListener("click", () => openChampion(p.championId, position));
  return button;
}

// Lit les lignes à l'écran pas encore lues, une à la fois (OP.GG répond à une demande à la fois), de haut en bas ;
// une ligne sortie de l'écran avant son tour n'est pas lue. Relancée à l'affichage du mode, quand la liste défile et
// quand la fenêtre change de taille. Chaque réponse remplit les lignes de ce champion, sans redessiner la page.
// S'arrête si tu quittes ce mode ou la page ; une erreur reste jusqu'à la prochaine ouverture du poste.
async function loadRoleHelp(view) {
  if (view.helpLoading) return;
  view.helpLoading = true;
  const { meta } = view;
  while (roleView === view && view.mode === "help") {
    const box = $("rp-body").getBoundingClientRect();
    const next = view.helpRows.find(({ champ, row }) => {
      if (view.help[champ.championId] || !row.isConnected) return false;
      const rect = row.getBoundingClientRect();
      return rect.bottom > box.top && rect.top < box.bottom;
    });
    if (!next) break;
    const id = next.champ.championId;
    // Un autre champion du poste : OP.GG donne la liste complète des duels avec un guide de couloir contre lui.
    const against = meta.champions.find((o) => o.championId !== id)?.championId ?? 0;
    try {
      view.help[id] = await invoke("role_help", { position: meta.position, championId: id, againstId: against });
    } catch (error) {
      view.help[id] = { error: String(error) };
    }
    for (const { champ, row } of view.helpRows) {
      if (champ.championId === id && row.isConnected) row.lastElementChild.replaceWith(helpBody(view, champ));
    }
  }
  view.helpLoading = false;
}

// Une ligne cliquable des encarts de droite : le champion, puis ses chiffres ; ouvre sa page à ce poste.
function roleLine(id, name, stats, position, title) {
  const row = el("button", "rp-line", [champIcon(id, name), el("span", "rp-name", upper(name)), ...stats]);
  row.type = "button";
  row.title = `${title} · voir sa page`;
  row.addEventListener("click", () => openChampion(id, position));
  return row;
}

function tierBadge(meta, id) {
  const c = meta.champions.find((m) => m.championId === id);
  return c ? el("span", `opgg-tier t${c.tier}`, `T${c.tier}`) : el("span", "rp-stat", "–");
}

// Tes parties à ce poste (celles que l'app a suivies) : % de victoires, KDA moyen, puis tes 3 champions les plus
// joués à ce poste avec leur tier du moment.
function renderRoleMe(mine, meta) {
  const totals = mine?.totals;
  if (!totals?.games) {
    return $("rp-me-body").replaceChildren(el("p", "empty-msg", "Pas encore de partie suivie à ce poste."));
  }
  const per = (n) => decimal(n / totals.games);
  $("rp-me-body").replaceChildren(
    el("div", "rp-me-line", [
      el("b", `rp-me-rate ${rateClassOf(totals.wins / totals.games)}`, `${whole((totals.wins / totals.games) * 100)} %`),
      el("span", "rp-stat", plural(totals.games, "partie")),
      el("span", "rp-me-kda", `${per(totals.kills)} / ${per(totals.deaths)} / ${per(totals.assists)}`),
    ]),
    ...mine.champions.slice(0, 3).map((c) =>
      roleLine(
        c.championId,
        c.champion,
        [el("span", "rp-stat", `${plural(c.games, "partie")} · ${whole((c.wins / c.games) * 100)} %`), tierBadge(meta, c.championId)],
        meta.position,
        `${c.champion} : ${plural(c.games, "partie")} à ce poste, ${whole((c.wins / c.games) * 100)} % de victoires`,
      ),
    ),
  );
}

// Les 3 plus grosses montées et chutes au classement depuis le patch précédent.
function renderRolePatch(meta) {
  const moves = meta.champions.filter((c) => c.rankPrevPatch > 0);
  const ups = moves.filter((c) => moveOf(c) > 0).sort((a, b) => moveOf(b) - moveOf(a)).slice(0, 3);
  const downs = moves.filter((c) => moveOf(c) < 0).sort((a, b) => moveOf(a) - moveOf(b)).slice(0, 3);
  const column = (title, list, kind) =>
    el("div", "rp-list", [
      el("div", "sub-head", [el("span", "kicker", title)]),
      ...(list.length
        ? list.map((c) => {
            const moved = moveOf(c);
            const text = `${kind === "up" ? "▲" : "▼"} ${Math.abs(moved)}`;
            return roleLine(c.championId, c.name, [el("span", `rp-stat ${kind}`, text)], meta.position, `${c.name} : ${place(c.rank)}, ${place(c.rankPrevPatch)} au patch précédent`);
          })
        : [el("p", "empty-msg", "Aucune")]),
    ]);
  $("rp-patch-body").replaceChildren(column("MONTÉES", ups, "up"), column("CHUTES", downs, "down"));
}

// Les 3 plus bannis, et 3 pépites : beaucoup de victoires (51 % et plus) parmi les moins joués du poste (moitié
// basse des % de pick).
function renderRoleWatch(meta) {
  const banned = [...meta.champions].sort((a, b) => b.banRate - a.banRate).slice(0, 3);
  const games = meta.champions.map((c) => c.play).sort((a, b) => a - b);
  const median = games[Math.floor(games.length / 2)] ?? 0;
  const gems = meta.champions
    .filter((c) => c.play < median && c.winRate >= 0.51)
    .sort((a, b) => b.winRate - a.winRate)
    .slice(0, 3);
  const column = (title, list, stat, label) =>
    el("div", "rp-list", [
      el("div", "sub-head", [el("span", "kicker", title)]),
      ...(list.length
        ? list.map((c) => roleLine(c.championId, c.name, [el("span", "rp-stat", stat(c))], meta.position, label(c)))
        : [el("p", "empty-msg", "Aucune en ce moment")]),
    ]);
  $("rp-watch-body").replaceChildren(
    column("LES PLUS BANNIS", banned, (c) => `${opggRate(c.banRate)} %`, (c) => `${c.name} : ${opggRate(c.banRate)} % de bans`),
    column(
      "PÉPITES",
      gems,
      (c) => `${decimal(c.winRate * 100)} %`,
      (c) => `${c.name} : ${decimal(c.winRate * 100)} % de victoires pour ${opggRate(c.pickRate)} % de pick (${whole(c.play)} parties)`,
    ),
  );
}

// Postes à côté de la recherche : leur icône (src/roles) en masque, voir .role-btn i. Un clic ouvre la page du
// poste (bouton doré), un autre la referme.
function setupRoles() {
  for (const button of document.querySelectorAll(".role-btn")) {
    button.querySelector("i").style.setProperty("--icon", `url("/roles/${button.dataset.icon}.png")`);
    button.addEventListener("click", () => {
      if (roleView?.meta.position === button.dataset.role) leaveSearch(true);
      else openRole(button.dataset.role);
    });
  }
  const moreHelp = () => {
    if (roleView?.mode === "help") loadRoleHelp(roleView);
  };
  $("rp-body").addEventListener("scroll", moreHelp, { passive: true });
  window.addEventListener("resize", moreHelp);
  for (const button of document.querySelectorAll(".rp-mode")) {
    button.addEventListener("click", () => {
      if (!roleView || roleView.mode === button.dataset.mode) return;
      roleView.mode = button.dataset.mode;
      if (lastState) render(lastState);
    });
  }
}
