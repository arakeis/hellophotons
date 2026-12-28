"""Essai de bout en bout : Apache, PHP-FPM et MySQL jetables, en local. Ne lit aucun secret du site.

PHP_FPM=/chemin/php-fpm python3 tests/integration.py [--garder]
"""
import http.client, json, os, re, secrets, shutil, signal, socket, subprocess, sys, tempfile, time, urllib.parse
from pathlib import Path

HERE = Path(__file__).resolve().parents[1]
SITE = HERE.parents[1] / "website"
FPM = os.environ.get("PHP_FPM", "php-fpm")
MODULES = "/usr/libexec/apache2"
FIREFOX = "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:140.0) Gecko/20100101 Firefox/140.0"
SAFARI = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/19.0 Safari/605.1.15"
FILES = {"exe": b"MZ" + bytes(range(256)) * 40, "dmg": b"dmg" * 900}
PASSWORD = "mot de passe d'essai"

root = Path(tempfile.mkdtemp(prefix="suivi-", dir="/tmp"))
web = root / "web"
children = []


def start(args, name, ready):
    child = subprocess.Popen(args, stdout=open(root / f"{name}.log", "w"), stderr=subprocess.STDOUT)
    children.append(child)
    for _ in range(200):
        if child.poll() is not None:
            break
        if ready():
            return
        time.sleep(0.1)
    raise RuntimeError(name + "\n" + "".join(p.read_text()[-2000:] for p in root.glob("*.log")))


def listening(port):
    with socket.socket() as s:
        return s.connect_ex(("127.0.0.1", port)) == 0


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def sql(query, db="suivi"):
    return subprocess.check_output(["mysql", "--no-defaults", "--no-login-paths", "-uroot", "-N", "-B",
        f"--socket={root}/db.sock", *([db] if db else [])], input=query, text=True).strip()


def call(path, method="GET", ip="203.0.113.7", agent=FIREFOX, body=None, **headers):
    con = http.client.HTTPConnection("127.0.0.1", PORT, timeout=10)
    sent = {"Host": "www.hellophotons.org", "User-Agent": agent, "X-Test-Ip": ip, "Accept-Language": "fr-FR,fr;q=0.9"}
    con.request(method, path, body, sent | {k.replace("_", "-"): v for k, v in headers.items()})
    answer = con.getresponse()
    result = answer.status, {k.lower(): v for k, v in answer.getheaders()}, answer.read()
    con.close()
    return result


def count(where="1", expected=None):
    # L'enregistrement suit la réponse : attendre un peu avant de conclure.
    for _ in range(30):
        value = int(sql(f"SELECT COUNT(*) FROM suivi_events WHERE {where}"))
        if value == expected:
            break
        time.sleep(0.05)
    assert value == expected, (where, value, expected)


def setup():
    global PORT
    web.mkdir()
    shutil.copy(SITE / "index.html", web)
    for folder in ("assets", "images"):
        shutil.copytree(SITE / folder, web / folder)
    shutil.copy(HERE / "apache/racine.htaccess", web / ".htaccess")
    for name in ("suivi-private", "compteur"):
        shutil.copytree(HERE / name, web / name)
    shutil.copytree(HERE / "page", web / "prive")
    release = web / "downloads/alpha-2026-12-26"
    release.mkdir(parents=True)
    shutil.copy(HERE / "apache/downloads.htaccess", web / "downloads/.htaccess")
    (release / WIN).write_bytes(FILES["exe"])
    (release / MAC).write_bytes(FILES["dmg"])
    (release / "SHA256SUMS.txt").write_text("empreintes")
    (web / "bbd-private").mkdir()
    shutil.copy(HERE.parent / "feedback-php/bbd-private/database.php", web / "bbd-private")
    (web / "bbd-private/config.php").write_text(
        f"<?php return ['dsn'=>'mysql:unix_socket={root}/db.sock;dbname=suivi;charset=utf8mb4','user'=>'root','password'=>''];")
    digest = subprocess.check_output(["php", "-r", "echo password_hash(stream_get_contents(STDIN),PASSWORD_DEFAULT);"], input=PASSWORD, text=True)
    (web / "suivi-private/config.php").write_text(f"<?php return ['password_hash'=>'{digest}','secret'=>'{secrets.token_hex(32)}'];")
    server = ["mysqld", "--no-defaults", f"--datadir={root}/db", f"--socket={root}/db.sock", "--skip-networking", "--mysqlx=OFF"]
    subprocess.check_output([*server, "--initialize-insecure"], stderr=subprocess.DEVNULL)
    start(server, "mysql", lambda: (root / "db.sock").exists())
    sql("CREATE DATABASE suivi", None)
    sql((HERE / "schema.sql").read_text())
    sql((HERE / "schema.sql").read_text())  # rejouable
    (root / "fpm.conf").write_text(f"[global]\ndaemonize=no\nerror_log={root}/fpm-errors.log\n[www]\nlisten={root}/fpm.sock\npm=static\npm.max_children=4\ncatch_workers_output=yes\nphp_admin_value[error_log]={root}/php.log\nphp_admin_flag[log_errors]=on\n")
    start([FPM, "-n", "-y", str(root / "fpm.conf")], "fpm", lambda: (root / "fpm.sock").exists())
    PORT = free_port()
    mods = {"mpm_event": "mpm_event", "unixd": "unixd", "authz_core": "authz_core", "dir": "dir", "mime": "mime",
            "rewrite": "rewrite", "headers": "headers", "remoteip": "remoteip", "proxy": "proxy", "proxy_fcgi": "proxy_fcgi", "env": "env", "setenvif": "setenvif"}
    (root / "httpd.conf").write_text("\n".join(f"LoadModule {m}_module {MODULES}/mod_{m}.so" for m in mods) + f"""
ServerName www.hellophotons.org
Listen 127.0.0.1:{PORT}
DefaultRuntimeDir {root}
Mutex file:{root}
PidFile {root}/httpd.pid
ErrorLog {root}/apache.log
DocumentRoot {web}
DirectoryIndex index.html index.php
TypesConfig /etc/apache2/mime.types
RemoteIPHeader X-Test-Ip
SetEnv HTTPS on
<Directory {web}>
  AllowOverride All
  Require all granted
</Directory>
<FilesMatch "\\.php$">
  SetHandler "proxy:unix:{root}/fpm.sock|fcgi://localhost"
</FilesMatch>
""")
    start(["/usr/sbin/httpd", "-DFOREGROUND", "-f", str(root / "httpd.conf")], "httpd", lambda: listening(PORT))


