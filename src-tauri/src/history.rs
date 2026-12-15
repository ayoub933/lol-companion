//! Historique local de tes parties : une ligne JSON par partie (historique.jsonl), chacune rangée sous
//! son compte (plusieurs comptes peuvent jouer sur le même PC), et la dernière partie telle que le client
//! l'a donnée (derniere-partie.json). Les repères du bilan (reperes.json) : les joueurs de tes parties.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::Write,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

const FILE: &str = "historique.jsonl";
const RAW_FILE: &str = "derniere-partie.json";

/// Une partie terminée, avec tes stats exactes (celles de l'historique du client).
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct GameRecord {
    pub game_id: i64,
    /// Compte qui a joué la partie (identifiant Riot « puuid ») ; vide pour les parties enregistrées avant
    /// que l'historique ne soit rangé par compte, le temps de retrouver leur compte.
    pub puuid: String,
    /// Début de la partie, en millisecondes depuis 1970.
    pub date: i64,
    pub queue_id: i64,
    /// 11 = Faille de l'invocateur, 12 = Abîme hurlant.
    pub map_id: i64,
    pub champion_id: i64,
    pub champion: String,
    /// "top", "jungle", "mid", "adc" ou "support" ; vide si inconnu.
    pub position: String,
    /// Adversaire direct ; 0 si inconnu.
    pub opponent_id: i64,
    pub opponent: String,
    pub win: bool,
    /// Durée en secondes.
    pub duration: u64,
    pub kills: u64,
    pub deaths: u64,
    pub assists: u64,
    /// Sbires et monstres tués : le compte exact (en partie, l'API ne le donne que par paliers de 10).
    pub cs: u64,
    pub gold: u64,
    /// Dégâts infligés aux champions.
    pub damage: u64,
    pub vision: u64,
    /// Skin joué (numéro du client, ex. 267002) ; 0 si inconnu.
    pub skin_id: i64,
    /// En classée, LP gagnés (positif) ou perdus (négatif) : tes LP après la partie moins ceux d'avant.
    /// Absent si l'app ne les a pas vus (autre file, partie jouée sans l'app...).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lp_change: Option<i64>,
    /// Bilan de la partie (voir Review) : ses points forts et à travailler, par leur clé ("cs", "vision"…).
    /// Vides si la partie n'a pas été lue en entier.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub strengths: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub weaknesses: Vec<String>,
    /// Poste deviné pour une partie de la liste du client (voir roles) ; ni enregistré ni envoyé à l'interface.
    #[serde(skip)]
    pub lane: String,
}

/// Totaux d'un champion : l'interface en tire les moyennes.
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    pub champion_id: i64,
    pub champion: String,
    /// true = parties en ARAM, comptées à part (CS et KDA n'y sont pas comparables).
    pub aram: bool,
    pub games: u64,
    pub wins: u64,
    pub kills: u64,
    pub deaths: u64,
    pub assists: u64,
    pub cs: u64,
    /// Temps de jeu total, en secondes.
    pub duration: u64,
}

/// Ce que le salon affiche : la dernière partie et tes champions les plus joués.
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub last: GameRecord,
    pub champions: Vec<Totals>,
    /// Par poste ("top"…), sur la Faille, dans les parties suivies par l'app (les seules où il est connu).
    pub roles: Vec<RoleTotals>,
}

/// Tes parties à un poste : tes totaux, et tes 10 champions les plus joués à ce poste.
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RoleTotals {
    pub position: String,
    pub totals: Totals,
    pub champions: Vec<Totals>,
}

pub struct History {
    dir: PathBuf,
    games: Vec<GameRecord>,
    /// Dernier résumé (`overview`) et son compte : la boucle le demande à chaque tour, il n'est refait que si
    /// l'historique ou le compte a changé.
    overview: Option<(Option<String>, Option<Overview>)>,
}

impl History {
    /// Lit l'historique ; une ligne illisible est ignorée, le reste est gardé.
    pub fn load(dir: PathBuf) -> Self {
        let games = fs::read_to_string(dir.join(FILE))
            .unwrap_or_default()
            .lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect();
        Self { dir, games, overview: None }
    }

    pub fn contains(&self, game_id: i64, puuid: &str) -> bool {
        self.get(game_id, puuid).is_some()
    }

    /// Tes champions à ce poste, (champion, parties, victoires) : d'après les parties suivies par l'app, et celles
    /// de `recent` (ta liste du client, poste deviné) qu'elle n'a pas suivies.
    pub fn champions_at(&self, puuid: Option<&str>, position: &str, recent: &[GameRecord]) -> Vec<(i64, u64, u64)> {
        let known: HashSet<i64> = self.of(puuid).map(|g| g.game_id).collect();
        let tracked = self.of(puuid).filter(|g| g.position == position);
        let others = recent
            .iter()
            .filter(|g| puuid.is_some_and(|puuid| g.puuid == puuid) && g.lane == position && !known.contains(&g.game_id));
        let mut totals: HashMap<i64, (u64, u64)> = HashMap::new();
        for g in tracked.chain(others) {
            let entry = totals.entry(g.champion_id).or_default();
            entry.0 += 1;
            entry.1 += u64::from(g.win);
        }
        totals.into_iter().map(|(id, (games, wins))| (id, games, wins)).collect()
    }

    /// Cette partie, jouée par ce compte.
    pub fn get(&self, game_id: i64, puuid: &str) -> Option<&GameRecord> {
        self.games.iter().find(|g| g.game_id == game_id && g.puuid == puuid)
    }

    /// Parties de ce compte. Compte pas encore connu (client fermé) : celui de la partie la plus récente.
    fn of(&self, puuid: Option<&str>) -> impl Iterator<Item = &GameRecord> {
        let owner = match puuid {
            Some(puuid) => puuid.to_string(),
            None => self.games.iter().max_by_key(|g| g.date).map(|g| g.puuid.clone()).unwrap_or_default(),
        };
        self.games.iter().filter(move |g| g.puuid == owner)
    }

    /// Les `count` dernières parties suivies par l'app pour ce compte, la plus récente d'abord.
    pub fn latest(&self, puuid: &str, count: usize) -> Vec<GameRecord> {
        let mut games: Vec<GameRecord> = self.games.iter().filter(|g| g.puuid == puuid).cloned().collect();
        games.sort_by_key(|g| std::cmp::Reverse(g.date));
        games.truncate(count);
        games
    }

    /// Parties enregistrées sans leur compte : (partie, champion joué).
    pub fn unowned(&self) -> Vec<(i64, i64)> {
        self.games.iter().filter(|g| g.puuid.is_empty()).map(|g| (g.game_id, g.champion_id)).collect()
    }

    /// Range sous leur compte des parties qui n'en avaient pas (partie → compte), et réécrit le fichier.
    pub fn set_owners(&mut self, owners: &HashMap<i64, String>) -> Result<(), String> {
        self.overview = None;
        for g in self.games.iter_mut().filter(|g| g.puuid.is_empty()) {
            if let Some(puuid) = owners.get(&g.game_id) {
                g.puuid.clone_from(puuid);
            }
        }
        let lines: Vec<String> = self.games.iter().filter_map(|g| serde_json::to_string(g).ok()).collect();
        let text = lines.iter().map(|line| format!("{line}\n")).collect::<String>();
        // Écrit à côté puis remplace : l'ancien fichier reste entier si l'écriture échoue.
        let (file, temp) = (self.dir.join(FILE), self.dir.join(format!("{FILE}.tmp")));
        fs::write(&temp, text)
            .and_then(|()| fs::rename(&temp, &file))
            .map_err(|e| format!("historique non réécrit : {e}"))
    }

