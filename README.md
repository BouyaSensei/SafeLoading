# SafeLoad

Partage la carte graphique entre **Strata**, **Basalt** (LLM) et **ComfyUI** (images) sur un seul poste.
Trois feux rouge/vert disent qui tient la GPU ; l’interface web montre les étapes en direct.

## Démarrer

```powershell
E:\Outils\SafeLoad2\safeload.exe serve     # démon + superviseur, survit à la fermeture du terminal
E:\Outils\SafeLoad2\safeload.exe open      # ouvre l'interface dans le navigateur
```

Interface : <http://127.0.0.1:8765/>

## Utiliser

| Commande | Effet |
|---|---|
| `safeload.exe acquire` | Attend les files, décharge Strata et Basalt, démarre ComfyUI (code 1) |
| `safeload.exe release` | Arrête ComfyUI et recharge le provider qui tenait la GPU avant acquire |
| `safeload.exe hotload` | Hotload Basalt : arrête ComfyUI/Strata puis appelle `/v1/load` (code 3) |
| `safeload.exe status` | État, mesures et séquence en cours en texte |
| `safeload.exe stop` | Arrête le démon |
| `safeload.exe url` | Donne l’adresse de l’interface |

Les commandes `acquire`, `release` et `hotload` existent aussi comme boutons dans l’interface.
Si Basalt sert déjà le modèle demandé et que ComfyUI est arrêté, le hotload est un no-op : il ne recharge pas le modèle.

## Les codes

| Code | Signification |
|---|---|
| 0 | Strata tient la GPU |
| 1 | ComfyUI tient la GPU |
| 2 | Transition en cours |
| 3 | Basalt tient la GPU |
| 9 | Erreur, la cause est dans `last_error` |

## Configuration Basalt

Par défaut, SafeLoad interroge `http://127.0.0.1:8080`. Les réglages peuvent venir de `safeload.json` ou de variables d’environnement :

| Clé JSON / variable | Effet |
|---|---|
| `basalt_url` / `BASALT_URL` | URL de l’API Basalt |
| `basalt_api_key` / `BASALT_API_KEY` | Clé Bearer ; `STRATA_API_KEY` est un secours |
| `basalt_model` / `BASALT_MODEL` | Modèle à charger ; sans cette clé, le modèle courant ou le premier modèle déclaré est utilisé |
| `basalt_load_s` / `BASALT_LOAD_S` | Délai maximal de chargement, 420 s par défaut |

Le modèle Basalt n’est jamais codé en dur dans le programme.

## API

- `GET /` — interface
- `GET /api/state` — état complet : phases, trois lumières, providers, GPU, RAM, séquences, historique et journal
- `POST /api/acquire`, `POST /api/release`, `POST /api/basalt/hotload`, `POST /api/panic`, `POST /api/stop`

## Construire

```powershell
$env:RUSTFLAGS = "-LC:/victory-libs/msvc1444"
cargo build --release
```

Après un rebuild, arrêter les processus `safeload.exe` avant de copier `target/release/safeload.exe` à la racine du dossier.

## Règles respectées par le code

- Les noms de modèles Strata et Basalt sont **lus à chaque chargement** ; les ids et ports d’instance changent et ne sont pas gravés.
- `/v1/load` et `/v1/unload` Basalt sont validés par leur statut JSON, pas seulement par le HTTP 200.
- ComfyUI est arrêté **par le PID qui écoute sur le port**, jamais par nom de programme.
- L’état est écrit par **fichier temporaire puis renommage** : une mort brutale ne laisse pas de fichier tronqué.
- Le démon écrit son **panique dans le journal** avant de mourir, et le superviseur le relance.
- Au démarrage, l’état persisté est **confronté aux faits** (ComfyUI vivant, Strata ou Basalt chargé) avant de servir la lumière.
- Un seul `acquire`, `release` ou `hotload` à la fois : un verrou refuse la seconde requête.
- Si un provider se recharge tout seul pendant la session ComfyUI, le démon le décharge de nouveau ; au-delà de trois fois, un disjoncteur ouvre et journalise.
