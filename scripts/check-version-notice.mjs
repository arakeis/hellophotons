// Contrôle local avant diffusion ; ne contacte jamais le site public.
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { resolve } from 'node:path';

const required = {
  'darwin-aarch64':['dmg'], 'darwin-x86_64':['intel'],
  'windows-x86_64':['windows'], 'linux-x86_64':['deb','appimage'],
};
const versionPattern=/^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-((?:0|[1-9]\d*|\d*[A-Za-z-][0-9A-Za-z-]*)(?:\.(?:0|[1-9]\d*|\d*[A-Za-z-][0-9A-Za-z-]*))*))?(?:\+([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?$/;
export function validateNotice(manifest, versions, page) {
  if(Buffer.byteLength(JSON.stringify(manifest)??'')>64*1024)throw Error('Fichier d’annonce trop volumineux.');
  if(manifest?.schemaVersion!==1||!Array.isArray(manifest.releases))throw Error('Schéma du fichier d’annonce invalide.');
  if(new Set(versions).size!==1)throw Error('Versions du dépôt divergentes.');
  const seen=new Set();
  for(const release of manifest.releases) {
    if(!versionPattern.test(release.version)||!['alpha','stable'].includes(release.channel)
      ||(release.channel==='stable'&&release.version.split('+')[0].includes('-'))
      ||!Array.isArray(release.targets)||!release.targets.length)throw Error('Version, canal ou cibles invalides.');
    const url=new URL(release.pageUrl);
    if(url.protocol!=='https:'||!['hellophotons.org','www.hellophotons.org'].includes(url.hostname)||url.username||url.password||url.port
      ||/\.(exe|dmg|deb|appimage|zip|gz)$/i.test(url.pathname))throw Error('Page officielle invalide.');
    for(const target of release.targets) {
      const key=release.channel+':'+target;
      if(!Object.hasOwn(required,target)||seen.has(key))throw Error('Cible inconnue ou dupliquée.');
      seen.add(key);
      // Une livraison partielle peut garder une architecture à la version précédente,
      // à condition que sa page de téléchargement propose réellement cette version.
      for(const id of required[target]) {
        const href=page.match(new RegExp('<a\\b[^>]*id="'+id+'"[^>]*href="([^"]+)"'))?.[1];
        if(!href||!href.includes('HelloPhotons-'+release.version+'-'))throw Error(`Paquet ${id} absent ou de version divergente.`);
      }
    }
  }
  if(!manifest.releases.some(r=>r.version===versions[0]))throw Error('Aucune annonce de la version courante.');
}

export async function checkNotice() {
  const root=new URL('../',import.meta.url);
  const json=async path=>JSON.parse(await readFile(new URL(path,root),'utf8'));
  const [manifest,config,pkg,cargo,page]=await Promise.all([
    json('website/app-versions.json'),json('app/src-tauri/tauri.conf.json'),json('app/package.json'),
    readFile(new URL('Cargo.toml',root),'utf8'),readFile(new URL('website/index.html',root),'utf8'),
  ]);
  validateNotice(manifest,[config.version,pkg.version,cargo.match(/^version = "([^"]+)"/m)?.[1]],page);
  return manifest;
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)) {
  await checkNotice();console.log('Annonce valide ; versions du dépôt et liens de paquets cohérents. Disponibilité publique à vérifier lors de la diffusion.');
}