    /// Ajoute la partie au fichier, et garde à côté le document complet du client.
    pub fn add(&mut self, record: GameRecord, raw: &Value) -> Result<(), String> {
        let write = || -> std::io::Result<()> {
            fs::create_dir_all(&self.dir)?;
            let mut file = fs::OpenOptions::new().create(true).append(true).open(self.dir.join(FILE))?;
            writeln!(file, "{}", serde_json::to_string(&record)?)?;
            fs::write(self.dir.join(RAW_FILE), serde_json::to_string_pretty(raw)?)
        };
        write().map_err(|e| format!("historique non enregistré : {e}"))?;
        self.games.push(record);
        self.overview = None;
        Ok(())
    }

    /// (parties, victoires) de ce champion contre cet adversaire, sur ce compte.
    pub fn versus(&self, puuid: Option<&str>, champion_id: i64, opponent_id: i64) -> (u64, u64) {
        self.of(puuid)
            .filter(|g| g.champion_id == champion_id && g.opponent_id == opponent_id)
            .fold((0, 0), |(games, wins), g| (games + 1, wins + u64::from(g.win)))
    }

    /// Poste où ce compte joue le plus ce champion sur la Faille, d'après les parties suivies par l'app
    /// (à égalité, le premier dans l'ordre alphabétique).
    pub fn main_position(&self, puuid: Option<&str>, champion_id: i64) -> Option<String> {
        let mut counts: HashMap<&str, u32> = HashMap::new();
        for g in self.of(puuid).filter(|g| g.champion_id == champion_id && g.map_id == 11 && !g.position.is_empty()) {
            *counts.entry(g.position.as_str()).or_default() += 1;
        }
        counts.into_iter().max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(a.0))).map(|(position, _)| position.to_string())
    }

    /// Dernière partie et stats de ce compte (`None` : compte pas encore connu, voir `of`).
    pub fn overview(&mut self, puuid: Option<&str>) -> Option<Overview> {
        if let Some((_, overview)) = self.overview.as_ref().filter(|(account, _)| account.as_deref() == puuid) {
            return overview.clone();
        }
        let overview = self.summary(puuid);
        self.overview = Some((puuid.map(str::to_string), overview.clone()));
        overview
    }

    fn summary(&self, puuid: Option<&str>) -> Option<Overview> {
        let last = self.of(puuid).max_by_key(|g| g.date)?.clone();
        let mut roles: HashMap<String, (Totals, HashMap<i64, Totals>)> = HashMap::new();
        for g in self.of(puuid).filter(|g| g.map_id == 11 && !g.position.is_empty()) {
            let (all, played) = roles.entry(g.position.clone()).or_default();
            all.add(g);
            let new = || Totals { champion_id: g.champion_id, champion: g.champion.clone(), ..Default::default() };
            played.entry(g.champion_id).or_insert_with(new).add(g);
        }
        // Toujours dans le même ordre : le salon ne se redessine pas pour rien.
        let mut roles: Vec<RoleTotals> = roles
            .into_iter()
            .map(|(position, (totals, played))| RoleTotals { position, totals, champions: most_played(played.into_values(), 10) })
            .collect();
        roles.sort_by(|a, b| a.position.cmp(&b.position));
        Some(Overview {
            last,
            champions: champion_totals(self.of(puuid)),
            roles,
        })
    }
}

/// Tes 5 champions les plus joués dans ces parties (ou ceux d'un joueur cherché), avec leurs totaux : Faille de
/// l'invocateur et ARAM seulement (les autres modes, Arena…, ne se comparent pas), l'ARAM à part.
pub fn champion_totals<'a>(games: impl Iterator<Item = &'a GameRecord>) -> Vec<Totals> {
    let mut champions: HashMap<(i64, bool), Totals> = HashMap::new();
    for g in games.filter(|g| matches!(g.map_id, 11 | 12)) {
        let aram = g.map_id == 12;
        let new = || Totals { champion_id: g.champion_id, champion: g.champion.clone(), aram, ..Default::default() };
        champions.entry((g.champion_id, aram)).or_insert_with(new).add(g);
    }
    most_played(champions.into_values(), 5)
}

impl Totals {
    fn add(&mut self, g: &GameRecord) {
        self.games += 1;
        self.wins += u64::from(g.win);
        self.kills += g.kills;
        self.deaths += g.deaths;
        self.assists += g.assists;
        self.cs += g.cs;
        self.duration += g.duration;
    }
}

/// Les plus joués d'abord (à égalité : le plus de victoires, puis l'ordre alphabétique).
fn most_played(list: impl Iterator<Item = Totals>, count: usize) -> Vec<Totals> {
    let mut list: Vec<Totals> = list.collect();
    list.sort_by(|a, b| {
        b.games
            .cmp(&a.games)
            .then(b.wins.cmp(&a.wins))
            .then(a.champion.cmp(&b.champion))
    });
    list.truncate(count);
    list
}

/// Une partie en détail, pour le salon : les deux équipes, la tienne d'abord.
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct MatchDetails {
    pub game_id: i64,
    pub teams: [MatchTeam; 2],
    /// Bilan du joueur dont c'est la partie (toi, ou le joueur cherché) ; seulement avec la partie du client.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub review: Option<Review>,
    /// D'après l'écran de fin du client (voir `doc_from_end_of_game`), en attendant l'historique : sans score carry
    /// à montrer (il y manque les objectifs), et un bilan sans eux ni premier sang.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub early: bool,
}

/// Bilan d'une partie pour un joueur : ses points forts et à travailler, ses stats face aux repères de son poste
/// et à son adversaire de couloir, et les deux équipes (la sienne d'abord).
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    /// "top", "jungle", "mid", "adc" ou "support" ; "aram" en ARAM ; vide si son rôle est inconnu.
    pub position: String,
    /// Points forts puis à travailler, du plus marquant au moins marquant (3 au plus chacun).
    pub good: Vec<ReviewPoint>,
    pub bad: Vec<ReviewPoint>,
    pub mine: PlayerStats,
    /// Son adversaire de couloir (le même rôle en face), s'il est connu.
    pub opponent: Option<PlayerStats>,
    pub opponent_id: i64,
    /// Repères de son poste (voir References) ; None tant qu'ils sont moins de REFERENCE_MIN joueurs.
    pub reference: Option<Reference>,
    pub teams: [TeamTotals; 2],
    /// Écart d'or à chaque minute, puis à la fin de la partie, d'après sa chronologie dans le client
    /// (/lol-match-history/v1/game-timelines/{id}) : (secondes, or gagné par son équipe − or gagné en face).
    /// Vide sans la chronologie (écran de fin du client, partie dont le client ne la donne pas).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub gold_by_minute: Vec<(u32, i64)>,
}

/// Repères d'un poste : moyenne et écart-type de chaque chiffre chez les joueurs de ce poste dans tes parties
/// (sans la partie du bilan).
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Reference {
    pub players: usize,
    pub mean: PlayerStats,
    pub sd: PlayerStats,
}

/// Un point du bilan : l'interface en fait une phrase.
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ReviewPoint {
    /// "cs", "vision", "lane", "kp", "deaths", "damage", "control_wards", "first_blood" ou "turrets".
    pub key: String,
    /// Son chiffre et la moyenne de son poste (couloir : écart d'or et écart de CS avec son adversaire).
    pub value: f64,
    pub other: f64,
    /// "most" / "fewest" : le plus / le moins de morts de la partie ; "team_most" : le plus de dégâts de son
    /// équipe.
    pub note: String,
}

/// Les stats d'un joueur dans une partie : par minute, en part de son équipe (en %) ou par partie.
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PlayerStats {
    pub cs_per_min: f64,
    pub gold_per_min: f64,
    pub damage_per_min: f64,
    pub vision_per_min: f64,
    pub deaths: f64,
    pub kill_part: f64,
    pub damage_share: f64,
    pub control_wards: f64,
    pub turrets: f64,
}

/// Les totaux d'une équipe ; les objectifs viennent du client (à 0 hors de la Faille).
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TeamTotals {
    pub kills: u64,
    pub gold: u64,
    pub damage: u64,
    pub vision: u64,
    pub towers: u64,
    pub dragons: u64,
    pub barons: u64,
    pub heralds: u64,
    pub grubs: u64,
}

