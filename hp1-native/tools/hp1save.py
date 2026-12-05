#!/usr/bin/env python3
"""Guardado de PC para HP1 sobre el estado del juego.

Formato (plan D de GOAL.md):
  saves/slotN.hpsave   JSON con metadatos + blob base64 de 0x580 bytes
  - bloque de estado: 0x82404..0x82984
  - tupla de localizacion: 0x7B5E8, 0x7B5DC, 0x7D338, 0x7C800
  - estado principal/guardado: 0x7759C, 0x775A4

Usa el driver lockstep (`PS1_STEP`) para leer/escribir RAM en un VBlank fijo.
No necesita la memory card; para saltar el aviso de tarjeta se puede arrancar
con `--boot-level 4000` (HP1_BOOT_LEVEL), que fuerza el estado 3.

Ejemplos:
  python3 tools/hp1save.py save --slot 1 --boot-level 4000 --frame 6000
  python3 tools/hp1save.py load --slot 1 --boot-level 4000 --frame 6000
  python3 tools/hp1save.py info --slot 1
"""
from __future__ import annotations

import argparse
import base64
import hashlib
import json
import os
import sys
import time
from datetime import datetime, timezone

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ps1play  # noqa: E402
from ps1play import Player  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SAVE_DIR = os.path.join(ROOT, "saves")
STATE_ADDR = 0x82404
STATE_SIZE = 0x580
TUPLE = (0x7B5E8, 0x7B5DC, 0x7D338, 0x7C800)
MAIN_STATE = 0x7759C
SAVED_STATE = 0x775A4
WORK_DIR = os.path.join(ROOT, "local/ps1recomp/build/dbg/hp1save")


def now_iso() -> str:
    return datetime.now(timezone.utc).astimezone().isoformat(timespec="seconds")


def read_block(p: Player, addr: int, size: int) -> bytes:
    out = bytearray()
    for off in range(0, size, 4):
        out += int(p.peek(addr + off)).to_bytes(4, "little")
    return bytes(out)


def write_block(p: Player, addr: int, data: bytes) -> None:
    if len(data) % 4:
        data = data + b"\0" * (4 - len(data) % 4)
    for off in range(0, len(data), 4):
        p.poke(addr + off, int.from_bytes(data[off:off + 4], "little"))


def save_path(slot: int) -> str:
    return os.path.join(SAVE_DIR, f"slot{slot}.hpsave")


def load_meta(slot: int) -> dict:
    path = save_path(slot)
    with open(path, "r", encoding="utf-8") as f:
        return json.load(f)


def do_save(args: argparse.Namespace) -> int:
    os.makedirs(SAVE_DIR, exist_ok=True)
    ps1play.ENV.pop("PS1_CARD", None)
    ps1play.ENV.pop("PS1_CARD_WAIT_READY", None)
    ps1play.ENV.pop("PS1_CARD_TRACE", None)
    if args.boot_level:
        ps1play.ENV["HP1_BOOT_LEVEL"] = str(args.boot_level)
        ps1play.ENV.setdefault(
            "PS1_INPUT_SCRIPT", "700:start,950:cross,1400:cross")
    if args.force_transition:
        ps1play.ENV["HP1_FORCE_TRANSITION"] = "1"
        ps1play.ENV.setdefault(
            "PS1_INPUT_SCRIPT", "700:start,950:cross,1400:cross")
    p = Player(args.dir)
    try:
        p.advance(args.frame)
        blob = read_block(p, STATE_ADDR, STATE_SIZE)
        level = {f"f{i}": p.peek(a) for i, a in enumerate(TUPLE)}
        main_state = p.peek(MAIN_STATE)
        saved_state = p.peek(SAVED_STATE)
        digest = hashlib.sha256(blob).hexdigest()
        created = now_iso()
        path = save_path(args.slot)
        play_time = 0
        if os.path.exists(path):
            try:
                old = load_meta(args.slot)
                created = old.get("created_at", created)
                play_time = int(old.get("play_time_ms", 0))
            except Exception:
                pass
        meta = {
            "format": 1,
            "slot": args.slot,
            "created_at": created,
            "updated_at": now_iso(),
            "frame": p.frame,
            "play_time_ms": play_time,
            "level": level,
            "main_state": main_state,
            "saved_state": saved_state,
            "state_size": STATE_SIZE,
            "sha256": digest,
            "state_b64": base64.b64encode(blob).decode("ascii"),
        }
        with open(path, "w", encoding="utf-8") as f:
            json.dump(meta, f, ensure_ascii=False, indent=2)
        print(f"guardado slot {args.slot} frame {p.frame}: {path}")
        print(f"  sha256={digest} level={level} main={main_state} saved={saved_state}")
        p.shot(f"save_slot{args.slot}")
    finally:
        p.close()
    return 0


