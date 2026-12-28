<?php
declare(strict_types=1);

// Page privée. Le nom de son dossier est choisi au déploiement et n'est pas publié.
ini_set('display_errors', '0');
$nonce = base64_encode(random_bytes(18));
header('Cache-Control: no-store');
header('X-Robots-Tag: noindex, nofollow');
header('Referrer-Policy: no-referrer');
header('X-Content-Type-Options: nosniff');
header("Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; script-src 'nonce-$nonce'; form-action 'self'; frame-ancestors 'none'; base-uri 'none'");
if (($_SERVER['HTTPS'] ?? '') !== 'on') {
    header('Location: https://www.hellophotons.org' . strtok($_SERVER['REQUEST_URI'], '?'), true, 302);
    exit;
}
require dirname(__DIR__) . '/suivi-private/suivi.php';

const ATTEMPTS = 5; // par adresse et par quart d'heure
const SESSION = 7 * 86400;

$config = require dirname(__DIR__) . '/suivi-private/config.php';
$here = strtok($_SERVER['REQUEST_URI'], '?');
$cookie = ['path' => $here, 'secure' => true, 'httponly' => true, 'samesite' => 'Strict'];
// Changer le mot de passe ferme toutes les sessions.
$sign = static fn(string $until): string => hash_hmac('sha256', $until . '|' . $config['password_hash'], $config['secret']);
$error = '';
$data = null;
try {
    $db = Suivi\db();
    if ($_SERVER['REQUEST_METHOD'] === 'POST') {
        if (isset($_POST['logout'])) {
            setcookie('suivi', '', ['expires' => 1] + $cookie);
            header('Location: ' . $here, true, 303);
            exit;
        }
        // Le compteur d'essais garde une empreinte, jamais l'adresse. Une IPv6 vaut pour son /64.
        $ip = (string)inet_pton($_SERVER['REMOTE_ADDR']);
        $who = hash_hmac('sha256', strlen($ip) === 16 ? substr($ip, 0, 8) : $ip, $config['secret'], true);
        $db->prepare('DELETE FROM suivi_attempts WHERE at<?')->execute([Suivi\utc('-15 minutes')]);
        $db->prepare('INSERT INTO suivi_attempts (who,at) VALUES (?,?)')->execute([$who, Suivi\utc()]);
        $tries = $db->prepare('SELECT COUNT(*) FROM suivi_attempts WHERE who=?');
        $tries->execute([$who]);
        if ($tries->fetchColumn() > ATTEMPTS) {
            http_response_code(429);
            $error = 'Trop d’essais. Réessaie dans un quart d’heure.';
        } elseif (is_string($_POST['password'] ?? null) && password_verify($_POST['password'], $config['password_hash'])) {
            $db->prepare('DELETE FROM suivi_attempts WHERE who=?')->execute([$who]);
            $until = (string)(time() + SESSION);
            setcookie('suivi', $until . '.' . $sign($until), ['expires' => (int)$until] + $cookie);
            header('Location: ' . $here, true, 303);
            exit;
        } else {
            http_response_code(401);
            $error = 'Mot de passe incorrect.';
        }
    } else {
        [$until, $mark] = explode('.', is_string($_COOKIE['suivi'] ?? null) ? $_COOKIE['suivi'] : '', 2) + ['', ''];
        if (ctype_digit($until) && (int)$until > time() && hash_equals($sign($until), $mark)) {
            Suivi\clean($db);
            $counts = $db->prepare('SELECT day,action,country c,os,browser nav,version,COUNT(*) n FROM suivi_events WHERE day>=? GROUP BY day,action,country,os,browser,version');
            $counts->execute([Suivi\today('-89 days')]);
            $latest = static fn(string $where): array => array_map(static function (array $row): array {
                $row['ip'] = inet_ntop($row['ip']);
                return $row;
            }, $db->query("SELECT CONCAT(at,'Z') t,day,ip,ip_full,country c,os,browser nav,lang,origin,action,version
                FROM suivi_events $where ORDER BY id DESC LIMIT 30")->fetchAll(PDO::FETCH_ASSOC));
            $data = ['today' => Suivi\today(), 'counts' => $counts->fetchAll(PDO::FETCH_ASSOC),
                'all' => $latest(''), 'd' => $latest("WHERE action<>'visit'")];
        }
    }
} catch (Throwable $failure) {
    error_log('Suivi: ' . $failure::class . ' ' . $failure->getCode());
    http_response_code(503);
    $error = 'Suivi indisponible pour le moment.';
}
?>
<!doctype html>
<html lang="fr"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Suivi du site · HelloPhotons</title>
<style>
*{box-sizing:border-box}html,body{margin:0;background:#0d121d}
.app{--bg:#0d121d;--card:#121928;--text:#f6f7fa;--copy:#bdc7d7;--dim:#9aaac1;--line:#27303e;--blue:#3987e5;--gold:#c98500;color-scheme:dark;background:var(--bg);color:var(--text);border-radius:12px;padding:22px;font:400 14px/1.5 -apple-system,BlinkMacSystemFont,"Segoe UI",Helvetica,Arial,sans-serif;max-width:1120px;margin:auto}
h2,h3,p,ul,dl,dd{margin:0}h2{font-size:21px;letter-spacing:-.03em}h3{font-size:14px;font-weight:600}
button{font:inherit;color:inherit;background:none;border:0;cursor:pointer}:focus-visible{outline:2px solid #ffc658;outline-offset:2px}
.top{display:flex;flex-wrap:wrap;gap:12px 20px;align-items:center;justify-content:space-between}
.seg{display:inline-flex;border:1px solid var(--line);border-radius:8px;padding:3px}.seg button{padding:6px 12px;border-radius:6px;color:var(--copy);font-size:13px}.seg button[aria-pressed=true]{background:#24324a;color:var(--text);font-weight:600}
.kpis{display:grid;grid-template-columns:repeat(3,1fr);gap:12px;margin:20px 0 12px}.kpi,.card{background:var(--card);border:1px solid var(--line);border-radius:10px;padding:14px 16px;min-width:0}
.kpi dt{color:var(--dim);font-size:12.5px;display:flex;align-items:center;gap:7px}.kpi dd{font-size:28px;font-weight:620;letter-spacing:-.03em;line-height:1.25}.kpi small{display:block;color:var(--dim);font-size:12px}
.kpi small span{white-space:nowrap}
.key{width:9px;height:9px;border-radius:2px;flex:none;display:inline-block}
.two{display:grid;grid-template-columns:1fr 1fr;gap:12px}.head{display:flex;justify-content:space-between;gap:10px;flex-wrap:wrap;align-items:center}.legend{display:flex;gap:12px;color:var(--copy);font-size:12px}.legend span{display:flex;align-items:center;gap:6px}
svg.chart{display:block;width:100%;height:150px;margin-top:10px;overflow:visible}.chart text{fill:var(--dim);font-size:11px}.chart .hit{fill:transparent}.chart g.day:hover .hit,.chart g.day:focus .hit{fill:#ffffff0d}.chart g.day{outline:none}
.section{margin-top:22px;margin-bottom:10px}.three{display:grid;grid-template-columns:repeat(3,1fr);gap:12px}
.bars{list-style:none;padding:0;margin-top:10px;display:grid;gap:9px}.bars div{display:flex;justify-content:space-between;font-size:13px}.bars b{font-weight:500}.bars span{color:var(--copy);font-variant-numeric:tabular-nums}.bars i{display:block;height:6px;border-radius:0 4px 4px 0;background:var(--blue);margin-top:4px}
.scroll{overflow-x:auto;margin-top:10px}table{border-collapse:collapse;width:100%;min-width:820px;font-size:13px}th{text-align:left;color:var(--dim);font-weight:500;font-size:12px}th,td{padding:8px 10px 8px 0;border-bottom:1px solid var(--line);white-space:nowrap}td.ip{font-family:ui-monospace,Menlo,monospace;font-size:12px}tr:last-child td{border:0}.act{display:flex;align-items:center;gap:7px}
.foot{color:var(--dim);font-size:12.5px;margin-top:12px}.tip{position:fixed;pointer-events:none;background:#24324a;color:#fff;border-radius:7px;padding:7px 10px;font-size:12px;line-height:1.5;z-index:5;box-shadow:0 4px 16px #0008}
@media(max-width:620px){.app{padding:16px 14px}.two,.three{grid-template-columns:1fr}.kpis{gap:8px;grid-template-columns:1fr 1fr}.kpi{padding:11px}.kpi:first-child{grid-column:1/-1}.kpi dd{font-size:23px}.kpi:first-child small{display:none}}
.out{color:var(--dim);font-size:12.5px;text-decoration:underline;text-underline-offset:3px}.foot a{color:var(--copy)}.empty{color:var(--dim);font-size:13px;margin-top:10px}
.login{max-width:340px;margin:16vh auto 0}.login label{display:block;color:var(--copy);font-size:13px;margin:18px 0 6px}.login input{width:100%;font:inherit;color:var(--text);background:var(--card);border:1px solid #54637d;border-radius:8px;padding:10px 12px}.login button{margin-top:14px;width:100%;background:#ffc658;color:#161209;font-weight:650;border-radius:8px;padding:11px}.login .error{color:#ffb4a5;font-size:13px;margin-top:12px}
</style></head><body>
<?php if ($data === null): ?>
<main class="app"><form method="post" class="login"><h2>Suivi du site</h2>
<label for="password">Mot de passe</label><input id="password" name="password" type="password" autocomplete="current-password" required autofocus>
<button>Ouvrir</button><?php if ($error): ?><p class="error" role="alert"><?= $error ?></p><?php endif ?></form></main>
<?php else: ?>
<main class="app">
<div class="top"><h2>Suivi du site</h2>
<div class="seg" id="period" role="group" aria-label="Période"><button data-v="7" aria-pressed="false">7 jours</button><button data-v="30" aria-pressed="true">30 jours</button><button data-v="90" aria-pressed="false">90 jours</button></div></div>
<dl class="kpis" id="kpis"></dl>
<div class="two">
<section class="card"><h3>Visites par jour</h3><svg class="chart" id="c1" role="img" aria-label="Visites par jour"></svg></section>
<section class="card"><div class="head"><h3>Téléchargements par jour</h3><div class="legend"><span><i class="key" style="background:var(--blue)"></i>macOS</span><span><i class="key" style="background:var(--gold)"></i>Windows</span></div></div><svg class="chart" id="c2" role="img" aria-label="Téléchargements par jour, macOS et Windows"></svg></section>
</div>
<div class="head section"><h3>Qui vient ?</h3><div class="seg" id="kind" role="group" aria-label="Répartition affichée"><button data-v="v" aria-pressed="true">Visites</button><button data-v="d" aria-pressed="false">Téléchargements</button></div></div>
<div class="three" id="split"></div>
<div class="head section"><h3>Dernières connexions</h3><div class="seg" id="rows" role="group" aria-label="Lignes affichées"><button data-v="all" aria-pressed="true">Tout</button><button data-v="d" aria-pressed="false">Téléchargements</button></div></div>
<section class="card"><div class="scroll" tabindex="0" aria-label="Dernières connexions"><table><thead><tr><th>Date</th><th>IP</th><th>Pays</th><th>Système</th><th>Navigateur</th><th>Langue</th><th>Venu de</th><th>Action</th><th>Version</th></tr></thead><tbody id="tb"></tbody></table></div></section>
<p class="foot">L’IP complète est gardée 30 jours, puis sa fin est effacée. Le pays est une estimation. Les robots connus ne sont pas comptés. Pays : <a href="https://db-ip.com" rel="noreferrer">IP Geolocation by DB-IP</a>.</p>
<form method="post" class="foot"><button class="out" name="logout" value="1">Se déconnecter</button></form>
</main><div class="tip" id="tip" hidden></div>
<script nonce="<?= $nonce ?>">
const DATA=<?= json_encode($data, JSON_HEX_TAG | JSON_HEX_AMP | JSON_THROW_ON_ERROR) ?>;
const $=s=>document.querySelector(s),names=new Intl.DisplayNames('fr',{type:'region'}),languages=new Intl.DisplayNames('fr',{type:'language'});
const esc=s=>String(s).replace(/[&<>"]/g,c=>`&#${c.charCodeAt(0)};`),place=c=>c?names.of(c):'Inconnu',speech=l=>{try{return l?languages.of(l):''}catch{return l}};
const noon=d=>Date.parse(d+'T12:00:00Z'),NOW=noon(DATA.today),age=d=>Math.round((NOW-noon(d))/864e5);
const E=DATA.counts.map(e=>({...e,a:age(e.day),n:+e.n,c:place(e.c)})),sum=l=>l.reduce((s,e)=>s+e.n,0);
const S={period:30,kind:'v',rows:'all'},f1=n=>n.toLocaleString('fr-FR'),day=a=>new Date(NOW-a*864e5).toLocaleDateString('fr-FR',{day:'numeric',month:'short',timeZone:'UTC'});
function chart(sel,series,cur){const el=$(sel),W=Math.max(240,el.clientWidth),H=150,L=24,B=20,n=S.period;el.setAttribute('viewBox',`0 0 ${W} ${H}`);
 const d=[...Array(n)].map((_,i)=>series.map(s=>sum(cur.filter(e=>e.a===n-1-i&&s.act(e)))));
 const top=Math.max(4,...d.map(x=>x.reduce((p,q)=>p+q)))+0,m=Math.ceil(top/4)*4,w=(W-L)/n,bw=Math.max(1.5,Math.min(24,w-2)),y=v=>(H-B-6)*(v/m);let h='';
 for(const g of [0,m/2,m])h+=`<line x1="${L}" x2="${W}" y1="${H-B-y(g)}" y2="${H-B-y(g)}" stroke="#27303e"/><text x="${L-6}" y="${H-B-y(g)+4}" text-anchor="end">${g}</text>`;
 d.forEach((v,i)=>{const x=L+i*w+(w-bw)/2;let b=0,r='';v.forEach((q,k)=>{if(!q)return;const hh=y(q)-(b?2:0),last=!v.slice(k+1).some(Boolean),rr=last?Math.min(4,bw/2,hh):0,yt=H-B-b-(b?2:0)-hh;r+=`<path fill="${series[k].col}" d="M${x} ${yt+hh}V${yt+rr}Q${x} ${yt} ${x+rr} ${yt}H${x+bw-rr}Q${x+bw} ${yt} ${x+bw} ${yt+rr}V${yt+hh}Z"/>`;b+=y(q)});
  const lab=`${day(n-1-i)}<br>`+series.map((s,k)=>`${s.name} : ${v[k]}`).join('<br>');h+=`<g class="day" data-tip="${lab}"><rect class="hit" x="${L+i*w}" y="0" width="${w}" height="${H-B}"/>${r}</g>`});
 h+=`<text x="${L}" y="${H-3}">${day(n-1)}</text><text x="${W}" y="${H-3}" text-anchor="end">aujourd’hui</text>`;el.innerHTML=h}
// Total par version, de la plus récente à la plus ancienne.
function versions(list){const o={};list.forEach(e=>o[e.version]=(o[e.version]||0)+e.n);
 const l=Object.entries(o).sort((a,b)=>b[0].localeCompare(a[0],'fr',{numeric:true})),shown=l.slice(0,3).map(([v,n])=>`<span>${esc(v)} : ${f1(n)}</span>`),rest=l.slice(3).reduce((s,x)=>s+x[1],0);
 return [...shown,...(rest?[`<span>plus anciennes : ${f1(rest)}</span>`]:[])].join(' · ')||'aucun'}
function draw(){for(const k in S)document.querySelectorAll('#'+k+' button').forEach(b=>b.setAttribute('aria-pressed',String(b.dataset.v==S[k])));
 const cur=E.filter(e=>e.a<S.period),v=cur.filter(e=>e.action==='visit'),m=cur.filter(e=>e.action==='macos'),w=cur.filter(e=>e.action==='windows');
 $('#kpis').innerHTML=[['Visites',sum(v),`sur ${S.period} jours`],['Téléchargements macOS',sum(m),versions(m),'--blue'],['Téléchargements Windows',sum(w),versions(w),'--gold']].map(k=>`<div class="kpi"><dt>${k[3]?`<i class="key" style="background:var(${k[3]})"></i>`:''}${k[0]}</dt><dd>${f1(k[1])}</dd><small>${k[2]}</small></div>`).join('');
 chart('#c1',[{name:'Visites',col:'#3987e5',act:e=>e.action==='visit'}],cur);chart('#c2',[{name:'macOS',col:'#3987e5',act:e=>e.action==='macos'},{name:'Windows',col:'#c98500',act:e=>e.action==='windows'}],cur);
 const base=S.kind==='v'?v:[...m,...w],total=sum(base);$('#split').innerHTML=[['Pays','c'],['Système','os'],['Navigateur','nav']].map(([t,k])=>{const o={};base.forEach(e=>o[e[k]]=(o[e[k]]||0)+e.n);let l=Object.entries(o).sort((a,b)=>b[1]-a[1]);if(l.length>5)l=[...l.slice(0,4),['Autres',l.slice(4).reduce((s,x)=>s+x[1],0)]];const mx=Math.max(...l.map(x=>x[1]));return `<section class="card"><h3>${t}</h3>${l.length?`<ul class="bars">${l.map(([n,c])=>`<li><div><b>${esc(n)}</b><span>${f1(c)} · ${Math.round(100*c/total)} %</span></div><i style="width:${100*c/mx}%"></i></li>`).join('')}</ul>`:'<p class="empty">Rien sur cette période.</p>'}</section>`}).join('');
 const rows=DATA[S.rows].filter(e=>age(e.day)<S.period);
 $('#tb').innerHTML=rows.map(e=>`<tr><td>${new Date(e.t.replace(' ','T')).toLocaleString('fr-FR',{day:'2-digit',month:'2-digit',hour:'2-digit',minute:'2-digit',timeZone:'Europe/Paris'})}</td><td class="ip">${esc(+e.ip_full?e.ip:e.ip.replace(/(\.0|:)$/,m=>m==='.0'?'.…':':…'))}</td><td>${esc(place(e.c))}</td><td>${esc(e.os)}</td><td>${esc(e.nav)}</td><td>${esc(speech(e.lang))}</td><td>${esc(e.origin||'–')}</td><td><span class="act">${e.action==='visit'?'Visite':`<i class="key" style="background:var(${e.action==='macos'?'--blue':'--gold'})"></i>${e.action==='macos'?'macOS':'Windows'}`}</span></td><td>${esc(e.version||'–')}</td></tr>`).join('')||'<tr><td colspan="9">Rien sur cette période.</td></tr>'}
for(const k in S)$('#'+k).onclick=e=>{const b=e.target.closest('button');if(b){S[k]=k==='period'?+b.dataset.v:b.dataset.v;draw()}};
addEventListener('pointermove',e=>{const g=e.target.closest?.('g.day'),t=$('#tip');t.hidden=!g;if(g){t.innerHTML=g.dataset.tip;t.style.left=Math.min(e.clientX+12,innerWidth-130)+'px';t.style.top=e.clientY+12+'px'}});
let lastW=0;new ResizeObserver(()=>{if(innerWidth!==lastW){lastW=innerWidth;draw()}}).observe($('.app'));draw();
</script>
<?php endif ?>
</body></html>