#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct MatchTeam {
    pub win: bool,
    /// Dans l'ordre du client (en classée : haut, jungle, milieu, bas, support).
    pub players: Vec<MatchPlayer>,
}

#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct MatchPlayer {
    /// Pour lire son rang, et ouvrir son profil d'un clic ; vide sur OP.GG.
    pub puuid: String,
    /// Riot ID : nom, et tag sans le « # ».
    pub name: String,
    pub tag: String,
    pub me: bool,
    pub champion_id: i64,
    pub level: u64,
    /// Sorts d'invocateur : D puis F.
    pub spells: Vec<i64>,
    /// Rune principale et voie secondaire.
    pub keystone: i64,
    pub sub_style: i64,
    pub kills: u64,
    pub deaths: u64,
    pub assists: u64,
    /// Dégâts infligés aux champions.
    pub damage: u64,
    pub gold: u64,
    pub cs: u64,
    /// Balises posées.
    pub wards: u64,
    /// Cases d'objets dans l'ordre (balise comprise) ; 0 = case vide.
    pub items: Vec<i64>,
    /// Rang solo/duo actuel ; None s'il n'a pas pu être lu.
    pub rank: Option<crate::lol::Rank>,
    /// Score « carry » de 0 à 100 (voir carry_scores) et place dans la partie selon ce score (1 = le meilleur).
    pub score: f64,
    pub place: u32,
}

/// Objets de support : l'Atlas du monde, ses étapes (Boussole runique, Butin des mondes) et ses 5 versions
/// finales (les 5 derniers : quête de support finie). Qui en a un joue support.
const SUPPORT_ITEMS: [i64; 8] = [3865, 3866, 3867, 3869, 3870, 3871, 3876, 3877];
/// Sort d'invocateur Châtiment : qui l'a joue jungle.
const SMITE: i64 = 11;
/// Objet lié au rôle (quêtes de rôle), donné par le client pour chaque joueur (« roleBoundItem ») ; le bas a
/// ses bottes à la place. Vu sur les deux équipes d'une partie classée de novembre 2026.
const ROLE_ITEMS: [(i64, Role); 4] = [(1220, Role::Top), (1209, Role::Jungle), (1206, Role::Mid), (1208, Role::Support)];

/// Rôle d'un joueur, pour son score carry.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Role {
    Top,
    Jungle,
    Mid,
    Bot,
    Support,
    /// Hors de la Faille (ARAM...) ou rôle introuvable.
    Other,
}

/// Barème du score carry pour un rôle, calé sur les notes de dpm.lol (voir carry_scores).
struct Scale {
    /// Points par kill, par mort (retirés) et par assistance.
    kill: f64,
    death: f64,
    assist: f64,
    /// CS par minute : (pente, référence à 0 point) ; aucun pour le support.
    cs: Option<(f64, f64)>,
    /// Or par minute : (pente, référence à 0 point).
    gold: (f64, f64),
    /// Dégâts aux champions et vision par minute : (pente, décalage).
    damage: (f64, f64),
    vision: (f64, f64),
    /// Par point de participation aux kills au-delà de 25 %, de part des dégâts et des dégâts encaissés
    /// de l'équipe.
    kill_share: f64,
    damage_share: f64,
    taken_share: f64,
    /// Dégâts aux objectifs par minute : (pente, décalage).
    objectives: (f64, f64),
    /// Par tour détruite (haut, milieu, bas).
    turret: f64,
    /// Points de rôle que le client ne donne pas de quoi calculer (plaques, solo kills, crabes, buffs volés,
    /// alliés sauvés...) : leur moyenne sur dpm.lol.
    missing: f64,
}

impl Role {
    fn scale(self) -> Scale {
        match self {
            Role::Top => Scale {
                kill: 0.8,
                death: 1.5,
                assist: 0.8,
                cs: Some((2.0, 5.3)),
                gold: (0.0483, 339.0),
                damage: (0.0067, 0.44),
                vision: (6.62, -2.97),
                kill_share: 0.14,
                damage_share: 0.09,
                taken_share: 0.07,
                objectives: (0.0028, 1.17),
                turret: 0.85,
                missing: 8.1,
            },
            Role::Jungle => Scale {
                kill: 0.75,
                death: 1.5,
                assist: 0.75,
                cs: Some((1.53, 5.9)),
                gold: (0.0449, 342.0),
                damage: (0.0069, 0.47),
                vision: (5.98, -3.68),
                kill_share: 0.125,
                damage_share: 0.05,
                taken_share: 0.05,
                objectives: (0.0012, 0.2),
                turret: 0.0,
                missing: 13.4,
            },
            Role::Mid => Scale {
                kill: 0.75,
                death: 1.5,
                assist: 0.75,
                cs: Some((1.71, 5.5)),
                gold: (0.0419, 337.0),
                damage: (0.0062, 0.8),
                vision: (7.51, -4.0),
                kill_share: 0.13,
                damage_share: 0.07,
                taken_share: 0.05,
                objectives: (0.006, 0.15),
                turret: 0.75,
                missing: 9.7,
            },
            Role::Bot => Scale {
                kill: 0.75,
                death: 1.5,
                assist: 0.75,
                cs: Some((1.87, 6.0)),
                gold: (0.0388, 343.0),
                damage: (0.0065, 0.32),
                vision: (6.26, -3.26),
                kill_share: 0.12,
                damage_share: 0.1,
                taken_share: 0.03,
                objectives: (0.0029, 0.18),
                turret: 0.75,
                missing: 7.2,
            },
            Role::Support => Scale {
                kill: 0.85,
                death: 1.25,
                assist: 0.9,
                cs: None,
                gold: (0.054, 263.0),
                damage: (0.0043, 0.18),
                vision: (3.5, -3.38),
                kill_share: 0.14,
                damage_share: 0.06,
                taken_share: 0.06,
                objectives: (0.0, 0.0),
                turret: 0.0,
                missing: 5.2,
            },
            // ARAM ou rôle introuvable : comme le milieu, sans les points de couloir ni de rôle.
            Role::Other => Scale { turret: 0.0, missing: 0.0, ..Role::Mid.scale() },
        }
    }
}

