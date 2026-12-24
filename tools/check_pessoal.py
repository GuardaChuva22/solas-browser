# python tools/check_pessoal.py [solas.exe avora-bridge.exe …]
# Trava de lançamento: procura no código e nos binários qualquer dado pessoal de quem compila.
# Os termos saem das contas conectadas e das skills deste PC, na hora: nada pessoal fica escrito aqui.
import json, os, re, subprocess, sys

base = os.path.join(os.environ["LOCALAPPDATA"], "Solas", "data", "ai")
load = lambda n: json.load(open(os.path.join(base, n), encoding="utf-8")) if os.path.exists(os.path.join(base, n)) else []
raw = set()
for c in load("connections.json"):
    if c.get("kind") in ("instagram", "google", "x", "github", "whatsapp", "linkedin"):
        raw.update([c.get("account", "")] + [a.get("account", "") for a in c.get("accounts") or []])
for a in load("accounts.json") if isinstance(load("accounts.json"), list) else []:
    raw.add(str(a.get("email", "")))
for s in load("skills.json"):
    raw.update(re.findall(r"@[\w.]{5,}", json.dumps(s, ensure_ascii=False)))
apps = {"google", "googleflow", "whatsapp", "instagram", "tinder", "clickup", "gmail", "drive"}
owner = subprocess.run(["git", "remote", "get-url", "origin"], capture_output=True, text=True).stdout.lower()
terms = set()
for t in raw:
    for h in re.findall(r"[\w.+-]+@[\w-]+\.[\w.]+|@[\w.]{5,}", t or ""):
        h = h.lower().strip("@.")
        if h not in apps and h not in owner and len(h) >= 5:
            terms.add(h)
files = subprocess.run(["git", "ls-files", "-co", "--exclude-standard"], capture_output=True, text=True, encoding="utf-8").stdout.splitlines()
bad = 0
for f in files + sys.argv[1:]:
    if not os.path.isfile(f):
        continue
    data = open(f, "rb").read().lower()
    for t in terms:
        # Identificador inteiro: "ana.dev" não acusa "banana.device".
        if re.search(rb"(?<![\w.])" + re.escape(t.encode()) + rb"(?![\w])", data):
            print("VAZOU", f, t[:3] + "...")
            bad += 1
print(f"{len(terms)} termos, {len(files) + len(sys.argv) - 1} arquivos, {bad} vazamentos")
sys.exit(1 if bad or not terms else 0)
