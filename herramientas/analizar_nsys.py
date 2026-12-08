"""GALIFORNIA: lectura de una medicion de Nsight Systems exportada a SQLite.
Uso: python analizar_nsys.py mediciones\\nsys-<fecha>.sqlite [proceso]   (proceso: neon-engine.exe)
Saca: inventario de tablas, hilos del motor (tiempo en CPU, en que nucleos, por que se paran),
uso de nucleos, tarjeta (contadores GPU metrics y colas WDDM) por tramos de 10 s."""
import sqlite3, sys, collections

db = sqlite3.connect(sys.argv[1])
want = (sys.argv[2] if len(sys.argv) > 2 else "neon-engine.exe").lower()
q = lambda s, a=(): db.execute(s, a).fetchall()
tables = {r[0] for r in q("select name from sqlite_master where type='table'")}
cols = lambda t: [r[1] for r in q(f"pragma table_info({t})")]
count = lambda t: q(f"select count(*) from {t}")[0][0]

print("== tablas con datos")
for t in sorted(tables):
    n = count(t)
    if n:
        print(f"  {t}: {n}  {cols(t)}")

strings = dict(q("select id, value from StringIds")) if "StringIds" in tables else {}

# El proceso.
pids = []
if "PROCESSES" in tables:
    for gp, pid, name in q("select globalPid, pid, name from PROCESSES"):
        if name and want in name.lower():
            pids.append(pid)
print("\n== proceso", want, "pid", pids)
names = {}
if "ThreadNames" in tables:
    for nid, gt in q("select nameId, globalTid from ThreadNames"):
        names[gt] = strings.get(nid, str(nid))
pid_of = lambda gt: (gt >> 24) & 0xFFFFFF

if "SCHED_EVENTS" not in tables:
    sys.exit("sin SCHED_EVENTS")
t0, t1 = q("select min(start), max(start) from SCHED_EVENTS")[0]
span = (t1 - t0) / 1e9
print(f"tramo medido: {span:.0f} s")
pidset = ",".join(str(p) for p in pids) or "-1"
where_pid = f"((globalTid >> 24) & 16777215) in ({pidset})"

# Tiempo en CPU por hilo: de cada entrada a la salida siguiente.
on = q(f"""
with e as (select globalTid, start, cpu, isSchedIn,
   lead(start) over (partition by globalTid order by start) nx,
   lead(isSchedIn) over (partition by globalTid order by start) nxin
   from SCHED_EVENTS where {where_pid})
select globalTid, cpu, sum(nx - start), count(*) from e where isSchedIn = 1 and nxin = 0 group by globalTid, cpu""")
per_thread = collections.defaultdict(float); per_core = collections.defaultdict(float)
cores_of = collections.defaultdict(collections.Counter); runs = collections.Counter()
for gt, cpu, ns, n in on:
    per_thread[gt] += ns; per_core[cpu] += ns; cores_of[gt][cpu] += ns; runs[gt] += n
total = sum(per_thread.values())
print(f"\n== CPU del motor: {total/1e9/span:.2f} nucleos de media ({total/1e9:.0f} s de CPU en {span:.0f} s)")
# i9-13900K: 0-15 nucleos P (8 con hyperthreading), 16-31 nucleos E.
ecore = lambda c: c >= 16
print("hilo                                   %nucleo  tramos/s  us/tramo  %en E  nucleos principales")
by_name = collections.defaultdict(lambda: [0.0, 0, 0])
for gt, ns in sorted(per_thread.items(), key=lambda x: -x[1])[:40]:
    nm = names.get(gt, str(gt & 0xFFFFFF))
    top = ", ".join(f"{c}:{v*100/ns:.0f}%" for c, v in cores_of[gt].most_common(3))
    e = sum(v for c, v in cores_of[gt].items() if ecore(c)) * 100 / ns
    print(f"{nm[:38]:38} {ns/1e9/span*100:6.1f}  {runs[gt]/span:8.0f}  {ns/max(runs[gt],1)/1e3:8.0f}  {e:5.0f}  {top}")
for gt, ns in per_thread.items():
    nm = names.get(gt, "?").rstrip("0123456789-_ ")
    by_name[nm][0] += ns; by_name[nm][1] += 1
print("\n== por familia de hilos (nombre sin numero)")
for nm, (ns, k, _) in sorted(by_name.items(), key=lambda x: -x[1][0])[:20]:
    print(f"  {nm[:40]:40} {k:3} hilos  {ns/1e9/span:.2f} nucleos")
eall = sum(v for c, v in per_core.items() if ecore(c))
print(f"\n== nucleos (uso por el motor): {eall*100/max(total,1):.0f}% de su CPU en nucleos E")
print("  " + "  ".join(f"{c}:{v/1e9/span*100:.0f}%" for c, v in sorted(per_core.items())))

