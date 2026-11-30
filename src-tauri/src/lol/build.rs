//! Build en partie : prochain achat, ordre des objets, besoins contre l'équipe d'en face (Blessures
//! graves, résistances…) et panneau des objets.

use super::*;

/// Atlas, l'objet de départ de tous les supports (OP.GG ne le compte pas dans les départs).
const ATLAS: i64 = 3865;

/// Objet gardé ce temps-là après son achat : acheté pour de bon, il reste grisé dans le panneau même vendu ou
/// utilisé ensuite (un achat annulé tout de suite n'y compte pas).
const BOUGHT_AFTER: Duration = Duration::from_secs(30);

/// Bottes de base (300 pièces d'or).
pub(super) const BOOTS: i64 = 1001;

/// Or dépensé dans l'emplacement de quête du poste bas (invisible, voir `CurrentGame::quest_boots`) : dès 250, des
/// bottes de base (300) ; dès 450, des bottes améliorées (leur amélioration coûte au moins 600).
const QUEST_BOOTS_MIN: f64 = 250.0;

const QUEST_BOOTS_UPGRADED: f64 = 450.0;

/// Champions aux gros soins : contre eux, un objet à Blessures graves.
const HEALERS: [i64; 20] = [16, 350, 266, 8, 517, 36, 19, 50, 233, 420, 267, 37, 902, 9, 2, 106, 48, 147, 57, 154];

/// Ce que l'écran de l'app ajoute au panneau posé sur le jeu.
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GameBuild {
    /// Adversaire du duel dont viennent les objets ; vide : ceux de ton champion à ton poste.
    pub versus: String,
    /// Forme de Kayn dont viennent les objets : "red", "blue" ; vide pour les autres champions.
    pub form: String,
    /// Prochain achat ; None quand tout le build est acheté.
    pub next: Option<NextBuy>,
    /// Ordre de montée des compétences, ex. ["Q", "E", "W"].
    pub skills: Vec<String>,
    /// Ce que l'app voit en face, ex. « 4 AD · 1 AP · 2 tanks · soins : Soraka ».
    pub enemy_note: String,
    /// Conseil d'OP.GG contre ton adversaire de couloir (vide sans duel).
    pub tip: DuelTip,
    /// Sets d'objets (3 objets principaux) les plus joués du duel, le classique d'abord ; un seul sans duel.
    pub sets: Vec<GameSet>,
}

/// Un set d'objets proposé à l'écran de l'app : ses 3 objets (grisés si tu les as), ses parties et victoires sur
/// OP.GG, et s'il est celui de l'ordre des achats.
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GameSet {
    pub items: Vec<PanelItem>,
    pub games: u64,
    pub wins: u64,
    pub current: bool,
}

/// Conseil d'OP.GG pour un duel : style de jeu ("defensive", "aggressive", "even") et astuce (en anglais : OP.GG ne
/// la traduit pas).
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DuelTip {
    pub versus: String,
    pub play_style: String,
    pub text: String,
}

/// Le prochain achat : les objets de départ, ou un objet avec ce qu'il coûte encore et ses composants.
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct NextBuy {
    pub items: Vec<PanelItem>,
    /// Prix total dans la boutique.
    pub price: u64,
    /// Ce qu'il reste à payer : ses composants que tu as déjà sont déduits.
    pub left: u64,
    /// Ses composants (un composant que tu as est `owned`).
    pub components: Vec<PanelItem>,
}

/// Une rangée du panneau posé sur le jeu.
#[derive(Serialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PanelRow {
    /// « 1. » à « 5. » : le build dans l'ordre d'achat ; « + » : la suite ; « VS » : contre l'équipe d'en face.
    pub label: String,
    pub items: Vec<PanelItem>,
    /// Étape faite (un de ses objets acheté) : grisée.
    pub done: bool,
    /// La prochaine étape à acheter : mise en avant.
    pub next: bool,
}