/// Rôle de chaque participant (même ordre), sur la Faille de l'invocateur ; ailleurs (ARAM...), aucun.
/// Rempli équipe par équipe, un rôle par joueur :
/// - l'objet lié au rôle donné par le client (quêtes de rôle), s'il donne des rôles différents ;
/// - puis, pour les rôles encore libres : Châtiment → jungle (s'ils sont plusieurs, celui qui a tué le plus
///   de monstres) ; objet de support → support (sinon celui qui a le moins de sbires, s'il en a moins de 3
///   par minute) ; haut, milieu, bas selon le couloir annoncé par le client, une fois chacun ; le dernier
///   rôle libre au dernier joueur.
///
/// Le couloir annoncé vient d'une ancienne estimation de Riot (la position en début de partie) et se trompe
/// parfois (ex. un top annoncé en jungle) : la jungle et le support ne s'y fient donc jamais.
fn roles(doc: &Value, participants: &[Value]) -> Vec<Role> {
    let mut roles = vec![Role::Other; participants.len()];
    if doc["mapId"] != 11 {
        return roles;
    }
    let minutes = (doc["gameDuration"].as_f64().unwrap_or(0.0) / 60.0).max(1.0);
    let stat = |i: usize, key: &str| participants[i]["stats"][key].as_f64().unwrap_or(0.0);
    let smite = |i: usize| [&participants[i]["spell1Id"], &participants[i]["spell2Id"]].iter().any(|s| s.as_i64() == Some(SMITE));
    let support_item = |i: usize| {
        (0..7).any(|k| participants[i]["stats"][format!("item{k}")].as_i64().is_some_and(|item| SUPPORT_ITEMS.contains(&item)))
    };
    for team in [100, 200] {
        let members: Vec<usize> = (0..participants.len()).filter(|i| participants[*i]["teamId"] == team).collect();
        let mut free = members.clone();
        let bound: Vec<(usize, Role)> = free
            .iter()
            .filter_map(|i| {
                let item = participants[*i]["stats"]["roleBoundItem"].as_i64()?;
                ROLE_ITEMS.iter().find(|(id, _)| *id == item).map(|(_, role)| (*i, *role))
            })
            .collect();
        let distinct = bound.iter().enumerate().all(|(k, (_, role))| bound[..k].iter().all(|(_, other)| other != role));
        if distinct {
            for (i, role) in &bound {
                roles[*i] = *role;
            }
            free.retain(|i| bound.iter().all(|(j, _)| j != i));
        }
        let taken = |roles: &[Role], role: Role| members.iter().any(|i| roles[*i] == role);
        if !taken(&roles, Role::Jungle) {
            let jungler = free
                .iter()
                .copied()
                .filter(|i| smite(*i))
                .max_by(|a, b| stat(*a, "neutralMinionsKilled").total_cmp(&stat(*b, "neutralMinionsKilled")));
            if let Some(i) = jungler {
                roles[i] = Role::Jungle;
                free.retain(|j| *j != i);
            }
        }
        if !taken(&roles, Role::Support) {
            let minions = |i: &usize| stat(*i, "totalMinionsKilled");
            let support = free
                .iter()
                .copied()
                .filter(|i| support_item(*i))
                .min_by(|a, b| minions(a).total_cmp(&minions(b)))
                .or_else(|| {
                    free.iter().copied().min_by(|a, b| minions(a).total_cmp(&minions(b))).filter(|i| minions(i) < 3.0 * minutes)
                });
            if let Some(i) = support {
                roles[i] = Role::Support;
                free.retain(|j| *j != i);
            }
        }
        let mut open: Vec<Role> = [Role::Top, Role::Mid, Role::Bot].into_iter().filter(|role| !taken(&roles, *role)).collect();
        let mut unknown = Vec::new();
        for i in free {
            let lane = match participants[i]["timeline"]["lane"].as_str().unwrap_or_default() {
                "TOP" => Some(Role::Top),
                "MIDDLE" | "MID" => Some(Role::Mid),
                "BOTTOM" | "BOT" => Some(Role::Bot),
                _ => None,
            };
            match lane.filter(|lane| open.contains(lane)) {
                Some(lane) => {
                    roles[i] = lane;
                    open.retain(|role| *role != lane);
                }
                None => unknown.push(i),
            }
        }
        if let ([i], [role]) = (unknown.as_slice(), open.as_slice()) {
            roles[*i] = *role;
        }
    }
    roles
}

/// Score carry de chaque participant (même ordre), de 0 à 100, calé sur la note de dpm.lol : 15 points de
/// base, plus (barème de chaque rôle dans Role::scale) :
/// - global : kills, morts, assistances, premier sang (5) ; or, dégâts, CS et vision par minute (de -4 à 10
///   chacun) ;
/// - couloir : écart d'or et de CS par minute avec le vis-à-vis (de -5 à 10) ;
/// - objectifs de l'équipe (2 par dragon et nashor, 3 par héraut, 0,5 par larve) et dégâts aux objectifs ;
/// - équipe : participation aux kills, part des dégâts et des dégâts encaissés ;
/// - résultat : +3 ou -3 ;
/// - rôle : première tour (5) et tours détruites ; balises et quête du support ; la moyenne de dpm.lol pour
///   ce que le client ne donne pas (plaques, solo kills, crabes...).
fn carry_scores(doc: &Value, participants: &[Value], roles: &[Role]) -> Vec<f64> {
    let minutes = (doc["gameDuration"].as_f64().unwrap_or(0.0) / 60.0).max(1.0);
    let stat = |p: &Value, key: &str| p["stats"][key].as_f64().unwrap_or(0.0);
    let flag = |p: &Value, key: &str| p["stats"][key].as_bool().unwrap_or(false);
    let team_total = |team: &Value, key: &str| -> f64 {
        participants.iter().filter(|p| &p["teamId"] == team).map(|p| stat(p, key)).sum()
    };
    let cs = |p: &Value| stat(p, "totalMinionsKilled") + stat(p, "neutralMinionsKilled");
    let team_objectives = |team: &Value| -> f64 {
        let teams = doc["teams"].as_array().into_iter().flatten();
        teams
            .filter(|t| &t["teamId"] == team)
            .map(|t| {
                let n = |key: &str| t[key].as_f64().unwrap_or(0.0);
                2.0 * n("dragonKills") + 3.0 * n("riftHeraldKills") + 2.0 * n("baronKills") + 0.5 * n("hordeKills")
            })
            .sum()
    };
    let team_towers = |team: &Value| -> f64 {
        let teams = doc["teams"].as_array().into_iter().flatten();
        teams.filter(|t| &t["teamId"] == team).map(|t| t["towerKills"].as_f64().unwrap_or(0.0)).sum()
    };
    let first_tower = |p: &Value| flag(p, "firstTowerKill") || flag(p, "firstTowerAssist");
    let final_support_item = |p: &Value| {
        (0..7).any(|k| p["stats"][format!("item{k}")].as_i64().is_some_and(|item| SUPPORT_ITEMS[3..].contains(&item)))
    };
    participants
        .iter()
        .zip(roles)
        .map(|(p, role)| {
            let s = role.scale();
            let team = &p["teamId"];
            let per_min = |x: f64| x / minutes;
            let share = |key: &str| 100.0 * stat(p, key) / team_total(team, key).max(1.0);
            let mut points = 15.0;
            // Global.
            points += s.kill * stat(p, "kills") + s.assist * stat(p, "assists") - s.death * stat(p, "deaths");
            if flag(p, "firstBloodKill") {
                points += 5.0;
            }
            if let Some((slope, reference)) = s.cs {
                points += (slope * (per_min(cs(p)) - reference)).clamp(-4.0, 10.0);
            }
            points += (s.gold.0 * (per_min(stat(p, "goldEarned")) - s.gold.1)).clamp(-4.0, 10.0);
            points += (s.damage.0 * per_min(stat(p, "totalDamageDealtToChampions")) + s.damage.1).clamp(0.0, 10.0);
            points += (s.vision.0 * per_min(stat(p, "visionScore")) + s.vision.1).clamp(-4.0, 10.0);
            // Couloir : écart avec le joueur du même rôle en face.
            let opponent = participants
                .iter()
                .zip(roles)
                .find(|(q, r)| *r == role && *role != Role::Other && &q["teamId"] != team)
                .map(|(q, _)| q);
            if let Some(opp) = opponent {
                let gap = per_min(stat(p, "goldEarned") - stat(opp, "goldEarned")) + 10.0 * per_min(cs(p) - cs(opp));
                points += (0.0311 * gap + 1.92).clamp(-5.0, 10.0);
            }
            // Objectifs.
            points += team_objectives(team);
            points += (s.objectives.0 * per_min(stat(p, "damageDealtToObjectives")) + s.objectives.1).clamp(0.0, 4.0);
            // Équipe.
            let kill_part = 100.0 * (stat(p, "kills") + stat(p, "assists")) / team_total(team, "kills").max(1.0);
            points += (s.kill_share * (kill_part - 25.0)).clamp(-4.0, 10.0);
            points += s.damage_share * share("totalDamageDealtToChampions") + s.taken_share * share("totalDamageTaken");
            // Résultat.
            points += if flag(p, "win") { 3.0 } else { -3.0 };
            // Rôle.
            points += s.missing + s.turret * stat(p, "turretKills");
            // Première tour de son couloir : +5 au joueur dont l'équipe l'a prise. Le client ne dit que qui a pris
            // la première tour de la partie ; dans les autres couloirs, c'est l'équipe gagnante (vrai pour 30
            // couloirs sur 36 sur dpm.lol), si elle a pris au moins une tour.
            if matches!(role, Role::Top | Role::Mid | Role::Bot) {
                let lane_first = first_tower(p)
                    || (!opponent.is_some_and(&first_tower) && flag(p, "win") && team_towers(team) > 0.0);
                if lane_first {
                    points += 5.0;
                }
            }
            if *role == Role::Support {
                points += (0.44 * stat(p, "visionWardsBoughtInGame") + 0.27).clamp(-3.0, 3.5);
                points += (0.21 * stat(p, "wardsKilled") + 1.0).clamp(0.0, 3.5);
                points += (0.011 * stat(p, "wardsPlaced") + 3.16).min(3.5);
                points += if final_support_item(p) { 1.5 } else { -3.0 };
            }
            points.clamp(0.0, 100.0)
        })
        .collect()
}