# Todo el sistema por nucleo, y quien mas.
allc = q("""with e as (select globalTid, start, cpu, isSchedIn,
   lead(start) over (partition by globalTid order by start) nx,
   lead(isSchedIn) over (partition by globalTid order by start) nxin from SCHED_EVENTS)
select (globalTid >> 24) & 16777215, cpu, sum(nx - start) from e where isSchedIn = 1 and nxin = 0 group by 1, 2""")
core_all = collections.defaultdict(float); proc_all = collections.defaultdict(float)
for p, cpu, ns in allc:
    core_all[cpu] += ns; proc_all[p] += ns
print("\n== nucleos (uso por todo el sistema)")
print("  " + "  ".join(f"{c}:{v/1e9/span*100:.0f}%" for c, v in sorted(core_all.items())))
pname = dict(q("select pid, name from PROCESSES")) if "PROCESSES" in tables else {}
print("== procesos que mas CPU usan")
for p, ns in sorted(proc_all.items(), key=lambda x: -x[1])[:10]:
    print(f"  {pname.get(p, p)!s:40} {ns/1e9/span:.2f} nucleos")

# Por que se paran los hilos del motor (estado al salir).
c = cols("SCHED_EVENTS")
for col in ("threadBlock", "threadState"):
    if col in c:
        print(f"\n== {col} al pararse (hilos del motor), por familia")
        rows = q(f"select globalTid, {col}, count(*) from SCHED_EVENTS where {where_pid} and isSchedIn = 0 group by 1, 2")
        fam = collections.defaultdict(collections.Counter)
        for gt, v, n in rows:
            fam[names.get(gt, "?").rstrip("0123456789-_ ")][v] += n
        for nm, ctr in sorted(fam.items(), key=lambda x: -sum(x[1].values()))[:12]:
            tot = sum(ctr.values())
            print(f"  {nm[:34]:34} {tot/span:8.0f}/s  " + ", ".join(f"{k}:{v*100/tot:.0f}%" for k, v in ctr.most_common(5)))

# Tarjeta: contadores.
if "GPU_METRICS" in tables and "TARGET_INFO_GPU_METRICS" in tables:
    mname = {}
    for row in q("select * from TARGET_INFO_GPU_METRICS"):
        d = dict(zip(cols("TARGET_INFO_GPU_METRICS"), row))
        mname[d.get("metricId")] = d.get("metricName")
    print("\n== contadores de la tarjeta (media en todo el tramo)")
    for mid, avg, mx in q("select metricId, avg(value), max(value) from GPU_METRICS group by metricId"):
        print(f"  {mname.get(mid, mid)!s:45} media {avg:8.1f}  max {mx:8.1f}")
    print("\n== por tramos de 10 s: CPU del motor (nucleos) y contadores clave")
    keys = [m for m, n in mname.items() if n and any(k in n.lower() for k in ("gr active", "graphics", "sm active", "sync copy", "async copy", "dram"))][:5]
    cpu10 = collections.defaultdict(float)
    for b, ns in q(f"""with e as (select globalTid, start, isSchedIn, lead(start) over (partition by globalTid order by start) nx,
        lead(isSchedIn) over (partition by globalTid order by start) nxin from SCHED_EVENTS where {where_pid})
        select (start - {t0}) / 10000000000, sum(nx - start) from e where isSchedIn = 1 and nxin = 0 group by 1"""):
        cpu10[b] = ns / 1e10
    gpu10 = collections.defaultdict(dict)
    if keys:
        for b, mid, v in q(f"select (timestamp - {t0}) / 10000000000, metricId, avg(value) from GPU_METRICS where metricId in ({','.join(map(str, keys))}) group by 1, 2"):
            gpu10[b][mid] = v
    print("  s     cpu  " + "  ".join(f"{str(mname[k])[:18]:>18}" for k in keys))
    for b in sorted(set(cpu10) | set(gpu10)):
        print(f"  {b*10:4}  {cpu10.get(b,0):4.1f}  " + "  ".join(f"{gpu10[b].get(k,0):18.1f}" for k in keys))

# Colas de la tarjeta (WDDM).
for t in sorted(tables):
    if t.startswith("WDDM") and count(t):
        cc = cols(t)
        if "start" in cc and "end" in cc:
            r = q(f"select count(*), sum(end - start), avg(end - start) from {t}")[0]
            print(f"\n== {t}: {r[0]} paquetes, ocupado {r[1]/1e9/span*100 if r[1] else 0:.0f}% del tramo, media {r[2]/1e3 if r[2] else 0:.0f} us")
