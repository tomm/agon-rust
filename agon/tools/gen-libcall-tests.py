#!/usr/bin/env python3
"""Generate an ADL-mode (ez80-agon-mos) test program for the runtime helpers the
eZ80 LLVM backend calls (../agon-rs/asm: int.s, int32.s, intmem.s, bits.s, float.s).

Each test fills every register with a sentinel, loads the inputs into the
registers the backend uses (see Z80CallingConv.td / RuntimeLibcalls.td in the
LLVM fork), pushes stack operands, calls the helper and saves all registers.
It then checks the result bytes and that every other byte of A, BC, DE, HL, IX
and IY still holds what it held before the call: the backend assumes libcalls
preserve everything but their result (flags excepted). On a mismatch it prints
"F<n>:<helper>=<saved registers in hex> "; at the end "DONE <count>".
With a file argument, also writes the expected register states there as JSON
(for tools/test-libcalls to explain failures). With a second argument K/N, the
program has only every Nth test from the Kth (all of them do not fit in memory
at once); the tests and their numbers are the same whatever the split.

Prints the assembly (a `_main` called by the startup code, ../agon-rs/asm/crt0.s) on stdout.
"""
import random
import sys

random.seed(2412)
PART, PARTS = map(int, sys.argv[2].split("/")) if len(sys.argv) > 2 else (0, 1)

M8, M16, M24, M32, M64 = (1 << 8) - 1, (1 << 16) - 1, (1 << 24) - 1, (1 << 32) - 1, (1 << 64) - 1

def s(v, bits):
    v &= (1 << bits) - 1
    return v - (1 << bits) if v >> (bits - 1) else v

def tdiv(a, b):
    q = abs(a) // abs(b)
    return q if (a < 0) == (b < 0) else -q

def trem(a, b):
    return a - tdiv(a, b) * b

# Register bytes, in the order they are saved: name -> (save slot, byte offset).
REGS = {}
for slot, names in (("r_af", ("F", "A", "AFU")), ("r_bc", ("C", "B", "BCU")),
                    ("r_de", ("E", "D", "DEU")), ("r_hl", ("L", "H", "HLU")),
                    ("r_ix", ("IXL", "IXH", "IXU")), ("r_iy", ("IYL", "IYH", "IYU"))):
    for i, n in enumerate(names):
        REGS[n] = (slot, i)
CHECKED = [r for r in REGS if r not in ("F", "AFU")]

# Register groups holding a value of each width, low byte first.
GROUPS = {
    "A": ["A"], "B": ["B"], "C": ["C"], "L": ["L"],
    "HL": ["L", "H"], "BC": ["C", "B"],
    "UHL": ["L", "H", "HLU"], "UBC": ["C", "B", "BCU"],
    "E:UHL": ["L", "H", "HLU", "E"], "A:UBC": ["C", "B", "BCU", "A"],
    "BC:UDE:UHL": ["L", "H", "HLU", "E", "D", "DEU", "C", "B"],
    "UDE:UHL": ["L", "H", "HLU", "E", "D", "DEU"],
    "UIY:UBC": ["C", "B", "BCU", "IYL", "IYH", "IYU"],
}

def put(state, group, value):
    for i, r in enumerate(GROUPS[group]):
        state[r] = (value >> (8 * i)) & 0xFF

out = []
emit = out.append
n = 0
names = {}
expect = {}