/// Le poste d'un rôle, au sens d'OP.GG ; vide pour Role::Other.
fn position_of(role: Role) -> &'static str {
    match role {
        Role::Top => "top",
        Role::Jungle => "jungle",
        Role::Mid => "mid",
        Role::Bot => "adc",
        Role::Support => "support",
        Role::Other => "",
    }
}

/// Files dont les joueurs servent de repères : sur la Faille, normales (choix, aveugle), classées, partie rapide
/// et Clash ; et l'ARAM. Pas les modes à part (URF, Swiftplay…), où l'or et les CS ne se comparent pas.
const RIFT_QUEUES: [i64; 6] = [400, 420, 430, 440, 490, 700];
const ARAM_QUEUE: i64 = 450;

/// Partie d'une file qui sert de repère (voir RIFT_QUEUES).
pub fn counts_for_references(queue_id: i64) -> bool {
    queue_id == ARAM_QUEUE || RIFT_QUEUES.contains(&queue_id)
}

/// Groupe de repères d'un joueur de cette partie : son poste sur la Faille, "aram" en ARAM ; None pour les
/// autres modes ou un rôle introuvable.
fn reference_group(doc: &Value, role: Role) -> Option<&'static str> {
    let queue = doc["queueId"].as_i64().unwrap_or(0);
    if queue == ARAM_QUEUE {
        return Some("aram");
    }
    Some(position_of(role)).filter(|position| !position.is_empty() && RIFT_QUEUES.contains(&queue))
}

/// Partie à deux équipes de 5 (Faille, ARAM) assez longue pour un bilan (pas une partie annulée).
fn reviewable(doc: &Value) -> bool {
    let players = doc["participants"].as_array().map_or(0, Vec::len);
    players == 10 && doc["gameDuration"].as_f64().unwrap_or(0.0) >= 300.0
}

fn minutes_of(doc: &Value) -> f64 {
    (doc["gameDuration"].as_f64().unwrap_or(0.0) / 60.0).max(1.0)
}

fn stat(q: &Value, key: &str) -> f64 {
    q["stats"][key].as_f64().unwrap_or(0.0)
}

fn cs_of(q: &Value) -> f64 {
    stat(q, "totalMinionsKilled") + stat(q, "neutralMinionsKilled")
}

/// Les stats d'un participant de la partie (voir PlayerStats).
fn player_stats(doc: &Value, participants: &[Value], q: &Value) -> PlayerStats {
    let minutes = minutes_of(doc);
    let team_sum = |key: &str| -> f64 {
        participants.iter().filter(|p| p["teamId"] == q["teamId"]).map(|p| stat(p, key)).sum()
    };
    PlayerStats {
        cs_per_min: cs_of(q) / minutes,
        gold_per_min: stat(q, "goldEarned") / minutes,
        damage_per_min: stat(q, "totalDamageDealtToChampions") / minutes,
        vision_per_min: stat(q, "visionScore") / minutes,
        deaths: stat(q, "deaths"),
        kill_part: 100.0 * (stat(q, "kills") + stat(q, "assists")) / team_sum("kills").max(1.0),
        damage_share: 100.0 * stat(q, "totalDamageDealtToChampions")
            / team_sum("totalDamageDealtToChampions").max(1.0),
        control_wards: stat(q, "visionWardsBoughtInGame"),
        turrets: stat(q, "turretKills"),
    }
}

/// Son adversaire direct : le joueur du même rôle dans l'autre équipe (sur la Faille).
fn opponent_of(participants: &[Value], roles: &[Role], i: usize) -> Option<usize> {
    let role = roles[i];
    let team = &participants[i]["teamId"];
    participants
        .iter()
        .zip(roles)
        .position(|(q, r)| role != Role::Other && *r == role && &q["teamId"] != team)
}

/// Écart avec son adversaire direct, en or par minute (un CS compte pour 10 pièces, comme dans le score carry).
fn lane_gap(doc: &Value, p: &Value, o: &Value) -> f64 {
    (stat(p, "goldEarned") - stat(o, "goldEarned") + 10.0 * (cs_of(p) - cs_of(o))) / minutes_of(doc)
}

/// Repères du bilan, pour chaque compte : les derniers joueurs de chaque poste dans ses parties (pas lui), et
/// les parties déjà lues. Fichier REFERENCES_FILE, à côté de l'historique.
#[derive(Default)]
pub struct References {
    dir: PathBuf,
    accounts: HashMap<String, AccountReferences>,
    /// Compte connecté : ses repères servent aux bilans.
    current: Option<String>,
}

#[derive(Serialize, Deserialize, Default)]
struct AccountReferences {
    /// Parties déjà lues, la plus récente à la fin (REFERENCE_GAMES au plus).
    games: Vec<i64>,
    /// Par poste ("top"… "support", "aram") : ses derniers joueurs, le plus récent à la fin
    /// (REFERENCE_PLAYERS au plus).
    positions: HashMap<String, Vec<Sample>>,
}

/// Un joueur d'une de tes parties, pour les repères de son poste : les chiffres de PlayerStats, arrondis
/// (noms courts : le fichier en garde 600 par compte).
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
struct Sample {
    game: i64,
    cs: f64,
    gold: u32,
    damage: u32,
    vision: f64,
    deaths: u32,
    kp: f64,
    share: f64,
    wards: u32,
    turrets: u32,
    /// Écart avec son adversaire direct (voir lane_gap) ; None sans adversaire connu.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lane: Option<f64>,
}

const REFERENCES_FILE: &str = "reperes.json";
/// Joueurs gardés par poste : au-delà, le plus ancien sort.
const REFERENCE_PLAYERS: usize = 100;
/// Parties lues retenues, pour ne pas lire deux fois la même.
const REFERENCE_GAMES: usize = 200;
/// Joueurs qu'il faut au moins à un poste pour en tirer des repères.
const REFERENCE_MIN: usize = 10;

impl References {
    /// Lit le fichier ; illisible ou absent : aucun repère pour l'instant.
    pub fn load(dir: PathBuf) -> Self {
        let accounts = fs::read_to_string(dir.join(REFERENCES_FILE))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        Self { dir, accounts, current: None }
    }

    pub fn set_account(&mut self, puuid: Option<&str>) {
        if self.current.as_deref() != puuid {
            self.current = puuid.map(str::to_string);
        }
    }

    fn current(&self) -> Option<&AccountReferences> {
        self.accounts.get(self.current.as_deref()?)
    }

    /// Partie déjà lue pour ce compte.
    pub fn has(&self, puuid: &str, game_id: i64) -> bool {
        self.accounts.get(puuid).is_some_and(|account| account.games.contains(&game_id))
    }

    /// Ajoute les joueurs d'une partie complète du client (tous sauf toi : ton compte, sinon ton champion) aux
    /// repères de leur poste. false si la partie était déjà lue.
    pub fn add(&mut self, puuid: &str, doc: &Value, champion_id: i64) -> bool {
        let Some(game_id) = doc["gameId"].as_i64() else {
            return false;
        };
        let account = self.accounts.entry(puuid.to_string()).or_default();
        if account.games.contains(&game_id) {
            return false;
        }
        account.games.push(game_id);
        let extra = account.games.len().saturating_sub(REFERENCE_GAMES);
        account.games.drain(..extra);
        for (group, sample) in samples_of(doc, puuid, champion_id) {
            let list = account.positions.entry(group.to_string()).or_default();
            list.push(sample);
            let extra = list.len().saturating_sub(REFERENCE_PLAYERS);
            list.drain(..extra);
        }
        true
    }

