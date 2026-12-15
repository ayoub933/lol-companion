//! Fichiers et données du client gardés en mémoire (icônes, illustrations, objets, textes en anglais),
//! détail d'une partie (les 10 joueurs, le bilan) et liste d'amis.

use super::*;

/// Illustrations de skins gardées en mémoire (les plus récentes).
const SPLASH_CACHE: usize = 6;

/// Illustrations d'écran de chargement gardées en mémoire : celles des 10 joueurs de la partie.
const LOAD_SCREEN_CACHE: usize = 10;

/// Carrés de skins gardés en mémoire (les plus récents) : ceux de la partie en cours d'un joueur affiché.
const TILE_CACHE: usize = 10;

/// Objets à Blessures graves connus (si leur description ne le dit pas dans la langue du client) : Appel du
/// bourreau, Rappel mortel, Glaive chimiotech, Orbe d'oubli, Morellonomicon, Gilet épineux, Cotte épineuse.
const GRIEVOUS: [i64; 7] = [3123, 3033, 6609, 3916, 3165, 3076, 3075];

/// Fichiers du client en anglais (objets, runes, sorts), repris par CommunityDragon : réglage « noms en anglais ».
const ENGLISH_DATA: &str = "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/v1";

/// Noms anglais pas encore lus (CommunityDragon injoignable) : nouvel essai au plus une fois par minute.
const ENGLISH_RETRY: Duration = Duration::from_secs(60);

/// Accès au client partagé avec l'interface, pour afficher les icônes des champions et des objets.
#[derive(Clone)]
pub struct Assets {
    pub(super) http: reqwest::Client,
    /// (adresse, mot de passe) de l'API du client ; None si le client est fermé.
    pub(super) auth: Arc<Mutex<Option<(String, String)>>>,
    icons: Arc<Mutex<HashMap<u32, Vec<u8>>>>,
    /// Objets du jeu d'après le client, lus une fois.
    pub(super) items: Arc<Mutex<HashMap<i64, ItemData>>>,
    item_icons: Arc<Mutex<HashMap<i64, Vec<u8>>>>,
    /// Dernières illustrations de skins lues, la plus récente à la fin (de même pour les écrans de chargement et les
    /// carrés).
    splashes: Arc<Mutex<Vec<Splash>>>,
    load_screens: Arc<Mutex<Vec<Splash>>>,
    tiles: Arc<Mutex<Vec<Splash>>>,
    /// Chemin de l'icône de chaque rune et de chaque voie de runes, lus une fois dans le client.
    perk_paths: Arc<Mutex<HashMap<i64, String>>>,
    /// Chemin de l'icône de chaque sort d'invocateur, lus une fois dans le client.
    spell_paths: Arc<Mutex<HashMap<i64, String>>>,
    /// Parties déjà ouvertes en détail : (partie, ton champion) → les deux équipes.
    pub(super) matches: Arc<Mutex<HashMap<(i64, i64), history::MatchDetails>>>,
    /// Repères du bilan (joueurs de tes parties), chargés et complétés par le Tracker.
    pub(super) references: Arc<Mutex<history::References>>,
    /// Partie qui vient de finir, d'après l'écran de fin du client (au format de l'historique), en attendant que
    /// l'historique l'ait (voir Tracker::read_end_of_game).
    pub(super) end_of_game: Arc<Mutex<Option<Value>>>,
    /// Nom de chaque champion d'après le client, lus une fois (salon d'un joueur cherché).
    champion_names: Arc<Mutex<HashMap<i64, String>>>,
    /// Chemins des icônes des compétences de chaque champion déjà demandé (build de la sélection).
    abilities: Arc<Mutex<HashMap<i64, Abilities>>>,
    /// Icônes des runes et emblèmes des rangs déjà lus, par chemin.
    images: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    /// Requêtes en cours vers le client : 6 au plus (voir client_file).
    gate: Arc<tokio::sync::Semaphore>,
    /// Listes lues une fois (objets, runes, sorts) : une seule lecture à la fois. Sans ça, chaque icône
    /// demandée pendant la lecture relirait toute la liste.
    pub(super) loading: Arc<tokio::sync::Mutex<()>>,
    /// Pour Internet (CommunityDragon), avec la vérification normale des certificats.
    web: reqwest::Client,
    /// Noms anglais des objets, runes et sorts (réglage « noms en anglais »), lus une fois sur CommunityDragon.
    english: Arc<Mutex<English>>,
}

/// Compétences d'un champion : (touche en minuscule, chemin de son icône dans le client).
type Abilities = Vec<(String, String)>;

