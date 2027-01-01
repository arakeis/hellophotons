"""Build a self-contained comparison, with actual crops and calculated AP meshes."""
import argparse
import json
from pathlib import Path

VARIANTS = {"base": ("40 px · grille 32 px", "."), "sparse": ("40 px · grille 48 px", "sparse"),
            "wide": ("64 px · grille 48 px", "wide"), "mixed": ("40 + 80 px · deux grilles", "mixed"), "auto": ("Automatique · selon l’image", "auto")}


def build(root):
    data = {}
    for key, (label, sub) in VARIANTS.items():
        cases = {}
        for case in ("JUP", "SAT", "MARS"):
            folder = root / sub / case
            cases[case] = {"metrics": json.loads((folder / "metrics.json").read_text()),
                           "views": json.loads((folder / "views.json").read_text())}
        data[key] = {"label": label, "cases": cases}
    html = '''<!doctype html><html lang="fr"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><style>
    :root{font-family:var(--font-sans,system-ui);color:var(--foreground,#ddd);--border:#60636c;--success:#6ebd9d;--warning:#d6a86a;--info:#90aef0}body{margin:0}p{font-size:13px;line-height:1.55}label{font-size:13px}select,button{font:inherit;padding:5px 8px;max-width:100%;margin:4px 8px 4px 0;background:var(--card,#282c36);color:inherit;border:1px solid var(--border);border-radius:5px}.controls{display:flex;flex-wrap:wrap;gap:8px;align-items:center}.images{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:10px;margin-top:12px}.images figure{margin:0;min-width:0}.images img{width:100%;aspect-ratio:1;object-fit:contain;image-rendering:pixelated;background:#060606}figcaption{font-size:12px;padding-top:5px}.scroll{overflow-x:auto}table{width:100%;border-collapse:collapse;font-size:12px;margin:12px 0}th,td{text-align:left;padding:7px;border-bottom:1px solid var(--border);white-space:nowrap}h2{font-size:16px;margin-top:20px}.meter{display:inline-block;width:70px;height:5px;background:var(--secondary,#303540);vertical-align:middle;margin-left:5px}.meter i{height:5px;display:block}.note{color:var(--muted-foreground,#aaa)}summary{cursor:pointer;font-size:13px}#mesh{max-width:360px;width:100%;background:#000}a{color:var(--info)}
    </style><body><p><strong>Empilement par zones · expérience du 1 janvier 2027</strong><br>Trois extraits réels de 1 200 images, 25 % retenues par zone. Les images ci-dessous sont calculées ; les carrés correspondent aux zones réellement utilisées. Comparaison au moteur actuel en alignement global.</p>
    <p><strong>Essai volontaire, désactivé par défaut dans l’app.</strong> Le défaut restera global jusqu’à un gain de détail reproductible &gt; 5 % sur cinq captures indépendantes, sans hausse du résidu. Ce seuil n’est pas atteint.</p>
    <div class="controls"><label>Vidéo <select id="case"><option value="JUP">Jupiter</option><option value="SAT">Saturne</option><option value="MARS">Mars</option></select></label><label>Zones <select id="variant"></select></label></div>
    <div class="controls"><label>Méthode <select id="mode"><option value="4">Sélection + alignement locaux</option><option value="3">Sélection locale seule</option><option value="2">Alignement local seul</option><option value="1">Alignement local du moteur actuel</option></select></label><label><input id="detail" type="checkbox"> Zone témoin P0</label><label><input id="sharp" type="checkbox"> Même accentuation de lecture</label></div>
    <div class="images"><figure><img id="left" alt="Empilement actuel global"><figcaption>Moteur actuel · global</figcaption></figure><figure><img id="right" alt="Empilement expérimental"><figcaption id="caption"></figcaption></figure></div>
    <p id="geometry"></p><details><summary>Voir les zones calculées</summary><p>Vert : premier maillage. Violet : second maillage de grandes zones, lorsqu’il existe. Les tracés n’entrent jamais dans les images produites.</p><img id="mesh" alt="Position et taille des zones calculées"></details>
    <h2>Ce qui change selon les zones</h2><p>Écarts au global pour la méthode sélection + alignement locaux, mesurés sans accentuation sur deux demi-piles disjointes. Le détail fin mesure des structures communes aux deux moitiés : ce n’est ni une résolution optique ni une preuve de nouveaux détails astrophysiques.</p><div class="scroll"><table><thead><tr><th>Fenêtres / espacement</th><th>Zones actives</th><th>Détail · surface centrale</th><th>Détail · témoin P0</th><th>Résidu · surface</th></tr></thead><tbody id="rows"></tbody></table></div>
    <details><summary>Protocole, limites et références</summary><p>La surface centrale exclut le limbe. La zone témoin P0 a été définie avant cette expérience. Le résidu contient du bruit et des différences de sélection ou d’alignement ; plus bas est préférable, mais ne prouve pas un gain de détail. Les sélections différentes des zones voisines peuvent réunir davantage d’images distinctes par pixel. Les références moyennes des deux moitiés n’utilisent aucun pixel en commun ; le suivi global initial et le repère sont communs.</p><p>Le témoin global du prototype est identique pixel par pixel au moteur actuel. Les mesures « alignement local seul » concernent le prototype à référence moyenne, distinct du mode local actuel montré dans les images. Il n’y a pas de comparaison directe à une exécution d’AutoStakkert. Les grilles fixes utilisent une moyenne de champs continus. Le placement automatique utilise des repères irréguliers et une fusion locale avec retour progressif au global. Le comparatif change donc la géométrie et sa fusion, sans reproduire le moteur d’AutoStakkert.</p><p>Le témoin synthétique à détail connu améliore l’erreur RMS de 42 % avec sélection + alignement locaux. Il vérifie le mécanisme sur un cas construit pour la turbulence locale ; il ne valide pas un modèle physique complet de l’atmosphère. Les vidéos complètes, d’autres objets et d’autres seeing restent à tester.</p><p><a href="https://doi.org/10.1051/0004-6361/200913955">Hirsch et al., A&amp;A, 2011</a> · <a href="https://doi.org/10.1007/s11207-017-1211-3">Popowicz et al., Solar Physics, 2017</a> · <a href="https://media.afastronomie.fr/RCE/RCE2026/S02-J1_DAUVERGNE.pdf">J.-L. Dauvergne, RCE 2026</a></p></details>
    <script>const data=DATA;
    const $=id=>document.getElementById(id);Object.entries(data).forEach(([key,v])=>$('variant').add(new Option(v.label,key)));
    const pct=(v,b)=>100*(v/b-1),fmt=v=>(v>=0?'+':'')+v.toFixed(2)+' %';
    function update(){const c=$('case').value,v=data[$('variant').value].cases[c],ims=v.views.images,detail=$('detail').checked,sharp=$('sharp').checked,key=detail?(sharp?'detailSharp':'detail'):(sharp?'sharp':'raw');$('left').src=ims[0][key];$('right').src=ims[Number($('mode').value)][key];$('caption').textContent=ims[Number($('mode').value)].label;$('mesh').src=v.views.zones;$('geometry').textContent=v.metrics.run.layers.map(l=>`${l.count} zones de ${l.size} px`+(l.spacing===null?", placement selon l’image":`, espacées de ${l.spacing} px`)).join(' + ')+'.';$('rows').innerHTML=Object.values(data).map(d=>{const r=d.cases[c].metrics,regions=r.regions,s=regions.surface.modes,b=s.global,q=s.both,p=regions['contrôle P0'].modes,gain=pct(q.fine.detail,b.fine.detail),control=pct(p.both.fine.detail,p.global.fine.detail),noise=pct(q.grain,b.grain),color=gain>=0?'--success':'--warning';return `<tr><td>${d.label}</td><td>${r.run.active_nodes}</td><td>${fmt(gain)}<span class="meter"><i style="width:${Math.min(Math.abs(gain)*12,100)}%;background:var(${color})"></i></span></td><td>${fmt(control)}</td><td>${fmt(noise)}</td></tr>`}).join('')}
    document.querySelectorAll('select,input').forEach(e=>e.onchange=update);update();</script></body></html>'''
    return html.replace("const data=DATA;", "const data=" + json.dumps(data, ensure_ascii=False) + ";")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(); parser.add_argument("root", type=Path)
    root = parser.parse_args().root
    (root / "comparison.html").write_text(build(root))