WIN = "HelloPhotons-0.2.0-alpha-20261226-windows-x64-setup.exe"
MAC = "HelloPhotons-0.2.0-alpha-20261226-macos-arm64.dmg"
D = "/downloads/alpha-2026-12-26/"


def visits():
    page = call("/")
    assert page[0] == 200 and page[1]["cache-control"] == "no-cache", page[1]
    again = call("/", If_None_Match=page[1]["etag"])
    assert again[0] == 304
    v = "/compteur/visite.php"
    status, headers, body = call(v, "POST", body="www.astrosurf.com")
    assert (status, body, headers["cache-control"]) == (204, b"", "no-store")
    assert "set-cookie" not in headers
    count(expected=1)
    row = sql("SELECT action,INET_NTOA(CONV(HEX(ip),16,10)),ip_full,os,browser,lang,origin,country,version FROM suivi_events").split("\t")
    assert row[:7] == ["visit", "203.0.113.7", "1", "Windows", "Firefox", "fr", "www.astrosurf.com"], row
    call(v, "POST", body="")  # même visite
    call(v, "POST", agent="Mozilla/5.0 (compatible; Googlebot/2.1)", body="")
    call(v, "POST", agent="", body="")
    assert call(v, "POST", body="", ip="198.51.100.9", Sec_Fetch_Site="cross-site")[0] == 403
    assert call(v)[0] == 405
    time.sleep(0.4)
    count(expected=1)
    for bad in ("<script>alert(1)</script>.com", "www.hellophotons.org", "a" * 5000, "x' OR 1=1"):
        call(v, "POST", body=bad, ip=f"198.51.100.{len(bad) % 200 + 1}")
    count("origin=''", expected=4)
    sql("UPDATE suivi_events SET at=at-INTERVAL 31 MINUTE WHERE origin<>''")
    call(v, "POST", body="")
    count("ip=x'CB007107'", expected=2)
    print("Visites : une seule par demi-heure, robots et origines invalides écartés, aucun cookie")


