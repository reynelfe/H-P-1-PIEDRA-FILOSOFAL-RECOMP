#!/usr/bin/env python3
"""Post-proceso local para el PoC de overlays de PS1Recomp.

El emisor de overlays nombra las funciones `overlay_<name>__<addr>` pero las
llamadas directas usan `func_<addr>`. Este script añade envoltorios para que
compilen. Las direcciones que no son funciones de overlay ni del loader se
convierten en stubs que llaman a `recomp_dispatch` (fallo visible, no silencio).

Además, las funciones `libcd` del overlay que el runtime ya implementa en HLE
se sustituyen por `psyq_dispatch`, para no mezclar el estado nativo del juego
con el estado HLE (causa de los `CD timeout`).

Uso:
    python3 ps1recomp/fix_overlay_names.py <entrada.cpp> <salida.cpp> \
        [hle_map.tsv] [libcd_map.tsv]
"""
import os
import re
import sys
from pathlib import Path

# Nombres libcd que el runtime HLE implementa (psyq_libcd.cpp).  Las funciones
# puras (_cmp, CdPosToInt, CdIntToPos) y el streaming XA (St*) siguen nativas.
SUPPORTED_LIBCD = {
    "libcd_CdControl",
    "libcd_CdControlB",
    "libcd_CdControlF",
    "libcd_CdDataCallback",
    "libcd_CdGetSector",
    "libcd_CdInit",
    "libcd_CdRead",
    "libcd_CdReadBreak",
    "libcd_CdReadCallback",
    "libcd_CdReadSync",
    "libcd_CdReady",
    "libcd_CdReadyCallback",
    "libcd_CdSync",
    "libcd_CD_cw",
    "libcd_CD_datasync",
    "libcd_CD_flush",
    "libcd_CD_getsector",
    "libcd_CD_init",
    "libcd_CD_initvol",
    # libcd_CD_ready se deja nativa: el HLE no invoca el callback de usuario
    # (0x10C970), que es quien marca el fin de la lectura del anillo.
    "libcd_CD_sync",
    "libcd_StSetMask",
}


def read_map(path: str | None) -> dict[int, str]:
    mapping: dict[int, str] = {}
    if not path:
        return mapping
    for line in Path(path).read_text().splitlines():
        line = line.strip()
        if not line:
            continue
        addr, name = line.split("\t", 1)
        mapping[int(addr, 16)] = name
    return mapping


def replace_function_body(src: str, fname: str, dispatch_name: str) -> tuple[str, bool]:
    marker = f"void {fname}(uint8_t* rdram, recomp_context* ctx) {{"
    if marker not in src:
        return src, False
    start = src.index(marker)
    brace = src.index("{", start)
    depth = 0
    end = None
    for i in range(brace, len(src)):
        c = src[i]
        if c == "{":
            depth += 1
        elif c == "}":
            depth -= 1
            if depth == 0:
                end = i + 1
                break
    if end is None:
        return src, False
    new = (
        f"void {fname}(uint8_t* rdram, recomp_context* ctx) {{\n"
        f'    psyq_dispatch("{dispatch_name}", ctx);\n'
        f"}}"
    )
    return src[:start] + new + src[end:], True