def test(helper, inputs, results, stack=(), flags=None, clobber=(), after=()):
    """inputs/results: [(group, value)]; stack: 24-bit slots, first = lowest
    address; flags: {'Z': bool, 'C': bool, 'S': bool}; clobber: register bytes
    the helper may change besides the results; after: instructions the backend
    always emits right after the call (e.g. `call pe, __setflag`)."""
    global n
    n += 1
    first = len(out)
    pre = {r: random.randrange(256) for r in CHECKED}
    for g, v in inputs:
        put(pre, g, v)
    post = dict(pre)
    for g, v in results:
        put(post, g, v)
    expect[n] = {"helper": helper, "pre": pre, "post": post, "flags": flags or {},
                 "clobber": list(clobber), "inputs": inputs}
    emit(f"; test {n}: {helper} {inputs} -> {results} {flags or ''}")
    for v in reversed(stack):
        emit(f"\tld hl, {v & M24}\n\tpush hl")
    def w(*rs):
        return sum(pre[r] << (8 * i) for i, r in enumerate(rs))
    emit(f"\tld bc, {w('C', 'B', 'BCU')}\n\tld de, {w('E', 'D', 'DEU')}")
    emit(f"\tld hl, {w('L', 'H', 'HLU')}\n\tld ix, {w('IXL', 'IXH', 'IXU')}")
    emit(f"\tld iy, {w('IYL', 'IYH', 'IYU')}\n\tld a, {pre['A']}")
    emit(f"\tcall {helper}")
    for a in after:
        emit(f"\t{a}")
    emit("\tcall save_regs")
    for _ in stack:
        emit("\tpop hl")
    for r in CHECKED:
        if r in clobber:
            continue
        slot, off = REGS[r]
        emit(f"\tld a, ({slot} + {off})\n\tcp a, {post[r]}\n\tjp nz, fail_{n}")
    for f, want in (flags or {}).items():
        bit = {"Z": 6, "C": 0, "S": 7}[f]
        emit(f"\tld a, (r_af)\n\tbit {bit}, a\n\tjp {'z' if want else 'nz'}, fail_{n}")
    emit(f"\tjp next_{n}")
    emit(f"fail_{n}:\n\tld hl, {n}\n\tld de, name_{n}\n\tcall print_fail")
    emit(f"next_{n}:")
    if n % PARTS == PART:
        names[n] = helper
    else:
        del out[first:]

def vals(bits, k=6):
    m = (1 << bits) - 1
    edge = [0, 1, 2, m, m - 1, 1 << (bits - 1), (1 << (bits - 1)) - 1, 0x5A5A5A5A5A5A5A5A & m]
    return edge + [random.randrange(m + 1) for _ in range(k)]

