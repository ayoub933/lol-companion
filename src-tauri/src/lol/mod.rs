//! Connexion au client LoL (API locale « LCU ») et à la partie en cours
//! (Live Client Data API). Tout se passe en local sur 127.0.0.1 :
//! aucune clé API Riot n'est nécessaire.
//!
//! Ce fichier garde l'état envoyé à l'interface (`Snapshot`) et la boucle qui interroge le client
//! (`Tracker::poll`, qui appelle les autres fichiers selon la phase). Le reste est rangé par fonction :
//! - `client.rs` : lockfile et requêtes à l'API locale ;
//! - `assets.rs` : icônes, illustrations, objets et détail d'une partie, gardés en mémoire ;
//! - `champions.rs` : champions, sorts, postes et classements partagés par les autres fichiers ;
//! - `select.rs` : sélection des champions (runes, sorts, objets, équipes) ;
//! - `advice.rs` : aide au choix (contres, meilleurs choix, bans) ;
//! - `game.rs` : partie en cours (joueurs, saisons, groupes) ;
//! - `build.rs` : build en partie et panneau des objets ;
//! - `profile.rs` : profil, historique, enregistrement des parties et repères du bilan.

use crate::{history, opgg, settings::Settings};
use reqwest::Method;
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

mod advice;
mod assets;
mod build;
mod champions;
mod client;
mod game;
mod profile;
mod select;

use self::{advice::*, assets::*, build::*, champions::*, game::*, profile::*, select::*};

// Ce que le reste de l'app utilise.
pub(crate) use self::champions::champion_by_name;
pub use self::{
    assets::{Assets, Friend},
    champions::Form,
    profile::{rank_in, searched_extras, summarize, Profile, Rank},
    select::RunePage,
};

/// Ce que l'interface affiche. Envoyé au front à chaque changement.
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub client_found: bool,
    pub riot_id: Option<String>,
    pub summoner_level: Option<u64>,
    /// Phase du client : "Lobby", "ChampSelect", "InProgress"...
    pub phase: Option<String>,
    /// Ton rang et tes dernières parties, d'après le client.
    pub profile: Option<Profile>,
    /// Présent seulement pendant la sélection des champions.
    pub runes: Option<RuneImport>,
    /// Présent seulement pendant une partie.
    pub game: Option<Game>,
    /// Historique de l'app : dernière partie et stats (absent tant qu'aucune partie n'est enregistrée).
    pub history: Option<history::Overview>,
    /// true pendant la récupération des stats de la partie qui vient de finir.
    pub recording: bool,
    /// Partie qui vient de finir, pour la page de fin de partie : d'après l'écran de fin du client, puis telle que
    /// l'app l'a enregistrée ; jusqu'à la prochaine sélection.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_game: Option<history::GameRecord>,
    /// Nouvelle version de l'app à installer (ajoutée par lib.rs).
    pub update: Option<String>,
}

