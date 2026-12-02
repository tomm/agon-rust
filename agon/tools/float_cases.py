"""Test cases for the floating-point runtime helpers (agon-mos/asm/float_*.s), shared by
gen-libcall-tests.py (Z80 mode) and gen-libcall-tests-adl.py (ADL mode), which map
them onto each mode's registers.

cases(rng) returns (helper, [operand bits], result bits or None, flags or None), where
operands and results are f32/i32 (32 bits) or f64/i64 (64 bits) values as unsigned
integers, as given by WIDTHS, and flags is {"Z": x == y, "S": x < y} for comparisons.
Expected results are exact (IEEE round to nearest, ties to even).
"""
import math
import struct
from fractions import Fraction

M32, M64 = (1 << 32) - 1, (1 << 64) - 1

# helper -> (operand widths, result width or None for flags)
WIDTHS = {
    **{h: ((32, 32), 32) for h in ("__fadd", "__fsub", "__fmul", "__fdiv", "__frem")},
    "__fneg": ((32,), 32), "__fcmp": ((32, 32), None),
    **{h: ((32,), 32) for h in ("__ftol", "__ftoul", "__ltof", "__ultof")},
    **{h: ((32,), 64) for h in ("__ftoll", "__ftoull", "__ftod", "__ltod", "__ultod")},
    **{h: ((64,), 32) for h in ("__lltof", "__ulltof", "__dtof", "__dtol", "__dtoul")},
    **{h: ((64,), 64) for h in ("__dtoll", "__dtoull", "__lltod", "__ulltod", "__dneg")},
    **{h: ((64, 64), 64) for h in ("__dadd", "__dsub", "__dmul", "__ddiv", "__drem")},
    "__dcmp": ((64, 64), None),
}


def f32(x):
    return struct.unpack("<I", struct.pack("<f", x))[0]


def f64(x):
    return struct.unpack("<Q", struct.pack("<d", x))[0]


def from32(b):
    return struct.unpack("<f", struct.pack("<I", b))[0]


def round32(q):
    """Exact rational (nonzero, in range) -> nearest f32 bits, ties to even."""
    sign, q = (1 << 31 if q < 0 else 0), abs(Fraction(q))
    e = q.numerator.bit_length() - q.denominator.bit_length()
    if q >= Fraction(2) ** e:
        e += 1                     # now 2^(e-1) <= q < 2^e
    e = max(e, -125)               # subnormals
    m = q * Fraction(2) ** (24 - e)
    n, r = divmod(m.numerator, m.denominator)
    if 2 * r > m.denominator or (2 * r == m.denominator and n & 1):
        n += 1
    return sign | f32(n * 2.0 ** (e - 24))