/// Un objet du panneau posé sur le jeu.
#[derive(Serialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PanelItem {
    pub id: i64,
    /// Ex. 2 pour deux potions de départ.
    pub count: u32,
    /// Taille de l'icône : "starter", "main", "boots", "alt" (autre choix possible) ou "option" (suite, et
    /// contre l'équipe d'en face).
    pub size: &'static str,
    /// Dans ton inventaire, ou acheté pendant la partie : grisé, avec une coche.
    pub owned: bool,
    /// Pourquoi il est proposé contre l'équipe d'en face : "soins", "AD", "AP" ou "tanks" ; vide sinon.
    pub reason: &'static str,
    /// Pour l'écran de l'app : nom (dans la langue choisie) et prix dans la boutique.
    pub name: String,
    pub price: u64,
    /// Parties et victoires OP.GG de ce choix (choix suivants et objets contre l'équipe d'en face) ; 0 sinon.
    pub games: u64,
    pub wins: u64,
}

/// Ce que l'équipe d'en face demande, et ton champion pour y répondre.
#[derive(Default)]
pub(super) struct Needs {
    /// Ce que l'app voit en face (pour l'écran de l'app), ex. « 4 AD · 1 AP · 2 tanks · soins : Soraka ».
    pub(super) note: String,
    /// Au moins un gros soigneur en face.
    anti_heal: bool,
    /// Dégâts physiques (ou magiques) en large majorité en face.
    armor: bool,
    magic_resist: bool,
    /// Au moins 2 tanks en face : la pénétration qui va avec tes dégâts.
    penetration: Option<&'static str>,
    /// Ton composant à Blessures graves si OP.GG n'en propose pas : selon tes dégâts (ou si tu es tank).
    grievous_component: i64,
}

/// Bottes achetées dans l'emplacement de quête du poste bas (on ne sait pas lesquelles quand elles sont améliorées).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum QuestBoots {
    Basic,
    Upgraded,
}

impl Tracker {
    /// Note depuis quand chaque objet est dans ton inventaire : gardé 30 s, il est acheté pour de bon (et reste
    /// grisé dans le panneau même vendu ou utilisé ensuite).
    /// Bottes achetées dans l'emplacement de quête du poste bas (voir `CurrentGame::quest_boots`) : de l'or en
    /// moins, sans objet de plus dans ton inventaire visible (un consommable utilisé ne compte pas, un objet vendu
    /// non plus : l'or remonte).
    pub(super) fn spot_quest_boots(&mut self, player: &Value, gold: f64) {
        let assets = &self.assets;
        let Some(game) = &mut self.game else {
            return;
        };
        let (mut items, mut consumables) = (0, 0);
        for it in player["items"].as_array().into_iter().flatten() {
            let value = it["itemID"].as_i64().map_or(0, |id| assets.price(id)) * it["count"].as_u64().unwrap_or(1);
            if it["consumable"].as_bool().unwrap_or(false) {
                consumables += value;
            } else {
                items += value;
            }
        }
        if let Some((last_gold, last_items, last_consumables)) = game.purse.filter(|_| game.position == "adc") {
            let spent = last_gold - gold;
            let gained = items as f64 - last_items as f64 + (consumables as f64 - last_consumables as f64).max(0.0);
            let hidden = spent - gained;
            if spent > 0.0 && hidden >= QUEST_BOOTS_MIN && game.quest_boots != Some(QuestBoots::Upgraded) {
                let boots = if hidden >= QUEST_BOOTS_UPGRADED { QuestBoots::Upgraded } else { QuestBoots::Basic };
                eprintln!("[partie] {hidden:.0} pièces d'or dépensées sans objet visible : bottes dans l'emplacement de quête ({boots:?})");
                game.quest_boots = Some(boots);
            }
        }
        game.purse = Some((gold, items, consumables));
    }

    pub(super) fn track_purchases(&mut self, owned: &[i64]) {
        let Some(game) = &mut self.game else {
            return;
        };
        let now = Instant::now();
        game.held_since.retain(|id, _| owned.contains(id));
        for id in owned {
            game.held_since.entry(*id).or_insert(now);
        }
        for (id, since) in &game.held_since {
            if now.duration_since(*since) >= BOUGHT_AFTER {
                game.bought.insert(*id);
            }
        }
    }