/// Lit l'état du client et de la partie, en gardant ce qui ne change pas souvent.
pub struct Tracker {
    http: reqwest::Client,
    assets: Assets,
    opgg: opgg::Client,
    /// Réglages du moment (relus à chaque tour).
    settings: Settings,
    history: history::History,
    puuid: Option<String>,
    summoner_id: Option<u64>,
    profile: Option<Profile>,
    /// Tes 20 dernières parties à la dernière lecture (de quoi compléter une liste raccourcie par le client).
    recent_records: Vec<history::GameRecord>,
    /// Profil à relire (connexion au client, partie enregistrée).
    profile_due: bool,
    /// Historique du client incomplet ou illisible à la dernière lecture : quand relire le profil, et combien de
    /// fois encore (voir PROFILE_RETRY).
    profile_retry: Option<(Instant, u8)>,
    /// Contres et partenaires d'OP.GG par (champion, poste, mode).
    help_cache: HashMap<(i64, String, String), opgg::Help>,
    /// Liste complète des contres d'un champion à un poste : (champion, poste) -> contres.
    counters_cache: HashMap<(i64, String), Vec<opgg::Pick>>,
    /// Sorts mis par l'app pendant cette sélection : s'ils ont changé depuis, c'est toi qui les as changés.
    spells_set: Option<[i64; 2]>,
    /// Tes sorts tels que tu les as mis, relus à chaque tour tant que l'app n'y a pas touché :
    /// de quoi savoir où est ton Saut éclair si le client les donne mal au moment de l'import.
    seen_spells: Option<[i64; 2]>,
    /// Page de runes écrite par l'app pendant cette sélection : (numéro, runes). Si tu as changé de page
    /// ou de runes depuis, c'est ton choix : on n'y touche plus.
    page_set: Option<(i64, Vec<i64>)>,
    /// Compte pour lequel les anciennes parties sans compte ont déjà été rangées.
    owners_checked: Option<String>,
    /// Parties sans compte déjà essayées en vain depuis le démarrage du client.
    owners_skip: usize,
    /// Parties de ta liste que le client n'a pas données pour les repères : nombre d'échecs (3 au plus, compteur
    /// remis à zéro à son prochain démarrage).
    references_failed: HashMap<i64, u8>,
    /// Ton champion, ton poste et ton adversaire à la fin de la sélection, pour l'historique.
    last_pick: Option<(i64, String, Option<i64>, Option<Form>)>,
    game: Option<CurrentGame>,
    finished: Option<Finished>,
    /// Partie qui vient de finir, pour la page de fin de partie (Snapshot::end_game).
    end_game: Option<history::GameRecord>,
    /// Contenu du lockfile utilisé : s'il change, le client a redémarré.
    lockfile: String,
    /// (adresse, mot de passe) de l'API du client, tirés du lockfile.
    lcu: Option<(String, String)>,
    last_phase: Option<String>,
    riot_id: Option<String>,
    summoner_level: Option<u64>,
    /// Import fait pendant cette sélection : (champion, poste, mode, adversaire) et son résultat.
    rune_import: Option<(ImportKey, RuneImport)>,
    /// Page de runes choisie d'un clic dans la sélection (ses runes), sinon la première proposée.
    picked_page: Option<Vec<i64>>,
    /// Dernière page choisie qu'on a essayé de mettre : pas de nouvel essai à chaque tour si le client la refuse.
    page_tried: Option<Vec<i64>>,
    /// Aperçu du champion cliqué mais pas verrouillé (rien d'importé), même forme que `rune_import`.
    rune_preview: Option<(ImportKey, RuneImport)>,
    /// Réponses OP.GG déjà récupérées, pour ne pas redemander à chaque partie.
    cache: HashMap<(i64, String, String), opgg::Analysis>,
    /// Réponses d'OP.GG pour les duels (lues selon la forme de Kayn si besoin).
    matchups: HashMap<(i64, i64, String), Value>,
    /// Part des parties d'un champion à chaque poste (au sens d'OP.GG), selon OP.GG ; vide si OP.GG n'a pas répondu.
    roles: HashMap<i64, Vec<(String, f64)>>,
    /// Noms des champions, lus une fois dans le client.
    champs: HashMap<i64, opgg::Champ>,
    /// Numéro de chaque champion d'après son nom interne en minuscules (« monkeyking » → 62).
    champion_ids: HashMap<String, i64>,
    /// Tous les champions du client : (numéro, nom interne, nom affiché), lus avec `champion_ids`.
    champion_list: Vec<(i64, String, String)>,
    /// Classement d'OP.GG de chaque poste, et quand le relire (None : à lire dès que possible).
    meta: Option<HashMap<String, Vec<opgg::MetaChamp>>>,
    meta_due: Option<Instant>,
    /// Noms des sorts d'invocateur, lus une fois dans le client.
    spell_names: HashMap<i64, String>,
    /// Dernière ligne écrite dans le terminal par sujet, pour ne pas la répéter.
    last_log: HashMap<&'static str, String>,
}

/// Ce qui déclenche un nouvel import : (champion, poste, mode, adversaire direct).
/// (champion, poste, mode, adversaire, forme de Kayn).
type ImportKey = (i64, String, String, Option<i64>, Option<Form>);

