---
rubrique: Parcours
titre: Signer une application
resume: La signature associe un fichier à une clé de publication et permet de détecter toute modification du fichier.
mots: [mise à jour, clé publique, clé privée, notarisation, sécurité, Gatekeeper]
---

La clé privée sert à signer chaque fichier de mise à jour. HelloPhotons intègre la clé publique, qui permet de vérifier la signature sans donner le pouvoir de signer. Si le téléchargement diffère du fichier signé, l’installation est refusée. HelloPhotons vérifie aussi que la version annoncée correspond à celle inscrite dans la signature. [Documentation Tauri](https://v2.tauri.app/plugin/updater/)

Sur macOS, Developer ID relie l’application à son éditeur. La notarisation ajoute un contrôle automatisé par Apple. Gatekeeper peut consulter le ticket fourni après ce contrôle lorsqu’il vérifie l’application au premier lancement. [Documentation Apple](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution)

## Exercice

Le catalogue des mises à jour annonce la version 0.1.2, mais propose un fichier authentique signé pour 0.1.1. HelloPhotons doit-il l’installer ?

<details>
<summary>Vérifier</summary>
Non. La signature est valide pour ce fichier, mais la version signée est différente de celle annoncée. L’installation est refusée.
</details>