    /// Ce que l'équipe d'en face demande (voir `Needs`), d'après la fiche de chaque champion dans le client :
    /// son type de dégâts, ses rôles, et les gros soigneurs (`HEALERS`).
    pub(super) async fn needs(&mut self, base: &str, password: &str, me: i64, enemies: &[i64]) -> Needs {
        let mine = self.champ(base, password, me).await;
        let (mut physical, mut magic, mut tanks) = (0.0, 0.0, 0);
        let mut healers = Vec::new();
        for id in enemies {
            let enemy = self.champ(base, password, *id).await;
            if HEALERS.contains(id) {
                healers.push(enemy.name.clone());
            }
            match enemy.damage.as_str() {
                "kPhysical" => physical += 1.0,
                "kMagic" => magic += 1.0,
                "kMixed" => {
                    physical += 0.5;
                    magic += 0.5;
                }
                _ => {}
            }
            tanks += usize::from(enemy.roles.iter().any(|r| r == "tank"));
        }
        self.log("contre", format!("[panneau] en face : {physical} AD, {magic} AP, {tanks} tank(s), {} soigneur(s)", healers.len()));
        // « 3,5 AD · 1,5 AP · 2 tanks · soins : Soraka » (un champion aux dégâts mixtes compte pour moitié).
        let num = |n: f64| n.to_string().replace('.', ",");
        let mut note = vec![format!("{} AD", num(physical)), format!("{} AP", num(magic))];
        if tanks > 0 {
            note.push(format!("{tanks} tank{}", if tanks > 1 { "s" } else { "" }));
        }
        if !healers.is_empty() {
            note.push(format!("soins : {}", healers.join(", ")));
        }
        let magic_damage = mine.damage == "kMagic";
        Needs {
            note: note.join(" · "),
            anti_heal: !healers.is_empty(),
            armor: physical >= 3.5,
            magic_resist: magic >= 3.5,
            penetration: (tanks >= 2).then_some(if magic_damage { "MagicPenetration" } else { "ArmorPenetration" }),
            // Gilet épineux pour un tank, Orbe d'oubli pour des dégâts magiques, sinon Appel du bourreau.
            grievous_component: if mine.roles.iter().any(|r| r == "tank") {
                3076
            } else if magic_damage {
                3916
            } else {
                3123
            },
        }
    }

    /// Objets du panneau en jeu : ceux du duel contre ton adversaire de couloir (si OP.GG a assez de parties),
    /// sinon ceux de ton champion à ton poste. Cherchés une fois par (champion, poste, adversaire).
    pub(super) async fn game_build(&mut self, base: &str, password: &str) -> Option<opgg::Build> {
        let game = self.game.as_ref()?;
        // La forme retenue en sélection ne vaut que pour Kayn.
        let form = game.form.filter(|_| game.champion_id == KAYN);
        let key = (game.champion_id, game.position.clone(), game.opponent_id, form);
        if game.build_for.as_ref() == Some(&key) {
            return game.build.clone();
        }
        if key.0 <= 0 || key.1.is_empty() {
            return None;
        }
        let mode = game.mode.clone();
        let me = self.champ(base, password, key.0).await;
        let mut build = None;
        let mut versus = String::new();
        let mut tip = DuelTip::default();
        if let Some(id) = key.2 {
            let opponent = self.champ(base, password, id).await;
            match self.matchup(&me, &opponent, &key.1, key.3).await {
                Ok(m) => {
                    // Le conseil vaut même quand le duel a trop peu de parties pour ses objets.
                    tip = DuelTip { versus: opponent.name.clone(), play_style: m.play_style, text: m.tip };
                    if m.analysis.runes.games >= MIN_MATCHUP_GAMES {
                        build = Some(m.analysis.build);
                        versus = opponent.name;
                    } else {
                        eprintln!("[panneau] {} vs {} : trop peu de parties, objets généraux", me.name, opponent.name);
                    }
                }
                Err(e) => eprintln!("[panneau] duel introuvable ({e}), objets généraux"),
            }
        }
        // Kayn sans duel utilisable : le build de sa forme d'après son duel contre Lee Sin.
        if let Some(form) = key.3.filter(|_| build.is_none()) {
            let reference = self.champ(base, password, LEE_SIN).await;
            match self.matchup(&me, &reference, &key.1, Some(form)).await {
                Ok(m) if !m.analysis.build.is_empty() => build = Some(m.analysis.build),
                Ok(_) => eprintln!("[panneau] {} {} : rien contre Lee Sin, objets généraux", me.name, form.name()),
                Err(e) => eprintln!("[panneau] duel de référence introuvable ({e}), objets généraux"),
            }
        }
        if build.is_none() {
            match self.analysis(&me, &key.1, &mode).await {
                Ok(a) => build = Some(a.build),
                Err(e) => eprintln!("[panneau] objets introuvables : {e}"),
            }
        }
        let build = build.filter(|b| !b.is_empty()).map(|b| with_atlas(b, &key.1));
        if let Some(b) = &build {
            let name = |i: Option<&opgg::Item>| i.map_or_else(|| "-".to_string(), |i| i.name.clone());
            eprintln!(
                "[panneau] {} : départ {}, 1er {} (ou {}), bottes {}, 2e {} (ou {})",
                me.name,
                b.starter.iter().map(|i| i.name.as_str()).collect::<Vec<_>>().join(" + "),
                name(b.core.first()),
                name(b.first_alt.as_ref()),
                name(b.boots.first()),
                name(b.core.get(1)),
                name(b.second_alt.as_ref()),
            );
            // Liste des objets du client : pour les icônes et pour voir quand tes objets sont faits.
            self.assets.load_items().await;
        }
        if let Some(game) = &mut self.game {
            game.build_for = Some(key);
            game.build = build.clone();
            game.build_versus = versus;
            game.tip = tip;
        }
        build
    }
}

