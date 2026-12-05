#!/usr/bin/env python3
"""Driver lockstep para probar HP1 con tarjeta y input automatizado.

Arranca ps1Runtime en modo PS1_STEP, avanza por VBlanks exactos y puede
pulsar botones, leer memoria y volcar VRAM.  Sirve para seleccionar los
mensajes de tarjeta (Sí/No) sin depender del teclado ni del foco de la ventana.

Uso:
    python3 tools/ps1play.py
    python3 tools/ps1play.py --actions "700:start,950:cross,1400:cross,1900:left,2000:cross"
    python3 tools/ps1play.py --shot-at 1800,2100,2400

Los PPM se escriben en local/ps1recomp/build/dbg/ps1play/ y se convierten a
PNG con ImageMagick si está disponible.
"""
from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
VENDOR = os.path.join(ROOT, "local/vendor/ps1-recomp")
RUNTIME = os.path.join(VENDOR, "build/ps1Runtime/ps1Runtime")
CFG = os.path.join(ROOT, "ps1recomp/hp1_runtime_loader.toml")
DIR = os.path.join(ROOT, "local/ps1recomp/build/dbg/ps1play")

BUTTONS = {
    "select": 0x0001,
    "start": 0x0008,
    "up": 0x0010,
    "right": 0x0020,
    "down": 0x0040,
    "left": 0x0080,
    "l2": 0x0100,
    "r2": 0x0200,
    "l1": 0x0400,
    "r1": 0x0800,
    "triangle": 0x1000,
    "circle": 0x2000,
    "cross": 0x4000,
    "square": 0x8000,
}

ENV = {
    "PS1_CARD": "1",
    "PS1_CARD_WAIT_READY": "1",
    "HP1_SKIP_CDINIT": "1",
    "HP1_PRELOAD_OVERLAY_DIR": "1",
    "HP1_FORCE_AUDIO_CONSUME": "1",
    "HP1_RING_FILL": "1",
    "HP1_MOVIE_ZERO_LBA": "241521",
    "HP1_TICK_TIMER": "1",
    "HP1_PAD_BRIDGE": "1",
    "PS1_DISPATCH_PERMISSIVE": "1",
}