/// Noms anglais par numéro, et quand ils ont été demandés.
#[derive(Default)]
struct English {
    pub(super) items: HashMap<i64, String>,
    /// Runes et voies de runes.
    pub(super) perks: HashMap<i64, String>,
    pub(super) spells: HashMap<i64, String>,
    pub(super) asked: Option<Instant>,
}

/// Un ami de ta liste dans le client, pour la barre de recherche.
#[derive(Serialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Friend {
    /// « Pseudo#TAG ».
    pub riot_id: String,
    pub puuid: String,
    /// Icône de profil.
    pub icon: i64,
    /// Voir `FRIEND_ORDER`.
    pub status: String,
    /// Son champion en partie ou en sélection (0 sinon).
    pub champion_id: i64,
    pub champion: String,
    /// File de la partie (numéro du client, voir QUEUES dans src/js/common.js) ; -1 si inconnue.
    pub queue_id: i64,
    /// Mode de jeu (« CLASSIC », « ARAM », « TFT »…).
    pub mode: String,
    /// Début de sa partie (ms), 0 si inconnu.
    pub since: i64,
    /// Dernière connexion (ms), 0 si inconnue.
    pub last_seen: i64,
    /// Autre jeu Riot où il joue (« Valorant »).
    pub product: String,
}

/// Ordre des amis : en partie, en sélection, en file, sur un autre jeu Riot, dans un salon, en ligne, absent,
/// sur mobile, hors ligne.
const FRIEND_ORDER: [&str; 9] = ["game", "select", "queue", "other", "lobby", "online", "away", "mobile", "offline"];

/// Nombre du client, écrit en nombre ou en texte (« 157 ») ; 0 sinon.
fn text_number(value: &Value) -> i64 {
    value.as_i64().or_else(|| value.as_str().and_then(|s| s.parse().ok())).unwrap_or(0)
}

/// Rangs dont le client a un emblème (images/ranked-emblem/emblem-<rang>.png).
const TIERS: [&str; 10] =
    ["iron", "bronze", "silver", "gold", "platinum", "emerald", "diamond", "master", "grandmaster", "challenger"];

/// Illustration d'un skin : (numéro du skin, image).
type Splash = (i64, Vec<u8>);

#[derive(Clone)]
pub(super) struct ItemData {
    /// Nom dans la langue du client.
    pub(super) name: String,
    /// Chemin de l'icône dans le client.
    icon: String,
    /// Composants (pour savoir ce qu'il reste à payer quand tu en as déjà).
    pub(super) from: Vec<i64>,
    /// Prix total dans la boutique (0 pour les balises, données gratuitement).
    pub(super) price: u64,
    /// Catégories de la boutique : "Boots", "Armor", "SpellBlock", "ArmorPenetration", "MagicPenetration"…
    tags: Vec<String>,
    /// Applique Blessures graves (réduit les soins des ennemis).
    pub(super) grievous: bool,
}