def downloads():
    for name, kind, action in ((WIN, "exe", "windows"), (MAC, "dmg", "macos")):
        status, headers, _ = call(D + name, ip="192.0.2.1")
        assert status == 302 and headers["location"] == D + name + "?fichier=1" and headers["cache-control"] == "no-store", headers
        status, headers, body = call(headers["location"], ip="192.0.2.1")
        assert status == 200 and body == FILES[kind]
        count(f"action='{action}' AND version='0.2.0' AND file='{name}'", expected=1)
        call(D + name, ip="192.0.2.1")  # double clic
        assert call(D + name, "HEAD")[0] == 200
        status, _, body = call(D + name, Range="bytes=100-199")
        assert status == 206 and body == FILES[kind][100:200]  # reprise, non comptée
        assert call(D + name, agent="Python-urllib/3.13")[0] == 302
    assert call(D + WIN, ip="192.0.2.2", Range="bytes=0-")[0] == 302
    assert call(D + "HelloPhotons-9.9.9-absent.exe")[0] == 404
    assert call(D + "SHA256SUMS.txt")[2] == b"empreintes"
    assert call("/compteur/telechargement.php")[0] == 404
    time.sleep(0.4)
    count("action='windows'", expected=2)
    count("action='macos'", expected=1)
    # Compteur en panne ou retiré : le fichier part quand même.
    config = web / "bbd-private/config.php"
    saved = config.read_text()
    config.write_text(saved.replace("db.sock", "absent.sock"))
    t = time.time()
    assert call(D + WIN, ip="192.0.2.3")[0] == 302 and call(D + WIN + "?fichier=1")[2] == FILES["exe"]
    assert call("/compteur/visite.php", "POST", body="", ip="192.0.2.3")[0] == 204
    assert time.time() - t < 2
    config.write_text(saved)
    (web / "compteur").rename(web / "compteur-retire")
    assert call(D + WIN, ip="192.0.2.3")[2] == FILES["exe"]
    (web / "compteur-retire").rename(web / "compteur")
    print("Téléchargements : comptés une fois, reprises intactes, fichier servi même si le suivi est en panne")


def limits():
    sql("INSERT INTO suivi_events (at,day,action,ip,os,browser) SELECT UTC_TIMESTAMP(),DATE(CONVERT_TZ(UTC_TIMESTAMP(),'+00:00','%s')),'visit',x'CB007163',CONCAT('x',n),'x' FROM (WITH RECURSIVE s AS (SELECT 1 n UNION ALL SELECT n+1 FROM s WHERE n<60) SELECT n FROM s) t" % paris())
    call("/compteur/visite.php", "POST", ip="203.0.113.99", body="")
    time.sleep(0.4)
    count("ip=x'CB007163'", expected=60)
    sql("DELETE FROM suivi_events WHERE ip=x'CB007163'")
    print("Plafond par adresse respecté")


def paris():
    offset = subprocess.check_output(["php", "-r", "echo (new DateTime('now',new DateTimeZone('Europe/Paris')))->format('P');"], text=True)
    return offset


def retention():
    call("/compteur/visite.php", "POST", ip="2a01:cb00:1234:5678::9", body="")
    count("LENGTH(ip)=16", expected=1)
    before = int(sql("SELECT COUNT(*) FROM suivi_events"))
    sql("UPDATE suivi_events SET at=at-INTERVAL 31 DAY, day=day-INTERVAL 31 DAY WHERE LENGTH(ip)=16 OR ip=x'C0000202'")
    sql("INSERT INTO suivi_events (at,day,action,ip,os,browser) SELECT UTC_TIMESTAMP()-INTERVAL 400 DAY,CURDATE()-INTERVAL 400 DAY,'visit',CONCAT(x'0A0000',CHAR(n)),'Linux','Firefox' FROM (SELECT 1 n UNION SELECT 2 UNION SELECT 3) t")
    sql("INSERT INTO suivi_events (at,day,action,ip,os,browser) VALUES (UTC_TIMESTAMP()-INTERVAL 29 DAY,CURDATE()-INTERVAL 29 DAY,'visit',x'0A000009','Linux','Firefox')")
    call("/compteur/visite.php", "POST", agent="Googlebot/2.1", body="")  # suffit à déclencher l'entretien
    count("day<CURDATE()-INTERVAL 370 DAY", expected=0)
    assert sql("SELECT action,total FROM suivi_totals") == "visit\t3"
    count(expected=before + 1)
    assert sorted(sql("SELECT HEX(ip) FROM suivi_events WHERE ip_full=0").split()) == ["2A01CB0012340000" + "0" * 16, "C0000200"]
    count("ip=x'0A000009' AND ip_full=1", expected=1)
    print("Durées : fin de l'IP effacée après 30 jours, lignes supprimées après 12 mois, totaux gardés")


