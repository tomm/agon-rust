#!/usr/bin/env python3
"""Generate the floating-point runtime helpers the eZ80 LLVM backend calls
(__fadd, __dmul, __dcmp, __ftol, ...) as shims onto compiler_builtins'
soft-float routines (__addsf3, __muldf3, __ledf2, __fixsfsi, ...).

    tools/gen-float-shims.py > agon-mos/asm/float.s

The backend passes helper operands in registers (see Z80CallingConv.td and
RuntimeLibcalls.td in the LLVM fork; the conventions below were read off llc
output) and assumes a helper preserves every register except its result
(flags excepted). compiler_builtins' functions use the C convention (operands
on the stack, IX preserved, everything else clobbered). Each shim therefore
saves all registers in a frame, pushes the operands for the C call from the
saved copies, calls, stores the result over the saved copies of the result
registers and restores everything.

Comparisons (__fcmp, __dcmp) return flags as for x - y: Z if equal, S if
x < y. The backend tests unordered operands (NaN) itself before the call and
only branches on Z and S afterwards.

Everything libagon.a has is replaced as well. Its f32 arithmetic is not
IEEE-exact (__fadd/__fsub round wrongly, -0.0 is lost, and __fcmp finds 0.0
and -0.0 unequal; see tools/test-libcalls), and AgonDev's `double` is 32 bits:
libagon defines __dtol, __ltod, ... as aliases of the f32 routines, in the
same objects as __ftol, __ltof, ....
"""
import sys

# --- frame layout and register groups -------------------------------------
#
# Prologue: push af, bc, de, hl, iy, ix; ld ix, 0; add ix, sp. The frame then
# holds IX at 0, IY 3, HL 6, DE 9, BC 12, F 15, A 16, the return address at 18
# and the helper's stack operands from 21.
# A group lists the frame offsets of its C argument slots (each loaded with
# `ld hl, (ix + o)`, 3 bytes; only the bytes the C callee reads matter), low
# part first.
GROUPS = {
    "A:UBC": [12, 16],
    "E:UHL": [6, 9],
    "BC:UDE:UHL": [6, 9, 12],
    "stack64": [21, 24, 27],   # second f64 operand
}
# Storing a C result (32-bit E:UHL, 64-bit BC:UDE:UHL) over the saved registers.
STORE = {
    "A:UBC": ["ld (ix + 12), hl", "ld (ix + 16), e"],
    "E:UHL": ["ld (ix + 6), hl", "ld (ix + 9), e"],
    "BC:UDE:UHL": ["ld (ix + 6), hl", "ld (ix + 9), de",
                   "ld (ix + 12), c", "ld (ix + 13), b"],
}


def helpers():
    # f32 "L" convention: x A:UBC, y E:UHL, result A:UBC; other 32-bit values
    # E:UHL; 64-bit values BC:UDE:UHL, a second one on the stack.
    l, ly, lres = "A:UBC", "E:UHL", "A:UBC"
    r32, r64, r64res = "E:UHL", "BC:UDE:UHL", "BC:UDE:UHL"
    h = []  # (name, C function, [input groups], result group or "flags")

    for op, fn in (("fadd", "___addsf3"), ("fsub", "___subsf3"),
                   ("fmul", "___mulsf3"), ("fdiv", "___divsf3")):
        h.append((f"__{op}", fn, [l, ly], lres))
    h.append(("__fcmp", "___lesf2", ["E:UHL", "A:UBC"], "flags"))
    h.append(("__frem", "_fmodf", [l, ly], lres))
    h += [
        ("__ftol", "___fixsfsi", [l], lres),
        ("__ftoul", "___fixunssfsi", [l], lres),
        ("__ltof", "___floatsisf", [l], lres),
        ("__ultof", "___floatunsisf", [l], lres),
        ("__ftoll", "___fixsfdi", [r32], r64res),
        ("__ftoull", "___fixunssfdi", [r32], r64res),
        ("__lltof", "___floatdisf", [r64], r32),
        ("__ulltof", "___floatundisf", [r64], r32),
        ("__ftod", "___extendsfdf2", [r32], r64res),
        ("__dtof", "___truncdfsf2", [r64], r32),
        ("__dtol", "___fixdfsi", [r64], r32),
        ("__dtoul", "___fixunsdfsi", [r64], r32),
        ("__dtoll", "___fixdfdi", [r64], r64res),
        ("__dtoull", "___fixunsdfdi", [r64], r64res),
        ("__ltod", "___floatsidf", [r32], r64res),
        ("__ultod", "___floatunsidf", [r32], r64res),
        ("__lltod", "___floatdidf", [r64], r64res),
        ("__ulltod", "___floatundidf", [r64], r64res),
        ("__dadd", "___adddf3", [r64, "stack64"], r64res),
        ("__dsub", "___subdf3", [r64, "stack64"], r64res),
        ("__dmul", "___muldf3", [r64, "stack64"], r64res),
        ("__ddiv", "___divdf3", [r64, "stack64"], r64res),
        ("__drem", "_fmod", [r64, "stack64"], r64res),
        ("__dcmp", "___ledf2", [r64, "stack64"], "flags"),
    ]
    return h


