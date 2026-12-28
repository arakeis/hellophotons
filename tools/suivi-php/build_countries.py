"""Convertit la base DB-IP « IP to Country Lite » (CSV.gz, CC BY 4.0) en pays.bin.

python3 build_countries.py dbip-country-lite-AAAA-MM.csv.gz suivi-private/pays.bin
"""
import csv, gzip, ipaddress, struct, sys

tables = {4: [], 6: []}
with gzip.open(sys.argv[1], "rt") as stream:
    for start, _, code in csv.reader(stream):
        ip = ipaddress.ip_address(start)
        key = ip.packed[: 4 if ip.version == 4 else 8]
        table = tables[ip.version]
        assert len(code) == 2 and (not table or table[-1][0] <= key)
        # Plages voisines du même pays réunies. Rien de plus fin qu'un /64 en IPv6.
        if not table or (table[-1][1] != code and table[-1][0] != key):
            table.append((key, code))
assert int.from_bytes(tables[4][0][0], "big") == int.from_bytes(tables[6][0][0], "big") == 0
with open(sys.argv[2], "wb") as out:
    out.write(struct.pack(">II", len(tables[4]), len(tables[6])))
    for table in tables.values():
        out.write(b"".join(k for k, _ in table) + "".join(c for _, c in table).encode())
print(len(tables[4]), "plages IPv4,", len(tables[6]), "plages IPv6")
