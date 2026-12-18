# SafeLoad

Partage la carte graphique entre **Strata** (LLM) et **ComfyUI** (images) sur un seul poste.
Deux feux rouge/vert disent qui tient la GPU, une interface web montre les étapes en direct.

## Démarrer

```powershell
E:\Outils\SafeLoad2\safeload.exe serve     # démon + superviseur, survit à la fermeture du terminal
E:\Outils\SafeLoad2\safeload.exe open      # ouvre l'interface dans le navigateur
```

Interface : <http://127.0.0.1:8765/>

## Utiliser

| Commande | Effet |
|---|---|
| `safeload.exe acquire` | Décharge Strata, démarre ComfyUI, lumière verte à ComfyUI (code 1) |
| `safeload.exe release` | Arrête ComfyUI, recharge Strata, lumière verte à Strata (code 0) |
| `safeload.exe status` | État, mesures et séquence en cours en texte |
| `safeload.exe stop` | Arrête le démon |
| `safeload.exe url` | Donne l'adresse de l'interface |

Les deux commandes `acquire` et `release` existent aussi comme boutons dans l'interface.

## Les codes

| Code | Signification |
|---|---|
| 0 | Strata tient la GPU (lumière verte à Strata) |
| 1 | ComfyUI tient la GPU (lumière verte à ComfyUI) |
| 2 | Transition en cours |
| 9 | Erreur, la cause est dans `last_error` |

## API

- `GET /` — interface
- `GET /api/state` — état complet en JSON : phase, lumières, GPU, RAM, séquence en cours, historique, journal
- `POST /api/acquire`, `POST /api/release`, `POST /api/stop`

## Construire

```powershell
$env:RUSTFLAGS = "-LC:/victory-libs/msvc1444"
cargo build --release
```

## Règles respectées par le code

- Le nom du modèle Strata est **relu à chaque chargement** ; son id et son port changent à chaque fois et ne sont jamais gravés.
- ComfyUI est arrêté **par le PID qui écoute sur le port**, jamais par nom de programme.
- L'état est écrit par **fichier temporaire puis renommage** : une mort brutale ne laisse pas de fichier tronqué.
- Le démon écrit son **panique dans le journal** avant de mourir, et le superviseur le relance.
- Au démarrage, l'état persisté est **confronté aux faits** (ComfyUI vivant ? Strata chargé ?) avant de servir la lumière.
- Un seul `acquire`/`release` à la fois : un verrou refuse la seconde requête.
- Si Strata se recharge tout seul pendant la session ComfyUI, le démon le décharge de nouveau ; au-delà de trois fois, un disjoncteur ouvre et journalise.
