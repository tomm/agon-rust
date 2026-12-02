#!/usr/bin/env python3
"""Generate a Z80-mode test program for agon-mos/asm/libcalls.s.

Each test loads the inputs into the registers the backend uses, puts sentinel
values in every register the helper must preserve, calls it, then checks the
result and the sentinels. On a mismatch it prints "F<n> " (n = test number).
At the end it prints "DONE <count>".

The tests do not all fit in one 64 KiB program: the argument selects the integer
helpers ("int", the default) or part K of N of the float helpers ("float:K/N").
"""
import random, sys

random.seed(1234)
M8, M16, M32 = 0xFF, 0xFFFF, 0xFFFFFFFF

def s(v, bits):
    v &= (1 << bits) - 1
    return v - (1 << bits) if v >> (bits - 1) else v

def tdiv(a, b):
    q = abs(a) // abs(b)
    return q if (a < 0) == (b < 0) else -q

def trem(a, b):
    return a - tdiv(a, b) * b

out = []
emit = out.append
n = 0

def fail_check(label_ok):
    pass

def test(setup, call, checks):
    """setup: list of asm lines; checks: list of (reg, value) 16-bit or ('A', v8)
    or ('flag', 'z'/'nz'/'c'/'nc'/'m'/'p')."""
    global n
    n += 1
    emit(f"; test {n}: {call.splitlines()[0]}")
    emit("\tld ix, 0x1357")
    for l in setup:
        emit("\t" + l)
    emit(f"\tcall {call}")
    # Save everything to memory first (flags via push af).
    emit("\tpush af")
    emit("\tld (r_hl), hl")
    emit("\tld (r_de), de")
    emit("\tld (r_bc), bc")
    emit("\tld (r_ix), ix")
    emit("\tld (r_iy), iy")
    emit("\tpop hl")
    emit("\tld (r_af), hl")
    for reg, val in checks:
        if reg == 'flag':
            cond = {'z': 'nz', 'nz': 'z', 'c': 'nc', 'nc': 'c', 'm': 'p', 'p': 'm'}[val]
            emit("\tld hl, (r_af)\n\tpush hl\n\tpop af")
            emit(f"\tjp {cond}, fail_{n}")
        elif reg == 'A':
            emit("\tld hl, (r_af)")
            emit(f"\tld a, h\n\tcp a, {val & 0xFF}\n\tjp nz, fail_{n}")
        else:
            emit(f"\tld hl, ({ 'r_' + reg.lower() })")
            emit(f"\tld de, {val & 0xFFFF}")
            emit("\tor a, a\n\tsbc hl, de")
            emit(f"\tjp nz, fail_{n}")
    emit(f"\tjp next_{n}")
    emit(f"fail_{n}:")
    emit(f"\tld hl, {n}\n\tcall print_fail")
    emit(f"next_{n}:")

SENT_DE, SENT_IY, SENT_BC, SENT_HL, SENT_A = 0xD00E, 0x1F1F, 0xB0C0, 0x4141, 0x5A

# ---- 16-bit: HL op BC -> HL ----
ops16 = {
    '__smulu': lambda a, b: (a * b) & M16,
    '__sdivu': lambda a, b: a // b,
    '__sremu': lambda a, b: a % b,
    '__sdivs': lambda a, b: tdiv(s(a, 16), s(b, 16)) & M16,
    '__srems': lambda a, b: trem(s(a, 16), s(b, 16)) & M16,
    '__sand': lambda a, b: a & b,
    '__sor': lambda a, b: a | b,
    '__sxor': lambda a, b: a ^ b,
}
vals16 = [0, 1, 2, 3, 7, 10, 255, 256, 0x7FFF, 0x8000, 0x8001, 0xFFFF, 0xFFFE, 1000, 12345, 40000]
for name, f in ops16.items():
    for _ in range(5):
        a = random.choice(vals16 + [random.randrange(65536)])
        b = random.choice(vals16 + [random.randrange(65536)])
        if 'div' in name or 'rem' in name:
            if b == 0 or (name in ('__sdivs', '__srems') and a == 0x8000 and b == 0xFFFF):
                b = 3
        test([f"ld hl, {a}", f"ld bc, {b}", f"ld de, {SENT_DE}", f"ld iy, {SENT_IY}", f"ld a, {SENT_A}"],
             name, [('HL', f(a, b)), ('BC', b), ('DE', SENT_DE), ('IY', SENT_IY), ('IX', 0x1357), ('A', SENT_A)])