impl Tracker {
    /// `data_dir` : dossier de l'historique.
    pub fn new(assets: Assets, data_dir: PathBuf) -> Self {
        *assets.references.lock().unwrap() = history::References::load(data_dir.clone());
        Self {
            http: assets.http.clone(),
            assets,
            opgg: opgg::Client::new(),
            settings: Settings::default(),
            history: history::History::load(data_dir),
            puuid: None,
            summoner_id: None,
            profile: None,
            recent_records: Vec::new(),
            profile_due: true,
            profile_retry: None,
            help_cache: HashMap::new(),
            counters_cache: HashMap::new(),
            spells_set: None,
            seen_spells: None,
            page_set: None,
            owners_checked: None,
            owners_skip: 0,
            references_failed: HashMap::new(),
            last_pick: None,
            game: None,
            finished: None,
            end_game: None,
            lockfile: String::new(),
            lcu: None,
            last_phase: None,
            riot_id: None,
            summoner_level: None,
            rune_import: None,
            picked_page: None,
            page_tried: None,
            rune_preview: None,
            cache: HashMap::new(),
            matchups: HashMap::new(),
            roles: HashMap::new(),
            champs: HashMap::new(),
            champion_ids: HashMap::new(),
            champion_list: Vec::new(),
            meta: None,
            meta_due: None,
            spell_names: HashMap::new(),
            last_log: HashMap::new(),
        }
    }

    /// Délai avant la lecture suivante : rapide en sélection et en partie, lent quand rien ne tourne.
    pub fn next_delay(snap: &Snapshot) -> Duration {
        if snap.game.is_some() || snap.runes.is_some() {
            Duration::from_secs(1)
        } else if snap.client_found {
            Duration::from_secs(2)
        } else {
            Duration::from_secs(3)
        }
    }