# Sign flips need no call.
NEG = [
    # x and result in A:UBC
    ("__fneg", ["xor a, 0x80"]),
    ("__dneg", ["push af", "ld a, b", "xor a, 0x80", "ld b, a", "pop af"]),
]


# The backend calls f64 math functions by their `long double` names (CE's
# `double` is 32 bits): sqrtl, floorl, fmaxl, ... compiler_builtins provides the
# f64 versions under the plain names with the same C convention, so these just
# jump there. (libagon.a also defines some plain names, e.g. _sqrt and
# _fmax, for its 32-bit double; compiler_builtins precedes it on the link line,
# so its definitions are the ones picked up. tests: examples/floats.)
LIBM_F64 = ["fma", "sqrt", "cbrt", "log", "log2", "log10", "exp", "exp2", "sin",
            "cos", "tan", "asin", "acos", "atan", "sinh", "cosh", "tanh", "pow",
            "ceil", "trunc", "rint", "round", "roundeven", "floor", "copysign",
            "fmin", "fmax", "fabs"]


def gen():
    out = []
    e = out.append
    e("; Generated by tools/gen-float-shims.py; do not edit.")
    e("; Floating-point libcalls for the eZ80 backend, as shims onto")
    e("; compiler_builtins' soft-float routines. See the generator for the details.")
    e("")
    # One section per helper, so --gc-sections drops the unused ones (and the
    # soft-float code they would pull in).
    def section(name):
        e(f'\t.section .text.{name.lstrip("_")},"ax",@progbits')
        e("\t.assume adl = 1")
    names = []
    for name, body in NEG:
        names.append(name)
        section(name)
        e(f"\t.global {name}\n{name}:")
        for ins in body:
            e(f"\t{ins}")
        e("\tret\n")
    for name, fn, ins, res in helpers():
        names.append(name)
        e(f"; {name}: {' op '.join(ins)} -> {res}, via {fn}")
        section(name)
        e(f"\t.global {name}\n{name}:")
        for r in ("af", "bc", "de", "hl", "iy", "ix"):
            e(f"\tpush {r}")
        e("\tld ix, 0\n\tadd ix, sp")
        # C arguments: last slot of the last operand is pushed first.
        slots = [o for g in ins for o in GROUPS[g]]
        for o in reversed(slots):
            e(f"\tld hl, (ix + {o})\n\tpush hl")
        e(f"\tcall {fn}")
        if res == "flags":
            # __lesf2/__ledf2 return -1, 0 or 1 for ordered operands.
            e("\tld a, l\n\tld (__agon_fcmp_result), a")
        else:
            for ins_ in STORE[res]:
                e(f"\t{ins_}")
        e("\tld sp, ix")
        for r in ("ix", "iy", "hl", "de", "bc", "af"):
            e(f"\tpop {r}")
        if res == "flags":
            e("\tpush hl\n\tld hl, __agon_fcmp_result")
            e("\tinc (hl)\n\tdec (hl)\t\t; S, Z from the result")
            e("\tpop hl")
        e("\tret\n")
    for f in LIBM_F64:
        section(f"{f}l")
        e(f"\t.global _{f}l\n_{f}l:\n\tjp _{f}\n")
    # Not reentrant: an interrupt handler comparing floats could clobber it.
    e('\t.section .bss.agon_fcmp_result,"aw",@nobits')
    e("__agon_fcmp_result:\n\t.skip 1")
    return "\n".join(out) + "\n", names


if __name__ == "__main__":
    text, _ = gen()
    sys.stdout.write(text)