for name, f in [('__sshl', lambda a, c: (a << c) & M16), ('__sshru', lambda a, c: a >> c),
                ('__sshrs', lambda a, c: (s(a, 16) >> c) & M16)]:
    for c in [0, 1, 4, 7, 8, 9, 15]:
        a = random.choice([0x8001, 0x1234, 0xFFFF, random.randrange(65536)])
        b = 0x5500 | c
        test([f"ld hl, {a}", f"ld bc, {b}", f"ld de, {SENT_DE}", f"ld iy, {SENT_IY}", f"ld a, {SENT_A}"],
             name, [('HL', f(a, c)), ('BC', b), ('DE', SENT_DE), ('IY', SENT_IY), ('IX', 0x1357), ('A', SENT_A)])
for name, f in [('__sneg', lambda a: -a & M16), ('__snot', lambda a: ~a & M16)]:
    for a in [0, 1, 0x8000, 0x1234]:
        test([f"ld hl, {a}", f"ld bc, {SENT_BC}", f"ld de, {SENT_DE}", f"ld iy, {SENT_IY}", f"ld a, {SENT_A}"],
             name, [('HL', f(a)), ('BC', SENT_BC), ('DE', SENT_DE), ('IY', SENT_IY), ('A', SENT_A)])

# ---- 32-bit: DE:HL op IY:BC -> DE:HL ----
ops32 = {
    '__ladd': lambda a, b: (a + b) & M32,
    '__lsub': lambda a, b: (a - b) & M32,
    '__lmulu': lambda a, b: (a * b) & M32,
    '__ldivu': lambda a, b: a // b,
    '__lremu': lambda a, b: a % b,
    '__ldivs': lambda a, b: tdiv(s(a, 32), s(b, 32)) & M32,
    '__lrems': lambda a, b: trem(s(a, 32), s(b, 32)) & M32,
    '__land': lambda a, b: a & b,
    '__lor': lambda a, b: a | b,
    '__lxor': lambda a, b: a ^ b,
}
vals32 = [0, 1, 2, 10, 0xFFFF, 0x10000, 0x7FFFFFFF, 0x80000000, 0xFFFFFFFF, 0xFFFFFFFE, 1000000, 3000000000, 0x12345678]
for name, f in ops32.items():
    for _ in range(5):
        a = random.choice(vals32 + [random.randrange(1 << 32)])
        b = random.choice(vals32 + [random.randrange(1 << 32), random.randrange(1, 1000)])
        if 'div' in name or 'rem' in name:
            if b == 0 or (name in ('__ldivs', '__lrems') and a == 0x80000000 and b == M32):
                b = 7
        r = f(a, b)
        test([f"ld hl, {a & M16}", f"ld de, {a >> 16}", f"ld bc, {b & M16}", f"ld iy, {b >> 16}", f"ld a, {SENT_A}"],
             name, [('HL', r & M16), ('DE', r >> 16), ('BC', b & M16), ('IY', b >> 16), ('IX', 0x1357), ('A', SENT_A)])
