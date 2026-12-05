#!/usr/bin/env python3
"""Driver determinista del runtime PS1 (modo lockstep PS1_STEP).

Avanza el juego N VBlanks por comando y consulta estado/efecto con `peek`,
de modo que cada medición corresponde a un frame exacto, sin depender del
pacing del host ni del coste de las trazas.
"""
import os
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
VENDOR = os.path.join(ROOT, "local/vendor/ps1-recomp")
RUNTIME = os.path.join(VENDOR, "build/ps1Runtime/ps1Runtime")
CFG = os.path.join(ROOT, "ps1recomp/hp1_runtime_loader.toml")
DIR = os.path.join(ROOT, "local/tmp/step")
LOG = os.path.join(DIR, "runtime.log")

ENV = {
    "HP1_SKIP_CDINIT": "1",
    "HP1_PRELOAD_OVERLAY_DIR": "1",
    "HP1_FORCE_AUDIO_CONSUME": "1",
    "HP1_RING_FILL": "1",
    "HP1_MOVIE_ZERO_LBA": "241521",
    "HP1_TICK_TIMER": "1",
    "HP1_PAD_BRIDGE": "1",
    "PS1_DISPATCH_PERMISSIVE": "1",
}


def main() -> int:
    os.makedirs(DIR, exist_ok=True)
    for name in ("obs", "cmd"):
        path = os.path.join(DIR, name)
        if not os.path.exists(path):
            os.mkfifo(path)

    env = os.environ.copy()
    env.update(ENV)
    env["PS1_STEP"] = DIR

    log = open(LOG, "w")
    proc = subprocess.Popen(
        [RUNTIME, "--config", CFG],
        cwd=ROOT, env=env, stdout=log, stderr=log,
    )

    obs = os.fdopen(os.open(os.path.join(DIR, "obs"), os.O_RDWR), "r", buffering=1)
    cmd = os.fdopen(os.open(os.path.join(DIR, "cmd"), os.O_RDWR), "w", buffering=1)

    def send(line: str) -> None:
        cmd.write(line + "\n")

    def readline() -> str:
        return obs.readline().strip()

    # Saludo inicial: "frame <vsync>".
    first = readline()
    print("hello:", first)

    frame = 0
    plan = [
        (700, 0), (10, 0x0008), (200, 0), (10, 0x4000), (400, 0),
        (10, 0x4000), (600, 0),
    ]
    for frames, buttons in plan:
        send(f"step {frames} {buttons:x}")
        resp = readline()
        print("plan:", resp)

    for _ in range(60):
        # Alterna Cross (0x4000) para confirmar avisos ("continuar sin
        # tarjeta") y menús, y suelta el botón para que el juego vea el edge.
        send("step 30 4000")
        readline()
        send("step 30 0")
        resp = readline()
        if not resp.startswith("frame"):
            print("resp inesperada:", resp)
            break
        frame = int(resp.split()[1])
        if frame % 300 == 0 or frame >= 1800:
            vals = {}
            for addr in (0x7759C, 0x775A4, 0x78984, 0x78188, 0x7818C, 0x78190,
                         0x1FFFF0, 0x1FFFF4, 0x1FFFF8):
                send(f"peek {addr:x}")
                vals[addr] = readline()
            print(
                f"f={frame} state={vals[0x7759C]} cb={vals[0x78984]} "
                f"prog={vals[0x7818C]} loop98={vals[0x1FFFF0]} loopB8={vals[0x1FFFF4]} lastv={vals[0x1FFFF8]}"
            )
            if vals[0x7759C] not in ("6", "b", "2"):
                print("TRANSICION a estado", vals[0x7759C])
                break
        if frame >= 14000:
            break

    send("quit")
    proc.wait(timeout=20)
    log.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