class Player:
    def __init__(self, directory: str) -> None:
        self.dir = os.path.abspath(directory)
        os.makedirs(self.dir, exist_ok=True)
        for name in ("obs", "cmd"):
            path = os.path.join(self.dir, name)
            if os.path.exists(path):
                os.unlink(path)
            os.mkfifo(path)
        env = os.environ.copy()
        env.update(ENV)
        env["PS1_STEP"] = self.dir
        self.log = open(os.path.join(self.dir, "runtime.log"), "w")
        self.proc = subprocess.Popen(
            [RUNTIME, "--config", CFG],
            cwd=ROOT, env=env, stdout=self.log, stderr=self.log,
        )
        self.obs = os.fdopen(
            os.open(os.path.join(self.dir, "obs"), os.O_RDWR), "r", buffering=1
        )
        self.cmd = os.fdopen(
            os.open(os.path.join(self.dir, "cmd"), os.O_RDWR), "w", buffering=1
        )
        self.frame = 0
        hello = self.obs.readline().strip()
        if hello.startswith("frame "):
            self.frame = int(hello.split()[1])
        print(f"hello: {hello}")

    def send(self, line: str) -> str:
        self.cmd.write(line + "\n")
        return self.obs.readline().strip()

    def advance(self, target: int, mask: int = 0) -> None:
        if target > self.frame:
            resp = self.send(f"step {target - self.frame:x} {mask:x}")
            if resp.startswith("frame "):
                self.frame = int(resp.split()[1])
            else:
                print(f"respuesta inesperada: {resp}")
            print(f"frame {self.frame}")

    def press(self, button: str, hold: int = 4) -> None:
        mask = BUTTONS[button]
        first = self.send(f"step {hold:x} {mask:x}")
        second = self.send(f"step {hold:x} 0")
        if second.startswith("frame "):
            self.frame = int(second.split()[1])
        elif first.startswith("frame "):
            self.frame = int(first.split()[1])
        print(f"press {button} @ frame {self.frame}")

    def peek(self, addr: int) -> int:
        return int(self.send(f"peek {addr:x}"), 16)

    def hash(self, addr: int, length: int) -> int:
        return int(self.send(f"hash {addr:x} {length:x}"), 16)

    def poke(self, addr: int, value: int) -> None:
        resp = self.send(f"poke {addr:x} {value:x}")
        if resp != "ok":
            print(f"poke 0x{addr:X} -> {resp}")

    def shot(self, name: str) -> str:
        ppm = os.path.join(self.dir, name + ".ppm")
        resp = self.send(f"shot {ppm}")
        png = ppm[:-4] + ".png"
        if resp == "ok" and shutil.which("magick"):
            subprocess.run(["magick", ppm, png], check=False,
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        print(f"shot {name}: {resp} -> {png}")
        return ppm

    def state(self) -> None:
        print(
            "state: main=0x{:X} card1=0x{:X} card2=0x{:X} "
            "flags={:X},{:X},{:X},{:X},{:X},{:X},{:X},{:X}".format(
                self.peek(0x7759C), self.peek(0x88308), self.peek(0x88318),
                *[self.peek(a) for a in range(0x88378, 0x88398, 4)]
            )
        )

    def close(self) -> None:
        try:
            self.send("quit")
        except Exception:
            pass
        try:
            self.proc.wait(timeout=20)
        except subprocess.TimeoutExpired:
            self.proc.kill()
        self.log.close()


def parse_actions(spec: str) -> list[tuple[int, str]]:
    out: list[tuple[int, str]] = []
    for item in spec.split(","):
        item = item.strip()
        if not item:
            continue
        frame, _, button = item.partition(":")
        if not button:
            raise SystemExit(f"acción inválida: {item!r}")
        out.append((int(frame), button))
    return out


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument(
        "--actions",
        default="700:start,950:cross,1400:cross,1900:left,2000:cross",
        help="frame:boton separados por comas",
    )
    ap.add_argument(
        "--shot-at",
        default="1800,2100,2400",
        help="frames en los que volcar VRAM, separados por comas",
    )
    ap.add_argument(
        "--dir",
        default=DIR,
        help="directorio de trabajo (FIFOs, log y capturas)",
    )
    ap.add_argument(
        "--no-card",
        action="store_true",
        help="arranca sin tarjeta (para probar el camino 'continuar sin guardar')",
    )
    ap.add_argument(
        "--hold",
        type=int,
        default=4,
        help="frames que se mantiene cada botón (por defecto 4)",
    )
    ap.add_argument(
        "--wait-state",
        type=lambda s: int(s, 0),
        default=None,
        help="espera a que 0x7759C valga este valor antes de --then",
    )
    ap.add_argument(
        "--wait-from",
        type=lambda s: int(s, 0),
        default=0,
        help="frame desde el que se empieza a sondear --wait-state",
    )
    ap.add_argument(
        "--then",
        default="",
        help="acciones tras detectar el estado: boton@offset,boton@offset",
    )
    ap.add_argument(
        "--shot-after",
        default="",
        help="capturas por offset tras detectar el estado",
    )
    args = ap.parse_args()
    if args.no_card:
        for key in ("PS1_CARD", "PS1_CARD_WAIT_READY", "PS1_CARD_TRACE",
                    "PS1_CARD_ONE"):
            ENV.pop(key, None)
    actions = parse_actions(args.actions)
    shots = [int(x) for x in args.shot_at.split(",") if x.strip()]

    events: list[tuple[int, str, str]] = []
    for f, b in actions:
        events.append((f, "press", b))
    for f in shots:
        events.append((f, "shot", f"shot_{f:05d}"))
    events.sort()

    p = Player(args.dir)
    try:
        for f, kind, arg in events:
            p.advance(f)
            if kind == "press":
                p.press(arg, hold=args.hold)
            else:
                p.shot(arg)
                p.state()
        p.advance(max(events[-1][0] + 300, p.frame + 120))
        p.shot("final")
        p.state()
    finally:
        p.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