for name, f in [('__lshl', lambda a, c: (a << c) & M32), ('__lshru', lambda a, c: a >> c),
                ('__lshrs', lambda a, c: (s(a, 32) >> c) & M32)]:
    for c in [0, 1, 7, 8, 15, 16, 17, 31]:
        a = random.choice([0x80000001, 0x12345678, M32, random.randrange(1 << 32)])
        r = f(a, c)
        test([f"ld bc, {a & M16}", f"ld iy, {a >> 16}", f"ld a, {c}"],
             name, [('HL', r & M16), ('DE', r >> 16), ('BC', a & M16), ('IY', a >> 16), ('IX', 0x1357), ('A', c)])
for name, f in [('__lneg', lambda a: -a & M32), ('__lnot', lambda a: ~a & M32)]:
    for a in [0, 1, 0x80000000, 0x12345678, 0x10000]:
        r = f(a)
        test([f"ld hl, {a & M16}", f"ld de, {a >> 16}", f"ld bc, {SENT_BC}", f"ld iy, {SENT_IY}", f"ld a, {SENT_A}"],
             name, [('HL', r & M16), ('DE', r >> 16), ('BC', SENT_BC), ('IY', SENT_IY), ('A', SENT_A)])
# compares
for _ in range(16):
    a = random.choice(vals32 + [random.randrange(1 << 32)])
    b = random.choice(vals32 + [a, random.randrange(1 << 32)])
    regs = [f"ld hl, {a & M16}", f"ld de, {a >> 16}", f"ld bc, {b & M16}", f"ld iy, {b >> 16}", f"ld a, {SENT_A}"]
    keep = [('HL', a & M16), ('DE', a >> 16), ('BC', b & M16), ('IY', b >> 16), ('A', SENT_A)]
    test(regs, '__lcmpu', keep + [('flag', 'c' if a < b else 'nc'), ('flag', 'z' if a == b else 'nz')])
    sa, sb = s(a, 32), s(b, 32)
    # mimic the backend: call __lcmps, then `call pe, __setflag`
    test(regs, '__lcmps\n\tcall pe, __setflag', keep + [('flag', 'm' if sa < sb else 'p'), ('flag', 'z' if sa == sb else 'nz')])

# ---- compare with zero ----
for v in [0, 1, 0x80, 0x8000, 0x10000, 0x7FFFFFFF, 0x80000000, 0xFFFFFFFF, 0x00800000]:
    sv = s(v, 32)
    test([f"ld hl, {v & M16}", f"ld de, {v >> 16}", f"ld bc, {SENT_BC}", f"ld iy, {SENT_IY}", f"ld a, {SENT_A}"],
         '__lcmpzero', [('HL', v & M16), ('DE', v >> 16), ('BC', SENT_BC), ('IY', SENT_IY), ('A', SENT_A),
                        ('flag', 'z' if v == 0 else 'nz'), ('flag', 'm' if sv < 0 else 'p')])
for v in [0, 1, 0x80, 0x7FFF, 0x8000, 0xFFFF]:
    test([f"ld hl, {v}", f"ld de, {SENT_DE}", f"ld bc, {SENT_BC}", f"ld iy, {SENT_IY}", f"ld a, {SENT_A}"],
         '__scmpzero', [('HL', v), ('DE', SENT_DE), ('BC', SENT_BC), ('IY', SENT_IY), ('A', SENT_A),
                        ('flag', 'z' if v == 0 else 'nz'), ('flag', 'm' if s(v, 16) < 0 else 'p')])

