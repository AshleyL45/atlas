# Atlas

Atlas est un second cerveau numérique **personnel, local et hors ligne** pour Windows 11.
Il réunit le quotidien, le carnet de culture et l'apprentissage de l'anglais dans une seule application, sans compte ni abonnement.

![Icône d'Atlas](docs/app-icon.png)

## Installer Atlas

1. Ouvrez l'onglet **[Releases](../../releases)** de ce dépôt.
2. Téléchargez le fichier `Atlas_x.y.z_x64-setup.exe` de la version la plus récente.
3. Double-cliquez dessus. L'installation se fait pour votre compte Windows, sans droits administrateur.
4. Au premier lancement, Windows peut afficher « Windows a protégé votre ordinateur ». Cliquez sur **Informations complémentaires**, puis **Exécuter quand même**. C'est normal pour une application personnelle non signée.

À partir de la version 0.6, Atlas se met à jour tout seul : quand une nouvelle version existe, un bandeau propose **Mettre à jour**, et Atlas redémarre. Vos données ne sont jamais touchées. (Depuis une version plus ancienne, installez une dernière fois la nouvelle version par-dessus.)

## Où sont mes données ?

Tout est rangé dans **`Documents\Atlas`** :

| Élément | Contenu |
| --- | --- |
| `atlas.db` | Toutes vos pages, réglages et historiques (base SQLite, format ouvert) |
| `medias\` | Vos images et pièces jointes, sous forme de fichiers normaux |
| `sauvegardes\` | Une copie automatique par jour (les 14 dernières), plus vos sauvegardes manuelles |

Pour changer d'ordinateur, copiez ce dossier. Pour une sécurité maximale, copiez-le de temps en temps sur une clé USB ou dans OneDrive.

## Utiliser Atlas

| Raccourci | Action |
| --- | --- |
| `Ctrl` `K` | Rechercher partout (et aller dans un espace) |
| `Ctrl` `N` | Nouvelle note |
| `Ctrl` `Alt` `N` | Noter dans le pense-bête, depuis n'importe quelle application |
| `/` dans une page | Insérer un bloc : titre, liste, cases à cocher, encadré, tableau, image, code… |
| `[[` dans une page | Lier une autre page (et créer un lien retour) |
| `Espace`, puis `1` ou `2` | En révision de flashcards : retourner la carte, puis « Pas encore » ou « Je savais » |
| Sélectionner du texte | Gras, italique, souligné, surligné, lien |
| Glisser ou coller une image | Elle est ajoutée à la page et copiée dans `medias\` |

Atlas se lance avec Windows et reste discrètement près de l'horloge, ce qui permettra les rappels. Fermer la fenêtre la réduit ; pour quitter vraiment, faites un clic droit sur l'icône Atlas près de l'horloge, puis **Quitter**. Les deux comportements se règlent dans **Paramètres**.

### L'anglais en bref

- **Préparer ma séance** copie tout votre contexte (programme, propositions, erreurs, niveau, charte) : collez-le dans une conversation avec Claude.
- **Programme** : une file de séances que vous réorganisez en glissant. Les dates sont indicatives et glissent si vous faites une pause.
- **Flashcards** : un tableau sous un titre « Vocabulaire », « Expressions » ou « Mots et constructions » (mot, sens, exemple) devient un paquet de cartes. Le bouton **Réviser ce chapitre** ou **Réviser ce cours** met le paquet à jour. Vos cartes ajoutées à la main et votre progression sont conservées.
- **Rappel de révision** facultatif dans **Paramètres** : une notification par jour, seulement s'il y a des cartes à revoir.

### Sauvegardes et exports

- **Revenir en arrière** : Paramètres, Données, **Revenir à une sauvegarde…**. L'état actuel est d'abord sauvegardé, pour pouvoir annuler.
- **Tout exporter** : un fichier ZIP dans `Documents\Atlas\exports`, avec chaque page en Markdown (lisible par Obsidian, Notion, Word…), les images et toutes les données dans `atlas.json`.
- **Une page** : bouton d'export en haut à droite, en Markdown ou en PDF (via **Imprimer**, puis « Microsoft Print to PDF »).

### Travailler avec Claude

1. Installez l'application **Claude pour Windows** (claude.ai/download) et lancez-la une fois.
2. Dans Atlas : **Paramètres**, **Intelligence artificielle**, **Connecter Claude**.
3. Quittez complètement Claude (clic droit sur son icône près de l'horloge, **Quitter**) puis rouvrez-le.
4. Dans Claude, dites par exemple « On fait ma séance d'anglais ». Claude lit votre contexte dans Atlas et, à la fin, y enregistre le compte rendu, les erreurs, les flashcards et la suite du programme.

Vous choisissez ce que l'IA peut lire ou modifier, espace par espace. Le petit mot du jour n'est jamais accessible. Tout ce que l'IA enregistre apparaît dans le **Journal de l'IA**, avec un bouton **Annuler**.

Sans connexion, avec n'importe quelle IA : **Préparer ma séance** copie votre contexte et demande à l'IA un compte rendu au bon format, que vous collez ensuite avec **Importer un compte rendu**.

## Avancement

| Phase | Contenu | État |
| --- | --- | --- |
| 1. Fondations | Application Windows, base locale, navigation, thèmes clair et sombre, éditeur, images, enregistrement automatique, versions, corbeille, sauvegardes | ✅ Version 0.1 |
| 2. Organisation | Tableau de bord, actions du jour, petit mot, pense-bête, calendrier, rappels, capture rapide | ✅ Version 0.2 |
| 3. Connaissances | Carnet de culture (galerie, liste, tableau, frise), fiches et modèles, domaines, liens [[…]] et liens retour, banque de thèmes, import Notion | ✅ Version 0.3 |
| 4. Anglais | Séances et comptes rendus, programme souple, propositions, bloc-notes, journal d'erreurs, cours et fiches, flashcards (révision espacée, quiz), lectures par chapitre, niveau CECRL, Mes apprentissages | ✅ Version 0.4 |
| 5. IA | Connexion à l'application Claude (serveur MCP), compte rendu collé, autorisations par espace, journal de l'IA avec annulation | ✅ Version 0.5 |
| 6. Fiabilité | Mises à jour automatiques, restauration d'une sauvegarde, export complet (Markdown, JSON, images), export d'une page (Markdown, PDF), séances dans le calendrier, déplacement des blocs, fichiers PDF dans les pages | ✅ Version 0.6 |

Le détail des choix techniques est dans [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Pour les développeurs

Prérequis : Node.js 22, Rust stable, et sous Windows les outils de compilation C++ (Visual Studio Build Tools).

```bash
npm install
npm run tauri dev          # lance Atlas en mode développement
cargo test -p atlas-core   # tests de la logique métier
npm run tauri build        # fabrique l'installateur
```

Pour tester sans toucher à ses vraies données, définir la variable `ATLAS_DATA_DIR` vers un autre dossier.

Publier une version : changer le numéro dans `package.json`, `Cargo.toml` et `src-tauri/tauri.conf.json`, puis étiqueter (`git tag v0.2.0 && git push --tags`). GitHub fabrique alors l'installateur et le publie dans Releases.