    /// Réécrit le fichier : à côté puis remplace, l'ancien reste entier si l'écriture échoue.
    pub fn save(&self) -> Result<(), String> {
        let text = serde_json::to_string(&self.accounts).map_err(|e| e.to_string())?;
        let (file, temp) = (self.dir.join(REFERENCES_FILE), self.dir.join(format!("{REFERENCES_FILE}.tmp")));
        fs::create_dir_all(&self.dir)
            .and_then(|()| fs::write(&temp, text))
            .and_then(|()| fs::rename(&temp, &file))
            .map_err(|e| format!("repères non enregistrés : {e}"))
    }

    /// Joueurs par poste pour ce compte, pour le terminal (« top 31, jungle 28… »).
    pub fn summary(&self, puuid: &str) -> String {
        let Some(account) = self.accounts.get(puuid) else {
            return "aucun joueur".to_string();
        };
        ["top", "jungle", "mid", "adc", "support", "aram"]
            .iter()
            .map(|group| format!("{group} {}", account.positions.get(*group).map_or(0, Vec::len)))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// Les joueurs d'une partie (tous sauf toi) avec leur groupe de repères (voir reference_group). Rien si la
/// partie ne s'y prête pas, ou si on ne sait pas lequel est toi.
fn samples_of(doc: &Value, puuid: &str, champion_id: i64) -> Vec<(&'static str, Sample)> {
    let Some(participants) = doc["participants"].as_array().filter(|_| reviewable(doc)) else {
        return Vec::new();
    };
    let my_id = doc["participantIdentities"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|identity| identity["player"]["puuid"] == puuid)
        .map(|identity| identity["participantId"].clone());
    let me = participants
        .iter()
        .position(|p| my_id.as_ref().is_some_and(|id| p["participantId"] == *id))
        .or_else(|| participants.iter().position(|p| champion_id > 0 && p["championId"] == champion_id));
    let Some(me) = me else {
        return Vec::new();
    };
    let game = doc["gameId"].as_i64().unwrap_or(0);
    let roles = roles(doc, participants);
    let (hundredth, tenth) = (|x: f64| (x * 100.0).round() / 100.0, |x: f64| (x * 10.0).round() / 10.0);
    participants
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != me)
        .filter_map(|(i, q)| {
            let group = reference_group(doc, roles[i])?;
            let s = player_stats(doc, participants, q);
            let lane = opponent_of(participants, &roles, i).map(|o| tenth(lane_gap(doc, q, &participants[o])));
            let sample = Sample {
                game,
                cs: hundredth(s.cs_per_min),
                gold: s.gold_per_min.round() as u32,
                damage: s.damage_per_min.round() as u32,
                vision: hundredth(s.vision_per_min),
                deaths: s.deaths as u32,
                kp: tenth(s.kill_part),
                share: tenth(s.damage_share),
                wards: s.control_wards as u32,
                turrets: s.turrets as u32,
                lane,
            };
            Some((group, sample))
        })
        .collect()
}

/// Moyenne et écart-type de ces valeurs (au moins REFERENCE_MIN).
fn spread(values: impl Iterator<Item = f64>) -> Option<(f64, f64)> {
    let values: Vec<f64> = values.collect();
    let n = values.len();
    if n < REFERENCE_MIN {
        return None;
    }
    let mean = values.iter().sum::<f64>() / n as f64;
    let variance = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1) as f64;
    Some((mean, variance.sqrt()))
}

/// Repères d'un poste à partir de ses joueurs (voir Reference).
fn reference_from(samples: &[&Sample]) -> Option<Reference> {
    let field = |f: fn(&Sample) -> f64| spread(samples.iter().map(|s| f(s)));
    let (cs, gold) = (field(|s| s.cs)?, field(|s| f64::from(s.gold))?);
    let (damage, vision) = (field(|s| f64::from(s.damage))?, field(|s| s.vision)?);
    let (deaths, kp, share) = (field(|s| f64::from(s.deaths))?, field(|s| s.kp)?, field(|s| s.share)?);
    let (wards, turrets) = (field(|s| f64::from(s.wards))?, field(|s| f64::from(s.turrets))?);
    let stats = |pick: fn((f64, f64)) -> f64| PlayerStats {
        cs_per_min: pick(cs),
        gold_per_min: pick(gold),
        damage_per_min: pick(damage),
        vision_per_min: pick(vision),
        deaths: pick(deaths),
        kill_part: pick(kp),
        damage_share: pick(share),
        control_wards: pick(wards),
        turrets: pick(turrets),
    };
    Some(Reference { players: samples.len(), mean: stats(|(mean, _)| mean), sd: stats(|(_, sd)| sd) })
}

/// Bilan de la partie pour le participant `me` (voir Review). Chaque chiffre est comparé aux joueurs du même
/// poste dans tes parties (repères, sans cette partie) : son écart à leur moyenne, compté en écarts-types, est
/// sa note. Points forts : 1 ou plus (mieux que 84 % d'entre eux environ), à travailler : −1 ou moins.
/// - CS par minute (pas pour le support), vision par minute et balises de contrôle : sur la Faille ;
/// - participation aux kills, part des dégâts de son équipe, morts (moins, c'est mieux) ;
/// - avance ou retard sur son adversaire direct (or, et CS à 10 pièces), comparé à l'écart habituel à ce poste ;
/// - tours détruites et premier sang : seulement en point fort (le premier sang vaut 1,3).
fn review_of(
    doc: &Value,
    participants: &[Value],
    roles: &[Role],
    me: usize,
    pool: Option<&AccountReferences>,
) -> Review {
    let p = &participants[me];
    let role = roles[me];
    let team = &p["teamId"];
    let rift = role != Role::Other;
    let opponent = opponent_of(participants, roles, me);
    let mine = player_stats(doc, participants, p);
    let group = reference_group(doc, role);
    let game = doc["gameId"].as_i64().unwrap_or(0);
    let samples: Vec<&Sample> = group
        .zip(pool)
        .and_then(|(group, pool)| pool.positions.get(group))
        .into_iter()
        .flatten()
        .filter(|s| s.game != game)
        .collect();
    let reference = reference_from(&samples);
    let mut points: Vec<(f64, ReviewPoint)> = Vec::new();
    let mut add = |score: f64, key: &str, value: f64, other: f64, note: &str| {
        points.push((score, ReviewPoint { key: key.to_string(), value, other, note: note.to_string() }));
    };
    let z = |value: f64, mean: f64, sd: f64| if sd > 0.0 { (value - mean) / sd } else { 0.0 };
    if let Some(r) = &reference {
        let (m, s) = (&r.mean, &r.sd);
        if rift && role != Role::Support {
            add(z(mine.cs_per_min, m.cs_per_min, s.cs_per_min), "cs", mine.cs_per_min, m.cs_per_min, "");
        }
        if rift {
            let vision = z(mine.vision_per_min, m.vision_per_min, s.vision_per_min);
            add(vision, "vision", mine.vision_per_min, m.vision_per_min, "");
            let wards = z(mine.control_wards, m.control_wards, s.control_wards);
            add(wards, "control_wards", mine.control_wards, m.control_wards, "");
        }
        add(z(mine.kill_part, m.kill_part, s.kill_part), "kp", mine.kill_part, m.kill_part, "");
        let damage = stat(p, "totalDamageDealtToChampions");
        let team_most = participants
            .iter()
            .filter(|q| &q["teamId"] == team)
            .all(|q| stat(q, "totalDamageDealtToChampions") <= damage);
        let note = if team_most { "team_most" } else { "" };
        add(z(mine.damage_share, m.damage_share, s.damage_share), "damage", mine.damage_share, m.damage_share, note);
        let deaths: Vec<f64> = participants.iter().map(|q| stat(q, "deaths")).collect();
        let note = if mine.deaths > 0.0 && deaths.iter().all(|d| *d <= mine.deaths) {
            "most"
        } else if deaths.iter().all(|d| *d >= mine.deaths) {
            "fewest"
        } else {
            ""
        };
        add(-z(mine.deaths, m.deaths, s.deaths), "deaths", mine.deaths, m.deaths, note);
        let turrets = z(mine.turrets, m.turrets, s.turrets).max(0.0);
        add(turrets, "turrets", mine.turrets, m.turrets, "");
    }
    // Couloir : à ton poste, les repères sont tes adversaires directs, dont l'écart est l'inverse du tien. Pas de
    // moyenne donc : ton écart est compté en écart habituel à ce poste (racine de la moyenne des carrés).
    let lanes: Vec<f64> = samples.iter().filter_map(|s| s.lane).collect();
    let usual = (lanes.len() >= REFERENCE_MIN)
        .then(|| (lanes.iter().map(|gap| gap * gap).sum::<f64>() / lanes.len() as f64).sqrt());
    if let (Some(o), Some(usual)) = (opponent.map(|i| &participants[i]), usual.filter(|usual| *usual > 0.0)) {
        let (gold_gap, cs_gap) = (stat(p, "goldEarned") - stat(o, "goldEarned"), cs_of(p) - cs_of(o));
        add(lane_gap(doc, p, o) / usual, "lane", gold_gap, cs_gap, "");
    }
    if p["stats"]["firstBloodKill"].as_bool() == Some(true) {
        add(1.3, "first_blood", 0.0, 0.0, "");
    }
    points.sort_by(|a, b| b.0.total_cmp(&a.0));
    let good = points.iter().filter(|(score, _)| *score >= 1.0).take(3).map(|(_, point)| point.clone()).collect();
    let bad = points.iter().rev().filter(|(score, _)| *score <= -1.0).take(3).map(|(_, point)| point.clone()).collect();
    let totals = |team: &Value| {
        let objectives = doc["teams"].as_array().into_iter().flatten().find(|t| &t["teamId"] == team);
        let n = |key: &str| objectives.and_then(|t| t[key].as_u64()).unwrap_or(0);
        let sum = |key: &str| {
            participants.iter().filter(|q| &q["teamId"] == team).map(|q| stat(q, key)).sum::<f64>() as u64
        };
        TeamTotals {
            kills: sum("kills"),
            gold: sum("goldEarned"),
            damage: sum("totalDamageDealtToChampions"),
            vision: sum("visionScore"),
            towers: n("towerKills"),
            dragons: n("dragonKills"),
            barons: n("baronKills"),
            heralds: n("riftHeraldKills"),
            grubs: n("hordeKills"),
        }
    };
    let them = participants.iter().find(|q| &q["teamId"] != team).map_or(Value::Null, |q| q["teamId"].clone());
    Review {
        position: group.unwrap_or(position_of(role)).to_string(),
        good,
        bad,
        mine,
        opponent: opponent.map(|i| player_stats(doc, participants, &participants[i])),
        opponent_id: opponent.and_then(|i| participants[i]["championId"].as_i64()).unwrap_or(0),
        reference,
        teams: [totals(team), totals(&them)],
        gold_by_minute: Vec::new(),
    }
}