# ---- 64-bit: a = HL,DE,BC,[stack]; b on the stack; result HL,DE,BC,IY ----
M64 = (1 << 64) - 1
def w(v, i): return (v >> (16 * i)) & M16
POP5 = "\n\tld (tmp_hl), hl\n\tpop hl\n\tpop hl\n\tpop hl\n\tpop hl\n\tpop hl\n\tld hl, (tmp_hl)"
POP2 = "\n\tld (tmp_hl), hl\n\tpop hl\n\tpop hl\n\tld hl, (tmp_hl)"
vals64 = [0, 1, M64, 1 << 63, 0x0000FFFFFFFFFFFF, 0x123456789ABCDEF0, 0xFFFF0000FFFF0000]
for name, f in [('__lladd', lambda a, b: (a + b) & M64), ('__llsub', lambda a, b: (a - b) & M64)]:
    for _ in range(8):
        a = random.choice(vals64 + [random.randrange(1 << 64)])
        b = random.choice(vals64 + [random.randrange(1 << 64)])
        r = f(a, b)
        setup = [f"ld hl, {w(b, i)}\n\tpush hl" for i in (3, 2, 1, 0)] + [f"ld hl, {w(a, 3)}\n\tpush hl",
                 f"ld hl, {w(a, 0)}", f"ld de, {w(a, 1)}", f"ld bc, {w(a, 2)}", f"ld a, {SENT_A}"]
        test(setup, name + POP5, [('HL', w(r, 0)), ('DE', w(r, 1)), ('BC', w(r, 2)), ('IY', w(r, 3)),
                                  ('IX', 0x1357), ('A', SENT_A)])
for name, f in [('__llshl', lambda a, c: (a << c) & M64), ('__llshru', lambda a, c: a >> c),
                ('__llshrs', lambda a, c: (s(a, 64) >> c) & M64)]:
    for c in [0, 1, 15, 16, 17, 33, 48, 63]:
        a = random.choice([0x8000000000000001, 0x123456789ABCDEF0, M64, random.randrange(1 << 64)])
        r = f(a, c)
        setup = [f"ld hl, {c}\n\tpush hl", f"ld hl, {w(a, 3)}\n\tpush hl",
                 f"ld hl, {w(a, 0)}", f"ld de, {w(a, 1)}", f"ld bc, {w(a, 2)}", f"ld a, {SENT_A}"]
        test(setup, name + POP2, [('HL', w(r, 0)), ('DE', w(r, 1)), ('BC', w(r, 2)), ('IY', w(r, 3)),
                                  ('IX', 0x1357), ('A', SENT_A)])

# ---- more 64-bit ----
POP1 = "\n\tld (tmp_hl), hl\n\tpop hl\n\tld hl, (tmp_hl)"
def setup2(a, b):
    return [f"ld hl, {w(b, i)}\n\tpush hl" for i in (3, 2, 1, 0)] + [f"ld hl, {w(a, 3)}\n\tpush hl",
            f"ld hl, {w(a, 0)}", f"ld de, {w(a, 1)}", f"ld bc, {w(a, 2)}", f"ld a, {SENT_A}", f"ld iy, {SENT_IY}"]
ops64 = {
    '__llmulu': lambda a, b: (a * b) & M64,
    '__lldivu': lambda a, b: a // b,
    '__llremu': lambda a, b: a % b,
    '__lldivs': lambda a, b: tdiv(s(a, 64), s(b, 64)) & M64,
    '__llrems': lambda a, b: trem(s(a, 64), s(b, 64)) & M64,
    '__lland': lambda a, b: a & b,
    '__llor': lambda a, b: a | b,
    '__llxor': lambda a, b: a ^ b,
}
vals64b = vals64 + [10, 7, 1000000007, 1 << 32, (1 << 63) + 5, 0xFFFFFFFF]
for name, f in ops64.items():
    for _ in range(5):
        a = random.choice(vals64b + [random.randrange(1 << 64)])
        b = random.choice(vals64b + [random.randrange(1 << 64), random.randrange(1, 1 << 20)])
        if 'div' in name or 'rem' in name:
            if b == 0 or (name in ('__lldivs', '__llrems') and a == 1 << 63 and b == M64):
                b = 10
        r = f(a, b)
        test(setup2(a, b), name + POP5, [('HL', w(r, 0)), ('DE', w(r, 1)), ('BC', w(r, 2)), ('IY', w(r, 3)),
                                         ('IX', 0x1357), ('A', SENT_A)])
