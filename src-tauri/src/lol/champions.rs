//! Données partagées par la sélection, la partie et le profil : champions et sorts du client, classement
//! des postes (OP.GG), analyse d'un champion et d'un duel, postes et formes de Kayn.

use super::*;

/// En dessous de ce nombre de parties pour la page de runes du duel, on garde les runes générales.
pub(super) const MIN_MATCHUP_GAMES: u64 = 50;

/// Classement d'OP.GG (tier list) : relu toutes les 3 heures, ou 5 minutes après un échec.
const META_REFRESH: Duration = Duration::from_secs(3 * 3600);

const META_RETRY: Duration = Duration::from_secs(5 * 60);

/// Kayn : deux formes (rouge, bleue), chacune ses runes et son build.
pub(super) const KAYN: i64 = 141;

/// Pour les formes de Kayn sans adversaire connu : son duel contre Lee Sin (jungler très joué) sert de référence.
pub(super) const LEE_SIN: i64 = 64;

/// Voie de runes Précision (celle du Conquérant) : la page de Kayn rouge.
const PRECISION: i64 = 8000;

/// Forme de Kayn : rouge (Rhaast, le darkin : combattant) ou bleue (l'assassin de l'ombre).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Form {
    Red,
    Blue,
}

impl Form {
    pub fn parse(text: &str) -> Option<Form> {
        match text {
            "red" => Some(Form::Red),
            "blue" => Some(Form::Blue),
            _ => None,
        }
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Form::Red => "red",
            Form::Blue => "blue",
        }
    }
}