def cases(rng):
    out = []

    def fvals(k):
        edge = [0.0, -0.0, 1.0, -1.0, 0.5, 3.25, -1234.5, 1e-30, 6.5e20, 2.0 ** -126]
        return edge + [rng.choice((-1, 1)) * rng.uniform(0, 2) * 10.0 ** rng.randint(-6, 6)
                       for _ in range(k)]

    def f32vals(k):
        return [from32(f32(v)) for v in fvals(k)]

    # f32 arithmetic: exact result rounded once; zero results keep the sign that IEEE
    # gives them, which Python's doubles get right.
    for helper, f in (("__fadd", lambda a, b: a + b), ("__fsub", lambda a, b: a - b),
                      ("__fmul", lambda a, b: a * b), ("__fdiv", lambda a, b: a / b),
                      ("__frem", math.fmod)):
        for _ in range(6):
            a, b = rng.choice(f32vals(4)), rng.choice(f32vals(4))
            if b == 0 and helper in ("__fdiv", "__frem"):
                b = 7.0
            exact = {"__fadd": lambda: Fraction(a) + Fraction(b),
                     "__fsub": lambda: Fraction(a) - Fraction(b),
                     "__fmul": lambda: Fraction(a) * Fraction(b),
                     "__fdiv": lambda: Fraction(a) / Fraction(b),
                     "__frem": lambda: Fraction(math.fmod(a, b))}[helper]()
            r = round32(exact) if exact != 0 else f32(f(a, b))
            out.append((helper, [f32(a), f32(b)], r, None))
    for a in f32vals(3):
        out.append(("__fneg", [f32(a)], f32(-a), None))
    for a, b in [(rng.choice(f32vals(4)), rng.choice(f32vals(4))) for _ in range(8)] + \
            [(2.5, 2.5), (0.0, -0.0), (-1.0, 1.0)]:
        out.append(("__fcmp", [f32(a), f32(b)], None, {"Z": a == b, "S": a < b}))

    def ints(bits, signed):
        top = (1 << (bits - 1)) - 1 if signed else (1 << bits) - 1
        vs = [0, 1, 7, 1000, 123456789, top]
        vs += [rng.randrange(1 << (bits - 1 if signed else bits)) >> rng.randrange(bits - 1)
               for _ in range(4)]
        return vs + ([-v for v in vs[1:5]] + [-(1 << (bits - 1))] if signed else [])

    def fits(x, bits, signed):
        t = math.trunc(x)
        return (-(1 << (bits - 1)) <= t < (1 << (bits - 1))) if signed else (0 <= t < (1 << bits))

    conv = fvals(6) + [2.0 ** 31 - 128, -2.0 ** 31, 4e9, 1.8e19, -9.2e18, 0.999]
    for helper, bits, signed in (("__ftol", 32, True), ("__ftoul", 32, False),
                                 ("__ftoll", 64, True), ("__ftoull", 64, False)):
        for x in conv:
            x = from32(f32(x))
            if fits(x, bits, signed):
                out.append((helper, [f32(x)], math.trunc(x) & ((1 << bits) - 1), None))
    for helper, bits, signed in (("__dtol", 32, True), ("__dtoul", 32, False),
                                 ("__dtoll", 64, True), ("__dtoull", 64, False)):
        for x in conv + [123456789.75, -2147483648.9, 1.5e15 + 0.5]:
            if fits(x, bits, signed):
                out.append((helper, [f64(x)], math.trunc(x) & ((1 << bits) - 1), None))
    for helper, bits, signed in (("__ltof", 32, True), ("__ultof", 32, False),
                                 ("__lltof", 64, True), ("__ulltof", 64, False)):
        for i in ints(bits, signed):
            out.append((helper, [i & ((1 << bits) - 1)], round32(i) if i else 0, None))
    for helper, bits, signed in (("__ltod", 32, True), ("__ultod", 32, False),
                                 ("__lltod", 64, True), ("__ulltod", 64, False)):
        for i in ints(bits, signed):
            out.append((helper, [i & ((1 << bits) - 1)], f64(float(i)), None))
    for x in fvals(4):
        out.append(("__ftod", [f32(x)], f64(from32(f32(x))), None))
        out.append(("__dtof", [f64(x)], round32(Fraction(x)) if x else f32(x), None))

    for helper, f in (("__dadd", lambda a, b: a + b), ("__dsub", lambda a, b: a - b),
                      ("__dmul", lambda a, b: a * b), ("__ddiv", lambda a, b: a / b),
                      ("__drem", math.fmod)):
        for _ in range(6):
            a, b = rng.choice(fvals(4)), rng.choice(fvals(4))
            if b == 0 and helper in ("__ddiv", "__drem"):
                b = 3.0
            out.append((helper, [f64(a), f64(b)], f64(f(a, b)), None))
    for a in fvals(3):
        out.append(("__dneg", [f64(a)], f64(-a), None))
    for a, b in [(rng.choice(fvals(4)), rng.choice(fvals(4))) for _ in range(8)] + \
            [(2.5, 2.5), (-0.0, 0.0), (1.0, -1.0)]:
        out.append(("__dcmp", [f64(a), f64(b)], None, {"Z": a == b, "S": a < b}))
    return out
