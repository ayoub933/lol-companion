---
name: publie
description: Publie une nouvelle version de LoL Companion (version suivante, commit, push, puis tag qui construit l'installateur et envoie la mise à jour à tous les utilisateurs). Seulement quand l'utilisateur tape /publie ou dit « publie ».
---

# Publier une version

Une publication part chez tous les utilisateurs (mise à jour automatique) : ne la lancer que sur demande explicite.

1. `git pull`, puis vérifier qu'on est sur `main` et que tout est poussé (`git status` propre).
2. Lire la version actuelle dans `src-tauri/Cargo.toml` (ligne `version = "X.Y.Z"`). La suivante incrémente Z,
   sauf si l'utilisateur en donne une autre.
3. Mettre la nouvelle version :
   - `src-tauri/Cargo.toml` : `version = "X.Y.Z"` ;
   - `src-tauri/tauri.conf.json` : `"version": "X.Y.Z"` et le titre de la fenêtre `"title": "LoL Companion X.Y.Z"`.
4. `cargo build` dans `src-tauri` : met à jour `Cargo.lock` et doit compiler.
5. `git diff --stat` ne doit montrer que `Cargo.toml`, `Cargo.lock` et `tauri.conf.json`. Commit « Version X.Y.Z », push.
6. Tag : `git tag vX.Y.Z` puis `git push origin vX.Y.Z`. GitHub construit l'installateur et publie la mise à jour
   (6 à 9 min).
   Si le tag ne peut pas être poussé (session dans le cloud, où l'envoi de tags est refusé), donner à l'utilisateur,
   à lancer dans PowerShell :
   ```
   cd F:\Vibecode_poro\lol-companion
   git pull
   git tag vX.Y.Z
   git push origin vX.Y.Z
   ```
7. Résumer en français ce que contient la version, d'après les commits depuis le tag précédent
   (`git log vPRÉCÉDENT..HEAD --oneline`).
