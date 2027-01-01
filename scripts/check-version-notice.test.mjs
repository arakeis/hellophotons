import assert from 'node:assert/strict';
import test from 'node:test';
import {checkNotice,validateNotice} from './check-version-notice.mjs';
test('le fichier préparé correspond aux versions et téléchargements du dépôt',async()=>{await checkNotice()});
test('les annonces mal formées ou incohérentes ne sont pas publiables',()=>{
 const base={schemaVersion:1,releases:[{version:'0.3.0',channel:'alpha',targets:['windows-x86_64'],pageUrl:'https://www.hellophotons.org/#alpha'}]};
 const versions=['0.3.0','0.3.0','0.3.0'];const page='<a id="windows" href="/downloads/alpha-0-3-0/HelloPhotons-0.3.0-alpha-20261230-windows-x64-setup.exe">';
 validateNotice(base,versions,page);
 assert.throws(()=>validateNotice(base,['0.3.0','0.2.0'],page));
 assert.throws(()=>validateNotice(base,versions,''));
 for(const change of [r=>r.version='v0.3.0',r=>r.version='0.3.01',r=>r.version='0.3.0-01',r=>r.channel='beta',r=>r.targets.push('windows-x86_64'),r=>r.pageUrl='https://evil.test/',r=>r.pageUrl='https://hellophotons.org/installer.exe']) {
  const value=structuredClone(base);change(value.releases[0]);assert.throws(()=>validateNotice(value,versions,page));
 }
});

test('la page ne peut pas permuter les deux DMG ou désigner un fichier externe',()=>{
  const manifest={schemaVersion:1,releases:[{version:'1.2.3',channel:'alpha',targets:['darwin-aarch64'],pageUrl:'https://www.hellophotons.org/#alpha'}]};
  const page='<a id="dmg" href="/downloads/alpha-1-2-3/HelloPhotons-1.2.3-alpha-20261230-macos-arm64.dmg">';
  validateNotice(manifest,['1.2.3'],page);
  for(const bad of [page+page,page.replace('arm64','x64'),page.replace('/downloads','https://example.org/downloads')]) {
    assert.throws(()=>validateNotice(manifest,['1.2.3'],bad),/Paquet dmg/);
  }
});