impl Tracker {
    /// Nom et nom interne d'un champion, lus une fois dans le client.
    pub(super) async fn champ(&mut self, base: &str, password: &str, id: i64) -> opgg::Champ {
        if let Some(champ) = self.champs.get(&id) {
            return champ.clone();
        }
        let url = format!("{base}/lol-game-data/assets/v1/champions/{id}.json");
        let Some(info) = self.get(&url, Some(password)).await else {
            // Pas gardé en mémoire : on réessaiera au tour suivant.
            return opgg::Champ { id, name: id.to_string(), ..Default::default() };
        };
        let champ = opgg::Champ {
            id,
            name: info["name"].as_str().map_or_else(|| id.to_string(), str::to_string),
            alias: info["alias"].as_str().unwrap_or_default().to_string(),
            damage: info["tacticalInfo"]["damageType"].as_str().unwrap_or_default().to_string(),
            roles: info["roles"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect(),
            // "melee" ou "ranged" (vérifié sur les fichiers du client repris par CommunityDragon).
            ranged: info["tacticalInfo"]["attackType"] == "ranged",
        };
        self.champs.insert(id, champ.clone());
        champ
    }

    /// Liste de tous les champions du client, lue une fois (réessayée au tour suivant en cas d'échec).
    pub(super) async fn load_champion_list(&mut self, base: &str, password: &str) {
        if !self.champion_list.is_empty() {
            return;
        }
        let url = format!("{base}/lol-game-data/assets/v1/champion-summary.json");
        let Some(Value::Array(list)) = self.get(&url, Some(password)).await else {
            return;
        };
        let text = |c: &Value, key: &str| c[key].as_str().unwrap_or_default().to_string();
        self.champion_list = list
            .iter()
            .filter_map(|c| Some((c["id"].as_i64().filter(|id| *id > 0)?, text(c, "alias"), text(c, "name"))))
            .collect();
        self.champion_ids = self.champion_list.iter().map(|(id, alias, _)| (alias.to_lowercase(), *id)).collect();
    }

    /// Classement d'OP.GG de chaque poste, relu au plus toutes les 3 heures. None tant qu'il n'a pas pu être lu.
    pub(super) async fn lane_meta(&mut self, base: &str, password: &str) -> Option<&HashMap<String, Vec<opgg::MetaChamp>>> {
        if self.meta_due.is_none_or(|due| Instant::now() >= due) {
            // Sans la liste des champions du client, impossible de retrouver leurs numéros : au tour suivant.
            self.load_champion_list(base, password).await;
            if !self.champion_list.is_empty() {
                self.fetch_meta().await;
            }
        }
        self.meta.as_ref()
    }

    async fn fetch_meta(&mut self) {
        match self.opgg.lane_meta().await {
            Ok(mut meta) => {
                let mut unknown = Vec::new();
                for champ in meta.values_mut().flat_map(|list| list.iter_mut()) {
                    match champion_by_name(&champ.name, &self.champion_list) {
                        Some((id, name)) => (champ.champion_id, champ.name) = (id, name.to_string()),
                        None => unknown.push(champ.name.clone()),
                    }
                }
                unknown.sort();
                unknown.dedup();
                let counts: Vec<String> = meta.iter().map(|(position, list)| format!("{position} {}", list.len())).collect();
                eprintln!(
                    "[méta] classement OP.GG : {} ; noms non retrouvés dans le client : {}",
                    counts.join(", "),
                    if unknown.is_empty() { "aucun".to_string() } else { unknown.join(", ") }
                );
                self.meta = Some(meta);
                self.meta_due = Some(Instant::now() + META_REFRESH);
            }
            Err(e) => {
                eprintln!("[méta] classement : {e}");
                self.meta_due = Some(Instant::now() + META_RETRY);
            }
        }
    }

    /// Runes et build OP.GG pour (champion, poste, mode), gardés en mémoire.
    pub(super) async fn analysis(&mut self, me: &opgg::Champ, position: &str, mode: &str) -> Result<opgg::Analysis, String> {
        if position.is_empty() {
            return Err("Pas de poste attribué dans ce mode : import ignoré.".to_string());
        }
        let key = (me.id, position.to_string(), mode.to_string());
        if let Some(a) = self.cache.get(&key) {
            return Ok(a.clone());
        }
        let a = self.opgg.find(me, position, mode).await?;
        self.cache.insert(key, a.clone());
        Ok(a)
    }

    /// Duel OP.GG contre cet adversaire (réponse gardée en mémoire). `form` (Kayn) : seulement ce qui va avec sa
    /// forme (voir `KaynStyle`).
    pub(super) async fn matchup(
        &mut self,
        me: &opgg::Champ,
        opponent: &opgg::Champ,
        position: &str,
        form: Option<Form>,
    ) -> Result<opgg::Matchup, String> {
        let key = (me.id, opponent.id, position.to_string());
        if !self.matchups.contains_key(&key) {
            let doc = self.opgg.matchup_doc(me, opponent, position).await?;
            self.matchups.insert(key.clone(), doc);
        }
        let doc = &self.matchups[&key];
        let parsed = match form {
            Some(form) => {
                // Catégories des objets (santé, armure, létalité) : lues dans le client.
                self.assets.load_items().await;
                let kayn = KaynStyle::new(form, doc, &self.assets);
                let (runes, core, item) = (|p: &Value| kayn.runes(p), |c: &[i64]| kayn.core(c), |id| kayn.item(id));
                let style = opgg::Style { runes: &runes, core: &core, item: &item };
                opgg::matchup_from(doc, opponent.id, Some(&style))
            }
            None => opgg::matchup_from(doc, opponent.id, None),
        };
        parsed.ok_or_else(|| "Réponse OP.GG illisible (format changé ?)".to_string())
    }

    /// Noms des sorts d'invocateur (« Saut éclair »...), tels que le client les affiche.
    pub(super) async fn spell_names(&mut self, base: &str, password: &str, ids: &[i64]) -> Vec<String> {
        if self.spell_names.is_empty() {
            let url = format!("{base}/lol-game-data/assets/v1/summoner-spells.json");
            if let Some(Value::Array(list)) = self.get(&url, Some(password)).await {
                self.spell_names = list
                    .iter()
                    .filter_map(|s| Some((s["id"].as_i64()?, s["name"].as_str()?.to_string())))
                    .collect();
            }
        }
        ids.iter().filter_map(|id| self.spell_names.get(id).cloned()).collect()
    }
}

/// Numéro et nom dans le client d'un champion d'après son nom anglais sur OP.GG, comparés sans ponctuation, espaces
/// ni majuscules : son nom interne (« Kai'Sa » = Kaisa) ; sinon son nom affiché (« Wukong »), le plus petit numéro
/// s'il y en a plusieurs (le client liste aussi des variantes de modes spéciaux, « Jade_Annie » nommée Annie) ;
/// sinon le champion dont le nom interne est le premier mot de son nom (« Nunu & Willump » = Nunu).
/// Vérifié sur les vraies listes (client anglais ou français) : les 173 noms d'OP.GG sont retrouvés.
pub(crate) fn champion_by_name<'a>(name: &str, champions: &'a [(i64, String, String)]) -> Option<(i64, &'a str)> {
    let key = |text: &str| -> String { text.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_lowercase()).collect() };
    let wanted = key(name);
    let first = key(name.split_whitespace().next().unwrap_or_default());
    if wanted.is_empty() {
        return None;
    }
    let by_name = || champions.iter().filter(|(_, _, shown)| key(shown) == wanted).min_by_key(|(id, _, _)| *id);
    let by_first = || champions.iter().find(|(_, alias, _)| !first.is_empty() && key(alias) == first);
    champions
        .iter()
        .find(|(_, alias, _)| key(alias) == wanted)
        .or_else(by_name)
        .or_else(by_first)
        .map(|(id, _, shown)| (*id, shown.as_str()))
}