def private():
    p = "/prive/"
    for path in ("/suivi-private/access-check.txt", "/suivi-private/pays.bin", "/suivi-private/config.php", "/suivi-private/.htaccess", "/.htaccess", "/downloads/.htaccess"):
        expected = 403 if "private" in path else None
        status = call(path)[0]
        assert status == expected if expected else status in (403, 200), (path, status)
    status, headers, body = call(p)
    assert status == 200 and b"DATA" not in body and b"203.0.113" not in body and "noindex" in headers["x-robots-tag"]
    form = lambda word, ip, **h: call(p, "POST", ip=ip, body=urllib.parse.urlencode({"password": word}), Content_Type="application/x-www-form-urlencoded", **h)
    codes = [form("faux", "192.0.2.50")[0] for _ in range(6)]
    assert codes == [401] * 5 + [429], codes
    assert form(PASSWORD, "192.0.2.50")[0] == 429  # même le bon mot de passe attend
    status, headers, _ = form(PASSWORD, "192.0.2.51")
    cookie = headers["set-cookie"]
    assert status == 303 and all(w in cookie for w in ("secure", "HttpOnly", "SameSite=Strict", "path=/prive/")), cookie
    session = cookie.split(";")[0]
    until, mark = urllib.parse.unquote(session[6:]).split(".")
    for forged in ("suivi=x", "suivi=", f"suivi={int(until) + 9}.{mark}", f"suivi={until}.{'0' * 64}", "suivi[]=1"):
        assert b"DATA" not in call(p, Cookie=forged)[2]
    sql("UPDATE suivi_events SET origin='</script><b>' WHERE LENGTH(ip)=16")
    page = call(p, Cookie=session)[2].decode()
    data = json.loads(re.search(r"const DATA=(.*);\n", page)[1])
    assert "</script><b>" not in page and any(r["origin"] == "</script><b>" for r in data["all"])
    assert sum(int(r["n"]) for r in data["counts"]) == int(sql("SELECT COUNT(*) FROM suivi_events"))
    assert {r["action"] for r in data["d"]} == {"macos", "windows"}
    assert {(r["action"], r["version"]) for r in data["counts"]} == {("visit", ""), ("macos", "0.2.0"), ("windows", "0.2.0")}
    sql("UPDATE suivi_events SET origin='' WHERE LENGTH(ip)=16")
    status, headers, _ = call(p, "POST", body="logout=1", Cookie=session, Content_Type="application/x-www-form-urlencoded")
    assert status == 303 and "expires=Thu, 01" in headers["set-cookie"].lower().replace("thu", "Thu")
    print("Page privée : mot de passe, 5 essais, session signée, données échappées")
    return session


def agents():
    code = r"""require $argv[1];foreach(json_decode($argv[2]) as $a){$c=Suivi\client($a);echo $c?implode('/',$c):'robot',"\n";}
foreach(['8.8.8.8','194.2.0.20','2a01:cb00::1','::ffff:194.2.0.20','0.0.0.0','255.255.255.255','127.0.0.1','::','fd00::1'] as $i)echo Suivi\country(inet_pton($i)),"\n";"""
    ua = {FIREFOX: "Windows/Firefox", SAFARI: "macOS/Safari",
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36 Edg/143.0.0.0": "Windows/Edge",
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36 OPR/125.0": "Windows/Opera",
        "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36": "Linux/Chrome",
        "Mozilla/5.0 (iPhone; CPU iPhone OS 19_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) CriOS/143.0 Mobile/15E148 Safari/604.1": "iOS/Chrome",
        "Mozilla/5.0 (Linux; Android 16; SM-S931B) AppleWebKit/537.36 (KHTML, like Gecko) SamsungBrowser/29.0 Chrome/136.0 Mobile Safari/537.36": "Android/Samsung",
        "Mozilla/5.0 (X11; CrOS x86_64 16000.0.0) AppleWebKit/537.36 Chrome/143.0.0.0 Safari/537.36": "Autre/Chrome",
        "curl/8.7.1": "Autre/Autre", "Discordbot/2.0": "robot", "facebookexternalhit/1.1": "robot", "Mozilla/5.0 (compatible; bingbot/2.0)": "robot",
        "Mozilla/5.0 (Macintosh) HeadlessChrome/143.0": "robot"}
    lines = subprocess.check_output(["php", "-r", code, str(HERE / "suivi-private/suivi.php"), json.dumps(list(ua))], text=True).split("\n")
    assert lines[:len(ua)] == list(ua.values()), lines
    print("Systèmes et navigateurs reconnus. Pays d'essai :", lines[len(ua):-1])
    assert lines[len(ua):-1] == ["US", "FR", "FR", "FR", "", "", "", "", ""]


signal.signal(signal.SIGTERM, lambda *_: sys.exit(0))
try:
    agents()
    setup()
    visits()
    downloads()
    limits()
    retention()
    private()
    log = (root / "php.log").read_text() if (root / "php.log").exists() else ""
    unexpected = [l for l in log.splitlines() if "PDOException" not in l]
    assert not unexpected, unexpected[:5]
    print("Tout est réussi.")
    if "--garder" in sys.argv:
        print(f"http://127.0.0.1:{PORT}/prive/ {root}", flush=True)
        time.sleep(1500)
finally:
    for child in reversed(children):
        child.terminate()
        child.wait(timeout=20)
    shutil.rmtree(root, ignore_errors=True)
