//! Connexion au client LoL : son lockfile (port et mot de passe de l'API locale), les requêtes à
//! l'API locale et celles que le client relaie aux serveurs de Riot.

use super::*;

impl Tracker {
    /// Requête locale. `password` = authentification de l'API du client (utilisateur « riot »).
    pub(super) async fn send(&self, method: Method, url: &str, password: Option<&str>, body: Option<&Value>) -> Result<Value, String> {
        let mut req = self.http.request(method, url);
        if let Some(password) = password {
            req = req.basic_auth("riot", Some(password));
        }
        if let Some(body) = body {
            req = req.json(body);
        }
        let resp = req.send().await.map_err(|_| "client injoignable".to_string())?;
        let status = resp.status();
        if !status.is_success() {
            return Err(format!("HTTP {}", status.as_u16()));
        }
        let text = resp.text().await.unwrap_or_default();
        Ok(serde_json::from_str(&text).unwrap_or(Value::Null))
    }

    pub(super) async fn get(&self, url: &str, password: Option<&str>) -> Option<Value> {
        self.send(Method::GET, url, password, None).await.ok()
    }

    /// Comme `get`, pour ce que le client va chercher chez Riot : ça peut prendre plus que les 2 secondes habituelles.
    pub(super) async fn get_from_riot(&self, url: &str, password: &str) -> Option<Value> {
        let resp = self.http.get(url).basic_auth("riot", Some(password)).timeout(Duration::from_secs(5)).send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        resp.json().await.ok()
    }

    /// Le client écrit un fichier « lockfile » à chaque démarrage :
    /// nom:pid:port:mot_de_passe:protocole
    pub(super) fn refresh_lockfile(&mut self) {
        let raw = read_lockfile().unwrap_or_default();
        if raw == self.lockfile {
            return;
        }
        let parts: Vec<&str> = raw.trim().split(':').collect();
        self.lcu = match parts.as_slice() {
            [_, _, port, password, _, ..] => port
                .parse::<u16>()
                .ok()
                .map(|port| (format!("https://127.0.0.1:{port}"), password.to_string())),
            _ => None,
        };
        self.lockfile = raw;
        self.riot_id = None;
        self.summoner_level = None;
        // Le client a redémarré (peut-être sur un autre compte) : profil à relire.
        self.puuid = None;
        self.summoner_id = None;
        self.profile = None;
        self.recent_records.clear();
        self.profile_due = true;
        self.profile_retry = None;
        self.spells_set = None;
        self.seen_spells = None;
        self.page_set = None;
        self.owners_checked = None;
        self.owners_skip = 0;
        self.references_failed.clear();
        self.last_phase = None;
        self.rune_import = None;
        self.spell_names.clear();
        self.champs.clear();
        self.champion_ids.clear();
        self.champion_list.clear();
        *self.assets.auth.lock().unwrap() = self.lcu.clone();
    }
}

fn read_lockfile() -> Option<String> {
    let mut paths: Vec<PathBuf> = Vec::new();
    // Chemin forcé à la main si besoin : variable d'environnement LOL_LOCKFILE.
    if let Ok(path) = std::env::var("LOL_LOCKFILE") {
        paths.push(path.into());
    }
    paths.push(r"C:\Riot Games\League of Legends\lockfile".into());
    paths.push("/Applications/League of Legends.app/Contents/LoL/lockfile".into());
    if let Some(raw) = paths.iter().find_map(|p| fs::read_to_string(p).ok()) {
        return Some(raw);
    }

    // Jeu installé ailleurs (ex. D:\) : le Riot Client liste ses dossiers d'installation ici.
    let program_data = std::env::var("PROGRAMDATA").ok()?;
    let installs = PathBuf::from(program_data).join("Riot Games").join("RiotClientInstalls.json");
    let json: Value = serde_json::from_str(&fs::read_to_string(installs).ok()?).ok()?;
    json["associated_client"]
        .as_object()?
        .keys()
        .map(PathBuf::from)
        .filter(|dir| dir.join("LeagueClient.exe").exists())
        .find_map(|dir| fs::read_to_string(dir.join("lockfile")).ok())
}