/// Mode de jeu au sens d'OP.GG, d'après la file d'attente du client.
pub(super) fn game_mode(queue: &Value) -> &'static str {
    match (queue["id"].as_i64().unwrap_or(0), queue["gameMode"].as_str().unwrap_or_default()) {
        (440, _) => "flex",
        (_, "ARAM") => "aram",
        (_, "URF" | "ARURF") => "urf",
        (_, "NEXUSBLITZ") => "nexus_blitz",
        _ => "ranked",
    }
}

/// Poste au sens d'OP.GG. Vide si le client n'en attribue pas (hors ARAM/URF/Nexus Blitz).
/// Postes au sens d'OP.GG, dans l'ordre des couloirs.
pub(super) const POSITIONS: [&str; 5] = ["top", "jungle", "mid", "adc", "support"];

/// Poste au sens du client ("middle", "bottom", "utility"…) d'un poste au sens d'OP.GG ("mid", "adc", "support"…).
pub(super) fn client_lane(position: &str) -> &'static str {
    match position {
        "top" => "top",
        "jungle" => "jungle",
        "mid" => "middle",
        "adc" => "bottom",
        "support" => "utility",
        _ => "",
    }
}

/// Répartition des adversaires aux postes qui donne, au total, la plus forte part de parties à leur poste (d'après
/// `roles`, d'OP.GG), deux adversaires jamais au même poste : (champion, poste au sens d'OP.GG, part de ses parties
/// à ce poste). `fixed` : un adversaire placé d'office à un poste (choisi d'un clic, à ton poste).
pub(super) fn assign_roles(ids: &[i64], roles: &HashMap<i64, Vec<(String, f64)>>, fixed: Option<(i64, &str)>) -> Vec<(i64, &'static str, f64)> {
    let rate = |id: i64, lane: &str| {
        let shares = roles.get(&id).into_iter().flatten();
        shares.filter(|(p, _)| p == lane).map(|(_, rate)| *rate).next().unwrap_or(0.0)
    };
    let ids = &ids[..ids.len().min(POSITIONS.len())];
    let mut best: Option<(f64, Vec<usize>)> = None;
    // 120 façons de placer 5 adversaires : on les essaie toutes (à égalité, la première gagne).
    for order in permutations(POSITIONS.len()) {
        let lanes = &order[..ids.len()];
        let placed = |(id, lane): (&i64, &usize)| fixed.is_none_or(|(chosen, at)| *id != chosen || POSITIONS[*lane] == at);
        if !ids.iter().zip(lanes).all(placed) {
            continue;
        }
        let score: f64 = ids.iter().zip(lanes).map(|(id, lane)| rate(*id, POSITIONS[*lane])).sum();
        if best.as_ref().is_none_or(|(top, _)| score > *top) {
            best = Some((score, lanes.to_vec()));
        }
    }
    let lanes = best.map(|(_, lanes)| lanes).unwrap_or_default();
    ids.iter().zip(lanes).map(|(id, lane)| (*id, POSITIONS[lane], rate(*id, POSITIONS[lane]))).collect()
}

/// Kayn : ce qui va avec sa forme dans un duel OP.GG. Runes : voie principale Précision (Conquérant) pour le rouge,
/// une autre (Moisson noire, Grêle de lames…) pour le bleu. Combinaison d'objets principaux : rouge si elle compte
/// plus d'objets de combattant (santé ou armure) que d'objets de létalité (sans santé ni armure), bleue s'il y en a
/// moins. Autre objet : s'il apparaît dans des combinaisons, il va si les parties de celles de sa forme font au
/// moins le quart de celles de l'autre (Cyclosabre voltaïque va aux deux, Danse de la mort au rouge seulement) ;
/// sinon, s'il n'est pas un objet de l'autre forme (combattant pour le bleu, létalité seule pour le rouge).
struct KaynStyle {
    pub(super) form: Form,
    /// Pour chaque objet du duel : +1 combattant, −1 létalité seule, 0 ni l'un ni l'autre.
    sides: HashMap<i64, i32>,
    /// Parties des combinaisons de sa forme, et de celles de l'autre, où se trouve chaque objet.
    pub(super) mine: HashMap<i64, u64>,
    pub(super) theirs: HashMap<i64, u64>,
}