for name, f in [('__llneg', lambda a: -a & M64), ('__llnot', lambda a: ~a & M64)]:
    for a in [0, 1, 1 << 63, 0x123456789ABCDEF0, 1 << 32]:
        r = f(a)
        setup = [f"ld hl, {w(a, 3)}\n\tpush hl", f"ld hl, {w(a, 0)}", f"ld de, {w(a, 1)}",
                 f"ld bc, {w(a, 2)}", f"ld a, {SENT_A}"]
        test(setup, name + POP1, [('HL', w(r, 0)), ('DE', w(r, 1)), ('BC', w(r, 2)), ('IY', w(r, 3)),
                                  ('IX', 0x1357), ('A', SENT_A)])
for a in [0, 1, 1 << 63, 1 << 48, 1 << 32, 0x10000, 0x8000, M64]:
    setup = [f"ld hl, {w(a, 3)}\n\tpush hl", f"ld hl, {w(a, 0)}", f"ld de, {w(a, 1)}",
             f"ld bc, {w(a, 2)}", f"ld a, {SENT_A}", f"ld iy, {SENT_IY}"]
    test(setup, '__llcmpzero' + POP1, [('HL', w(a, 0)), ('DE', w(a, 1)), ('BC', w(a, 2)), ('IY', SENT_IY),
                                       ('A', SENT_A), ('flag', 'z' if a == 0 else 'nz'),
                                       ('flag', 'm' if s(a, 64) < 0 else 'p')])
for _ in range(14):
    a = random.choice(vals64b + [random.randrange(1 << 64)])
    b = random.choice(vals64b + [a, a ^ 1, a ^ (1 << 40), random.randrange(1 << 64)])
    keep = [('HL', w(a, 0)), ('DE', w(a, 1)), ('BC', w(a, 2)), ('IY', SENT_IY), ('A', SENT_A)]
    test(setup2(a, b), '__llcmpu' + POP5, keep + [('flag', 'c' if a < b else 'nc'), ('flag', 'z' if a == b else 'nz')])
    sa, sb = s(a, 64), s(b, 64)
    test(setup2(a, b), '__llcmps\n\tcall pe, __setflag' + POP5,
         keep + [('flag', 'm' if sa < sb else 'p'), ('flag', 'z' if sa == sb else 'nz')])

# ---- bit counts (result in A) ----
def clz(v, bits): return bits - v.bit_length()
def ctz(v, bits): return bits if v == 0 else (v & -v).bit_length() - 1
for v in [0, 1, 0x8000, 0x0F00, 0xFFFF, 0x1234]:
    keep = [('HL', v), ('DE', SENT_DE), ('BC', SENT_BC), ('IY', SENT_IY)]
    pre = [f"ld hl, {v}", f"ld de, {SENT_DE}", f"ld bc, {SENT_BC}", f"ld iy, {SENT_IY}"]
    test(pre, '__sctlz', keep + [('A', clz(v, 16))])
    test(pre, '__scttz', keep + [('A', ctz(v, 16))])
    test(pre, '__spopcnt', keep + [('A', bin(v).count('1'))])
for v in [0, 1, 0x80000000, 0x00010000, 0xFFFFFFFF, 0x00F00000, 0x12345678]:
    keep = [('HL', v & M16), ('DE', v >> 16), ('BC', SENT_BC), ('IY', SENT_IY)]
    pre = [f"ld hl, {v & M16}", f"ld de, {v >> 16}", f"ld bc, {SENT_BC}", f"ld iy, {SENT_IY}"]
    test(pre, '__lctlz', keep + [('A', clz(v, 32))])
    test(pre, '__lcttz', keep + [('A', ctz(v, 32))])
    test(pre, '__lpopcnt', keep + [('A', bin(v).count('1'))])