def pairs(bits, k=8, nonzero_b=False):
    vs = vals(bits)
    ps = [(random.choice(vs), random.choice(vs)) for _ in range(k)]
    ps += [(random.randrange(1 << bits), random.randrange(1 << bits)) for _ in range(k)]
    ps += [(random.randrange(1 << bits), random.randrange(1, 1 << (bits // 2))) for _ in range(4)]
    if nonzero_b:
        ps = [(a, b) for a, b in ps if b != 0]
    return ps

def unary(bits, k=6):
    return vals(bits, k)

# The top 16 bits of a 64-bit result are in BC, so nothing live can be in UBC
# across the call: its upper byte may be clobbered.
I64_CLOBBER = ("BCU",)

# Signed compare helpers leave "less than" as S xor V; the backend always folds
# it into S with this (buildSCMP).
SETFLAG = ("call pe, __setflag",)

# ---- bit counting and reversal (../agon-rs/asm/bits.s) ----
def ctz(v, bits):
    return next((i for i in range(bits) if v >> i & 1), bits)
for helper, bits, group in (("__bcttz", 8, "A"), ("__scttz", 16, "HL"), ("__icttz", 24, "UHL"),
                            ("__lcttz", 32, "E:UHL"), ("__i48cttz", 48, "UDE:UHL"),
                            ("__llcttz", 64, "BC:UDE:UHL")):
    for a in vals(bits, 3) + [1 << random.randrange(bits) for _ in range(4)]:
        test(helper, [(group, a)], [("A", ctz(a, bits))])
def clz(v, bits):
    return bits - v.bit_length()
def rev(v, bits):
    return int(format(v, f"0{bits}b")[::-1], 2)
def bswap(v, bits):
    return int.from_bytes(v.to_bytes(bits // 8, "little"), "big")
WIDTHS = (("b", 8, "A"), ("s", 16, "HL"), ("i", 24, "UHL"), ("l", 32, "E:UHL"),
          ("i48", 48, "UDE:UHL"), ("ll", 64, "BC:UDE:UHL"))
for p, bits, group in WIDTHS:
    clob = I64_CLOBBER if bits == 64 else ()
    for a in vals(bits, 3) + [1 << random.randrange(bits) for _ in range(3)]:
        test(f"__{p}ctlz", [(group, a)], [("A", clz(a, bits))], clobber=clob)
        test(f"__{p}popcnt", [(group, a)], [("A", bin(a).count("1"))], clobber=clob)
        test(f"__{p}bitrev", [(group, a)], [(group, rev(a, bits))], clobber=clob)
        if bits >= 32:
            test(f"__{p}bswap", [(group, a)], [(group, bswap(a, bits))], clobber=clob)

# ---- 8-bit ----
for helper, f in (("__bshl", lambda a, b: (a << b) & M8),
                  ("__bshru", lambda a, b: a >> b),
                  ("__bshrs", lambda a, b: (s(a, 8) >> b) & M8)):
    for a in vals(8, 3):
        b = random.randrange(8)
        test(helper, [("A", a), ("B", b)], [("A", f(a, b))])
for helper, f, signed in (("__bmulu", lambda a, b: (a * b) & M8, False),
                          ("__bdivu", lambda a, b: a // b, False),
                          ("__bdivs", lambda a, b: tdiv(s(a, 8), s(b, 8)) & M8, True)):
    for a, b in pairs(8, 4, nonzero_b=True):
        if signed and s(a, 8) == -128 and s(b, 8) == -1:
            continue
        test(helper, [("B", a), ("C", b)], [("A", f(a, b))])
for helper, f, signed in (("__bremu", lambda a, b: a % b, False),
                          ("__brems", lambda a, b: trem(s(a, 8), s(b, 8)) & M8, True)):
    for a, b in pairs(8, 4, nonzero_b=True):
        if signed and s(a, 8) == -128 and s(b, 8) == -1:
            continue
        test(helper, [("A", a), ("C", b)], [("A", f(a, b))])

# ---- 16-bit (HL; upper byte of the result unspecified) ----
for helper, f in (("__sand", lambda a, b: a & b), ("__sor", lambda a, b: a | b),
                  ("__sxor", lambda a, b: a ^ b), ("__smulu", lambda a, b: (a * b) & M16)):
    for a, b in pairs(16, 4):
        test(helper, [("HL", a), ("BC", b)], [("HL", f(a, b))], clobber=("HLU",))
# Z80_LibCall_16: may also clobber the upper bytes of HL and BC.
for helper, f, signed in (("__sdivu", lambda a, b: a // b, False),
                          ("__sremu", lambda a, b: a % b, False),
                          ("__sdivs", lambda a, b: tdiv(s(a, 16), s(b, 16)) & M16, True),
                          ("__srems", lambda a, b: trem(s(a, 16), s(b, 16)) & M16, True)):
    for a, b in pairs(16, 4, nonzero_b=True):
        if signed and s(a, 16) == -32768 and s(b, 16) == -1:
            continue
        test(helper, [("HL", a), ("BC", b)], [("HL", f(a, b))], clobber=("HLU", "BCU"))
for helper, f in (("__snot", lambda a: ~a & M16), ("__sneg", lambda a: -a & M16)):
    for a in unary(16, 3):
        test(helper, [("HL", a)], [("HL", f(a))], clobber=("HLU",))
for helper, f in (("__sshl", lambda a, b: (a << b) & M16),
                  ("__sshru", lambda a, b: a >> b),
                  ("__sshrs", lambda a, b: (s(a, 16) >> b) & M16)):
    for a in vals(16, 3):
        b = random.randrange(16)
        test(helper, [("HL", a), ("C", b)], [("HL", f(a, b))], clobber=("HLU",))
for a in vals(16, 2):
    test("__scmpzero", [("HL", a)], [], flags={"Z": a == 0, "S": a >> 15 == 1})

# ---- 24-bit (UHL) ----
for helper, f, signed, nz in (("__iand", lambda a, b: a & b, False, False),
                              ("__ior", lambda a, b: a | b, False, False),
                              ("__ixor", lambda a, b: a ^ b, False, False),
                              ("__imulu", lambda a, b: (a * b) & M24, False, False),
                              ("__idivu", lambda a, b: a // b, False, True),
                              ("__iremu", lambda a, b: a % b, False, True),
                              ("__idivs", lambda a, b: tdiv(s(a, 24), s(b, 24)) & M24, True, True),
                              ("__irems", lambda a, b: trem(s(a, 24), s(b, 24)) & M24, True, True)):
    for a, b in pairs(24, 5, nonzero_b=nz):
        if signed and s(a, 24) == -(1 << 23) and s(b, 24) == -1:
            continue
        test(helper, [("UHL", a), ("UBC", b)], [("UHL", f(a, b))])
for helper, f in (("__inot", lambda a: ~a & M24), ("__ineg", lambda a: -a & M24),
                  ("__ishru_1", lambda a: a >> 1), ("__ishrs_1", lambda a: (s(a, 24) >> 1) & M24)):
    for a in unary(24, 3):
        test(helper, [("UHL", a)], [("UHL", f(a))])
for helper, f in (("__ishl", lambda a, b: (a << b) & M24),
                  ("__ishru", lambda a, b: a >> b),
                  ("__ishrs", lambda a, b: (s(a, 24) >> b) & M24)):
    for a in vals(24, 3):
        b = random.randrange(24)
        test(helper, [("UHL", a), ("C", b)], [("UHL", f(a, b))])
for a in vals(24, 2):
    test("__icmpzero", [("UHL", a)], [], flags={"Z": a == 0, "S": a >> 23 == 1})
for a in unary(24, 3):
    test("__itol", [("UHL", a)], [("E:UHL", s(a, 24) & M32)])

# ---- 32-bit (E:UHL op A:UBC) ----
for helper, f, signed, nz in (("__ladd", lambda a, b: (a + b) & M32, False, False),
                              ("__lsub", lambda a, b: (a - b) & M32, False, False),
                              ("__land", lambda a, b: a & b, False, False),
                              ("__lor", lambda a, b: a | b, False, False),
                              ("__lxor", lambda a, b: a ^ b, False, False),
                              ("__lmulu", lambda a, b: (a * b) & M32, False, False),
                              ("__ldivu", lambda a, b: a // b, False, True),
                              ("__lremu", lambda a, b: a % b, False, True),
                              ("__ldivs", lambda a, b: tdiv(s(a, 32), s(b, 32)) & M32, True, True),
                              ("__lrems", lambda a, b: trem(s(a, 32), s(b, 32)) & M32, True, True)):
    for a, b in pairs(32, 6, nonzero_b=nz):
        if signed and s(a, 32) == -(1 << 31) and s(b, 32) == -1:
            continue
        test(helper, [("E:UHL", a), ("A:UBC", b)], [("E:UHL", f(a, b))])
for helper, f in (("__lnot", lambda a: ~a & M32), ("__lneg", lambda a: -a & M32),
                  ("__ladd_1", lambda a: (a + 1) & M32), ("__lsub_1", lambda a: (a - 1) & M32)):
    for a in unary(32, 3):
        test(helper, [("E:UHL", a)], [("E:UHL", f(a))])
# Z80_LibCall_L: value in A:UBC, amount in L, result in A:UBC.
for helper, f in (("__lshl", lambda a, b: (a << b) & M32),
                  ("__lshru", lambda a, b: a >> b),
                  ("__lshrs", lambda a, b: (s(a, 32) >> b) & M32)):
    for a in vals(32, 3):
        b = random.randrange(32)
        test(helper, [("A:UBC", a), ("L", b)], [("A:UBC", f(a, b))])
for a, b in pairs(32, 6) + [(v, v) for v in vals(32, 2)]:
    test("__lcmpu", [("E:UHL", a), ("A:UBC", b)], [], flags={"Z": a == b, "C": a < b})
    test("__lcmps", [("E:UHL", a), ("A:UBC", b)], [], after=SETFLAG,
         flags={"S": s(a, 32) < s(b, 32)})  # only S is used (EQ/NE use the unsigned helpers)
for a in vals(32, 2):
    test("__lcmpzero", [("E:UHL", a)], [], flags={"Z": a == 0, "S": a >> 31 == 1})

# ---- 48-bit (UDE:UHL op UIY:UBC) ----
M48 = (1 << 48) - 1
for helper, f, signed, nz in (("__i48add", lambda a, b: (a + b) & M48, False, False),
                              ("__i48sub", lambda a, b: (a - b) & M48, False, False),
                              ("__i48and", lambda a, b: a & b, False, False),
                              ("__i48or", lambda a, b: a | b, False, False),
                              ("__i48xor", lambda a, b: a ^ b, False, False),
                              ("__i48mulu", lambda a, b: (a * b) & M48, False, False),
                              ("__i48divu", lambda a, b: a // b, False, True),
                              ("__i48remu", lambda a, b: a % b, False, True),
                              ("__i48divs", lambda a, b: tdiv(s(a, 48), s(b, 48)) & M48, True, True),
                              ("__i48rems", lambda a, b: trem(s(a, 48), s(b, 48)) & M48, True, True)):
    for a, b in pairs(48, 5, nonzero_b=nz):
        if signed and s(a, 48) == -(1 << 47) and s(b, 48) == -1:
            continue
        test(helper, [("UDE:UHL", a), ("UIY:UBC", b)], [("UDE:UHL", f(a, b))])
for helper, f in (("__i48not", lambda a: ~a & M48), ("__i48neg", lambda a: -a & M48),
                  ("__i48add_1", lambda a: (a + 1) & M48), ("__i48sub_1", lambda a: (a - 1) & M48)):
    for a in unary(48, 3):
        test(helper, [("UDE:UHL", a)], [("UDE:UHL", f(a))])
for helper, f in (("__i48shl", lambda a, b: (a << b) & M48),
                  ("__i48shru", lambda a, b: a >> b),
                  ("__i48shrs", lambda a, b: (s(a, 48) >> b) & M48)):
    for a in vals(48, 3):
        b = random.randrange(48)
        test(helper, [("UDE:UHL", a), ("C", b)], [("UDE:UHL", f(a, b))])
for a, b in pairs(48, 5) + [(v, v) for v in vals(48, 2)]:
    test("__i48cmpu", [("UDE:UHL", a), ("UIY:UBC", b)], [], flags={"Z": a == b, "C": a < b})
    test("__i48cmps", [("UDE:UHL", a), ("UIY:UBC", b)], [], after=SETFLAG,
         flags={"S": s(a, 48) < s(b, 48)})
for a in vals(48, 2):
    test("__i48cmpzero", [("UDE:UHL", a)], [], flags={"Z": a == 0, "S": a >> 47 == 1})

# ---- 64-bit (BC:UDE:UHL op stack) ----
def slots64(v):
    return [v & M24, (v >> 24) & M24, (v >> 48) & M16]

for helper, f, signed, nz in (("__lladd", lambda a, b: (a + b) & M64, False, False),
                              ("__llsub", lambda a, b: (a - b) & M64, False, False),
                              ("__lland", lambda a, b: a & b, False, False),
                              ("__llor", lambda a, b: a | b, False, False),
                              ("__llxor", lambda a, b: a ^ b, False, False),
                              ("__llmulu", lambda a, b: (a * b) & M64, False, False),
                              ("__lldivu", lambda a, b: a // b, False, True),
                              ("__llremu", lambda a, b: a % b, False, True),
                              ("__lldivs", lambda a, b: tdiv(s(a, 64), s(b, 64)) & M64, True, True),
                              ("__llrems", lambda a, b: trem(s(a, 64), s(b, 64)) & M64, True, True)):
    for a, b in pairs(64, 5, nonzero_b=nz):
        if signed and s(a, 64) == -(1 << 63) and s(b, 64) == -1:
            continue
        test(helper, [("BC:UDE:UHL", a)], [("BC:UDE:UHL", f(a, b))], stack=slots64(b),
             clobber=I64_CLOBBER)
for helper, f in (("__llshl", lambda a, b: (a << b) & M64),
                  ("__llshru", lambda a, b: a >> b),
                  ("__llshrs", lambda a, b: (s(a, 64) >> b) & M64)):
    for a in vals(64, 3):
        b = random.randrange(64)
        test(helper, [("BC:UDE:UHL", a)], [("BC:UDE:UHL", f(a, b))], stack=[b],
             clobber=I64_CLOBBER)
for helper, f in (("__llnot", lambda a: ~a & M64), ("__llneg", lambda a: -a & M64),
                  ("__lladd_1", lambda a: (a + 1) & M64), ("__llsub_1", lambda a: (a - 1) & M64)):
    for a in unary(64, 3):
        test(helper, [("BC:UDE:UHL", a)], [("BC:UDE:UHL", f(a))], clobber=I64_CLOBBER)
for a, b in pairs(64, 5) + [(v, v) for v in vals(64, 2)]:
    test("__llcmpu", [("BC:UDE:UHL", a)], [], stack=slots64(b),
         flags={"Z": a == b, "C": a < b})
    test("__llcmps", [("BC:UDE:UHL", a)], [], stack=slots64(b), after=SETFLAG,
         flags={"S": s(a, 64) < s(b, 64)})  # only S is used (EQ/NE use the unsigned helpers)
for a in vals(64, 2):
    test("__llcmpzero", [("BC:UDE:UHL", a)], [], flags={"Z": a == 0, "S": a >> 63 == 1})

# ---- floating point (../agon-rs/asm/float.s; cases in tools/float_cases.py) ----
import importlib.util, os
_spec = importlib.util.spec_from_file_location(
    "float_cases", os.path.join(os.path.dirname(os.path.abspath(__file__)), "float_cases.py"))
float_cases = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(float_cases)

def float_regs(helper):
    """Operand groups and result group of a float helper in ADL mode."""
    ins, res = float_cases.WIDTHS[helper]
    if helper in ("__fadd", "__fsub", "__fmul", "__fdiv", "__frem"):
        return ["A:UBC", "E:UHL"], "A:UBC"
    if helper == "__fcmp":
        return ["E:UHL", "A:UBC"], None
    if helper in ("__fneg", "__ftol", "__ftoul", "__ltof", "__ultof"):
        return ["A:UBC"], "A:UBC"
    g = {32: "E:UHL", 64: "BC:UDE:UHL"}
    return [g[ins[0]]] + (["stack"] if len(ins) == 2 else []), res and g[res]

for helper, args, result, flags in float_cases.cases(random):
    groups, res = float_regs(helper)
    stack = slots64(args[1]) if groups[-1] == "stack" else ()
    inputs = [(g, v) for g, v in zip(groups, args) if g != "stack"]
    wide = any(g == "BC:UDE:UHL" for g in groups) or res == "BC:UDE:UHL"
    test(helper, inputs, [(res, result)] if res else [], stack=stack, flags=flags,
         clobber=I64_CLOBBER if wide else ())

body = out[:]
out.clear()
emit("""; Generated by tools/gen-libcall-tests.py
	.section .text._main,"ax",@progbits
	.assume	adl = 1
	.global	_main
_main:
	push	ix
	push	iy""")
out += body
emit(f"""	ld	hl, done_msg
	call	print_str
	ld	hl, {len(names)}
	call	print_num
	ld	a, 13
	rst.lil	0x10
	ld	a, 10
	rst.lil	0x10
	pop	iy
	pop	ix
	ld	hl, 0
	ret

	; Save every register (F/A from push af) without touching the stack below SP.
save_regs:
	ld	(r_hl), hl
	ld	(r_de), de
	ld	(r_bc), bc
	ld	(r_ix), ix
	ld	(r_iy), iy
	push	af
	pop	hl
	ld	(r_af), hl
	ret

	; HL = test number, DE = helper name
print_fail:
	push	de
	ld	a, 'F'
	rst.lil	0x10
	call	print_num
	ld	a, ':'
	rst.lil	0x10
	pop	hl
	call	print_str
	ld	a, '='
	rst.lil	0x10
	ld	hl, r_af
	ld	b, 18
.Ldump:
	ld	a, (hl)
	call	print_hex
	inc	hl
	djnz	.Ldump
	ld	a, ' '
	rst.lil	0x10
	ret

print_hex:
	push	af
	rrca
	rrca
	rrca
	rrca
	call	.Lnib
	pop	af
.Lnib:
	and	a, 15
	add	a, '0'
	cp	a, '9' + 1
	jr	c, .Lnib_out
	add	a, 'a' - '0' - 10
.Lnib_out:
	rst.lil	0x10
	ret

print_str:
	ld	a, (hl)
	or	a, a
	ret	z
	rst.lil	0x10
	inc	hl
	jr	print_str

	; print HL (< 10000) in decimal
print_num:
	ld	bc, 1000
	call	.Ldigit
	ld	bc, 100
	call	.Ldigit
	ld	bc, 10
	call	.Ldigit
	ld	a, l
	add	a, '0'
	rst.lil	0x10
	ret
.Ldigit:
	ld	a, '0' - 1
.Ldloop:
	inc	a
	or	a, a
	sbc	hl, bc
	jr	nc, .Ldloop
	add	hl, bc
	rst.lil	0x10
	ret

	.section .rodata.libcall_tests,"a",@progbits
done_msg:
	.asciz	"DONE "
""")
for k, name in names.items():
    emit(f'name_{k}:\n\t.asciz\t"{name}"')
emit("""
	.section .bss.libcall_tests,"aw",@nobits
r_af:	.skip 3
r_bc:	.skip 3
r_de:	.skip 3
r_hl:	.skip 3
r_ix:	.skip 3
r_iy:	.skip 3""")
print("\n".join(out))

import json
if len(sys.argv) > 1:
    with open(sys.argv[1], "w") as f:
        json.dump(expect, f)