/// Support : l'Atlas en premier objet de départ (OP.GG ne le compte pas dans les départs).
pub(super) fn with_atlas(mut build: opgg::Build, position: &str) -> opgg::Build {
    if position == "support" && !build.is_empty() && !build.starter.iter().any(|i| i.id == ATLAS) {
        build.starter.insert(0, opgg::Item { id: ATLAS, name: "Atlas".to_string(), count: 1, ..Default::default() });
    }
    build
}

/// Panneau en jeu, de haut en bas : départ, 1er objet (et son autre choix), bottes, 2e objet (et son autre choix),
/// 3e objet, puis « + » : les 3 premiers choix suivants d'OP.GG, et « VS » : jusqu'à 3 objets contre l'équipe d'en
/// face (`needs`), pris parmi ces choix avant la suite. Rien ne disparaît : un objet que tu as (`owned`) est grisé, une étape faite aussi, et la
/// prochaine étape est mise en avant. `started` : ton premier achat est fait ; `boots_done` : tu as des bottes
/// améliorées (pas forcément celles conseillées). `english` : noms des objets en anglais (écran de l'app).
pub(super) fn panel(
    build: &opgg::Build,
    owned: &HashSet<i64>,
    started: bool,
    boots_done: bool,
    needs: &Needs,
    assets: &Assets,
    english: bool,
) -> Vec<PanelRow> {
    // Un objet : grisé si tu l'as ; avec son nom et son prix pour l'écran de l'app.
    let entry = |id: i64, count: u32, size: &'static str| PanelItem {
        id,
        count,
        size,
        owned: owned.contains(&id),
        reason: "",
        name: assets.item_name(id, english),
        price: assets.price(id),
        games: 0,
        wins: 0,
    };
    let item = |i: &opgg::Item, size| entry(i.id, i.count, size);
    // Choix suivant, ou objet contre l'équipe d'en face : avec ses parties et victoires sur OP.GG.
    let option = |i: &opgg::Item| PanelItem { games: i.games, wins: i.wins, ..entry(i.id, i.count, "option") };
    // Une étape du build : faite dès qu'un de ses objets est acheté.
    let step = |main: Option<&opgg::Item>, alt: Option<&opgg::Item>, size| -> (Vec<PanelItem>, bool) {
        let items: Vec<PanelItem> = main.map(|m| item(m, size)).into_iter().chain(alt.map(|a| item(a, "alt"))).collect();
        let done = items.iter().any(|i| i.owned);
        (items, done)
    };
    let (boots, boots_owned) = step(build.boots.first(), None, "boots");
    let path = [
        (build.starter.iter().map(|i| item(i, "starter")).collect(), started),
        step(build.core.first(), build.first_alt.as_ref(), "main"),
        (boots, boots_owned || boots_done),
        step(build.core.get(1), build.second_alt.as_ref(), "main"),
        step(build.core.get(2), None, "main"),
    ];
    let mut rows: Vec<PanelRow> = Vec::new();
    for (items, done) in path.into_iter().filter(|(items, _)| !items.is_empty()) {
        rows.push(PanelRow { label: format!("{}.", rows.len() + 1), items, done, next: false });
    }
    let shown: Vec<i64> = rows.iter().flat_map(|r| r.items.iter().map(|i| i.id)).collect();
    // Contre l'équipe d'en face d'abord : parmi les autres choix d'OP.GG pour ton champion, les plus joués d'abord.
    let candidates: Vec<&opgg::Item> =
        build.options.iter().chain(&build.first_alt).chain(&build.second_alt).filter(|i| !shown.contains(&i.id)).collect();
    // Le premier candidat qui convient, pas déjà proposé.
    let pick = |taken: &[PanelItem], fits: &dyn Fn(i64) -> bool, reason: &'static str| -> Option<PanelItem> {
        let found = candidates.iter().find(|i| fits(i.id) && !taken.iter().any(|t| t.id == i.id))?;
        Some(PanelItem { reason, ..option(found) })
    };
    let mut against: Vec<PanelItem> = Vec::new();
    if needs.anti_heal {
        // Sans objet à Blessures graves parmi ses choix : le composant qui va avec tes dégâts.
        let id = needs.grievous_component;
        let component = (assets.price(id) > 0).then(|| PanelItem { reason: "soins", ..entry(id, 1, "option") });
        let found = pick(&against, &|id| assets.grievous(id), "soins").or(component);
        against.extend(found);
    }
    let wanted = [(needs.armor, "Armor", "AD"), (needs.magic_resist, "SpellBlock", "AP")];
    for (tag, reason) in wanted.into_iter().filter(|(wanted, _, _)| *wanted).map(|(_, tag, reason)| (tag, reason)) {
        let found = pick(&against, &|id| assets.has_tag(id, tag), reason);
        against.extend(found);
    }
    if let Some(tag) = needs.penetration {
        let found = pick(&against, &|id| assets.has_tag(id, tag), "tanks");
        against.extend(found);
    }
    against.truncate(3);
    // La suite : les 3 premiers choix suivants d'OP.GG, hors ceux déjà proposés contre l'équipe d'en face.
    let more: Vec<PanelItem> = build
        .options
        .iter()
        .filter(|i| !shown.contains(&i.id) && !against.iter().any(|a| a.id == i.id))
        .take(3)
        .map(option)
        .collect();
    if !more.is_empty() {
        rows.push(PanelRow { label: "+".to_string(), done: more.iter().all(|i| i.owned), items: more, next: false });
    }
    if !against.is_empty() {
        rows.push(PanelRow { label: "VS".to_string(), items: against, done: false, next: false });
    }
    // La prochaine étape : la première pas encore faite.
    if let Some(row) = rows.iter_mut().find(|r| !r.done && r.label != "VS") {
        row.next = true;
    }
    rows
}

