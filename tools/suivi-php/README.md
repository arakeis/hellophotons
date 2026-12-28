# Suivi du site

Compte les visites et les téléchargements de hellophotons.org, sur notre hébergement et sans service extérieur. La page de consultation est privée. Le texte destiné aux visiteurs se trouve dans `website/index.html`, derrière « Confidentialité ». **Toute modification des données ou des durées ci-dessous doit aussi y être reportée.**

## Ce qui est compté

- **Visite** : la page envoie un signal à `compteur/visite.php`, sans cookie. Deux ouvertures à moins de 30 minutes comptent pour une seule visite (même adresse, même système, même navigateur).
- **Téléchargement** : `downloads/.htaccess` fait passer les DMG et EXE par `compteur/telechargement.php`, qui redirige aussitôt vers le même fichier avec `?fichier=1`. Apache sert le fichier. Un lien direct vers l’adresse normale est donc compté, un lien copié avec `?fichier=1` ne l’est pas. Un même fichier compte une fois par tranche de 10 minutes. C’est le début du téléchargement qui est compté, pas sa fin.
- **Données** : date, IP, pays estimé, système, navigateur, langue, site d’origine (nom de domaine seul), fichier. L’en-tête complet du navigateur n’est pas conservé.
- Les robots connus sont écartés. Plafonds : 60 lignes par adresse et par jour, 20 000 lignes par jour.

La réponse part avant l’enregistrement. Si la base est en panne, le site et les téléchargements continuent. Avec `curl`, ajouter `-L` pour suivre la redirection.

## Durées

L’entretien se fait à chaque demande reçue, sans tâche planifiée. Après 30 jours, le dernier octet d’une IPv4 est effacé et une IPv6 est réduite à ses 48 premiers bits. Après 12 mois, les lignes sont supprimées et seuls les totaux par jour restent dans `suivi_totals`.

## Installation

| Dossier | Sur le serveur |
| --- | --- |
| `suivi-private/` | `/suivi-private/`, mode 0700, fichiers 0600, réponse HTTP 403 vérifiée avant d’y placer `config.php` |
| `compteur/` | `/compteur/` |
| `page/index.php` | dossier au nom choisi au déploiement, à ne pas publier ni écrire dans Git |
| `apache/racine.htaccess` | `/.htaccess` |
| `apache/downloads.htaccess` | `/downloads/.htaccess` |

La connexion MySQL réutilise `bbd-private/database.php` et `bbd-private/config.php` du [récepteur de contributions](../feedback-php/README.md). Importer [schema.sql](schema.sql). `config.php` contient l’empreinte du mot de passe et une clé aléatoire, voir `config.example.php`. Changer le mot de passe ferme toutes les sessions. Cinq essais par quart d’heure et par adresse.

Le pays vient de la base [IP to Country Lite de DB-IP](https://db-ip.com/db/download/ip-to-country-lite), sous licence CC BY 4.0, avec mention sur la page de suivi. Elle paraît chaque mois. Pour la mettre à jour, télécharger le CSV, le convertir puis remplacer `pays.bin` sur le serveur :

```sh
python3 build_countries.py dbip-country-lite-2026-12.csv.gz suivi-private/pays.bin
```

Pour arrêter le suivi des téléchargements, retirer `/downloads/.htaccess`.

## Essais

Apache de macOS, PHP-FPM et MySQL jetables, en local. Prévoir `pays.bin`.

```sh
PHP_FPM=/chemin/php-fpm python3 tests/integration.py
```