def main() -> int:
    if len(sys.argv) < 3:
        print(__doc__)
        return 1
    src = Path(sys.argv[1]).read_text()
    out = Path(sys.argv[2])
    hle = read_map(sys.argv[3] if len(sys.argv) >= 4 else None)
    libcd = read_map(sys.argv[4] if len(sys.argv) >= 5 else None)

    overlay_addrs = set(
        re.findall(r"void overlay_[A-Za-z0-9_]+__([0-9A-F]{8})\(", src)
    )
    defined = set(
        re.findall(r"void (func_[0-9A-F]{8})\(uint8_t\* rdram, recomp_context\* ctx\)", src)
    )
    calls = set(re.findall(r"\b(func_[0-9A-F]{8})\(", src))

    decls = []
    defs = []
    wrappers = 0
    stubs = 0
    for name in sorted(calls):
        if name in defined:
            continue
        addr = name[len("func_"):]
        decls.append(f"void {name}(uint8_t* rdram, recomp_context* ctx);\n")
        libcd_name = libcd.get(int(addr, 16))
        if libcd_name in SUPPORTED_LIBCD:
            defs.append(
                f"void {name}(uint8_t* rdram, recomp_context* ctx) "
                f'{{ psyq_dispatch("{libcd_name}", ctx); }}\n'
            )
            stubs += 1
        elif addr in overlay_addrs:
            defs.append(
                f"void {name}(uint8_t* rdram, recomp_context* ctx) "
                f"{{ overlay_EURO2__{addr}(rdram, ctx); }}\n"
            )
            wrappers += 1
        elif int(addr, 16) in hle:
            defs.append(
                f"void {name}(uint8_t* rdram, recomp_context* ctx) "
                f'{{ psyq_dispatch("{hle[int(addr, 16)]}", ctx); }}\n'
            )
            stubs += 1
        else:
            defs.append(
                f"void {name}(uint8_t* rdram, recomp_context* ctx) "
                f"{{ recomp_dispatch(rdram, ctx, 0x{addr}); }}\n"
            )
            stubs += 1

    # Declaración temprana del overlay para el salto del __start.
    early_decl = "void overlay_EURO2__0005B274(uint8_t* rdram, recomp_context* ctx);\n"
    recomp_marker = "void recomp_dispatch(uint8_t* rdram, recomp_context* ctx, uint32_t addr);\n"
    if recomp_marker in src:
        # Inserción temprana: la declaración del generador aparece más abajo,
        # después de __start, y C++ exige verla antes de la llamada.
        src = src.replace(
            recomp_marker,
            recomp_marker + early_decl +
                'extern "C" void hp1_preload_potter_dir();\n'
                'extern "C" void hp1_preload_overlay_dir();\n'
                'extern "C" void hp1_cd_fill_ring(uint32_t, uint32_t);\n'
                'extern "C" void hp1_note_open(const char *);\n'
                'extern "C" void hp1_overlay_read_fast(recomp_context *);\n'
                'extern std::string g_hp1MemberName;\n'
                'extern "C" int hp1_overlay_lookup(const char*);\n',
            1,
        )

    # PoC HP1: saltar la inicialización del file system del loader para probar
    # la ruta directa al Exec de EURO2.GAM.
    cdinit_marker = "void func_00100470(uint8_t* rdram, recomp_context* ctx) {\n"
    if cdinit_marker in src:
        src = src.replace(
            cdinit_marker,
            cdinit_marker
            + '    if (std::getenv("HP1_SKIP_CDINIT")) {\n'
            + '        fmt::print("[PoC] skip CD init\\n");\n'
            + "        return;\n"
            + "    }\n",
            1,
        )

    # El main usa r17 como flag de "file system listo".  Al saltar la init,
    # forzarlo para que no imprima "Loaded Failed".
    main_flag_marker = "void func_0010014C(uint8_t* rdram, recomp_context* ctx) {\n"
    if main_flag_marker in src:
        src = src.replace(
            main_flag_marker,
            main_flag_marker
            + '    if (std::getenv("HP1_SKIP_CDINIT")) {\n'
            + "        hp1_preload_potter_dir();\n"
            + "        ctx->r17 = 1;\n"
            + "    }\n",
            1,
        )

    # PoC HP1: saltar la pantalla de carga del loader para probar la ruta
    # directa al Exec de EURO2.GAM.
    loading_marker = "void func_00100F78(uint8_t* rdram, recomp_context* ctx) {\n"
    if loading_marker in src:
        src = src.replace(
            loading_marker,
            loading_marker
            + '    if (std::getenv("HP1_SKIP_CDINIT")) hp1_preload_potter_dir();\n'
            + '    if (std::getenv("HP1_SKIP_LOADING")) {\n'
            + '        fmt::print("[PoC] skip loading frame\\n");\n'
            + "        return;\n"
            + "    }\n",
            1,
        )

    # Traza del lector del anillo (FUN_001007e0): tamano pedido, estado de los
    # indices y bytes que quedan al salir.  Solo con HP1_TRACE_READER=1.
    reader_marker = "void func_001007E0(uint8_t* rdram, recomp_context* ctx) {\n"
    if reader_marker in src:
        src = src.replace(
            reader_marker,
            reader_marker
            + '    if (std::getenv("HP1_TRACE_READER")) {\n'
            + '        fmt::print("[READER] enter size={} d898={} d8a0={} d8b4={} d8c8={} d8c4={}\\n",\n'
            + "                   ctx->r5, MEM_READ32(ctx, ctx->r28 + 692),\n"
            + "                   MEM_READ32(ctx, ctx->r28 + 700),\n"
            + "                   MEM_READ32(ctx, ctx->r28 + 720),\n"
            + "                   MEM_READ32(ctx, ctx->r28 + 740),\n"
            + "                   MEM_READ32(ctx, ctx->r28 + 736));\n"
            + "    }\n",
            1,
        )
        exit_marker = "L_001009F0:\n"
        if exit_marker in src:
            src = src.replace(
                exit_marker,
                exit_marker
                + '    if (std::getenv("HP1_TRACE_READER")) {\n'
                + '        fmt::print("[READER] exit rem={} d8a0={} d8b4={} d8c8={}\\n",\n'
                + "                   ctx->r16, MEM_READ32(ctx, ctx->r28 + 700),\n"
                + "                   MEM_READ32(ctx, ctx->r28 + 720),\n"
                + "                   MEM_READ32(ctx, ctx->r28 + 740));\n"
                + "    }\n",
                1,
            )
        for label, tag in (("L_00100880:\n", "start"), ("L_001008A0:\n", "wait")):
            if label in src:
                src = src.replace(
                    label,
                    label
                    + '    if (std::getenv("HP1_TRACE_READER")) {\n'
                    + f'        fmt::print("[READER] {tag} v0={{}} d898={{}} d8a0={{}} d8b4={{}} d8c8={{}} d8c4={{}}\\n",\n'
                    + "                   static_cast<uint32_t>(ctx->r2),\n"
                    + "                   MEM_READ32(ctx, ctx->r28 + 692),\n"
                    + "                   MEM_READ32(ctx, ctx->r28 + 700),\n"
                    + "                   MEM_READ32(ctx, ctx->r28 + 720),\n"
                    + "                   MEM_READ32(ctx, ctx->r28 + 740),\n"
                    + "                   MEM_READ32(ctx, ctx->r28 + 736));\n"
                    + "    }\n",
                    1,
                )

    # Workaround PoC: inyectar la tabla POTTER.DIR en el open de miembro del
    # overlay (overlay_EURO2__00010AF8).  Debe ocurrir despues de que el
    # __start del overlay limpie su BSS.
    ov_open_marker = (
        "void overlay_EURO2__00010AF8(uint8_t* rdram, recomp_context* ctx) {\n"
    )
    if ov_open_marker in src:
        src = src.replace(
            ov_open_marker,
            ov_open_marker
            + '    {\n'
            + "        std::string _n;\n"
            + "        for (int _i = 0; _i < 64; ++_i) {\n"
            + "            char _c = static_cast<char>(MEM_READ8(ctx, ctx->r4 + _i));\n"
            + "            if (!_c) break;\n"
            + "            _n += _c;\n"
            + "        }\n"
            + "        hp1_note_open(_n.c_str());\n"
            + '        fmt::print("[OPEN] RA=0x{:08X} \'{}\' -> idx={}\\n",\n'
            + "                   static_cast<uint32_t>(ctx->r31), _n,\n"
            + "                   hp1_overlay_lookup(_n.c_str()));\n"
            + "    }\n"
            + '    if (std::getenv("HP1_PRELOAD_OVERLAY_DIR"))\n'
            + "        hp1_preload_overlay_dir();\n",
            1,
        )

    # Diagnostico por etapas del open de miembro del overlay (0x10AF8).
    ov_open_fn = "void overlay_EURO2__00010AF8(uint8_t* rdram, recomp_context* ctx) {\n"
    if ov_open_fn in src:
        stages = [
            ("    ctx->r31 = 0x00010B44; overlay_EURO2__0005C04C(rdram, ctx);\n",
             '    if (std::getenv("HP1_TRACE_OPEN_STAGE"))\n'
             '        fmt::print("[OPEN-STAGE] 1-basename ret=0x{:08X} r18=0x{:08X}\\n",\n'
             '                   static_cast<uint32_t>(ctx->r2), static_cast<uint32_t>(ctx->r18));\n'),
            ("L_00010B9C:\n",
             '    if (std::getenv("HP1_TRACE_OPEN_STAGE"))\n'
             '        fmt::print("[OPEN-STAGE] 2-dirlookup idx={} count={}\\n",\n'
             '                   static_cast<uint32_t>(ctx->r16),\n'
             '                   static_cast<uint32_t>(MEM_READ32(ctx, ctx->r28 + 5536)));\n'),
            ("    ctx->r31 = 0x00010BCC; overlay_EURO2__0005CB6C(rdram, ctx);\n",
             '    if (std::getenv("HP1_TRACE_OPEN_STAGE"))\n'
             '        fmt::print("[OPEN-STAGE] 3-lba calc lo=0x{:08X} hi=0x{:08X} cur=0x{:08X}\\n",\n'
             '                   static_cast<uint32_t>(MEM_READ32(ctx, ctx->r28 + 5488)),\n'
             '                   static_cast<uint32_t>(MEM_READ32(ctx, ctx->r28 + 5484)),\n'
             '                   static_cast<uint32_t>(MEM_READ32(ctx, ctx->r28 + 5492)));\n'),
            ("L_00010C1C:\n",
             '    if (std::getenv("HP1_TRACE_OPEN_STAGE"))\n'
             '        fmt::print("[OPEN-STAGE] 4-newpos target=0x{:08X} cur=0x{:08X}\\n",\n'
             '                   static_cast<uint32_t>(ctx->r3),\n'
             '                   static_cast<uint32_t>(MEM_READ32(ctx, ctx->r28 + 5492)));\n'),
            ("L_00010C48:\n",
             '    if (std::getenv("HP1_TRACE_OPEN_STAGE")) {\n'
             '        static long _s5 = 0;\n'
             '        if ((_s5++ & 0x3FF) == 0)\n'
             '            fmt::print("[OPEN-STAGE] 5-setmode retries={}\\n", _s5);\n'
             '    }\n'),
            ("L_00010C80:\n",
             '    if (std::getenv("HP1_TRACE_OPEN_STAGE"))\n'
             '        fmt::print("[OPEN-STAGE] 6-callbacks done\\n");\n'),
        ]
        for needle, code in stages:
            if needle in src:
                src = src.replace(needle, needle + code, 1)
            else:
                print("stage anchor missing:", needle.strip()[:40])

    # Diagnostico: identificar quien llama al halt (while(1)) del overlay.
    halt_marker = "void overlay_EURO2__0001108C(uint8_t* rdram, recomp_context* ctx) {\n"
    if halt_marker in src:
        src = src.replace(
            halt_marker,
            halt_marker
            + '    if (std::getenv("HP1_TRACE_HALT"))\n'
            + '        fmt::print("[HALT] ra=0x{:08X} a0=0x{:08X}\\n",\n'
            + "                   static_cast<uint32_t>(ctx->r31),\n"
            + "                   static_cast<uint32_t>(ctx->r4));\n",
            1,
        )

    # Diagnostico: estado del secuenciador de audio en FUN_00046DE4.
    spu_marker = "void overlay_EURO2__00046DE4(uint8_t* rdram, recomp_context* ctx) {\n"
    if spu_marker in src:
        src = src.replace(
            spu_marker,
            spu_marker
            + '    static const bool _spuTrace = std::getenv("HP1_TRACE_SPU") != nullptr;\n'
            + '    if (_spuTrace) {\n'
            + "        const uint32_t _c = static_cast<uint32_t>(ctx->r4);\n"
            + '        fmt::print("[SPU] ctx=0x{:08X} pending={} cur=0x{:08X} '
            + 'last=0x{:08X}\\n", _c,\n'
            + "                   MEM_READ32(ctx, _c + 0x34),\n"
            + "                   MEM_READ32(ctx, _c + 0x38),\n"
            + "                   MEM_READ32(ctx, _c + 0x3c));\n"
            + "    }\n",
            1,
        )
        spu_exit_marker = (
            "void overlay_EURO2__00046DE4(uint8_t* rdram, recomp_context* ctx) {\n"
        )
        # Forzar "listo" cuando no hay bloques pendientes (experimento).
        old_tail = (
            "    ctx->r2 = ctx->r2 ^ ctx->r3;\n"
            "    ctx->r2 = ((uint32_t)(ctx->r2) < 1) ? 1 : 0;\n"
        )
        new_tail = (
            "    ctx->r2 = ctx->r2 ^ ctx->r3;\n"
            "    ctx->r2 = ((uint32_t)(ctx->r2) < 1) ? 1 : 0;\n"
            + '    static const bool _skipSpuWait =\n'
            + '        std::getenv("HP1_SKIP_SPU_WAIT") != nullptr;\n'
            + '    if (_skipSpuWait &&\n'
            + "        MEM_READ32(ctx, static_cast<uint32_t>(ctx->r16) + 0x34) == 0)\n"
            + "        ctx->r2 = 1;\n"
        )
        if old_tail in src:
            src = src.replace(old_tail, new_tail, 1)

    # PoC: el generador no inserta yield en el bucle de espera del audio
    # (L_0004A8C8 de FUN_0004A744).  Sin drain, el vblank se congela, el
    # VSyncCallback no corre y el tick del secuenciador nunca avanza `cur`.
    wait_loop = (
        "      if ((int32_t)(_ds_r2) != (int32_t)((int32_t)0)) goto L_0004AB78;\n"
        "    }\n"
        "    // NOP // delay slot\n"
        "    goto L_0004A8C8;\n"
    )
    wait_loop_new = (
        "      if ((int32_t)(_ds_r2) != (int32_t)((int32_t)0)) goto L_0004AB78;\n"
        "    }\n"
        "    // NOP // delay slot\n"
        "    if (ctx->bios) ctx->bios->drainPendingCallbacks();\n"
        "    goto L_0004A8C8;\n"
    )
    if wait_loop in src:
        src = src.replace(wait_loop, wait_loop_new, 1)

    # Diagnostico: argumentos del sprintf.
    spf_marker = "void overlay_EURO2__0005B7AC(uint8_t* rdram, recomp_context* ctx) {\n"
    if spf_marker in src:
        src = src.replace(
            spf_marker,
            spf_marker
            + '    if (std::getenv("HP1_TRACE_SPRINTF"))\n'
            + '        fmt::print("[SPRINTF] dst=0x{:08X} fmt=0x{:08X} a2={} '
            + 'a3={} ra=0x{:08X}\\n",\n'
            + "                   static_cast<uint32_t>(ctx->r4),\n"
            + "                   static_cast<uint32_t>(ctx->r5),\n"
            + "                   static_cast<int32_t>(ctx->r6),\n"
            + "                   static_cast<int32_t>(ctx->r7),\n"
            + "                   static_cast<uint32_t>(ctx->r31));\n",
            1,
        )

    # Diagnostico: resultado del sprintf al terminar.
    spf_end = "void overlay_EURO2__0005BFF8(uint8_t* rdram, recomp_context* ctx) {\n"
    if spf_end in src:
        src = src.replace(
            spf_end,
            spf_end
            + '    if (std::getenv("HP1_TRACE_SPRINTF")) {\n'
            + "        std::string _s;\n"
            + "        for (int _i = 0; _i < 24; ++_i) {\n"
            + "            char _c = static_cast<char>(MEM_READ8(ctx, static_cast<uint32_t>(ctx->r20) + _i));\n"
            + "            if (!_c) break;\n"
            + "            _s += _c;\n"
            + "        }\n"
            + '        fmt::print("[SPRINTF] done dst=0x{:08X} result=\'{}\'\\n",\n'
            + "                   static_cast<uint32_t>(ctx->r20), _s);\n"
            + "    }\n",
            1,
        )

    # G1: llenar el anillo del overlay en su read callback (INT1).
    ring_marker = "void overlay_EURO2__00010950(uint8_t* rdram, recomp_context* ctx) {\n"
    if ring_marker in src and 'HP1_RING_FILL' not in src:
        src = src.replace(
            ring_marker,
            ring_marker
            + '    if (std::getenv("HP1_RING_FILL"))\n'
            + "        hp1_cd_fill_ring(0x00077700u, MEM_READ32(ctx, ctx->r28 + 5532));\n",
            1,
        )

    # G3: detectar saltos atras en la VM.
    jmp_marker = "    ctx->r3 = ctx->r5 & 0xFFFF;\n"
    if jmp_marker in src and 'HP1_TRACE_VMJMP' not in src:
        src = src.replace(
            jmp_marker,
            jmp_marker
            + '    static const bool _vmJmp = std::getenv("HP1_TRACE_VMJMP") != nullptr;\n'
            + "    if (_vmJmp) {\n"
            + "        static uint32_t _prevPc = 0;\n"
            + "        static uint32_t _prevOp = 0;\n"
            + "        const uint32_t _pc = MEM_READ32(ctx, static_cast<uint32_t>(ctx->r16) + 0) - 4;\n"
            + "        if (_prevPc != 0 && _pc < _prevPc) {\n"
            + "            static long _m = 0;\n"
            + "            if (++_m <= 40)\n"
            + '                fmt::print("[VMJMP] 0x{:08X} -> 0x{:08X} (op_prev=0x{:04X}) op=0x{:04X} arg=0x{:04X}\\n",\n'
            + "                           _prevPc, _pc, _prevOp,\n"
            + "                           static_cast<uint32_t>(ctx->r5) & 0xFFFF,\n"
            + "                           static_cast<uint32_t>(ctx->r5) >> 16);\n"
            + "        }\n"
            + "        _prevPc = _pc;\n"
            + "        _prevOp = static_cast<uint32_t>(ctx->r5) & 0xFFFF;\n"
            + "    }\n",
            1,
        )

    # G3: opcodes reales de la VM (r5 = instruccion, r3 = opcode).
    vm_marker = "    ctx->r3 = ctx->r5 & 0xFFFF;\n"
    if vm_marker in src and 'HP1_TRACE_VM2' not in src:
        src = src.replace(
            vm_marker,
            vm_marker
            + '    static const bool _vmTrace2 = std::getenv("HP1_TRACE_VM2") != nullptr;\n'
            + "    if (_vmTrace2) {\n"
            + "        static long _n2 = 0;\n"
            + "        if (++_n2 <= 300)\n"
            + '            fmt::print("[VM2] #{} pc=0x{:08X} op=0x{:04X} arg=0x{:04X}\\n",\n'
            + "                       _n2, MEM_READ32(ctx, static_cast<uint32_t>(ctx->r16) + 0) - 4,\n"
            + "                       static_cast<uint32_t>(ctx->r5) & 0xFFFF,\n"
            + "                       static_cast<uint32_t>(ctx->r5) >> 16);\n"
            + "    }\n",
            1,
        )

    # G3: opcodes de la VM.
    vm_marker = "L_00036F1C:\n"
    if vm_marker in src and 'HP1_TRACE_VM' not in src:
        src = src.replace(
            vm_marker,
            vm_marker
            + '    static const bool _vmTrace = std::getenv("HP1_TRACE_VM") != nullptr;\n'
            + "    if (_vmTrace) {\n"
            + "        static long _n = 0;\n"
            + "        if (++_n <= 24) {\n"
            + "            const uint32_t _pc = MEM_READ32(ctx, static_cast<uint32_t>(ctx->r16) + 0);\n"
            + '            fmt::print("[VMDUMP] pc=0x{:08X}:", _pc);\n'
            + "            for (int _i = 0; _i < 8; ++_i)\n"
            + '                fmt::print(" {:08X}", MEM_READ32(ctx, _pc - 4 + _i * 4));\n'
            + '            fmt::print("\\n");\n'
            + "        }\n"
            + "        if (++_n <= 400)\n"
            + '            fmt::print("[VM] #{} pc=0x{:08X} op=0x{:04X} arg=0x{:04X} flag=0x{:X}\\n",\n'
            + "                       _n, MEM_READ32(ctx, static_cast<uint32_t>(ctx->r16) + 0),\n"
            + "                       MEM_READ32(ctx, MEM_READ32(ctx, static_cast<uint32_t>(ctx->r16) + 0) - 4) & 0xFFFF,\n"
            + "                       MEM_READ32(ctx, MEM_READ32(ctx, static_cast<uint32_t>(ctx->r16) + 0) - 4) >> 16,\n"
            + "                       MEM_READ32(ctx, static_cast<uint32_t>(ctx->r16) + 156));\n"
            + "    }\n",
            1,
        )

    # Rama de cambio de estado (0x10230): quien deja de entrar.
    for _fn in ("0005B38C", "0005B254", "0004C640", "0005B4BC"):
        _mk = ("void overlay_EURO2__" + _fn
               + "(uint8_t* rdram, recomp_context* ctx) {\n")
        if _mk in src and ("NEXT-" + _fn) not in src:
            src = src.replace(
                _mk,
                _mk
                + "    { // NEXT-" + _fn + "\n"
                + '      static const bool _x = std::getenv("HP1_TRACE_NEXT") != nullptr;\n'
                + "      if (_x) { static long _n = 0; ++_n;\n"
                + '        if (_n == 1 || (_n % 300) == 0) fmt::print("[NEXT] ' + _fn + ' n={} vsync={} state={}\\n",\n'
                + "                           _n, MEM_READ32(ctx, 0x00070A38),\n"
                + "                           MEM_READ32(ctx, 0x0007759C)); }\n"
                + "    }\n",
                1,
            )

    # Retorno de la entrada de estado (0x10140) y estado inmediato.
    _ret_call = "ctx->r31 = 0x00010148; CALL_INDIRECT_AT(ctx, ctx->r3, 0x00010140u);"
    if _ret_call in src and "HP1_TRACE_RET" not in src:
        src = src.replace(
            _ret_call,
            _ret_call
            + '\n    if (std::getenv("HP1_TRACE_RET")) { static long _n = 0;\n'
            + '      if (++_n <= 30) fmt::print("[RET] n={} vsync={} state={} slot=0x{:08X}\\n",\n'
            + "        _n, MEM_READ32(ctx, 0x00070A38), MEM_READ32(ctx, 0x0007759C),\n"
            + "        MEM_READ32(ctx, 0x00080000 - 11484)); }",
            1,
        )

    # Post-proceso de cambio de estado (0x10178..0x10198).
    if "HP1_TRACE_POST" not in src:
        for _ra, _fn in (("00010178", "00013128"), ("00010180", "00052F14"),
                         ("00010188", "000231D0"), ("00010190", "0004DAB8"),
                         ("00010198", "00013C1C")):
            _l = ("ctx->r31 = 0x" + _ra + "; overlay_EURO2__" + _fn
                  + "(rdram, ctx);")
            if _l in src:
                src = src.replace(
                    _l,
                    '    if (std::getenv("HP1_TRACE_POST")) { static long _n = 0;\n'
                    + '      if (++_n <= 30) fmt::print("[P] ' + _fn
                    + ' n={} vsync={} state={}\\n", _n,\n'
                    + "        MEM_READ32(ctx, 0x00070A38), MEM_READ32(ctx, 0x0007759C)); }\n"
                    + _l,
                    1,
                )

    # Tramo de setup del bucle interno: 0x10198 -> 0x101B8.
    if "HP1_TRACE_L" not in src:
        for _i, _lab in enumerate(("L_00010198:", "L_000101B8:")):
            if _lab in src:
                src = src.replace(
                    _lab,
                    _lab
                    + '\n    { static long _n = 0; ++_n;\n'
                    + f'      MEM_WRITE32(ctx, 0x001FFFF0 + {_i * 4}, static_cast<uint32_t>(_n));\n'
                    + '      MEM_WRITE32(ctx, 0x001FFFF8, MEM_READ32(ctx, 0x00070A38));\n'
                    + '      MEM_WRITE32(ctx, 0x001FFFFC, MEM_READ32(ctx, 0x0007759C));\n'
                    + '      if (std::getenv("HP1_TRACE_L") && (_n % 1000) == 0)\n'
                    + '        fmt::print("[L] ' + _lab + ' n={} vsync={} state={}\\n", _n,\n'
                    + "          MEM_READ32(ctx, 0x00070A38), MEM_READ32(ctx, 0x0007759C));\n"
                    + '      if (_n >= 1584 && _n <= 1588)\n'
                    + '        fmt::print("[LAST] ' + _lab + ' n={} vsync={} state={} prog=0x{:08X} cb=0x{:08X}\\n",\n'
                    + "          _n, MEM_READ32(ctx, 0x00070A38), MEM_READ32(ctx, 0x0007759C),\n"
                    + "          MEM_READ32(ctx, 0x0007818C), MEM_READ32(ctx, 0x00078984)); }",
                    1,
                )

    # Marcas por llamada dentro de 0x10710, solo en estado 6.
    if "HP1_TRACE_FRAME" not in src:
        for _ra, _tag in (("00010720", "A140F0"), ("00010728", "B131CC"),
                          ("00010730", "C2A284"), ("00010738", "D4C880")):
            _l = "ctx->r31 = 0x" + _ra + "; "
            _i2 = src.find(_l)
            if _i2 < 0:
                continue
            _e2 = src.find("\n", _i2)
            _line = src[_i2:_e2]
            src = src[:_i2] + (
                '    if (std::getenv("HP1_TRACE_FRAME") && MEM_READ32(ctx, 0x0007759C) == 6) { '
                'static long _n = 0; if (++_n <= 30) '
                'fmt::print("[F] ' + _tag + ' n={} vsync={}\\n", _n, MEM_READ32(ctx, 0x00070A38)); }\n'
            ) + src[_i2:]

    # Rama de salida del bucle interno: valor comparado vs slot real.
    _br = ("      uint32_t _ds_r2 = ctx->r2; // save for branch\n"
           "      ctx->r2 = (int32_t)((uint32_t)((int32_t)0) + (uint32_t)(int32_t)4); // delay slot\n"
           "      if ((int32_t)(_ds_r2) == (int32_t)((int32_t)0)) goto L_00010198;")
    if _br in src and "HP1_TRACE_BR" not in src:
        # El bloque aparece dos veces (entrada 0x10148 y paso 0x10200):
        # instrumentar SOLO el del paso, anclado por su llamada.
        _anchor = "ctx->r31 = 0x00010200; CALL_INDIRECT_AT(ctx, ctx->r2, 0x000101F8u);"
        _pos = src.find(_anchor)
        _hit = src.find(_br, _pos) if _pos >= 0 else -1
        if _hit >= 0:
            _new = _br.replace(
                "      if ((int32_t)(_ds_r2) == (int32_t)((int32_t)0)) goto L_00010198;",
                '      if (std::getenv("HP1_TRACE_BR")) { static long _n = 0; ++_n;\n'
                + '        if (_n <= 20 || (_n % 200) == 0) fmt::print("[BR] n={} ds=0x{:08X} slot=0x{:08X} state={}\\n",\n'
                + "          _n, _ds_r2, MEM_READ32(ctx, 0x00080000 - 11484),\n"
                + "          MEM_READ32(ctx, 0x0007759C)); }\n"
                + "      if ((int32_t)(_ds_r2) == (int32_t)((int32_t)0)) goto L_00010198;",
            )
            src = src[:_hit] + _new + src[_hit + len(_br):]

    # Salida del bucle interno: 0x10230 solo se alcanza con ret != 0.
    if "L_00010230:" in src and "HP1_TRACE_EXIT" not in src:
        src = src.replace(
            "L_00010230:",
            'L_00010230:\n'
            + '    if (std::getenv("HP1_TRACE_EXIT")) { static long _n = 0; ++_n;\n'
            + '      if (_n <= 30) fmt::print("[EXIT] n={} vsync={} state={} v0=0x{:08X}\\n",\n'
            + "        _n, MEM_READ32(ctx, 0x00070A38), MEM_READ32(ctx, 0x0007759C),\n"
            + "        MEM_READ32(ctx, 0x00080000 - 11484)); }",
            1,
        )

    # Epilogo real de 0x2441C: r31 ya restaurado de la pila.
    _epi_fn = "void overlay_EURO2__0002441C(uint8_t* rdram, recomp_context* ctx) {\n"
    if _epi_fn in src and "HP1_TRACE_EPI" not in src:
        _i = src.find(_epi_fn)
        _j = src.find("\nvoid ", _i + len(_epi_fn))
        if _j < 0:
            _j = len(src)
        _body = src[_i:_j]
        _tail = ("    ctx->r31 = MEM_READ32(ctx, (int32_t)(ctx->r29) + 20);\n"
                 "    ctx->r16 = MEM_READ32(ctx, (int32_t)(ctx->r29) + 16);\n"
                 "    ctx->r29 = (int32_t)((uint32_t)(ctx->r29) + (uint32_t)(int32_t)24); // delay slot\n"
                 "    return;")
        _prn = ('    if (std::getenv("HP1_TRACE_EPI")) { static long _n = 0; ++_n;\n'
                '      if (_n <= 5 || (_n % 50) == 0) fmt::print("[EPI] n={} ra=0x{:08X} sp=0x{:08X} r2=0x{:08X} v0=0x{:08X} state={}\\n",\n'
                "        _n, static_cast<uint32_t>(ctx->r31), static_cast<uint32_t>(ctx->r29),\n"
                "        static_cast<uint32_t>(ctx->r2), MEM_READ32(ctx, 0x00080000 - 11484),\n"
                "        MEM_READ32(ctx, 0x0007759C)); }\n")
        _body = _body.replace(_tail, _prn + _tail, 1)
        src = src[:_i] + _body + src[_j:]

    # Tramo final del paso del estado 2 (0x2441C): quien no retorna.
    if "HP1_TRACE_STEP" not in src:
        for _ra, _fn in (("00024514", "0004CDD4"), ("00024520", "0004CD40"),
                         ("00024528", "0002A2CC"), ("00024544", "00028738"),
                         ("000246B8", "0004CDD4"), ("000246C4", "0004CD40"),
                         ("00024750", "0004CDD4"), ("0002475C", "0004CD40")):
            _l = ("ctx->r31 = 0x" + _ra + "; overlay_EURO2__" + _fn
                  + "(rdram, ctx);")
            if _l in src:
                src = src.replace(
                    _l,
                    '    if (std::getenv("HP1_TRACE_STEP")) fmt::print("[STEP] '
                    + _ra + '\\n");\n' + _l,
                    1,
                )

    # Marcadores del bucle interno (0x101B8): A=0x10710, B=table3, C=table1.
    _inner = (
        ("A", "ctx->r31 = 0x000101C0; overlay_EURO2__00010710(rdram, ctx);"),
        ("B", "ctx->r31 = 0x000101E0; CALL_INDIRECT_AT(ctx, ctx->r3, 0x000101D8u);"),
        ("C", "ctx->r31 = 0x00010200; CALL_INDIRECT_AT(ctx, ctx->r2, 0x000101F8u);"),
    )
    if "HP1_TRACE_INNER" not in src:
        for _tag, _line in _inner:
            if _line in src:
                src = src.replace(
                    _line,
                    '    if (std::getenv("HP1_TRACE_INNER")) { static long _n = 0;\n'
                    + '      if ((++_n % 60) == 0) fmt::print("[INNER] ' + _tag
                    + ' n={} vsync={} state={}\\n", _n,\n'
                    + "        MEM_READ32(ctx, 0x00070A38), MEM_READ32(ctx, 0x0007759C)); }\n"
                    + _line,
                    1,
                )

    # Bucle principal: valor de retorno del paso (0x101F8) y salida del bucle.
    _loop_call = "ctx->r31 = 0x00010200; CALL_INDIRECT_AT(ctx, ctx->r2, 0x000101F8u);"
    if _loop_call in src and "HP1_TRACE_LOOP" not in src:
        src = src.replace(
            _loop_call,
            _loop_call
            + '\n    { static const bool _l = std::getenv("HP1_TRACE_LOOP") != nullptr;\n'
            + "      if (_l) { static long _n = 0;\n"
            + '        if ((++_n % 60) == 0) fmt::print("[LOOP] n={} ret=0x{:08X} state={} vsync={}\\n",\n'
            + "                           _n, MEM_READ32(ctx, 0x00080000 - 11484),\n"
            + "                           MEM_READ32(ctx, 0x0007759C),\n"
            + "                           MEM_READ32(ctx, 0x00070A38)); }\n"
            + "    }",
            1,
        )

    # Entrada del estado 6: marcar la segunda espera de VSync y el retorno.
    _ent_fn = "void overlay_EURO2__00026868(uint8_t* rdram, recomp_context* ctx) {\n"
    if _ent_fn in src and "HP1_TRACE_ENTRY" not in src:
        _i = src.find(_ent_fn)
        _j = src.find("\nvoid ", _i + len(_ent_fn))
        if _j < 0:
            _j = len(src)
        _body = src[_i:_j]
        _dbg = ('      static const bool _e = std::getenv("HP1_TRACE_ENTRY") != nullptr;\n'
                '      if (_e) fmt::print("[ENTRY] {}\\n", "{}");\n')
        _body = _body.replace(
            _ent_fn,
            _ent_fn
            + '    { static long _n = 0; if (std::getenv("HP1_TRACE_ENTRY")) '
            + 'fmt::print("[ENTRY] in #{}\\n", ++_n); }\n',
            1,
        )
        _vs2 = "ctx->r31 = 0x000268D8; overlay_EURO2__0005B59C(rdram, ctx);"
        _body = _body.replace(
            _vs2,
            '    if (std::getenv("HP1_TRACE_ENTRY")) fmt::print("[ENTRY] beforeVSync2\\n");\n'
            + _vs2
            + '\n    if (std::getenv("HP1_TRACE_ENTRY")) fmt::print("[ENTRY] afterVSync2\\n");',
            1,
        )
        _epi = ("    ctx->r31 = MEM_READ32(ctx, (int32_t)(ctx->r29) + 16);\n"
                "    // NOP\n"
                "    ctx->r29 = (int32_t)((uint32_t)(ctx->r29) + (uint32_t)(int32_t)24); // delay slot\n"
                "    return;")
        _body = _body.replace(
            _epi,
            '    if (std::getenv("HP1_TRACE_ENTRY")) fmt::print("[ENTRY] out\\n");\n' + _epi,
            1,
        )
        src = src[:_i] + _body + src[_j:]

    # Gate del bucle exterior: primera llamada de 0x10044.
    _gate = ("void overlay_EURO2__00026088(uint8_t* rdram, recomp_context* ctx) {\n")
    if _gate in src and "HP1_TRACE_GATE" not in src:
        src = src.replace(
            _gate,
            _gate
            + "    { // GATE-ENTRY\n"
            + '      static const bool _g = std::getenv("HP1_TRACE_GATE") != nullptr;\n'
            + "      if (_g) {\n"
            + "        static long _n = 0;\n"
            + '        if ((++_n % 60) == 0) fmt::print("[GATE] n={} vsync={} state={}\\n",\n'
            + "                           _n, MEM_READ32(ctx, 0x00070A38),\n"
            + "                           MEM_READ32(ctx, 0x0007759C));\n"
            + "        if (_n <= 40) fmt::print(\"[GATE1] n={} vsync={} state={}\\n\",\n"
            + "                           _n, MEM_READ32(ctx, 0x00070A38),\n"
            + "                           MEM_READ32(ctx, 0x0007759C));\n"
            + "      }\n"
            + "    }\n",
            1,
        )

    # Present: 0x1150C es el unico llamante de VSync(0) en la ruta de frame.
    # Si sus entradas dejan de crecer, VSync(0) no retorna.
    _pres = ("void overlay_EURO2__0001150C(uint8_t* rdram, recomp_context* ctx) {\n")
    if _pres in src and "HP1_TRACE_PRESENT" not in src:
        src = src.replace(
            _pres,
            _pres
            + "    { // PRESENT-ENTRY\n"
            + '      static const bool _p = std::getenv("HP1_TRACE_PRESENT") != nullptr;\n'
            + "      if (_p) {\n"
            + "        static long _n = 0;\n"
            + '        if ((++_n % 60) == 0) fmt::print("[PRESENT] n={} vsync={} state={}\\n",\n'
            + "                           _n, MEM_READ32(ctx, 0x00070A38),\n"
            + "                           MEM_READ32(ctx, 0x0007759C));\n"
            + "      }\n"
            + "    }\n",
            1,
        )

    # Diagnostico del atasco del efecto: contadores de llamadas en la ruta
    # 0x10710 -> 0x140F0 -> 0x2A284 -> 0x2A234.  Con HP1_TRACE_COUNTERS=1
    # imprime cada 300 llamadas; comparar los contadores decide donde se
    # corta la cadena.
    _disp = ("void overlay_EURO2__0002A284(uint8_t* rdram, recomp_context* ctx) {\n")
    if _disp in src and "HP1_TRACE_DISPATCH" not in src:
        src = src.replace(
            _disp,
            _disp
            + "    { // DISPATCH-READ\n"
            + '      static const bool _d = std::getenv("HP1_TRACE_DISPATCH") != nullptr;\n'
            + "      if (_d) {\n"
            + "        static long _n = 0;\n"
            + '        if ((++_n % 300) == 0) fmt::print("[DISP] vsync={} state={} cb=0x{:08X}\\n",\n'
            + "                           MEM_READ32(ctx, 0x00070A38),\n"
            + "                           MEM_READ32(ctx, 0x0007759C),\n"
            + "                           MEM_READ32(ctx, 0x00078984));\n"
            + "      }\n"
            + "    }\n",
            1,
        )

    for _fn, _tag in (("00010710", "FRAME"), ("000140F0", "SWAP"),
                      ("0002A284", "EFFECT"), ("0002A234", "CALLBACK"),
                      ("000131CC", "PAD"), ("0004C880", "MASK")):
        _marker = ("void overlay_EURO2__" + _fn
                   + "(uint8_t* rdram, recomp_context* ctx) {\n")
        if _marker in src and ("COUNTER-" + _tag) not in src:
            src = src.replace(
                _marker,
                _marker
                + "    { // COUNTER-" + _tag + "\n"
                + '      static const bool _cnt = std::getenv("HP1_TRACE_COUNTERS") != nullptr;\n'
                + "      if (_cnt) {\n"
                + "        static long _n = 0;\n"
                + '        if ((++_n % 60) == 0) fmt::print("[CNT] ' + _tag + ' #{} vsync={} state={}\\n",\n'
                + "                           _n, MEM_READ32(ctx, 0x00070A38),\n"
                + "                           MEM_READ32(ctx, 0x0007759C));\n"
                + "      }\n"
                + "    }\n",
                1,
            )

    # G3: entidades del frame del motor.
    eng_marker = "void overlay_EURO2__00035CD4(uint8_t* rdram, recomp_context* ctx) {\n"
    if eng_marker in src and 'HP1_TRACE_ENGINE' not in src:
        src = src.replace(
            eng_marker,
            eng_marker
            + '    static const bool _engTrace = std::getenv("HP1_TRACE_ENGINE") != nullptr;\n'
            + "    if (_engTrace) {\n"
            + "        static long _n = 0;\n"
            + "        if ((++_n <= 6) || (_n % 300) == 0) {\n"
            + "            const uint32_t _e0 = MEM_READ32(ctx, 0x789EC);\n"
            + "            const uint32_t _e1 = MEM_READ32(ctx, 0x789D4);\n"
            + '            fmt::print("[ENGINE] frame#{} e0=0x{:08X} e1=0x{:08X} '
            + 'f156=0x{:08X} f160=0x{:08X} next=0x{:08X}\\n",\n'
            + "                       _n, _e0, _e1,\n"
            + "                       _e0 ? MEM_READ32(ctx, _e0 + 156) : 0u,\n"
            + "                       _e0 ? MEM_READ32(ctx, _e0 + 160) : 0u,\n"
            + "                       _e0 ? MEM_READ32(ctx, _e0 + 12) : 0u);\n"
            + "        }\n"
            + "    }\n",
            1,
        )

    # Entrada: estado del pad y edges (FUN_00013A20).
    in_marker = "void overlay_EURO2__00013A20(uint8_t* rdram, recomp_context* ctx) {\n"
    if in_marker in src and 'HP1_TRACE_INPUT' not in src:
        src = src.replace(
            in_marker,
            in_marker
            + '    static const bool _inTrace = std::getenv("HP1_TRACE_INPUT") != nullptr;\n'
            + "    if (_inTrace) {\n"
            + "        static long _n = 0;\n"
            + "        if ((++_n % 60) == 0)\n"
            + '            fmt::print("[INPUT] gp=0x{:08X} cur=0x{:08X} prev=0x{:08X}\\n",\n'
            + "                       ctx->r28, MEM_READ32(ctx, (int32_t)(ctx->r28) + 6216),\n"
            + "                       MEM_READ32(ctx, (int32_t)(ctx->r28) + 6060));\n"
            + "    }\n",
            1,
        )

    # Diagnostico: magic y tamano de cada chunk del WAD (tras leerlos).
    if 'HP1_TRACE_CHUNK' not in src:
        chunk_marker = "    ctx->r2 = 0x504F0000;\n"
        if chunk_marker in src:
            src = src.replace(
                chunk_marker,
                '    static const bool _chunkTrace = std::getenv("HP1_TRACE_CHUNK") != nullptr;\n'
                + "    if (_chunkTrace) {\n"
                + "        static long _n = 0;\n"
                + "        if (++_n < 30)\n"
                + '            fmt::print("[CHUNK] #{} magic=0x{:08X} size={} fin={}\\n",\n'
                + "                       _n, MEM_READ32(ctx, ctx->r29 + 92),\n"
                + "                       MEM_READ32(ctx, ctx->r29 + 96),\n"
                + "                       MEM_READ16(ctx, ctx->r29 + 104));\n"
                + "    }\n"
                + chunk_marker,
                1,
            )

    # Lector del anillo del overlay (FUN_00010CDC): por defecto se sirve el
    # miembro desde POTTER.DAT (HLE).  El lector real corrompe el XSPD de WADs
    # grandes a partir de ~0x50000; opt-out: HP1_NO_OVERLAY_READ_HLE=1.
    ov_reader = "void overlay_EURO2__00010CDC(uint8_t* rdram, recomp_context* ctx) {\n"
    if ov_reader in src:
        src = src.replace(
            ov_reader,
            ov_reader
            + '    if (std::getenv("HP1_NO_OVERLAY_READ_HLE") == nullptr && !g_hp1MemberName.empty()) {\n'
            + '        hp1_overlay_read_fast(ctx); return;\n'
            + '    }\n'
            + '    static const bool _ovReader = std::getenv("HP1_TRACE_OVREADER") != nullptr;\n'
            + '    if (_ovReader) {\n'
            + '        static std::string _m;\n'
            + '        static long _n = 0;\n'
            + '        static long _bytes = 0;\n'
            + '        static long _memBytes = 0;\n'
            + '        const uint32_t _sz = static_cast<uint32_t>(ctx->r5);\n'
            + '        ++_n; _bytes += _sz; _memBytes += _sz;\n'
            + '        if (_sz >= 2048 || g_hp1MemberName != _m)\n'
            + '            fmt::print("[OVREADER] member={} call#{} size={} memBytes={} total={} dst=0x{:08X} r24={} r34={} r38={} r28={} r32={}\\n",\n'
            + '                       g_hp1MemberName, _n, _sz, _memBytes, _bytes,\n'
            + '                       static_cast<uint32_t>(ctx->r4),\n'
            + '                       MEM_READ32(ctx, 0x78B24), MEM_READ32(ctx, 0x78B34),\n'
            + '                       MEM_READ32(ctx, 0x78B38), MEM_READ32(ctx, 0x78B28),\n'
            + '                       MEM_READ32(ctx, 0x78B2C));\n'
            + '        if (g_hp1MemberName != _m) { _m = g_hp1MemberName; _memBytes = 0; }\n'
            + '    }\n',
            1,
        )

    # Diagnostico: argumentos de entrada de FUN_00017754.
    wad_args = "void overlay_EURO2__00017754(uint8_t* rdram, recomp_context* ctx) {\n"
    if wad_args in src:
        src = src.replace(
            wad_args,
            wad_args
            + '    if (std::getenv("HP1_TRACE_WAD"))\n'
            + '        fmt::print("[WAD] args a0={} a1={} a2={} a3={} ra=0x{:08X}\\n",\n'
            + "                   static_cast<int32_t>(ctx->r4),\n"
            + "                   static_cast<int32_t>(ctx->r5),\n"
            + "                   static_cast<int32_t>(ctx->r6),\n"
            + "                   static_cast<int32_t>(ctx->r7),\n"
            + "                   static_cast<uint32_t>(ctx->r31));\n",
            1,
        )

    # Diagnostico: confirmar que el open de miembro retorna al loader.
    after_open = "    ctx->r31 = 0x00017A10; overlay_EURO2__00010AF8(rdram, ctx);\n"
    if after_open in src and 'WAD after-open' not in src:
        src = src.replace(
            after_open,
            after_open
            + '    if (std::getenv("HP1_TRACE_WAD"))\n'
            + '        fmt::print("[WAD] after-open ra=0x{:08X} sp=0x{:08X} r4=0x{:08X}\\n",\n'
            + '                   static_cast<uint32_t>(MEM_READ32(ctx, ctx->r29 + 148)),\n'
            + '                   static_cast<uint32_t>(ctx->r29),\n'
            + '                   static_cast<uint32_t>(ctx->r4));\n',
            1,
        )

    # Diagnostico: valor de retorno del loader 0x17754 (exito/fallo).
    wad_ret = "L_000193E8:\n"
    if wad_ret in src and 'WAD] return' not in src:
        src = src.replace(
            wad_ret,
            wad_ret
            + '    if (std::getenv("HP1_TRACE_WAD"))\n'
            + '        fmt::print("[WAD] return r2=0x{:08X}\\n",\n'
            + '                   static_cast<uint32_t>(ctx->r2));\n',
            1,
        )

    # Diagnostico: tipo de pista y contenido del buffer antes del strcpy.
    wad_marker = "L_000179CC:\n    ctx->r5 = 0x00080000;\n"
    if wad_marker in src:
        src = src.replace(
            wad_marker,
            "L_000179CC:\n"
            + '    if (std::getenv("HP1_TRACE_WAD")) {\n'
            + "        std::string _b;\n"
            + "        for (int _i = 0; _i < 24; ++_i) {\n"
            + "            char _c = static_cast<char>(MEM_READ8(ctx, 0x7911C + _i));\n"
            + "            if (!_c) break;\n"
            + "            _b += _c;\n"
            + "        }\n"
            + '        fmt::print("[WAD] type(t3)={} base=\'{}\'\\n",\n'
            + "                   static_cast<int32_t>(ctx->r11), _b);\n"
            + "    }\n"
            + "    ctx->r5 = 0x00080000;\n",
            1,
        )

    # Diagnostico: callback de VSync (swap).
    vs_marker = "void overlay_EURO2__00053E64(uint8_t* rdram, recomp_context* ctx) {\n"
    if vs_marker in src:
        src = src.replace(
            vs_marker,
            vs_marker
            + '    static const bool _vsTrace = std::getenv("HP1_TRACE_VS") != nullptr;\n'
            + '    if (_vsTrace) {\n'
            + '        static long _n = 0;\n'
            + '        if ((++_n % 60) == 0)\n'
            + '            fmt::print("[VS] swap cb #{}\\n", _n);\n'
            + '    }\n',
            1,
        )

    # Workaround: el contador `pending` del secuenciador nunca se incrementa
    # (solo se inicializa a 0), asi que el consumidor no avanza `cur` y el
    # bucle de espera no termina.  Con HP1_FORCE_AUDIO_CONSUME=1 se trata como
    # 1 cuando hay bloques pendientes.
    consume_marker = "void overlay_EURO2__00046D0C(uint8_t* rdram, recomp_context* ctx) {\n"
    if consume_marker in src:
        src = src.replace(
            consume_marker,
            consume_marker
            + '    static const bool _forceConsume =\n'
            + '        std::getenv("HP1_FORCE_AUDIO_CONSUME") != nullptr;\n'
            + '    if (_forceConsume) {\n'
            + '        const uint32_t _c = static_cast<uint32_t>(ctx->r4);\n'
            + '        if (MEM_READ32(ctx, _c + 0x34) == 0u &&\n'
            + '            MEM_READ32(ctx, _c + 0x38) != MEM_READ32(ctx, _c + 0x3c))\n'
            + '            MEM_WRITE32(ctx, _c + 0x34, 1);\n'
            + '    }\n',
            1,
        )

    # Diagnostico: tick del secuenciador.
    seq_marker = "void overlay_EURO2__00047D7C(uint8_t* rdram, recomp_context* ctx) {\n"
    if seq_marker in src:
        src = src.replace(
            seq_marker,
            seq_marker
            + '    static const bool _seqTrace = std::getenv("HP1_TRACE_SEQ") != nullptr;\n'
            + '    if (_seqTrace) {\n'
            + '        static long _n = 0;\n'
            + '        if ((++_n % 100) == 0) {\n'
            + '            const uint32_t _c = static_cast<uint32_t>(ctx->r4);\n'
            + '            fmt::print("[SEQ] tick #{} ctx=0x{:08X} pending={} cur=0x{:08X} last=0x{:08X} irqs={}\\n",\n'
            + '                       _n, _c, MEM_READ32(ctx, _c + 0x34),\n'
            + '                       MEM_READ32(ctx, _c + 0x38), MEM_READ32(ctx, _c + 0x3c),\n'
            + '                       MEM_READ32(ctx, _c + 0x48));\n'
            + '        }\n'
            + '    }\n',
            1,
        )

    # Diagnostico: consumidor/productor del secuenciador de audio.
    cons_marker = "void overlay_EURO2__00046D0C(uint8_t* rdram, recomp_context* ctx) {\n"
    if cons_marker in src:
        src = src.replace(
            cons_marker,
            cons_marker
            + '    static const bool _spuTrace2 = std::getenv("HP1_TRACE_SPU2") != nullptr;\n'
            + "    if (_spuTrace2) {\n"
            + "        const uint32_t _c = static_cast<uint32_t>(ctx->r4);\n"
            + "        const uint32_t _p = MEM_READ32(ctx, _c + 0x34);\n"
            + "        if (_p != 0u)\n"
            + '            fmt::print("[SPU2] ctx=0x{:08X} consume pending={} '
            + 'cur=0x{:08X} last=0x{:08X}\\n",\n'
            + "                       _c, _p, MEM_READ32(ctx, _c + 0x38),\n"
            + "                       MEM_READ32(ctx, _c + 0x3c));\n"
            + "    }\n",
            1,
        )
    prod_marker = "void overlay_EURO2__00046E18(uint8_t* rdram, recomp_context* ctx) {\n"
    if prod_marker in src:
        src = src.replace(
            prod_marker,
            prod_marker
            + '    static const bool _spuTrace3 = std::getenv("HP1_TRACE_SPU2") != nullptr;\n'
            + "    if (_spuTrace3) {\n"
            + "        const uint32_t _c = static_cast<uint32_t>(ctx->r4);\n"
            + '        fmt::print("[SPU2] ctx=0x{:08X} enqueue pending={} '
            + 'cur=0x{:08X} last=0x{:08X}\\n",\n'
            + "                   _c, MEM_READ32(ctx, _c + 0x34),\n"
            + "                   MEM_READ32(ctx, _c + 0x38),\n"
            + "                   MEM_READ32(ctx, _c + 0x3c));\n"
            + "    }\n",
            1,
        )

    # PoC HP1: saltar al overlay al entrar en el main del loader.  El main
    # original se queda en un bucle de ficheros/CD y nunca retorna; el
    # __start ya ha inicializado el heap.  Esto es un workaround local.
    no_early = os.environ.get("HP1_NO_EARLY_JUMP") == "1"
    main_marker = "void func_0010014C(uint8_t* rdram, recomp_context* ctx) {\n"
    if not no_early and main_marker in src:
        src = src.replace(
            main_marker,
            main_marker
            + '    fmt::print("[PoC] loader main early overlay jump\\n");\n'
            + "    overlay_EURO2__0005B274(rdram, ctx);\n"
            + "    return;\n",
            1,
        )

    # PoC HP1: saltar al overlay desde el __start del loader tras su init.
    start_marker = "void __start(uint8_t* rdram, recomp_context* ctx) {"
    if not no_early and start_marker in src:
        s0 = src.index(start_marker)
        e0 = src.find("\nvoid ", s0 + 10)
        body = src[s0:e0]
        body = body.replace(
            "BREAK(ctx);",
            'fmt::print("[PoC] loader __start -> overlay jump\\n");\n    overlay_EURO2__0005B274(rdram, ctx);\n    return;',
            1,
        )
        src = src[:s0] + body + src[e0:]

    marker = "void recomp_dispatch(uint8_t* rdram, recomp_context* ctx, uint32_t addr);\n"
    if marker not in src:
        print("error: no se encontró la declaración de recomp_dispatch", file=sys.stderr)
        return 2
    src = src.replace(marker, marker + "\n// Envoltorios locales para llamadas directas a overlays.\n" + "".join(decls), 1)
    entry_marker = "void overlay_EURO2__0005B274(uint8_t* rdram, recomp_context* ctx) {\n"
    if entry_marker in src:
        src = src.replace(
            entry_marker,
            entry_marker + '    fmt::print("[PoC] overlay entry 0x5B274\\n");\n',
            1,
        )

    # Sustituir las libcd nativas del overlay por HLE.  Se hace en el cuerpo de
    # `overlay_EURO2__<addr>` para cubrir tanto llamadas directas como las que
    # pasan por la tabla de despacho.
    libcd_hle = 0
    for addr, name in sorted(libcd.items()):
        if name not in SUPPORTED_LIBCD:
            continue
        fname = f"overlay_EURO2__{addr:08X}"
        src, ok = replace_function_body(src, fname, name)
        if ok:
            libcd_hle += 1

    # sprintf del overlay -> HLE.  El recompilado pierde el control en sus
    # saltos internos (recomp_dispatch a direcciones sin entrada en la tabla)
    # y termina sin formatear, dejando vacio el nombre del .WAD.
    src, sprintf_hle = replace_function_body(src, "overlay_EURO2__0005B7AC",
                                             "libc_sprintf")

    # Presupuesto de espera del VSync del juego (0x5B714).
    #
    # El bucle de espera cuenta iteraciones, no tiempo.  En hardware cada
    # iteracion tarda lo suficiente para que llegue el siguiente VBlank; en
    # este runtime es mucho mas rapida, agota el presupuesto antes de los
    # 16.6 ms y el juego imprime "VSync: timeout" miles de veces.  x32 da
    # margen para varios VBlanks sin cambiar el objetivo de la espera.
    vsync_budget = False
    fname_vs = "overlay_EURO2__0005B714"
    marker_vs = f"void {fname_vs}(uint8_t* rdram, recomp_context* ctx) {{"
    if marker_vs in src:
        vs_start = src.index(marker_vs)
        vs_end = src.find("\n}", vs_start)
        vs_body = src[vs_start:vs_end]
        old_shift = "ctx->r5 = (int32_t)((uint32_t)(ctx->r5) << 15);"
        new_shift = ("ctx->r5 = (int32_t)((uint32_t)(ctx->r5) << 20); "
                     "// presupuesto de espera VSync")
        if old_shift in vs_body:
            src = (src[:vs_start] +
                   vs_body.replace(old_shift, new_shift, 1) +
                   src[vs_end:])
            vsync_budget = True

    # Reset de input (0x12D74): dejar current/previous en 0xFFFF (sin
    # botones, activo-bajo).  Con 0, el detector de flancos de 0x13A20 ve
    # ~0 & 0xFFFF = 0xFFFF y el juego recibe "todos los botones pulsados"
    # en cada transicion.
    reset_ok = False
    fname_rst = "overlay_EURO2__00012D74"
    marker_rst = f"void {fname_rst}(uint8_t* rdram, recomp_context* ctx) {{"
    if marker_rst in src:
        rst_start = src.index(marker_rst)
        rst_end = src.find("\n}", rst_start)
        rst_body = src[rst_start:rst_end]
        for off in ("6060", "6216"):
            old_rst = (f"MEM_WRITE32(ctx, (int32_t)(ctx->r28) + {off}, "
                       f"(int32_t)0);")
            new_rst = (f"MEM_WRITE32(ctx, (int32_t)(ctx->r28) + {off}, "
                       f"(int32_t)0xFFFF);")
            if old_rst in rst_body:
                rst_body = rst_body.replace(old_rst, new_rst, 1)
                reset_ok = True
        src = src[:rst_start] + rst_body + src[rst_end:]

    # Timeout del menú (0x24460): se deja el original (3001).  Reducirlo a 60
    # arrancaba el demo/attract (T1L1M008) antes de que el jugador eligiera
    # «Empezar partida».  El menú debe esperar la selección; el skip del aviso
    # y el descriptor T1L1M000 hacen el resto.
    menu_timeout = False
    old_menu = "ctx->r2 = ((uint32_t)(ctx->r2) < 3001) ? 1 : 0;"
    if old_menu in src:
        menu_timeout = True

    src += "\n// Definiciones de envoltorios/stubs del post-proceso.\n" + "".join(defs)
    out.write_text(src)
    print(
        f"overlay_addrs={len(overlay_addrs)} wrappers={wrappers} stubs={stubs} "
        f"libcd_hle={libcd_hle} vsync_budget={vsync_budget} "
        f"input_reset={reset_ok} menu_timeout={menu_timeout} -> {out}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