/// Écart d'or à chaque minute (voir `Review::gold_by_minute`) pour le joueur qui a joué `champion_id`, d'après la
/// chronologie de la partie. `game` : la partie dans l'historique du client, pour savoir qui est dans quelle équipe.
pub fn gold_by_minute(timeline: &Value, game: &Value, champion_id: i64) -> Vec<(u32, i64)> {
    let Some(participants) = game["participants"].as_array() else {
        return Vec::new();
    };
    let Some(my_team) = participants.iter().find(|p| p["championId"] == champion_id).map(|p| &p["teamId"]) else {
        return Vec::new();
    };
    // Numéro dans la partie → de son équipe ou non.
    let ours: HashMap<i64, bool> = participants
        .iter()
        .filter_map(|p| Some((p["participantId"].as_i64()?, &p["teamId"] == my_team)))
        .collect();
    let frames = timeline["frames"].as_array().into_iter().flatten();
    frames
        .filter_map(|frame| {
            let time = frame["timestamp"].as_u64().filter(|ms| *ms >= 1000)? / 1000;
            // Or gagné depuis le début de la partie (dépensé compris), son équipe moins celle d'en face.
            let gap = frame["participantFrames"]
                .as_object()?
                .values()
                .filter_map(|p| {
                    let total = p["totalGold"].as_i64()?;
                    p["participantId"].as_i64().and_then(|id| ours.get(&id)).map(|mine| if *mine { total } else { -total })
                })
                .sum();
            Some((time as u32, gap))
        })
        .collect()
}

/// Bilan de la partie pour le joueur de ce champion, avec les repères du compte connecté ; None pour une
/// partie trop courte ou sans deux équipes de 5.
pub fn review_for(doc: &Value, champion_id: i64, references: &References) -> Option<Review> {
    let participants = doc["participants"].as_array().filter(|_| reviewable(doc))?;
    let me = participants.iter().position(|p| p["championId"] == champion_id)?;
    Some(review_of(doc, participants, &roles(doc, participants), me, references.current()))
}

/// Les deux équipes d'une partie complète du client ; « toi » = le joueur de ton champion. Son bilan utilise
/// les repères du compte connecté.
pub fn match_from(doc: &Value, champion_id: i64, references: &References) -> Option<MatchDetails> {
    let participants = doc["participants"].as_array()?;
    let identities = doc["participantIdentities"].as_array();
    let my_team = &participants.iter().find(|p| p["championId"] == champion_id)?["teamId"];
    // Score « carry » et place de chaque participant (par son numéro dans la partie).
    let roles = roles(doc, participants);
    // Rôles trouvés, à côté du couloir annoncé par le client (pour vérifier sur une vraie partie).
    let name_of = |p: &Value| {
        identities
            .into_iter()
            .flatten()
            .find(|identity| identity["participantId"] == p["participantId"])
            .and_then(|identity| identity["player"]["gameName"].as_str())
            .unwrap_or("?")
    };
    let found: Vec<String> = participants
        .iter()
        .zip(&roles)
        .map(|(p, role)| {
            let lane = |key: &str| p["timeline"][key].as_str().unwrap_or("-").to_string();
            format!("{} {:?} (client {}/{})", name_of(p), role, lane("lane"), lane("role"))
        })
        .collect();
    eprintln!("[détail] partie {} : {}", doc["gameId"], found.join(", "));
    let scores = carry_scores(doc, participants, &roles);
    let mut order: Vec<usize> = (0..participants.len()).collect();
    order.sort_by(|a, b| scores[*b].total_cmp(&scores[*a]));
    let carry = |p: &Value| -> (f64, u32) {
        let i = participants.iter().position(|q| q["participantId"] == p["participantId"]).unwrap_or(0);
        let place = order.iter().position(|j| *j == i).unwrap_or(0) as u32 + 1;
        (scores.get(i).copied().unwrap_or(0.0).round(), place)
    };
    let player = |p: &Value| {
        let who = identities
            .into_iter()
            .flatten()
            .find(|identity| identity["participantId"] == p["participantId"])
            .map(|identity| &identity["player"]);
        let text = |key: &str| who.and_then(|w| w[key].as_str()).unwrap_or_default().to_string();
        let s = &p["stats"];
        let n = |key: &str| s[key].as_u64().unwrap_or(0);
        let id = |value: &Value| value.as_i64().unwrap_or(0);
        let name = text("gameName");
        let (score, place) = carry(p);
        MatchPlayer {
            puuid: text("puuid"),
            name: if name.is_empty() { text("summonerName") } else { name },
            tag: text("tagLine"),
            me: p["championId"] == champion_id,
            champion_id: id(&p["championId"]),
            level: n("champLevel"),
            spells: vec![id(&p["spell1Id"]), id(&p["spell2Id"])],
            keystone: id(&s["perk0"]),
            sub_style: id(&s["perkSubStyle"]),
            kills: n("kills"),
            deaths: n("deaths"),
            assists: n("assists"),
            damage: n("totalDamageDealtToChampions"),
            gold: n("goldEarned"),
            cs: n("totalMinionsKilled") + n("neutralMinionsKilled"),
            wards: n("wardsPlaced"),
            // item0 à item6 (et item7 si le client en donne un de plus).
            items: (0..8).map_while(|i| s.get(format!("item{i}")).map(id)).collect(),
            rank: None,
            score,
            place,
        }
    };
    let team = |ours: bool| {
        let players: Vec<&Value> = participants.iter().filter(|p| (&p["teamId"] == my_team) == ours).collect();
        MatchTeam {
            win: players.first().is_some_and(|p| p["stats"]["win"] == true),
            players: players.into_iter().map(player).collect(),
        }
    };
    let me = participants.iter().position(|p| p["championId"] == champion_id);
    let pool = references.current();
    let review = me.filter(|_| reviewable(doc)).map(|me| review_of(doc, participants, &roles, me, pool));
    Some(MatchDetails { game_id: doc["gameId"].as_i64()?, teams: [team(true), team(false)], review, early: false })
}