    /// `manual` = adversaire direct choisi d'un clic dans l'interface ; `form` : forme de Kayn choisie d'un clic.
    pub async fn poll(&mut self, manual: Option<i64>, form: Option<Form>, page: Option<Vec<i64>>, settings: &Settings) -> Snapshot {
        self.settings = settings.clone();
        if page.is_none() {
            self.page_tried = None;
        }
        self.picked_page = page;
        self.refresh_lockfile();
        let Some((base, password)) = self.lcu.clone() else {
            return self.offline();
        };
        let phase = match self.get(&format!("{base}/lol-gameflow/v1/gameflow-phase"), Some(&password)).await {
            Some(Value::String(phase)) => phase,
            _ => return self.offline(),
        };

        let phase_changed = self.last_phase.as_deref() != Some(phase.as_str());
        if phase_changed {
            eprintln!("[client] phase : {phase}");
        }
        // Compte : relu quand la phase change (ex. niveau gagné en fin de partie).
        let me = if self.riot_id.is_none() || phase_changed {
            self.get(&format!("{base}/lol-summoner/v1/current-summoner"), Some(&password)).await
        } else {
            None
        };
        if let Some(me) = me {
            let name = me["gameName"].as_str().unwrap_or_default();
            let tag = me["tagLine"].as_str().unwrap_or_default();
            if !name.is_empty() {
                self.riot_id = Some(format!("{name}#{tag}"));
                self.summoner_level = me["summonerLevel"].as_u64();
                self.puuid = me["puuid"].as_str().map(str::to_string);
                self.summoner_id = me["summonerId"].as_u64();
                self.assets.references.lock().unwrap().set_account(self.puuid.as_deref());
            }
        }
        // Rang et dernières parties : relus à la connexion, au retour à l'accueil ou au salon,
        // et quand une partie vient d'être enregistrée. En cas d'échec, on garde l'ancien profil. Historique du
        // client incomplet (moins de 20 parties) ou illisible : relu un peu plus tard (voir PROFILE_RETRY).
        let retry = self.profile_retry.filter(|(at, _)| Instant::now() >= *at);
        let asked = self.profile_due || (phase_changed && matches!(phase.as_str(), "None" | "Lobby"));
        if asked || retry.is_some() {
            self.profile_due = false;
            // Relectures encore possibles après celle-ci : toutes de nouveau pour une lecture demandée.
            let left = if asked { PROFILE_RETRIES } else { retry.map_or(0, |(_, left)| left) };
            let read = self.read_profile(&base, &password).await;
            let complete = read.as_ref().is_some_and(|(_, given)| *given >= RECENT_GAMES);
            if let Some((profile, _)) = read {
                self.profile = Some(profile);
            }
            self.profile_retry = (!complete && left > 0).then(|| (Instant::now() + PROFILE_RETRY, left - 1));
        }
        // Parties enregistrées avant le rangement par compte : une fois par compte connecté, petit à petit
        // et seulement à l'accueil ou au salon (le client va chercher chaque partie chez Riot).
        if self.puuid.is_some()
            && self.owners_checked != self.puuid
            && matches!(phase.as_str(), "None" | "Lobby")
            && self.assign_owners(&base, &password).await
        {
            self.owners_checked.clone_from(&self.puuid);
        }
        // Repères du bilan : les joueurs de tes dernières parties, lues 5 par 5, aux mêmes moments.
        if self.puuid.is_some() && matches!(phase.as_str(), "None" | "Lobby") {
            self.fill_references(&base, &password).await;
        }
        // Classement d'OP.GG pour tes champions du moment, hors sélection et partie (en sélection, il sert aux bans).
        let lobby = !matches!(phase.as_str(), "ChampSelect" | "GameStart" | "InProgress" | "Reconnect");
        if lobby && self.profile.is_some() {
            self.lane_meta(&base, &password).await;
        }
        if phase_changed && phase == "ChampSelect" {
            self.last_pick = None;
        }
        self.last_phase = Some(phase.clone());

        let runes = if phase == "ChampSelect" {
            let mut runes = self.champ_select_runes(&base, &password, manual, form).await;
            // Seulement à l'affichage : un changement du réglage se voit tout de suite.
            if settings.english_names {
                self.assets.in_english(&mut runes);
            }
            Some(runes)
        } else {
            self.rune_import = None;
            self.rune_preview = None;
            self.spells_set = None;
            self.seen_spells = None;
            self.page_set = None;
            None
        };

        let in_game = matches!(phase.as_str(), "GameStart" | "InProgress" | "Reconnect");
        let game = if in_game { Some(self.live_game(&base, &password).await) } else { None };
        // Fin de partie : on va chercher ses stats exactes dans l'historique du client.
        if let Some(game) = self.game.take_if(|_| !in_game) {
            let now = Instant::now();
            self.finished = Some(Finished { game, next_try: now, give_up: now + RECORD_TIMEOUT, lp_until: None, end_read: false });
        }
        self.record_finished(&base, &password).await;
        if matches!(phase.as_str(), "PreEndOfGame" | "EndOfGame") {
            self.read_end_of_game(&base, &password).await;
        }
        // Une nouvelle sélection (ou partie) referme la page de fin de la précédente.
        if in_game || phase == "ChampSelect" {
            self.end_game = None;
        }

        Snapshot {
            client_found: true,
            riot_id: self.riot_id.clone(),
            summoner_level: self.summoner_level,
            phase: Some(phase),
            profile: self.profile.clone().map(|mut profile| {
                self.rate_champions(&mut profile);
                profile
            }),
            runes,
            game,
            history: self.history.overview(self.puuid.as_deref()),
            recording: self.finished.is_some(),
            end_game: self.end_game.clone(),
            update: None,
        }
    }

    /// Client fermé (ou en train de démarrer) : l'historique de l'app reste consultable
    /// (celui du compte de la dernière partie, tant que le compte n'est pas connu).
    fn offline(&mut self) -> Snapshot {
        Snapshot { history: self.history.overview(self.puuid.as_deref()), ..Default::default() }
    }

    /// Affiche une ligne dans le terminal (lancement par `cargo run`), sans répéter la même.
    fn log(&mut self, topic: &'static str, line: String) {
        if self.last_log.get(topic) != Some(&line) {
            eprintln!("{line}");
            self.last_log.insert(topic, line);
        }
    }
}