impl Assets {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            // Le client et la partie utilisent un certificat auto-signé sur 127.0.0.1.
            // On l'accepte : ce client HTTP ne contacte QUE 127.0.0.1.
            .tls_danger_accept_invalid_certs(true)
            .no_proxy()
            .connect_timeout(Duration::from_millis(800))
            .timeout(Duration::from_secs(2))
            .build()
            .expect("impossible de créer le client HTTP");
        let web = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(3))
            .timeout(Duration::from_secs(6))
            .build()
            .expect("impossible de créer le client HTTP");
        Self {
            http,
            auth: Arc::default(),
            icons: Arc::default(),
            items: Arc::default(),
            item_icons: Arc::default(),
            splashes: Arc::default(),
            load_screens: Arc::default(),
            tiles: Arc::default(),
            perk_paths: Arc::default(),
            spell_paths: Arc::default(),
            matches: Arc::default(),
            references: Arc::default(),
            end_of_game: Arc::default(),
            champion_names: Arc::default(),
            abilities: Arc::default(),
            images: Arc::default(),
            gate: Arc::new(tokio::sync::Semaphore::new(6)),
            loading: Arc::default(),
            web,
            english: Arc::default(),
        }
    }

    /// Réglage « noms en anglais » : runes, objets et sorts de la sélection renommés d'après leurs numéros. Les noms
    /// sont demandés à CommunityDragon la première fois, sans attendre : d'ici là (ou s'il ne répond pas), ceux du
    /// client et d'OP.GG restent.
    pub fn in_english(&self, runes: &mut RuneImport) {
        self.fetch_english();
        let english = self.english.lock().unwrap();
        let rename = |names: &HashMap<i64, String>, id: i64, name: &mut String| {
            if let Some(found) = names.get(&id) {
                name.clone_from(found);
            }
        };
        rename(&english.perks, runes.keystone_id, &mut runes.keystone);
        rename(&english.perks, runes.primary_id, &mut runes.primary);
        rename(&english.perks, runes.secondary_id, &mut runes.secondary);
        // Sorts : seulement si tous sont connus en anglais (pas de « Flash + Embrasement »).
        let spells = |ids: &[i64]| -> Option<Vec<String>> { ids.iter().map(|id| english.spells.get(id).cloned()).collect() };
        if let Some(build) = &mut runes.build {
            let items = build.starter.iter_mut().chain(&mut build.core).chain(&mut build.boots).chain(&mut build.options);
            for item in items.chain(&mut build.first_alt).chain(&mut build.second_alt) {
                rename(&english.items, item.id, &mut item.name);
            }
            if let Some(names) = spells(&build.spells) {
                runes.spells = names;
            }
        }
        if let Some(names) = spells(&runes.applied_spells) {
            runes.spells_applied = names;
        }
    }

    /// Demande les noms anglais à CommunityDragon sans attendre la réponse : une fois, ou de nouveau une minute
    /// après un échec.
    fn fetch_english(&self) {
        {
            let mut english = self.english.lock().unwrap();
            let complete = !english.items.is_empty() && !english.perks.is_empty() && !english.spells.is_empty();
            if complete || english.asked.is_some_and(|at| at.elapsed() < ENGLISH_RETRY) {
                return;
            }
            english.asked = Some(Instant::now());
        }
        let assets = self.clone();
        tauri::async_runtime::spawn(async move {
            // Adresse remplaçable pour les tests (faux CommunityDragon).
            let base = std::env::var("ENGLISH_DATA_URL").unwrap_or_else(|_| ENGLISH_DATA.to_string());
            let items = assets.english_file(&base, "items.json").await;
            let mut perks = assets.english_file(&base, "perks.json").await;
            perks.extend(assets.english_file(&base, "perkstyles.json").await);
            let spells = assets.english_file(&base, "summoner-spells.json").await;
            eprintln!("[noms] noms anglais lus : {} objets, {} runes, {} sorts", items.len(), perks.len(), spells.len());
            // Ce qui a été lu sert tout de suite ; une liste manquante sera redemandée.
            let mut guard = assets.english.lock().unwrap();
            let english = &mut *guard;
            for (names, found) in [(&mut english.items, items), (&mut english.perks, perks), (&mut english.spells, spells)] {
                if !found.is_empty() {
                    *names = found;
                }
            }
        });
    }

    /// Numéro → nom, d'un fichier de CommunityDragon (une liste, ou { "styles": [...] } pour les voies de runes) ;
    /// vide s'il ne répond pas.
    async fn english_file(&self, base: &str, file: &str) -> HashMap<i64, String> {
        let doc = match self.web.get(format!("{base}/{file}")).timeout(Duration::from_secs(20)).send().await {
            Ok(resp) if resp.status().is_success() => resp.json::<Value>().await.unwrap_or(Value::Null),
            Ok(resp) => {
                eprintln!("[noms] {file} : réponse {}", resp.status());
                Value::Null
            }
            Err(e) => {
                eprintln!("[noms] {file} injoignable : {e}");
                Value::Null
            }
        };
        let entries = doc.as_array().or(doc["styles"].as_array()).into_iter().flatten();
        // Quelques objets spéciaux ont un nom mis en forme (« <rarityLegendary>… ») : laissés de côté.
        let named = |e: &Value| {
            let name = e["name"].as_str().filter(|n| !n.is_empty() && !n.contains('<'))?;
            Some((e["id"].as_i64()?, name.to_string()))
        };
        entries.filter_map(named).collect()
    }

    /// Une partie de ton historique en détail (les 10 joueurs et leur rang solo/duo actuel), lue dans le
    /// client puis gardée en mémoire. `champion_id` : ton champion, pour savoir quelle équipe est la tienne.
    pub async fn match_details(&self, game_id: i64, champion_id: i64) -> Result<history::MatchDetails, String> {
        if let Some(details) = self.matches.lock().unwrap().get(&(game_id, champion_id)) {
            return Ok(details.clone());
        }
        let Some((base, password)) = self.auth.lock().unwrap().clone() else {
            return Err("Lance le client League of Legends pour voir le détail de la partie.".to_string());
        };
        // Le client va la chercher chez Riot : ça peut prendre plus que les 2 secondes habituelles.
        let resp = self
            .http
            .get(format!("{base}/lol-match-history/v1/games/{game_id}"))
            .basic_auth("riot", Some(password))
            .timeout(Duration::from_secs(10))
            .send()
            .await
            .ok()
            .filter(|resp| resp.status().is_success());
        let doc = match resp {
            Some(resp) => resp.json::<Value>().await.ok(),
            None => None,
        };
        // Partie qui vient de finir, pas encore dans l'historique : les stats de l'écran de fin du client.
        let early = doc.is_none();
        let doc = doc.or_else(|| self.end_of_game.lock().unwrap().clone().filter(|doc| doc["gameId"] == game_id));
        let details = {
            let references = self.references.lock().unwrap();
            doc.as_ref().and_then(|doc| history::match_from(doc, champion_id, &references))
        };
        let mut details = details.ok_or("Le client n'a pas donné le détail de cette partie.")?;
        // Sans objectifs ni premier sang (voir doc_from_end_of_game) : le bilan s'en passe, le score carry non.
        details.early = early;
        // Le bilan : l'écart d'or minute par minute, d'après la chronologie de la partie (environ 75 ko pour 30
        // minutes, réduits à une trentaine de chiffres). Pas pour l'écran de fin : le client n'a la chronologie
        // qu'avec la partie dans son historique.
        if let Some(review) = details.review.as_mut().filter(|_| !early) {
            let timeline = self.client_json(&format!("/lol-match-history/v1/game-timelines/{game_id}"), true).await;
            review.gold_by_minute = timeline
                .zip(doc.as_ref())
                .map(|(timeline, doc)| history::gold_by_minute(&timeline, doc, champion_id))
                .unwrap_or_default();
            match review.gold_by_minute.len() {
                0 => eprintln!("[détail] pas de chronologie pour la partie {game_id}"),
                n => eprintln!("[détail] partie {game_id} : écart d'or sur {n} minutes"),
            }
        }
        for player in details.teams.iter_mut().flat_map(|team| team.players.iter_mut()) {
            if player.puuid.is_empty() {
                continue;
            }
            let stats = self.client_file(&format!("/lol-ranked/v1/ranked-stats/{}", player.puuid)).await;
            player.rank = stats
                .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
                .map(|stats| rank_in(&stats, "RANKED_SOLO_5x5"));
        }
        // Celle de l'écran de fin sera remplacée par celle de l'historique : pas gardée. Sans chronologie non plus :
        // le client la donnera peut-être à la prochaine ouverture.
        if !early && details.review.as_ref().is_none_or(|review| !review.gold_by_minute.is_empty()) {
            self.matches.lock().unwrap().insert((game_id, champion_id), details.clone());
        }
        Ok(details)
    }

    /// Icône d'un sort d'invocateur (PNG), lue dans le client puis gardée en mémoire.
    pub async fn spell_icon(&self, id: i64) -> Option<Vec<u8>> {
        if self.spell_paths.lock().unwrap().is_empty() {
            // Liste lue une seule fois : les icônes demandées en même temps attendent et s'en servent.
            let _loading = self.loading.lock().await;
            if self.spell_paths.lock().unwrap().is_empty() {
                let doc = self.client_file("/lol-game-data/assets/v1/summoner-spells.json").await;
                let doc = doc.and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok()).unwrap_or(Value::Null);
                let paths: HashMap<i64, String> = doc
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|spell| Some((spell["id"].as_i64()?, spell["iconPath"].as_str()?.to_string())))
                    .collect();
                if paths.is_empty() {
                    return None;
                }
                *self.spell_paths.lock().unwrap() = paths;
            }
        }
        let path = self.spell_paths.lock().unwrap().get(&id)?.clone();
        self.cached_client_file(&path).await
    }

    /// Icône d'une rune ou d'une voie de runes (PNG), lue dans le client puis gardée en mémoire.
    pub async fn perk_icon(&self, id: i64) -> Option<Vec<u8>> {
        if self.perk_paths.lock().unwrap().is_empty() {
            // Listes lues une seule fois (comme pour les sorts).
            let _loading = self.loading.lock().await;
            if self.perk_paths.lock().unwrap().is_empty() {
                let mut paths = HashMap::new();
                // perks.json : une liste ; perkstyles.json : { "styles": [...] }.
                for file in ["/lol-game-data/assets/v1/perks.json", "/lol-game-data/assets/v1/perkstyles.json"] {
                    let doc = self.client_file(file).await.and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
                    let doc = doc.unwrap_or(Value::Null);
                    for entry in doc.as_array().or(doc["styles"].as_array()).into_iter().flatten() {
                        if let (Some(id), Some(path)) = (entry["id"].as_i64(), entry["iconPath"].as_str()) {
                            paths.insert(id, path.to_string());
                        }
                    }
                }
                if paths.is_empty() {
                    return None;
                }
                *self.perk_paths.lock().unwrap() = paths;
            }
        }
        let path = self.perk_paths.lock().unwrap().get(&id)?.clone();
        self.cached_client_file(&path).await
    }

    /// Emblème d'un rang (PNG 16:9, l'emblème au milieu), lu dans le client ; sinon sur CommunityDragon,
    /// qui reprend les fichiers du client. Gardé en mémoire.
    pub async fn rank_emblem(&self, tier: &str) -> Option<Vec<u8>> {
        let tier = TIERS.iter().find(|t| **t == tier)?;
        let path = format!("/fe/lol-static-assets/images/ranked-emblem/emblem-{tier}.png");
        if let Some(png) = self.cached_client_file(&path).await {
            return Some(png);
        }
        let url = format!(
            "https://raw.communitydragon.org/latest/plugins/rcp-fe-lol-static-assets/global/default/images/ranked-emblem/emblem-{tier}.png"
        );
        let resp = self.web.get(url).send().await.ok().filter(|r| r.status().is_success())?;
        let png = resp.bytes().await.ok()?.to_vec();
        self.images.lock().unwrap().insert(path, png.clone());
        Some(png)
    }

    /// Icône de l'or (celle du tableau des scores de l'historique du client), lue dans le client ;
    /// sinon sur CommunityDragon, qui reprend ses fichiers. Gardée en mémoire.
    pub async fn gold_icon(&self) -> Option<Vec<u8>> {
        let path = "/fe/lol-match-history/icon_gold.png";
        if let Some(png) = self.cached_client_file(path).await {
            return Some(png);
        }
        let url = "https://raw.communitydragon.org/latest/plugins/rcp-fe-lol-match-history/global/default/icon_gold.png";
        let resp = self.web.get(url).send().await.ok().filter(|r| r.status().is_success())?;
        let png = resp.bytes().await.ok()?.to_vec();
        self.images.lock().unwrap().insert(path.to_string(), png.clone());
        Some(png)
    }

    /// Un fichier du client gardé en mémoire après la première lecture.
    async fn cached_client_file(&self, path: &str) -> Option<Vec<u8>> {
        if let Some(bytes) = self.images.lock().unwrap().get(path) {
            return Some(bytes.clone());
        }
        let bytes = self.client_file(path).await?;
        self.images.lock().unwrap().insert(path.to_string(), bytes.clone());
        Some(bytes)
    }

    /// Icône d'une compétence d'un champion (q, w, e ou r), d'après sa fiche dans le client (lue une fois par
    /// champion) ; l'image est gardée en mémoire.
    pub async fn ability_icon(&self, champion: i64, key: &str) -> Option<Vec<u8>> {
        if !self.abilities.lock().unwrap().contains_key(&champion) {
            let doc = self.client_file(&format!("/lol-game-data/assets/v1/champions/{champion}.json")).await?;
            let doc: Value = serde_json::from_slice(&doc).ok()?;
            let paths: Abilities = doc["spells"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|s| Some((s["spellKey"].as_str()?.to_lowercase(), s["abilityIconPath"].as_str()?.to_string())))
                .collect();
            self.abilities.lock().unwrap().insert(champion, paths);
        }
        let path = self.abilities.lock().unwrap().get(&champion)?.iter().find(|(k, _)| k == key)?.1.clone();
        self.cached_client_file(&path).await
    }

    /// Icône carrée d'un champion (PNG), lue dans le client puis gardée en mémoire.
    pub async fn champion_icon(&self, id: u32) -> Option<Vec<u8>> {
        if let Some(png) = self.icons.lock().unwrap().get(&id) {
            return Some(png.clone());
        }
        let png = self.client_file(&format!("/lol-game-data/assets/v1/champion-icons/{id}.png")).await?;
        self.icons.lock().unwrap().insert(id, png.clone());
        Some(png)
    }

    /// Icône d'un objet (PNG), lue dans le client puis gardée en mémoire.
    pub async fn item_icon(&self, id: i64) -> Option<Vec<u8>> {
        if let Some(png) = self.item_icons.lock().unwrap().get(&id) {
            return Some(png.clone());
        }
        if !self.load_items().await {
            return None;
        }
        let icon = self.items.lock().unwrap().get(&id)?.icon.clone();
        let png = self.client_file(&icon).await?;
        self.item_icons.lock().unwrap().insert(id, png.clone());
        Some(png)
    }

    /// Lit une fois la liste des objets du client. false si elle n'est pas disponible.
    pub(super) async fn load_items(&self) -> bool {
        if !self.items.lock().unwrap().is_empty() {
            return true;
        }
        // Liste lue une seule fois (comme pour les sorts).
        let _loading = self.loading.lock().await;
        if !self.items.lock().unwrap().is_empty() {
            return true;
        }
        let Some(bytes) = self.client_file("/lol-game-data/assets/v1/items.json").await else {
            return false;
        };
        let Ok(Value::Array(list)) = serde_json::from_slice::<Value>(&bytes) else {
            return false;
        };
        let items: HashMap<i64, ItemData> = list
            .iter()
            .filter_map(|it| {
                let id = it["id"].as_i64()?;
                let price = it["priceTotal"].as_u64().unwrap_or(0);
                let tags = it["categories"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
                // Blessures graves : dit dans sa description (client en français ou en anglais), ou objet connu.
                let text = it["description"].as_str().unwrap_or_default().to_lowercase();
                let grievous = GRIEVOUS.contains(&id) || text.contains("blessures graves") || text.contains("grievous wounds");
                let name = it["name"].as_str().unwrap_or_default().to_string();
                let from = it["from"].as_array().into_iter().flatten().filter_map(Value::as_i64).collect();
                Some((id, ItemData { name, icon: it["iconPath"].as_str()?.to_string(), from, price, tags, grievous }))
            })
            .collect();
        let loaded = !items.is_empty();
        *self.items.lock().unwrap() = items;
        loaded
    }

    /// Prix d'un objet dans la boutique (0 tant que la liste des objets n'est pas lue).
    pub(super) fn price(&self, id: i64) -> u64 {
        self.items.lock().unwrap().get(&id).map_or(0, |i| i.price)
    }

    /// L'objet est dans cette catégorie de la boutique (« Armor », « SpellBlock »…).
    pub(super) fn has_tag(&self, id: i64, tag: &str) -> bool {
        self.items.lock().unwrap().get(&id).is_some_and(|i| i.tags.iter().any(|t| t == tag))
    }

    /// L'objet applique Blessures graves.
    pub(super) fn grievous(&self, id: i64) -> bool {
        self.items.lock().unwrap().get(&id).is_some_and(|i| i.grievous)
    }

    /// Bottes améliorées (pas les bottes de base, à 300 pièces d'or).
    pub(super) fn upgraded_boots(&self, id: i64) -> bool {
        self.has_tag(id, "Boots") && self.price(id) > 300
    }

    /// Nom d'un objet : en anglais si demandé (et déjà lu), sinon celui du client.
    pub(super) fn item_name(&self, id: i64, english: bool) -> String {
        if english {
            self.fetch_english();
            if let Some(name) = self.english.lock().unwrap().items.get(&id) {
                return name.clone();
            }
        }
        self.items.lock().unwrap().get(&id).map(|i| i.name.clone()).unwrap_or_default()
    }

    /// Ce qu'il reste à payer pour un objet avec ton inventaire (ses composants que tu as, et les leurs, déduits
    /// comme dans la boutique), et ses composants avec, pour chacun, s'il est dans ton inventaire.
    pub(super) fn recipe(&self, id: i64, inventory: &[i64]) -> (u64, Vec<(i64, bool)>) {
        let items = self.items.lock().unwrap();
        let Some(item) = items.get(&id) else {
            return (0, Vec::new());
        };
        let mut left_over = inventory.to_vec();
        let mut have = 0;
        let mut parts = Vec::new();
        for part in &item.from {
            parts.push((*part, left_over.contains(part)));
            have += owned_value(&items, *part, &mut left_over);
        }
        (item.price.saturating_sub(have), parts)
    }

    /// Valeur d'un inventaire au prix de la boutique : (objet, nombre) ; None tant que les prix ne sont pas lus.
    pub(super) fn items_value(&self, owned: &[(i64, u64)]) -> Option<u64> {
        let items = self.items.lock().unwrap();
        if items.is_empty() {
            return None;
        }
        Some(owned.iter().map(|(id, count)| items.get(id).map_or(0, |i| i.price) * count).sum())
    }

    /// Illustration d'un skin (ex. 103015), lue dans le client puis gardée en mémoire.
    /// Le chemin de l'image est dans la fiche du champion ; pour un chroma, c'est celle de son skin.
    pub async fn splash(&self, skin_id: i64) -> Option<Vec<u8>> {
        // Ancien emplacement des illustrations, au cas où la fiche ne serait pas lisible.
        let old = format!("/lol-game-data/assets/v1/champion-splashes/{}/{skin_id}.jpg", skin_id / 1000);
        let keys = ["splashPath", "uncenteredSplashPath"];
        self.skin_image(skin_id, &keys, Some(old), &self.splashes, SPLASH_CACHE).await
    }

    /// Illustration d'écran de chargement d'un skin (portrait, ~308 × 560), lue dans le client puis gardée en
    /// mémoire (celles de la partie en cours) ; celle de son skin de base si la sienne manque.
    pub async fn load_screen(&self, skin_id: i64) -> Option<Vec<u8>> {
        self.skin_image(skin_id, &["loadScreenPath"], None, &self.load_screens, LOAD_SCREEN_CACHE).await
    }

    /// Carré d'un skin (son illustration recadrée sur le champion), en guise d'icône : lu dans le client puis gardé
    /// en mémoire ; celui de son skin de base si le sien manque.
    pub async fn tile(&self, skin_id: i64) -> Option<Vec<u8>> {
        let old = format!("/lol-game-data/assets/v1/champion-tiles/{}/{skin_id}.jpg", skin_id / 1000);
        self.skin_image(skin_id, &["tilePath"], Some(old), &self.tiles, TILE_CACHE).await
    }

    /// Image d'un skin : les chemins `keys` de la fiche de son champion (voir `splash_paths`), puis `old` ;
    /// gardée dans `cache`, qui garde les `max` plus récentes.
    async fn skin_image(
        &self,
        skin_id: i64,
        keys: &[&str],
        old: Option<String>,
        cache: &Mutex<Vec<Splash>>,
        max: usize,
    ) -> Option<Vec<u8>> {
        if let Some((_, image)) = cache.lock().unwrap().iter().find(|(id, _)| *id == skin_id) {
            return Some(image.clone());
        }
        let champion = skin_id / 1000;
        let doc = self.client_file(&format!("/lol-game-data/assets/v1/champions/{champion}.json")).await;
        let doc = doc.and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
        let mut paths = doc.map_or_else(Vec::new, |doc| splash_paths(&doc, skin_id, keys));
        paths.extend(old);
        for path in paths {
            if let Some(image) = self.client_file(&path).await {
                let mut cache = cache.lock().unwrap();
                cache.push((skin_id, image.clone()));
                if cache.len() > max {
                    cache.remove(0);
                }
                return Some(image);
            }
        }
        None
    }

    /// Un fichier du client (`path` commence par « / ») ; None si le client est fermé ou ne l'a pas.
    /// Au plus 6 à la fois, comme un navigateur : une partie en détail demande ~80 icônes d'un coup,
    /// et une rafale de connexions peut être refusée.
    async fn client_file(&self, path: &str) -> Option<Vec<u8>> {
        let (base, password) = self.auth.lock().unwrap().clone()?;
        let _turn = self.gate.acquire().await.ok()?;
        let resp = self.http.get(format!("{base}{path}")).basic_auth("riot", Some(password)).send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        Some(resp.bytes().await.ok()?.to_vec())
    }

    /// Réponse JSON du client. `from_riot` : ce que le client va chercher chez Riot (10 s au plus, au lieu de 2).
    pub async fn client_json(&self, path: &str, from_riot: bool) -> Option<Value> {
        let (base, password) = self.auth.lock().unwrap().clone()?;
        let timeout = Duration::from_secs(if from_riot { 10 } else { 2 });
        let resp = self.http.get(format!("{base}{path}")).basic_auth("riot", Some(password)).timeout(timeout).send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        resp.json().await.ok()
    }

    /// Région du client (« EUW », « NA »…) ; None si le client est fermé.
    pub async fn client_region(&self) -> Option<String> {
        let locale = self.client_json("/riotclient/region-locale", false).await?;
        locale["region"].as_str().filter(|r| !r.is_empty()).map(str::to_uppercase)
    }

    /// Icône de profil (liste d'amis), lue dans le client à chaque fois : il y en a trop pour les garder.
    pub async fn profile_icon(&self, id: i64) -> Option<Vec<u8>> {
        self.client_file(&format!("/lol-game-data/assets/v1/profile-icons/{id}.jpg")).await
    }

    /// Tes amis d'après le client, ceux qui jouent d'abord (voir `Friend`) ; None si le client est fermé.
    pub async fn friends(&self) -> Option<Vec<Friend>> {
        let list = self.client_json("/lol-chat/v1/friends", false).await?;
        let mut friends = Vec::new();
        for f in list.as_array()?.iter() {
            let name = f["gameName"].as_str().unwrap_or_default();
            if name.is_empty() {
                continue;
            }
            let lol = &f["lol"];
            let product = match f["product"].as_str().unwrap_or_default() {
                "valorant" => "Valorant",
                "bacon" => "Legends of Runeterra",
                _ => "",
            };
            let status = match (f["availability"].as_str().unwrap_or("offline"), lol["gameStatus"].as_str().unwrap_or_default()) {
                ("offline", _) => "offline",
                ("mobile", _) => "mobile",
                _ if !product.is_empty() => "other",
                (_, "inGame" | "spectating") => "game",
                (_, "championSelect" | "champSelect") => "select",
                (_, "inQueue" | "matchmaking" | "readyCheck") => "queue",
                (_, game) if game == "lobby" || game.starts_with("hosting") => "lobby",
                ("away", _) => "away",
                _ => "online",
            };
            let champion_id = text_number(&lol["championId"]);
            let champion = if champion_id > 0 && matches!(status, "game" | "select") {
                self.champion_name(champion_id).await
            } else {
                String::new()
            };
            friends.push(Friend {
                riot_id: format!("{name}#{}", f["gameTag"].as_str().unwrap_or_default()),
                puuid: f["puuid"].as_str().unwrap_or_default().to_string(),
                icon: text_number(&f["icon"]),
                status: status.to_string(),
                champion_id: if champion.is_empty() { 0 } else { champion_id },
                champion,
                queue_id: lol["queueId"].as_str().and_then(|q| q.parse().ok()).unwrap_or(-1),
                mode: lol["gameMode"].as_str().unwrap_or_default().to_string(),
                since: if status == "game" { text_number(&lol["timeStamp"]) } else { 0 },
                last_seen: text_number(&f["lastSeenOnlineTimestamp"]),
                product: product.to_string(),
            });
        }
        // Ceux qui jouent, puis en ligne, puis hors ligne (vus le plus récemment d'abord) ; sinon par nom.
        let rank = |f: &Friend| FRIEND_ORDER.iter().position(|s| *s == f.status).unwrap_or(FRIEND_ORDER.len());
        friends.sort_by(|a, b| {
            let seen = if a.status == "offline" { b.last_seen.cmp(&a.last_seen) } else { std::cmp::Ordering::Equal };
            rank(a).cmp(&rank(b)).then(seen).then_with(|| a.riot_id.to_lowercase().cmp(&b.riot_id.to_lowercase()))
        });
        Some(friends)
    }

    /// Tous les champions d'après le client : (numéro, nom affiché, nom interne, rôles) ; vide si le client est fermé.
    pub async fn champion_entries(&self) -> Vec<(i64, String, String, Vec<String>)> {
        let list = self.client_json("/lol-game-data/assets/v1/champion-summary.json", false).await;
        list.as_ref()
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            // Pas « None » (-1), ni les formes spéciales de mode de jeu (numéros à partir de 10 000).
            .filter(|c| c["id"].as_i64().is_some_and(|id| (1..10_000).contains(&id)))
            .filter_map(|c| {
                let roles = c["roles"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
                Some((c["id"].as_i64()?, c["name"].as_str()?.to_string(), c["alias"].as_str()?.to_string(), roles))
            })
            .collect()
    }

    /// Nom d'un champion d'après le client (la liste est lue une fois) ; son numéro s'il est inconnu.
    pub async fn champion_name(&self, id: i64) -> String {
        if self.champion_names.lock().unwrap().is_empty() {
            let _once = self.loading.lock().await;
            if self.champion_names.lock().unwrap().is_empty() {
                let list = self.client_json("/lol-game-data/assets/v1/champion-summary.json", false).await;
                let names = list.as_ref().and_then(Value::as_array).into_iter().flatten();
                let names = names.filter_map(|c| Some((c["id"].as_i64()?, c["name"].as_str()?.to_string())));
                self.champion_names.lock().unwrap().extend(names);
            }
        }
        self.champion_names.lock().unwrap().get(&id).cloned().unwrap_or_else(|| id.to_string())
    }
}

/// Chemins possibles de l'illustration d'un skin, d'après la fiche du champion (le premier qui existe gagne) :
/// le skin lui-même, ou celui dont c'est un chroma, ou le palier d'un skin à paliers ; sinon le skin de base.
fn splash_paths(champion: &Value, skin_id: i64, keys: &[&str]) -> Vec<String> {
    let skins: Vec<&Value> = champion["skins"].as_array().into_iter().flatten().collect();
    let has = |list: &Value| list.as_array().is_some_and(|l| l.iter().any(|x| x["id"] == skin_id));
    let tier = skins
        .iter()
        .flat_map(|s| s["questSkinInfo"]["tiers"].as_array().into_iter().flatten())
        .find(|t| t["id"] == skin_id);
    let skin = skins
        .iter()
        .find(|s| s["id"] == skin_id || has(&s["chromas"]) || has(&s["questSkinInfo"]["tiers"]));
    let base = skins.iter().find(|s| s["isBase"] == true).or(skins.first());
    let mut paths = Vec::new();
    for entry in [tier, skin.copied(), base.copied()].into_iter().flatten() {
        for key in keys {
            let new = |path: &&str| path.starts_with('/') && !paths.iter().any(|known| known == path);
            if let Some(path) = entry[key].as_str().filter(new) {
                paths.push(path.to_string());
            }
        }
    }
    paths
}
