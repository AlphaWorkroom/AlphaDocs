"""Rebuild the offline English index with Python 3. Supply a directory containing
wn.zip from https://raw.githubusercontent.com/nltk/nltk_data/gh-pages/packages/corpora/wordnet.zip
and cmu and cmulicense from https://github.com/cmusphinx/cmudict (cmudict.dict and LICENSE).
"""
import collections
from pathlib import Path
import sys
import zipfile

root = Path(sys.argv[1])
out = Path(__file__).resolve().parents[1] / "assets/proofing"
wn = zipfile.ZipFile(root / "wn.zip")
(out / "lexicon-notices.txt").write_bytes(wn.read("wordnet/LICENSE") + b"\n\nCMUdict\n" + (root / "cmulicense").read_bytes())
freq = collections.Counter()
for row in wn.read("wordnet/cntlist.rev").decode().splitlines():
    freq[row.split("%")[0].replace("_", " ").lower()] += int(row.split()[-1])
phones = {}
for row in (root / "cmu").read_text(encoding="utf8").splitlines():
    word, sound = row.split(" ", 1)
    if "(" not in word:
        phones[word] = sound.split("#")[0].strip()
senses = {}
for part in ["noun", "verb", "adj", "adv"]:
    for row in wn.read("wordnet/data." + part).decode().splitlines():
        if row.startswith(" "):
            continue
        left, gloss = row.split("|", 1)
        fields = left.split()
        end = 4 + 2 * int(fields[3], 16)
        words = [w.split("(")[0].replace("_", " ") for w in fields[4:end:2]]
        refs = [fields[i:i+4] for i in range(end+1,end+1+4*int(fields[end]),4)]
        senses[fields[0], fields[2].replace("s","a")] = (part, words, gloss.strip(), refs)
rows = []
for part, words, gloss, refs in senses.values():
    links = [[], []]
    for kind, offset, pos, indices in refs:
        if kind in ("!", "@", "~", "&", "^", "+"):
            target = senses[offset, pos.replace("s","a")][1]
            links[kind != "!"].append(target[max(0,int(indices[2:],16)-1)])
    rows.append("\t".join([part, "|".join(words), gloss, *("|".join(dict.fromkeys(group)) for group in links)]))
rows.append("noun\tpetrichor\tThe earthy smell of rain falling on dry ground.\t\train|scent")
rows.append("noun\tgeorgette\tA light, sheer fabric with a crinkled surface.\t\tchiffon|crepe")
rows.append("noun\tbittersweet\tA mixture of sadness and happiness.\t\tnostalgia")
with zipfile.ZipFile(out / "english.zip", "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
    z.writestr("senses", "\n".join(rows))
    z.writestr("sounds", "\n".join(f"{w}\t{freq[w]}\t{phones.get(w,'')}" for w in sorted(set(phones)|set(freq))))
print(len(rows),len(phones))
