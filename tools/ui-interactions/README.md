# Interactions du gradient et de BlurXTerminator

Le scénario `HP_UI_CONTRACT=sliders` exécute les vrais formulaires dans la WebView
Tauri, avec des mesures du moteur sur une copie d’un FITS. Il vérifie l’identité
des éléments, le focus, les valeurs, l’ouverture des options et la position des
curseurs après les retours asynchrones. Le contrôle existant du bruit reste joué.

Construire l’interface et le binaire du worktree avant de lancer :

```sh
npm --prefix app ci
npm --prefix app run build
CARGO_TARGET_DIR=/private/tmp/hellophotons-p1-target cargo build -p hellophotons
python3 tools/ui-interactions/window.py \
  /private/tmp/hellophotons-p1-target/debug/hellophotons \
  /chemin/vers/M_51.fits
```

Le cache Cargo est un exemple local : utiliser un disque disposant d’assez de
place. Le script crée un profil neuf par langue (`HOME` et `CFFIXED_USER_HOME`),
une copie du FITS et les rapports dans `target/diagnostics/interactions/native-*`.
Il contrôle l’empreinte du FITS source après exécution. Aucun logiciel externe
n’est lancé : sa disponibilité est activée uniquement dans les données du
panneau de test. Les pixels produits par BXT ne font donc pas partie du contrôle.

Pour compléter avec de vrais gestes souris et de vraies frappes, ajouter
`--languages fr --hold-step 3` (gradient), `--hold-step 5` (BXT complet, PSF) ou
`--languages en --hold-step 11` (BXT optique). La fenêtre reste ouverte après les
assertions, sans installation. Le terminal indique son PID. Fermer uniquement
cette fenêtre de test après contrôle. La barre latérale reste sur la dernière
étape du projet réel ; les deux panneaux BXT sont présentés directement pour
tester leurs formulaires sans calcul externe.

Pour la sélection par les outils d’accessibilité macOS, placer le binaire compilé
dans un bundle de test local distinct avec son propre identifiant ; ne pas
utiliser le bundle installé. Aucun profil utilisateur ne doit être repris.