/// Stats de l'écran de fin du client (/lol-end-of-game/v1/eog-stats-block), là dès la fin de la partie, mises au
/// format de l'historique (voir `match_from`), qui n'a la partie que quelques minutes plus tard. Chaque joueur y a
/// ses compteurs en capitales (CHAMPIONS_KILLED…) ; il n'y a ni les objectifs des équipes ni le premier sang.
/// `queue_id` : la file, que l'écran de fin ne donne pas en chiffre.
pub fn doc_from_end_of_game(block: &Value, queue_id: i64) -> Option<Value> {
    let mut participants = Vec::new();
    let mut identities = Vec::new();
    for team in block["teams"].as_array()? {
        let team_id = team["teamId"].as_i64()?;
        for p in team["players"].as_array()? {
            let s = &p["stats"];
            let n = |key: &str| s[key].as_u64().unwrap_or(0);
            let id = participants.len() + 1;
            let mut stats = json!({
                "win": team["isWinningTeam"].as_bool().unwrap_or(n("WIN") > 0),
                "kills": n("CHAMPIONS_KILLED"),
                "deaths": n("NUM_DEATHS"),
                "assists": n("ASSISTS"),
                "totalMinionsKilled": n("MINIONS_KILLED"),
                "neutralMinionsKilled": n("NEUTRAL_MINIONS_KILLED"),
                "goldEarned": n("GOLD_EARNED"),
                "totalDamageDealtToChampions": n("TOTAL_DAMAGE_DEALT_TO_CHAMPIONS"),
                "visionScore": n("VISION_SCORE"),
                "wardsPlaced": n("WARD_PLACED"),
                "wardsKilled": n("WARD_KILLED"),
                "visionWardsBoughtInGame": n("VISION_WARDS_BOUGHT_IN_GAME"),
                "turretKills": n("TURRETS_KILLED"),
                "damageDealtToObjectives": n("TOTAL_DAMAGE_DEALT_TO_OBJECTIVES"),
                "champLevel": n("LEVEL"),
                "perk0": n("PERK0"),
                "perkSubStyle": n("PERK_SUB_STYLE"),
            });
            for (k, item) in p["items"].as_array().into_iter().flatten().take(7).enumerate() {
                stats[format!("item{k}")] = item.clone();
            }
            let position = ["detectedTeamPosition", "selectedPosition"]
                .iter()
                .find_map(|key| p[*key].as_str().filter(|position| !position.is_empty()))
                .unwrap_or_default();
            let lane = match position {
                "UTILITY" => "BOTTOM",
                other => other,
            };
            participants.push(json!({
                "participantId": id,
                "teamId": team_id,
                "championId": p["championId"],
                "spell1Id": p["spell1Id"],
                "spell2Id": p["spell2Id"],
                "stats": stats,
                "timeline": { "lane": lane },
            }));
            let text = |keys: &[&str]| keys.iter().find_map(|key| p[*key].as_str().filter(|text| !text.is_empty())).unwrap_or_default();
            identities.push(json!({
                "participantId": id,
                "player": {
                    "puuid": p["puuid"],
                    "summonerId": p["summonerId"],
                    "gameName": text(&["riotIdGameName", "gameName", "summonerName"]),
                    "tagLine": text(&["riotIdTagLine", "tagLine"]),
                },
            }));
        }
    }
    if participants.is_empty() {
        return None;
    }
    let length = block["gameLength"].as_i64().unwrap_or(0);
    let map = match block["gameMode"].as_str().unwrap_or_default() {
        "CLASSIC" | "URF" | "ARURF" => 11,
        "ARAM" => 12,
        _ => 0,
    };
    // Début de la partie, à peu près : maintenant moins sa durée.
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
    Some(json!({
        "gameId": block["gameId"],
        "gameCreation": now - length * 1000,
        "gameDuration": length,
        "queueId": queue_id,
        "mapId": map,
        "participants": participants,
        "participantIdentities": identities,
    }))
}

/// Compte qui jouait ce champion dans cette partie (document complet du client, les 10 joueurs).
pub fn owner_of(doc: &Value, champion_id: i64) -> Option<String> {
    let participant = doc["participants"].as_array()?.iter().find(|p| p["championId"] == champion_id)?;
    let identity = doc["participantIdentities"]
        .as_array()?
        .iter()
        .find(|identity| identity["participantId"] == participant["participantId"])?;
    identity["player"]["puuid"].as_str().filter(|puuid| !puuid.is_empty()).map(str::to_string)
}

/// Ta ligne dans une partie de l'historique du client (/lol-match-history/v1/games/{id},
/// à l'ancien format « match-v4 »). `None` tant que la partie n'y est pas complète.
pub fn record_from(doc: &Value, puuid: Option<&str>, summoner_id: Option<u64>, champion_id: i64) -> Option<GameRecord> {
    let participants = doc["participants"].as_array()?;
    // Toi : d'après ton identité si le client la donne, sinon d'après ton champion.
    let my_id = doc["participantIdentities"].as_array().into_iter().flatten().find_map(|identity| {
        let player = &identity["player"];
        let same_puuid = puuid.is_some_and(|me| player["puuid"] == me);
        let same_summoner = summoner_id.is_some_and(|me| player["summonerId"] == me);
        (same_puuid || same_summoner).then(|| identity["participantId"].clone())
    });
    // (Dans la liste de tes dernières parties, le client ne met que toi.)
    let me = participants
        .iter()
        .find(|p| my_id.as_ref().is_some_and(|id| p["participantId"] == *id))
        .or_else(|| participants.iter().find(|p| champion_id > 0 && p["championId"] == champion_id))
        .or_else(|| participants.first().filter(|_| participants.len() == 1))?;
    let s = &me["stats"];
    let n = |key: &str| s[key].as_u64().unwrap_or(0);
    // Liste de tes dernières parties (le client n'y met que toi) : ton poste, deviné comme pour les 10 joueurs.
    let lane = if participants.len() == 1 { position_of(roles(doc, participants)[0]) } else { "" };
    Some(GameRecord {
        game_id: doc["gameId"].as_i64()?,
        puuid: puuid.unwrap_or_default().to_string(),
        date: doc["gameCreation"].as_i64().unwrap_or(0),
        queue_id: doc["queueId"].as_i64().unwrap_or(0),
        map_id: doc["mapId"].as_i64().unwrap_or(0),
        champion_id: me["championId"].as_i64().unwrap_or(champion_id),
        win: s["win"].as_bool()?,
        duration: doc["gameDuration"].as_u64().unwrap_or(0),
        kills: s["kills"].as_u64()?,
        deaths: n("deaths"),
        assists: n("assists"),
        cs: n("totalMinionsKilled") + n("neutralMinionsKilled"),
        gold: n("goldEarned"),
        damage: n("totalDamageDealtToChampions"),
        vision: n("visionScore"),
        lane: lane.to_string(),
        ..Default::default()
    })
}