for v in [0, 1, 1 << 63, 1 << 32, 1 << 31, M64, 0x0000F00000000000, 0x123456789ABCDEF0]:
    keep = [('HL', w(v, 0)), ('DE', w(v, 1)), ('BC', w(v, 2)), ('IY', SENT_IY)]
    pre = [f"ld hl, {w(v, 3)}\n\tpush hl", f"ld hl, {w(v, 0)}", f"ld de, {w(v, 1)}", f"ld bc, {w(v, 2)}", f"ld iy, {SENT_IY}"]
    test(pre, '__llctlz' + POP1, keep + [('A', clz(v, 64))])
    test(pre, '__llcttz' + POP1, keep + [('A', ctz(v, 64))])
    test(pre, '__llpopcnt' + POP1, keep + [('A', bin(v).count('1'))])

# ---- 8-bit ----
for _ in range(10):
    a, b = random.randrange(256), random.randrange(1, 256)
    common = [('DE', SENT_DE), ('HL', SENT_HL), ('IY', SENT_IY), ('IX', 0x1357)]
    test([f"ld b, {a}", f"ld c, {b}", f"ld de, {SENT_DE}", f"ld hl, {SENT_HL}", f"ld iy, {SENT_IY}"],
         '__bmulu', [('A', a * b), ('BC', a << 8 | b)] + common)
    test([f"ld b, {a}", f"ld c, {b}", f"ld de, {SENT_DE}", f"ld hl, {SENT_HL}", f"ld iy, {SENT_IY}"],
         '__bdivu', [('A', a // b), ('BC', a << 8 | b)] + common)
    test([f"ld a, {a}", f"ld bc, {0x3300 | b}", f"ld de, {SENT_DE}", f"ld hl, {SENT_HL}", f"ld iy, {SENT_IY}"],
         '__bremu', [('A', a % b), ('BC', 0x3300 | b)] + common)
    sa, sb = s(a, 8), s(b, 8)
    if not (sa == -128 and sb == -1):
        test([f"ld b, {a}", f"ld c, {b}", f"ld de, {SENT_DE}", f"ld hl, {SENT_HL}", f"ld iy, {SENT_IY}"],
             '__bdivs', [('A', tdiv(sa, sb)), ('BC', a << 8 | b)] + common)
        test([f"ld a, {a}", f"ld bc, {0x3300 | b}", f"ld de, {SENT_DE}", f"ld hl, {SENT_HL}", f"ld iy, {SENT_IY}"],
             '__brems', [('A', trem(sa, sb)), ('BC', 0x3300 | b)] + common)
for name, f in [('__bshl', lambda a, c: (a << c) & M8), ('__bshru', lambda a, c: a >> c),
                ('__bshrs', lambda a, c: (s(a, 8) >> c) & M8)]:
    for c in range(8):
        a = random.choice([0x81, 0xFF, 0x5A, random.randrange(256)])
        test([f"ld a, {a}", f"ld bc, {c << 8 | 0x77}", f"ld de, {SENT_DE}", f"ld hl, {SENT_HL}", f"ld iy, {SENT_IY}"],
             name, [('A', f(a, c)), ('BC', c << 8 | 0x77), ('DE', SENT_DE), ('HL', SENT_HL), ('IY', SENT_IY), ('IX', 0x1357)])

# ---- floating point (agon-mos/asm/float_z80.s; cases in tools/float_cases.py) ----
# f32 L convention: x IY:BC, y DE:HL, result DE:HL; __fcmp: x DE:HL, y IY:BC.
# Otherwise 32-bit values in DE:HL; 64-bit operands HL,DE,BC + top word on the
# stack (second operand: 4 more stack words); 64-bit results HL,DE,BC,IY.
import importlib.util, os
_spec = importlib.util.spec_from_file_location(
    "float_cases", os.path.join(os.path.dirname(os.path.abspath(__file__)), "float_cases.py"))
float_cases = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(float_cases)

SELECT = sys.argv[1] if len(sys.argv) > 1 else "int"
FLOAT_CASES = []
if SELECT != "int":
    out.clear()
    n = 0
    k, parts = map(int, SELECT.split(":")[1].split("/"))
    FLOAT_CASES = float_cases.cases(random)[k::parts]
for helper, args, result, flags in FLOAT_CASES:
    ins, rw = float_cases.WIDTHS[helper]
    regs = {'HL': SENT_HL, 'DE': SENT_DE, 'BC': SENT_BC, 'IY': SENT_IY}
    stack = []                      # lowest address first
    lconv = helper in ("__fadd", "__fsub", "__fmul", "__fdiv", "__frem", "__fneg",
                       "__ftol", "__ftoul", "__ltof", "__ultof")
    if lconv:
        regs['BC'], regs['IY'] = w(args[0], 0), w(args[0], 1)
        if len(args) == 2:
            regs['HL'], regs['DE'] = w(args[1], 0), w(args[1], 1)
    elif helper == "__fcmp":
        regs['HL'], regs['DE'] = w(args[0], 0), w(args[0], 1)
        regs['BC'], regs['IY'] = w(args[1], 0), w(args[1], 1)
    elif ins[0] == 32:
        regs['HL'], regs['DE'] = w(args[0], 0), w(args[0], 1)
    else:
        regs['HL'], regs['DE'], regs['BC'] = w(args[0], 0), w(args[0], 1), w(args[0], 2)
        stack = [w(args[0], 3)] + ([w(args[1], i) for i in range(4)] if len(args) == 2 else [])
    setup = [f"ld hl, {v}\n\tpush hl" for v in reversed(stack)]
    setup += [f"ld {r.lower()}, {v}" for r, v in regs.items()] + [f"ld a, {SENT_A}"]
    post = dict(regs)
    if rw == 32:
        post['HL'], post['DE'] = w(result, 0), w(result, 1)
    elif rw == 64:
        post['HL'], post['DE'], post['BC'], post['IY'] = (w(result, i) for i in range(4))
    checks = list(post.items()) + [('IX', 0x1357), ('A', SENT_A)]
    if flags:
        checks += [('flag', 'z' if flags["Z"] else 'nz'), ('flag', 'm' if flags["S"] else 'p')]
    pops = "".join("\n\tpop hl" for _ in stack)
    call = helper + (f"\n\tld (tmp_hl), hl{pops}\n\tld hl, (tmp_hl)" if stack else "")
    test(setup, call, checks)

print(f"""; generated by gen-libcall-tests.py -- {n} tests
	.section .text._main,"ax",@progbits
	.global _main
_main:
	push ix
""")
print("\n".join(out))
print(f"""
	ld hl, done_msg
	call print_str
	ld hl, {n}
	call print_dec
	ld a, 13
	rst.lis 0x10
	ld a, 10
	rst.lis 0x10
	pop ix
	ld hl, 0
	ret

print_fail:
	push hl
	ld a, 'F'
	rst.lis 0x10
	pop hl
	call print_dec
	ld a, ' '
	rst.lis 0x10
	ret

print_str:
	ld a, (hl)
	or a, a
	ret z
	rst.lis 0x10
	inc hl
	jr print_str

	; print HL in decimal (uses __sdivu/__sremu, which are under test, so
	; use a subtraction loop instead)
print_dec:
	ld de, 10000
	call 1f
	ld de, 1000
	call 1f
	ld de, 100
	call 1f
	ld de, 10
	call 1f
	ld a, l
	add a, '0'
	rst.lis 0x10
	ret
1:	ld a, '0' - 1
2:	inc a
	or a, a
	sbc hl, de
	jr nc, 2b
	add hl, de
	rst.lis 0x10
	ret

	.section .rodata
done_msg: .asciz "DONE "
	.section .bss
r_hl: .skip 2
r_de: .skip 2
r_bc: .skip 2
r_ix: .skip 2
r_iy: .skip 2
r_af: .skip 2
tmp_hl: .skip 2
""")