/// Prochain achat, d'après la prochaine étape du panneau : les objets de départ, sinon son premier objet que tu
/// n'as pas (l'objet conseillé avant son autre choix), avec ce qu'il coûte encore et ses composants.
pub(super) fn next_buy(rows: &[PanelRow], inventory: &[i64], assets: &Assets, english: bool) -> Option<NextBuy> {
    let row = rows.iter().find(|r| r.next)?;
    if row.items.iter().all(|i| i.size == "starter") {
        let price = row.items.iter().map(|i| i.price * u64::from(i.count)).sum();
        return Some(NextBuy { items: row.items.clone(), price, left: price, components: Vec::new() });
    }
    let item = row.items.iter().find(|i| !i.owned)?.clone();
    let (left, parts) = assets.recipe(item.id, inventory);
    let components = parts
        .into_iter()
        .map(|(id, owned)| PanelItem {
            id,
            count: 1,
            size: "option",
            owned,
            reason: "",
            name: assets.item_name(id, english),
            price: assets.price(id),
            games: 0,
            wins: 0,
        })
        .collect();
    Some(NextBuy { price: item.price, left, components, items: vec![item] })
}

/// Ce que tu as déjà pour cet objet, en or : lui-même s'il est dans `owned`, sinon ses composants (et les leurs).
/// Chaque objet de `owned` ne sert qu'une fois : il en est retiré.
pub(super) fn owned_value(items: &HashMap<i64, ItemData>, id: i64, owned: &mut Vec<i64>) -> u64 {
    if let Some(i) = owned.iter().position(|o| *o == id) {
        owned.swap_remove(i);
        return items.get(&id).map_or(0, |d| d.price);
    }
    let parts = items.get(&id).map(|d| d.from.clone()).unwrap_or_default();
    parts.into_iter().map(|part| owned_value(items, part, owned)).sum()
}