impl KaynStyle {
    pub(super) fn new(form: Form, doc: &Value, assets: &Assets) -> Self {
        let ids = |e: &Value| -> Vec<i64> { e["ids"].as_array().into_iter().flatten().filter_map(Value::as_i64).collect() };
        let d = &doc["data"];
        let entries: Vec<&Value> = d["core_items"].as_array().into_iter().flatten().collect();
        let combos: Vec<Vec<i64>> = entries.iter().map(|e| ids(e)).collect();
        let singles = d["single_items"].as_array().into_iter().flatten().flat_map(|s| s["items"].as_array().into_iter().flatten());
        let all: Vec<i64> = combos.iter().flatten().copied().chain(singles.flat_map(ids)).collect();
        let side = |id: i64| match (assets.has_tag(id, "Health") || assets.has_tag(id, "Armor"), assets.has_tag(id, "ArmorPenetration")) {
            (true, _) => 1,
            (false, true) => -1,
            (false, false) => 0,
        };
        let sides: HashMap<i64, i32> = all.into_iter().map(|id| (id, side(id))).collect();
        let (mut mine, mut theirs) = (HashMap::new(), HashMap::new());
        for (entry, combo) in entries.iter().zip(&combos) {
            let plays = entry["play"].as_u64().unwrap_or(0);
            let counts = match combo_form(combo, &sides) {
                Some(f) if f == form => &mut mine,
                Some(_) => &mut theirs,
                None => continue,
            };
            for id in combo {
                *counts.entry(*id).or_insert(0) += plays;
            }
        }
        Self { form, sides, mine, theirs }
    }

    pub(super) fn runes(&self, page: &Value) -> bool {
        (page["primary_page_id"] == PRECISION) == (self.form == Form::Red)
    }

    pub(super) fn core(&self, combo: &[i64]) -> bool {
        combo_form(combo, &self.sides) == Some(self.form)
    }

    pub(super) fn item(&self, id: i64) -> bool {
        let (mine, theirs) = (self.mine.get(&id).copied().unwrap_or(0), self.theirs.get(&id).copied().unwrap_or(0));
        if mine + theirs > 0 {
            return mine * 4 >= theirs;
        }
        let side = self.sides.get(&id).copied().unwrap_or(0);
        match self.form {
            Form::Red => side >= 0,
            Form::Blue => side <= 0,
        }
    }
}

/// Forme d'une combinaison d'objets de Kayn (voir `KaynStyle`) ; None à égalité.
fn combo_form(combo: &[i64], sides: &HashMap<i64, i32>) -> Option<Form> {
    let total: i32 = combo.iter().map(|id| sides.get(id).copied().unwrap_or(0)).sum();
    match total.cmp(&0) {
        std::cmp::Ordering::Greater => Some(Form::Red),
        std::cmp::Ordering::Less => Some(Form::Blue),
        std::cmp::Ordering::Equal => None,
    }
}

/// Toutes les façons d'ordonner 0, 1… n − 1.
fn permutations(n: usize) -> Vec<Vec<usize>> {
    let mut all: Vec<Vec<usize>> = vec![Vec::new()];
    for _ in 0..n {
        let mut longer = Vec::new();
        for start in &all {
            for i in (0..n).filter(|i| !start.contains(i)) {
                let mut next = start.clone();
                next.push(i);
                longer.push(next);
            }
        }
        all = longer;
    }
    all
}

pub(super) fn lane(assigned: &str, mode: &str) -> &'static str {
    match assigned {
        "top" => "top",
        "jungle" => "jungle",
        "middle" => "mid",
        "bottom" => "adc",
        "utility" => "support",
        // Modes sans couloirs : OP.GG demande quand même un poste.
        _ if matches!(mode, "aram" | "urf" | "nexus_blitz") => "mid",
        _ => "",
    }
}