def do_load(args: argparse.Namespace) -> int:
    meta = load_meta(args.slot)
    if meta.get("format") != 1:
        raise SystemExit("formato de guardado no soportado")
    blob = base64.b64decode(meta["state_b64"])
    if len(blob) != meta.get("state_size", STATE_SIZE):
        raise SystemExit("tamano de estado incorrecto")
    digest = hashlib.sha256(blob).hexdigest()
    if digest != meta.get("sha256"):
        raise SystemExit(f"checksum incorrecto: {digest} != {meta.get('sha256')}")
    ps1play.ENV.pop("PS1_CARD", None)
    ps1play.ENV.pop("PS1_CARD_WAIT_READY", None)
    ps1play.ENV.pop("PS1_CARD_TRACE", None)
    if args.boot_level:
        ps1play.ENV["HP1_BOOT_LEVEL"] = str(args.boot_level)
        ps1play.ENV.setdefault(
            "PS1_INPUT_SCRIPT", "700:start,950:cross,1400:cross")
    if args.force_transition:
        ps1play.ENV["HP1_FORCE_TRANSITION"] = "1"
        ps1play.ENV.setdefault(
            "PS1_INPUT_SCRIPT", "700:start,950:cross,1400:cross")
    p = Player(args.dir)
    try:
        p.advance(args.frame)
        before = hashlib.sha256(read_block(p, STATE_ADDR, STATE_SIZE)).hexdigest()
        write_block(p, STATE_ADDR, blob)
        for key, addr in zip(("f0", "f1", "f2", "f3"), TUPLE):
            p.poke(addr, int(meta["level"][key]))
        p.poke(MAIN_STATE, int(meta.get("main_state", 0)))
        p.poke(SAVED_STATE, int(meta.get("saved_state", 0)))
        after = hashlib.sha256(read_block(p, STATE_ADDR, STATE_SIZE)).hexdigest()
        print(f"cargado slot {args.slot} frame {p.frame}")
        print(f"  antes={before[:16]} despues={after[:16]} esperado={meta['sha256'][:16]}")
        if after != meta["sha256"]:
            print("AVISO: el estado leido no coincide con el guardado")
        p.shot(f"load_slot{args.slot}_immediate")
        p.advance(args.frame + 120)
        p.shot(f"load_slot{args.slot}")
        p.state()
    finally:
        p.close()
    return 0


def do_info(args: argparse.Namespace) -> int:
    meta = load_meta(args.slot)
    blob = base64.b64decode(meta["state_b64"])
    print(f"slot {meta.get('slot')} format {meta.get('format')}")
    print(f"  creado:   {meta.get('created_at')}")
    print(f"  actualizado: {meta.get('updated_at')}")
    print(f"  frame:    {meta.get('frame')}")
    print(f"  level:    {meta.get('level')}")
    print(f"  main/saved: {meta.get('main_state')}/{meta.get('saved_state')}")
    print(f"  bytes:    {len(blob)}")
    print(f"  sha256:   {meta.get('sha256')}")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("command", choices=("save", "load", "info"))
    ap.add_argument("--slot", type=int, default=1)
    ap.add_argument("--frame", type=int, default=6000)
    ap.add_argument("--boot-level", type=int, default=0)
    ap.add_argument("--force-transition", action="store_true")
    ap.add_argument("--dir", default=WORK_DIR)
    args = ap.parse_args()
    if args.command == "save":
        return do_save(args)
    if args.command == "load":
        return do_load(args)
    return do_info(args)


if __name__ == "__main__":
    raise SystemExit(main())
