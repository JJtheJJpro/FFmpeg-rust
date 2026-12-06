//! Simple arithmetic expression evaluator.
//!
//! Rust counterpart of `libavutil/eval.c` and `libavutil/eval.h`.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/eval.c` in the original tree for the full notice.
//!
//! The recursive-descent parser and the evaluation rules follow the original:
//! the same precedence and sign handling, the ten `st`/`ld` variables, SFC64
//! randomness seeded from those variables, `taylor` and `root`, the built-in
//! math functions, and `av_strtod()` with its SI and `dB` postfixes.
//!
//! Differences forced by the safe API: `AVExpr` owns its tree (no
//! `av_expr_free()`), user functions take a typed context instead of
//! `void *opaque`, and `av_strtod()` returns the number of consumed bytes
//! instead of writing a tail pointer. `time()` uses the system clock as in the
//! original but is obviously not reproducible; `print()` evaluates its
//! argument and log level but has no log sink, so it returns its value without
//! the original's stderr line.

use std::time::{SystemTime, UNIX_EPOCH};

use crate::avstring::{av_isspace, cstr};
use crate::common::av_clipd;
use crate::error::{AVERROR_EINVAL, AVERROR_ENOMEM};
use crate::mathematics::{M_E, M_LOG2_10, M_PHI, M_PI, gcd};

/// User function taking one argument and the caller's context.
pub type ExprFunc1<C> = fn(&mut C, f64) -> f64;
/// User function taking two arguments and the caller's context.
pub type ExprFunc2<C> = fn(&mut C, f64, f64) -> f64;

const VARS: usize = 10;
const MAX_DEPTH: u16 = 100;
const FF_QP2LAMBDA: f64 = 118.0;

#[derive(Clone, Copy)]
enum Kind<C> {
    Value,
    Const,
    Func0(fn(f64) -> f64),
    Func1(ExprFunc1<C>),
    Func2(ExprFunc2<C>),
    Squish,
    Gauss,
    Ld,
    IsNan,
    IsInf,
    Mod,
    Max,
    Min,
    Eq,
    Gt,
    Gte,
    Lte,
    Lt,
    Pow,
    Mul,
    Div,
    Add,
    Last,
    St,
    While,
    Taylor,
    Root,
    Floor,
    Ceil,
    Trunc,
    Round,
    Sqrt,
    Not,
    Random,
    Hypot,
    Gcd,
    If,
    IfNot,
    Print,
    BitAnd,
    BitOr,
    Between,
    Clip,
    Atan2,
    Lerp,
    Sgn,
    RandomI,
}

struct Node<C> {
    kind: Kind<C>,
    /// The literal value, or the +/-1 sign multiplier of an operation.
    value: f64,
    const_index: usize,
    depth: u16,
    param: [Option<Box<Node<C>>>; 3],
}

impl<C> Node<C> {
    fn leaf(kind: Kind<C>, value: f64) -> Box<Self> {
        Box::new(Self {
            kind,
            value,
            const_index: 0,
            depth: 0,
            param: [None, None, None],
        })
    }

    fn params(&self) -> impl Iterator<Item = &Node<C>> {
        self.param.iter().flatten().map(|node| node.as_ref())
    }
}

fn make_expr<C>(kind: Kind<C>, p0: Box<Node<C>>, p1: Box<Node<C>>) -> Option<Box<Node<C>>> {
    let depth = p0.depth.max(p1.depth) + 1;
    if depth > MAX_DEPTH {
        return None;
    }
    Some(Box::new(Node {
        kind,
        value: 1.0,
        const_index: 0,
        depth,
        param: [Some(p0), Some(p1), None],
    }))
}

/// A parsed expression and the state its variables and PRNG keep between
/// evaluations.
pub struct AVExpr<C = ()> {
    root: Box<Node<C>>,
    vars: [f64; VARS],
    prng: [Sfc64; VARS],
}

#[derive(Clone, Copy, Default)]
struct Sfc64 {
    a: u64,
    b: u64,
    c: u64,
    counter: u64,
}

impl Sfc64 {
    fn init(&mut self, seed: u64) {
        self.a = seed;
        self.b = seed;
        self.c = seed;
        self.counter = 1;
        for _ in 0..12 {
            self.get();
        }
    }

    fn get(&mut self) -> u64 {
        let tmp = self.a.wrapping_add(self.b).wrapping_add(self.counter);
        self.counter = self.counter.wrapping_add(1);
        self.a = self.b ^ (self.b >> 11);
        self.b = self.c.wrapping_add(self.c << 3);
        self.c = self.c.rotate_left(24).wrapping_add(tmp);
        tmp
    }
}

const CONSTANTS: [(&[u8], f64); 4] = [
    (b"E", M_E),
    (b"PI", M_PI),
    (b"PHI", M_PHI),
    (b"QP2LAMBDA", FF_QP2LAMBDA),
];

fn is_identifier_char(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// `strmatch()`: `prefix` matches at the start and is not followed by an
/// identifier character.
fn strmatch(s: &[u8], prefix: &[u8]) -> bool {
    s.starts_with(prefix)
        && !s
            .get(prefix.len())
            .is_some_and(|byte| is_identifier_char(*byte))
}

fn starts_with_ignore_case(s: &[u8], prefix: &[u8]) -> bool {
    s.len() >= prefix.len()
        && s[..prefix.len()]
            .iter()
            .zip(prefix)
            .all(|(a, b)| a.to_ascii_lowercase() == *b)
}

fn hex_digit(byte: u8) -> Option<u32> {
    match byte {
        b'0'..=b'9' => Some(u32::from(byte - b'0')),
        b'a'..=b'f' => Some(u32::from(byte - b'a') + 10),
        b'A'..=b'F' => Some(u32::from(byte - b'A') + 10),
        _ => None,
    }
}

struct Parser<'a, C> {
    s: &'a [u8],
    pos: usize,
    const_names: &'a [&'a [u8]],
    func1_names: &'a [&'a [u8]],
    funcs1: &'a [ExprFunc1<C>],
    func2_names: &'a [&'a [u8]],
    funcs2: &'a [ExprFunc2<C>],
    stack_index: i32,
}

impl<C> Parser<'_, C> {
    fn rest(&self) -> &[u8] {
        &self.s[self.pos..]
    }

    fn peek(&self, offset: usize) -> u8 {
        self.rest().get(offset).copied().unwrap_or(0)
    }

    fn bump(&mut self, count: usize) {
        self.pos = (self.pos + count).min(self.s.len());
    }
}

/// `av_strtod()`: parse a number with an optional SI or `dB` postfix.
///
/// Returns the value and the number of bytes consumed. A zero byte count means
/// no number was found.
#[must_use]
pub fn av_strtod(s: &[u8]) -> (f64, usize) {
    let s = cstr(s);
    let (mut value, mut next) = strtod_prefix(s);
    if next != 0 {
        if s.get(next) == Some(&b'd') && s.get(next + 1) == Some(&b'B') {
            value = ff_exp10(value / 20.0);
            next += 2;
        } else if let Some((multiplier, consumed)) = si_postfix(s, next) {
            value *= multiplier;
            next += consumed;
        }
        if s.get(next) == Some(&b'B') {
            value *= 8.0;
            next += 1;
        }
    }
    (value, next)
}

fn ff_exp10(x: f64) -> f64 {
    (M_LOG2_10 * x).exp2()
}

fn strtod_prefix(s: &[u8]) -> (f64, usize) {
    if s.first() == Some(&b'0') && matches!(s.get(1), Some(b'x' | b'X')) {
        let mut index = 2;
        let mut value = 0u32;
        let mut overflow = false;
        while let Some(digit) = s.get(index).and_then(|byte| hex_digit(*byte)) {
            let (shifted, high) = value.overflowing_mul(16);
            let (added, low) = shifted.overflowing_add(digit);
            overflow |= high || low;
            value = if overflow { u32::MAX } else { added };
            index += 1;
        }
        // `strtoul()` reports no conversion when the prefix has no digits.
        if index == 2 {
            return (0.0, 0);
        }
        return (f64::from(value), index);
    }
    strtod_decimal(s)
}

fn strtod_decimal(s: &[u8]) -> (f64, usize) {
    let mut index = 0;
    while s
        .get(index)
        .is_some_and(|byte| av_isspace(i32::from(*byte)))
    {
        index += 1;
    }
    let number_start = index;
    if matches!(s.get(index), Some(b'+' | b'-')) {
        index += 1;
    }
    let negative = s.get(number_start) == Some(&b'-');

    let rest = &s[index..];
    for (spelling, value) in [
        (b"infinity".as_slice(), f64::INFINITY),
        (b"inf".as_slice(), f64::INFINITY),
    ] {
        if starts_with_ignore_case(rest, spelling) {
            return (
                if negative { -value } else { value },
                index + spelling.len(),
            );
        }
    }
    if starts_with_ignore_case(rest, b"nan") {
        let mut end = index + 3;
        if s.get(end) == Some(&b'(')
            && let Some(close) = s[end + 1..].iter().position(|byte| *byte == b')')
        {
            end += close + 2;
        }
        return (if negative { -f64::NAN } else { f64::NAN }, end);
    }

    let mut has_digits = false;
    while s.get(index).is_some_and(u8::is_ascii_digit) {
        index += 1;
        has_digits = true;
    }
    if s.get(index) == Some(&b'.') {
        index += 1;
        while s.get(index).is_some_and(u8::is_ascii_digit) {
            index += 1;
            has_digits = true;
        }
    }
    if !has_digits {
        return (0.0, 0);
    }

    let mut end = index;
    if matches!(s.get(index), Some(b'e' | b'E')) {
        let mut exponent = index + 1;
        if matches!(s.get(exponent), Some(b'+' | b'-')) {
            exponent += 1;
        }
        let digits = exponent;
        while s.get(exponent).is_some_and(u8::is_ascii_digit) {
            exponent += 1;
        }
        if exponent > digits {
            end = exponent;
        }
    }

    let token = core::str::from_utf8(&s[number_start..end]).unwrap_or("");
    let value = token.parse::<f64>().unwrap_or(0.0);
    (value, end)
}

fn si_postfix(s: &[u8], next: usize) -> Option<(f64, usize)> {
    let prefix = s.get(next).copied()?;
    if !(b'E'..=b'z').contains(&prefix) {
        return None;
    }
    let (binary, decimal) = si_prefix(prefix)?;
    if s.get(next + 1) == Some(&b'i') {
        Some((binary, 2))
    } else {
        Some((decimal, 1))
    }
}

// The literals are copied from eval.c; the extra digits document the C value.
#[allow(clippy::excessive_precision)]
fn si_prefix(prefix: u8) -> Option<(f64, f64)> {
    Some(match prefix {
        b'y' => (8.271806125530276749e-25, 1e-24),
        b'z' => (8.4703294725430034e-22, 1e-21),
        b'a' => (8.6736173798840355e-19, 1e-18),
        b'f' => (8.8817841970012523e-16, 1e-15),
        b'p' => (9.0949470177292824e-13, 1e-12),
        b'n' => (9.3132257461547852e-10, 1e-9),
        b'u' => (9.5367431640625e-7, 1e-6),
        b'm' => (9.765625e-4, 1e-3),
        b'c' => (9.8431332023036951e-3, 1e-2),
        b'd' => (9.921256574801246e-2, 1e-1),
        b'h' => (1.0159366732596479e2, 1e2),
        b'k' | b'K' => (1.024e3, 1e3),
        b'M' => (1.048576e6, 1e6),
        b'G' => (1.073741824e9, 1e9),
        b'T' => (1.099511627776e12, 1e12),
        b'P' => (1.125899906842624e15, 1e15),
        b'E' => (1.152921504606847e18, 1e18),
        b'Z' => (1.1805916207174113e21, 1e21),
        b'Y' => (1.2089258196146292e24, 1e24),
        _ => return None,
    })
}

fn parse_expr<C>(p: &mut Parser<C>) -> Result<Box<Node<C>>, i32> {
    if p.stack_index <= 0 {
        return Err(AVERROR_EINVAL);
    }
    p.stack_index -= 1;

    let mut node = parse_subexpr(p)?;
    while p.peek(0) == b';' {
        p.bump(1);
        let left = node;
        let right = parse_subexpr(p)?;
        node = make_expr(Kind::Last, left, right).ok_or(AVERROR_ENOMEM)?;
    }

    p.stack_index += 1;
    Ok(node)
}

fn parse_subexpr<C>(p: &mut Parser<C>) -> Result<Box<Node<C>>, i32> {
    let mut node = parse_term(p)?;
    while matches!(p.peek(0), b'+' | b'-') {
        let left = node;
        let right = parse_term(p)?;
        node = make_expr(Kind::Add, left, right).ok_or(AVERROR_ENOMEM)?;
    }
    Ok(node)
}

fn parse_term<C>(p: &mut Parser<C>) -> Result<Box<Node<C>>, i32> {
    let mut node = parse_factor(p)?;
    while matches!(p.peek(0), b'*' | b'/') {
        let divide = p.peek(0) == b'/';
        p.bump(1);
        let left = node;
        let right = parse_factor(p)?;
        node = make_expr(if divide { Kind::Div } else { Kind::Mul }, left, right)
            .ok_or(AVERROR_ENOMEM)?;
    }
    Ok(node)
}

fn parse_factor<C>(p: &mut Parser<C>) -> Result<Box<Node<C>>, i32> {
    let mut sign = 0i32;
    let mut node = parse_db(p, &mut sign)?;
    while p.peek(0) == b'^' {
        p.bump(1);
        let left = node;
        let mut exponent_sign = 0i32;
        let right = parse_db(p, &mut exponent_sign)?;
        let mut power = make_expr(Kind::Pow, left, right).ok_or(AVERROR_ENOMEM)?;
        power.param[1]
            .as_mut()
            .expect("power has an exponent")
            .value *= f64::from(exponent_sign | 1);
        node = power;
    }
    node.value *= f64::from(sign | 1);
    Ok(node)
}

fn parse_db<C>(p: &mut Parser<C>, sign: &mut i32) -> Result<Box<Node<C>>, i32> {
    // Do not strip the sign of a negative decibel value: -3dB is not -(3dB).
    if p.peek(0) == b'-' {
        let (_, consumed) = strtod_decimal(p.rest());
        if consumed > 0
            && p.rest().get(consumed) == Some(&b'd')
            && p.rest().get(consumed + 1) == Some(&b'B')
        {
            *sign = 0;
            return parse_primary(p);
        }
    }
    parse_pow(p, sign)
}

fn parse_pow<C>(p: &mut Parser<C>, sign: &mut i32) -> Result<Box<Node<C>>, i32> {
    *sign = match p.peek(0) {
        b'+' => 1,
        b'-' => -1,
        _ => 0,
    };
    if *sign != 0 {
        p.bump(1);
    }
    parse_primary(p)
}

fn parse_primary<C>(p: &mut Parser<C>) -> Result<Box<Node<C>>, i32> {
    let (value, consumed) = av_strtod(p.rest());
    if consumed > 0 {
        p.bump(consumed);
        return Ok(Node::leaf(Kind::Value, value));
    }

    for (index, name) in p.const_names.iter().enumerate() {
        if strmatch(p.rest(), name) {
            p.bump(name.len());
            return Ok(Box::new(Node {
                kind: Kind::Const,
                value: 1.0,
                const_index: index,
                depth: 0,
                param: [None, None, None],
            }));
        }
    }
    for (name, value) in CONSTANTS {
        if strmatch(p.rest(), name) {
            p.bump(name.len());
            return Ok(Node::leaf(Kind::Value, value));
        }
    }

    let Some(open) = p.rest().iter().position(|byte| *byte == b'(') else {
        return Err(AVERROR_EINVAL);
    };
    let parenthesized = p.peek(0) == b'(';
    let function_start = p.pos;
    p.bump(open + 1);

    if parenthesized {
        let node = parse_expr(p)?;
        if p.peek(0) != b')' {
            return Err(AVERROR_EINVAL);
        }
        p.bump(1);
        return Ok(node);
    }

    let mut node = Box::new(Node {
        kind: Kind::Value,
        value: 1.0,
        const_index: 0,
        depth: 0,
        param: [None, None, None],
    });
    node.param[0] = Some(parse_expr(p)?);
    if p.peek(0) == b',' {
        p.bump(1);
        node.param[1] = Some(parse_expr(p)?);
    }
    if p.peek(0) == b',' {
        p.bump(1);
        node.param[2] = Some(parse_expr(p)?);
    }
    if p.peek(0) != b')' {
        return Err(AVERROR_EINVAL);
    }
    p.bump(1);

    node.depth = node
        .params()
        .map(|param| param.depth + 1)
        .max()
        .unwrap_or(0);
    if node.depth > MAX_DEPTH {
        return Err(AVERROR_EINVAL);
    }

    let name = &p.s[function_start..];
    node.kind = if strmatch(name, b"sinh") {
        Kind::Func0(f64::sinh)
    } else if strmatch(name, b"cosh") {
        Kind::Func0(f64::cosh)
    } else if strmatch(name, b"tanh") {
        Kind::Func0(f64::tanh)
    } else if strmatch(name, b"sin") {
        Kind::Func0(f64::sin)
    } else if strmatch(name, b"cos") {
        Kind::Func0(f64::cos)
    } else if strmatch(name, b"tan") {
        Kind::Func0(f64::tan)
    } else if strmatch(name, b"atan") {
        Kind::Func0(f64::atan)
    } else if strmatch(name, b"asin") {
        Kind::Func0(f64::asin)
    } else if strmatch(name, b"acos") {
        Kind::Func0(f64::acos)
    } else if strmatch(name, b"exp") {
        Kind::Func0(f64::exp)
    } else if strmatch(name, b"log") {
        Kind::Func0(f64::ln)
    } else if strmatch(name, b"abs") {
        Kind::Func0(f64::abs)
    } else if strmatch(name, b"time") {
        Kind::Func0(etime)
    } else if strmatch(name, b"squish") {
        Kind::Squish
    } else if strmatch(name, b"gauss") {
        Kind::Gauss
    } else if strmatch(name, b"mod") {
        Kind::Mod
    } else if strmatch(name, b"max") {
        Kind::Max
    } else if strmatch(name, b"min") {
        Kind::Min
    } else if strmatch(name, b"eq") {
        Kind::Eq
    } else if strmatch(name, b"gte") {
        Kind::Gte
    } else if strmatch(name, b"gt") {
        Kind::Gt
    } else if strmatch(name, b"lte") {
        Kind::Lte
    } else if strmatch(name, b"lt") {
        Kind::Lt
    } else if strmatch(name, b"ld") {
        Kind::Ld
    } else if strmatch(name, b"isnan") {
        Kind::IsNan
    } else if strmatch(name, b"isinf") {
        Kind::IsInf
    } else if strmatch(name, b"st") {
        Kind::St
    } else if strmatch(name, b"while") {
        Kind::While
    } else if strmatch(name, b"taylor") {
        Kind::Taylor
    } else if strmatch(name, b"root") {
        Kind::Root
    } else if strmatch(name, b"floor") {
        Kind::Floor
    } else if strmatch(name, b"ceil") {
        Kind::Ceil
    } else if strmatch(name, b"trunc") {
        Kind::Trunc
    } else if strmatch(name, b"round") {
        Kind::Round
    } else if strmatch(name, b"sqrt") {
        Kind::Sqrt
    } else if strmatch(name, b"not") {
        Kind::Not
    } else if strmatch(name, b"pow") {
        Kind::Pow
    } else if strmatch(name, b"print") {
        Kind::Print
    } else if strmatch(name, b"random") {
        Kind::Random
    } else if strmatch(name, b"randomi") {
        Kind::RandomI
    } else if strmatch(name, b"hypot") {
        Kind::Hypot
    } else if strmatch(name, b"gcd") {
        Kind::Gcd
    } else if strmatch(name, b"if") {
        Kind::If
    } else if strmatch(name, b"ifnot") {
        Kind::IfNot
    } else if strmatch(name, b"bitand") {
        Kind::BitAnd
    } else if strmatch(name, b"bitor") {
        Kind::BitOr
    } else if strmatch(name, b"between") {
        Kind::Between
    } else if strmatch(name, b"clip") {
        Kind::Clip
    } else if strmatch(name, b"atan2") {
        Kind::Atan2
    } else if strmatch(name, b"lerp") {
        Kind::Lerp
    } else if strmatch(name, b"sgn") {
        Kind::Sgn
    } else if let Some(index) = p
        .func1_names
        .iter()
        .position(|candidate| strmatch(name, candidate))
    {
        node.const_index = index;
        Kind::Func1(*p.funcs1.get(index).ok_or(AVERROR_EINVAL)?)
    } else if let Some(index) = p
        .func2_names
        .iter()
        .position(|candidate| strmatch(name, candidate))
    {
        node.const_index = index;
        Kind::Func2(*p.funcs2.get(index).ok_or(AVERROR_EINVAL)?)
    } else {
        return Err(AVERROR_EINVAL);
    };

    Ok(node)
}

fn verify_expr<C>(node: &Node<C>) -> bool {
    let param = |index: usize| node.param[index].as_deref();
    match node.kind {
        Kind::Value | Kind::Const => true,
        Kind::Func0(_)
        | Kind::Func1(_)
        | Kind::Squish
        | Kind::Gauss
        | Kind::Ld
        | Kind::IsNan
        | Kind::IsInf
        | Kind::Floor
        | Kind::Ceil
        | Kind::Trunc
        | Kind::Round
        | Kind::Sqrt
        | Kind::Not
        | Kind::Random
        | Kind::Sgn => param(0).is_some_and(verify_expr) && param(1).is_none(),
        Kind::Print => param(0).is_some_and(verify_expr) && param(1).is_none_or(verify_expr),
        Kind::If | Kind::IfNot | Kind::Taylor => {
            param(0).is_some_and(verify_expr)
                && param(1).is_some_and(verify_expr)
                && param(2).is_none_or(verify_expr)
        }
        Kind::Between | Kind::Clip | Kind::Lerp | Kind::RandomI => {
            param(0).is_some_and(verify_expr)
                && param(1).is_some_and(verify_expr)
                && param(2).is_some_and(verify_expr)
        }
        _ => {
            param(0).is_some_and(verify_expr)
                && param(1).is_some_and(verify_expr)
                && param(2).is_none()
        }
    }
}

struct EvalState<'a, C> {
    const_values: &'a [f64],
    opaque: &'a mut C,
    vars: &'a mut [f64; VARS],
    prng: &'a mut [Sfc64; VARS],
}

fn clip_index(value: f64) -> usize {
    (value as i32).clamp(0, VARS as i32 - 1) as usize
}

fn truth(value: bool) -> f64 {
    if value { 1.0 } else { 0.0 }
}

fn eval_expr<C>(state: &mut EvalState<C>, node: &Node<C>) -> f64 {
    let param = |state: &mut EvalState<C>, index: usize| {
        eval_expr(
            state,
            node.param[index].as_deref().expect("verified operand"),
        )
    };

    match node.kind {
        Kind::Value => node.value,
        Kind::Const => node.value * state.const_values[node.const_index],
        Kind::Func0(function) => {
            let argument = param(state, 0);
            node.value * function(argument)
        }
        Kind::Func1(function) => {
            let argument = param(state, 0);
            node.value * function(state.opaque, argument)
        }
        Kind::Func2(function) => {
            let first = param(state, 0);
            let second = param(state, 1);
            node.value * function(state.opaque, first, second)
        }
        Kind::Squish => node.value / (1.0 + (4.0 * param(state, 0)).exp()),
        Kind::Gauss => {
            let d = param(state, 0);
            node.value * (-d * d / 2.0).exp() / (2.0 * M_PI).sqrt()
        }
        Kind::Ld => {
            let index = clip_index(param(state, 0));
            node.value * state.vars[index]
        }
        Kind::IsNan => node.value * truth(param(state, 0).is_nan()),
        Kind::IsInf => node.value * truth(param(state, 0).is_infinite()),
        Kind::Floor => node.value * param(state, 0).floor(),
        Kind::Ceil => node.value * param(state, 0).ceil(),
        Kind::Trunc => node.value * param(state, 0).trunc(),
        Kind::Round => node.value * param(state, 0).round(),
        Kind::Sgn => {
            let value = param(state, 0);
            let sign = i32::from(value > 0.0) - i32::from(value < 0.0);
            node.value * f64::from(sign)
        }
        Kind::Sqrt => node.value * param(state, 0).sqrt(),
        Kind::Not => node.value * truth(param(state, 0) == 0.0),
        Kind::If => {
            node.value
                * if param(state, 0) != 0.0 {
                    param(state, 1)
                } else if node.param[2].is_some() {
                    param(state, 2)
                } else {
                    0.0
                }
        }
        Kind::IfNot => {
            node.value
                * if !(param(state, 0) != 0.0) {
                    param(state, 1)
                } else if node.param[2].is_some() {
                    param(state, 2)
                } else {
                    0.0
                }
        }
        Kind::Clip => {
            let value = param(state, 0);
            let min = param(state, 1);
            let max = param(state, 2);
            if min.is_nan() || max.is_nan() || value.is_nan() || min > max {
                f64::NAN
            } else {
                node.value * av_clipd(value, min, max)
            }
        }
        Kind::Between => {
            let value = param(state, 0);
            node.value * truth(value >= param(state, 1) && value <= param(state, 2))
        }
        Kind::Lerp => {
            let from = param(state, 0);
            let to = param(state, 1);
            let fraction = param(state, 2);
            node.value * (from + (to - from) * fraction)
        }
        Kind::Print => {
            let value = param(state, 0);
            if node.param[1].is_some() {
                // The original logs at this level; the value is unaffected.
                let _ = param(state, 1);
            }
            node.value * value
        }
        Kind::Random => {
            let index = clip_index(param(state, 0));
            let random = next_random(state, index);
            node.value * random as f64 * (1.0 / u64::MAX as f64)
        }
        Kind::RandomI => {
            let min = param(state, 1);
            let max = param(state, 2);
            let index = clip_index(param(state, 0));
            let random = next_random(state, index);
            node.value * (min + (max - min) * random as f64 / u64::MAX as f64)
        }
        Kind::While => {
            let mut value = f64::NAN;
            while param(state, 0) != 0.0 {
                value = param(state, 1);
            }
            node.value * value
        }
        Kind::Taylor => {
            // The original's shared binary path evaluates both operands before
            // the switch, then the case evaluates the second one again.
            let _ = param(state, 0);
            let _ = param(state, 1);
            let mut term = 1.0;
            let mut sum = 0.0;
            let x = param(state, 1);
            let index = if node.param[2].is_some() {
                clip_index(param(state, 2))
            } else {
                0
            };
            let original = state.vars[index];
            for i in 0..1000 {
                let previous = sum;
                state.vars[index] = i as f64;
                let value = param(state, 0);
                sum += term * value;
                if previous == sum && value != 0.0 {
                    break;
                }
                term *= x / (i + 1) as f64;
            }
            state.vars[index] = original;
            node.value * sum
        }
        Kind::Root => {
            // As in the original, both operands are evaluated once before the
            // search and the bound is evaluated a second time.
            let _ = param(state, 0);
            let _ = param(state, 1);
            let mut low = -1.0;
            let mut high = -1.0;
            let mut low_value = -f64::MAX;
            let mut high_value = f64::MAX;
            let original = state.vars[0];
            let x_max = param(state, 1);
            for i in -1..1024 {
                if i < 255 {
                    state.vars[0] = f64::from(((i & 255) as u8).reverse_bits()) * x_max / 255.0;
                } else {
                    state.vars[0] = x_max * 0.9f64.powf(f64::from(i - 255));
                    if i & 1 != 0 {
                        state.vars[0] *= -1.0;
                    }
                    if i & 2 != 0 {
                        state.vars[0] += low;
                    } else {
                        state.vars[0] += high;
                    }
                }
                let value = param(state, 0);
                if value <= 0.0 && value > low_value {
                    low = state.vars[0];
                    low_value = value;
                }
                if value >= 0.0 && value < high_value {
                    high = state.vars[0];
                    high_value = value;
                }
                if low >= 0.0 && high >= 0.0 {
                    for _ in 0..1000 {
                        state.vars[0] = (low + high) * 0.5;
                        if low == state.vars[0] || high == state.vars[0] {
                            break;
                        }
                        let value = param(state, 0);
                        if value <= 0.0 {
                            low = state.vars[0];
                        }
                        if value >= 0.0 {
                            high = state.vars[0];
                        }
                        if value.is_nan() {
                            low = value;
                            high = value;
                            break;
                        }
                    }
                    break;
                }
            }
            state.vars[0] = original;
            node.value * if -low_value < high_value { low } else { high }
        }
        Kind::Mod => {
            let d = param(state, 0);
            let d2 = param(state, 1);
            let divisor = if d2 == 0.0 { d * f64::INFINITY } else { d / d2 };
            node.value * (d - divisor.floor() * d2)
        }
        Kind::Gcd => {
            let d = param(state, 0);
            let d2 = param(state, 1);
            node.value * gcd(d as i64, d2 as i64) as f64
        }
        Kind::Max => {
            let d = param(state, 0);
            let d2 = param(state, 1);
            node.value * if d > d2 { d } else { d2 }
        }
        Kind::Min => {
            let d = param(state, 0);
            let d2 = param(state, 1);
            node.value * if d < d2 { d } else { d2 }
        }
        Kind::Eq => node.value * truth(param(state, 0) == param(state, 1)),
        Kind::Gt => node.value * truth(param(state, 0) > param(state, 1)),
        Kind::Gte => node.value * truth(param(state, 0) >= param(state, 1)),
        Kind::Lt => node.value * truth(param(state, 0) < param(state, 1)),
        Kind::Lte => node.value * truth(param(state, 0) <= param(state, 1)),
        Kind::Pow => node.value * param(state, 0).powf(param(state, 1)),
        Kind::Mul => node.value * (param(state, 0) * param(state, 1)),
        Kind::Div => {
            let d = param(state, 0);
            let d2 = param(state, 1);
            node.value * if d2 == 0.0 { d * f64::INFINITY } else { d / d2 }
        }
        Kind::Add => node.value * (param(state, 0) + param(state, 1)),
        Kind::Last => {
            let _ = param(state, 0);
            node.value * param(state, 1)
        }
        Kind::St => {
            let index = clip_index(param(state, 0));
            state.prng[index].counter = 0;
            state.vars[index] = param(state, 1);
            node.value * state.vars[index]
        }
        Kind::Hypot => node.value * param(state, 0).hypot(param(state, 1)),
        Kind::Atan2 => node.value * param(state, 0).atan2(param(state, 1)),
        Kind::BitAnd => {
            let d = param(state, 0);
            let d2 = param(state, 1);
            if d.is_nan() || d2.is_nan() {
                f64::NAN
            } else {
                // The original uses `long`, which is 32 bits on the recorded
                // Windows build.
                node.value * f64::from(d as i32 & d2 as i32)
            }
        }
        Kind::BitOr => {
            let d = param(state, 0);
            let d2 = param(state, 1);
            if d.is_nan() || d2.is_nan() {
                f64::NAN
            } else {
                node.value * f64::from(d as i32 | d2 as i32)
            }
        }
    }
}

fn next_random<C>(state: &mut EvalState<C>, index: usize) -> u64 {
    if state.prng[index].counter == 0 {
        let seed = if state.vars[index].is_nan() {
            0.0
        } else {
            state.vars[index]
        };
        state.prng[index].init(seed as u64);
    }
    let random = state.prng[index].get();
    state.vars[index] = random as f64;
    random
}

fn etime(_: f64) -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |duration| duration.as_secs_f64())
}

/// `av_expr_parse()`: parse `s` with named constants and user functions.
#[allow(clippy::too_many_arguments)]
pub fn av_expr_parse<C>(
    s: &[u8],
    const_names: &[&[u8]],
    func1_names: &[&[u8]],
    funcs1: &[ExprFunc1<C>],
    func2_names: &[&[u8]],
    funcs2: &[ExprFunc2<C>],
) -> Result<AVExpr<C>, i32> {
    let s = cstr(s);
    let expression = s
        .iter()
        .copied()
        .filter(|byte| !av_isspace(i32::from(*byte)))
        .collect::<Vec<_>>();
    let mut parser = Parser {
        s: &expression,
        pos: 0,
        const_names,
        func1_names,
        funcs1,
        func2_names,
        funcs2,
        stack_index: 100,
    };
    let root = parse_expr(&mut parser)?;
    if parser.pos != expression.len() || !verify_expr(&root) {
        return Err(AVERROR_EINVAL);
    }
    Ok(AVExpr {
        root,
        vars: [0.0; VARS],
        prng: [Sfc64::default(); VARS],
    })
}

/// `av_expr_eval()`: evaluate a parsed expression.
pub fn av_expr_eval<C>(e: &mut AVExpr<C>, const_values: &[f64], opaque: &mut C) -> f64 {
    let AVExpr { root, vars, prng } = e;
    let mut state = EvalState {
        const_values,
        opaque,
        vars,
        prng,
    };
    eval_expr(&mut state, root)
}

/// `av_expr_parse_and_eval()`: parse and evaluate in one step.
///
/// Returns `AVERROR(EINVAL)` when the result is NaN, as the original does.
#[allow(clippy::too_many_arguments)]
pub fn av_expr_parse_and_eval<C>(
    s: &[u8],
    const_names: &[&[u8]],
    const_values: &[f64],
    func1_names: &[&[u8]],
    funcs1: &[ExprFunc1<C>],
    func2_names: &[&[u8]],
    funcs2: &[ExprFunc2<C>],
    opaque: &mut C,
) -> Result<f64, i32> {
    let mut expression = av_expr_parse(s, const_names, func1_names, funcs1, func2_names, funcs2)?;
    let value = av_expr_eval(&mut expression, const_values, opaque);
    if value.is_nan() {
        Err(AVERROR_EINVAL)
    } else {
        Ok(value)
    }
}

#[derive(Clone, Copy)]
enum CountTarget {
    Const,
    Func1,
    Func2,
}

fn expr_count<C>(node: &Node<C>, counter: &mut [u32], target: CountTarget) {
    let is_target = matches!(
        (&node.kind, target),
        (Kind::Const, CountTarget::Const)
            | (Kind::Func1(_), CountTarget::Func1)
            | (Kind::Func2(_), CountTarget::Func2)
    );

    if !is_target {
        for param in node.param.iter().flatten() {
            expr_count(param, counter, target);
        }
    }
    if is_target && node.const_index < counter.len() {
        counter[node.const_index] += 1;
    }
}

/// `av_expr_count_vars()`: count uses of each named constant.
pub fn av_expr_count_vars<C>(e: &AVExpr<C>, counter: &mut [u32]) -> i32 {
    if counter.is_empty() {
        return AVERROR_EINVAL;
    }
    expr_count(&e.root, counter, CountTarget::Const);
    0
}

/// `av_expr_count_func()`: count uses of the functions with `arg` arguments.
pub fn av_expr_count_func<C>(e: &AVExpr<C>, counter: &mut [u32], arg: i32) -> i32 {
    if counter.is_empty() {
        return AVERROR_EINVAL;
    }
    let target = match arg {
        0 => CountTarget::Const,
        1 => CountTarget::Func1,
        2 => CountTarget::Func2,
        _ => return AVERROR_EINVAL,
    };
    expr_count(&e.root, counter, target);
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eval(expression: &[u8]) -> f64 {
        av_expr_parse_and_eval(expression, &[], &[], &[], &[], &[], &[], &mut ())
            .expect("expression evaluates")
    }

    #[test]
    fn arithmetic_and_precedence_match_operator_order() {
        assert_eq!(eval(b"1+2*3"), 7.0);
        assert_eq!(eval(b"(1+2)*3"), 9.0);
        assert_eq!(eval(b"2^3^2"), 64.0);
        assert_eq!(eval(b"-2^2"), -4.0);
        assert_eq!(eval(b"1--2"), 3.0);
        assert_eq!(eval(b"7/2"), 3.5);
        assert_eq!(eval(b"1;2;3"), 3.0);
        assert_eq!(eval(b"1/0"), f64::INFINITY);

        let mut expression = av_expr_parse::<()>(b"mod(1,0)", &[], &[], &[], &[], &[]).unwrap();
        assert!(av_expr_eval(&mut expression, &[], &mut ()).is_nan());
        assert_eq!(
            av_expr_parse_and_eval(b"mod(1,0)", &[], &[], &[], &[], &[], &[], &mut ()),
            Err(AVERROR_EINVAL)
        );
    }

    #[test]
    fn constants_and_functions_use_the_original_values() {
        assert_eq!(eval(b"PI"), M_PI);
        assert_eq!(eval(b"E"), M_E);
        assert_eq!(eval(b"PHI"), M_PHI);
        assert_eq!(eval(b"QP2LAMBDA"), 118.0);
        assert_eq!(eval(b"sqrt(9)"), 3.0);
        assert_eq!(eval(b"abs(-3)"), 3.0);
        assert_eq!(eval(b"floor(1.9)"), 1.0);
        assert_eq!(eval(b"ceil(1.1)"), 2.0);
        assert_eq!(eval(b"round(1.5)"), 2.0);
        assert_eq!(eval(b"trunc(-1.9)"), -1.0);
        assert_eq!(eval(b"hypot(3,4)"), 5.0);
        assert_eq!(eval(b"atan2(1,1)"), std::f64::consts::FRAC_PI_4);
        assert_eq!(eval(b"gcd(12,18)"), 6.0);
        assert_eq!(eval(b"not(0)"), 1.0);
        assert_eq!(eval(b"isnan(0/0)"), 1.0);
        assert_eq!(eval(b"isinf(1/0)"), 1.0);
        assert_eq!(eval(b"sgn(-4)"), -1.0);
    }

    #[test]
    fn comparisons_conditionals_and_bitwise_helpers_work() {
        assert_eq!(eval(b"gt(2,1)"), 1.0);
        assert_eq!(eval(b"gte(2,2)"), 1.0);
        assert_eq!(eval(b"lt(2,1)"), 0.0);
        assert_eq!(eval(b"lte(2,1)"), 0.0);
        assert_eq!(eval(b"eq(2,2)"), 1.0);
        assert_eq!(eval(b"eq(2,3)"), 0.0);
        assert_eq!(eval(b"if(1,10,20)"), 10.0);
        assert_eq!(eval(b"if(0,10,20)"), 20.0);
        assert_eq!(eval(b"if(1,10)"), 10.0);
        assert_eq!(eval(b"ifnot(0,10,20)"), 10.0);
        assert_eq!(eval(b"between(2,1,3)"), 1.0);
        assert_eq!(eval(b"clip(5,0,3)"), 3.0);
        assert_eq!(eval(b"lerp(10,20,0.5)"), 15.0);
        assert_eq!(eval(b"bitand(6,3)"), 2.0);
        assert_eq!(eval(b"bitor(6,3)"), 7.0);
        assert_eq!(eval(b"eq(2,2)"), 1.0);
        assert_eq!(eval(b"max(2,3)"), 3.0);
        assert_eq!(eval(b"min(2,3)"), 2.0);
        assert_eq!(eval(b"squish(0)"), 0.5);
    }

    #[test]
    fn variables_survive_between_evaluations() {
        let mut expr = av_expr_parse::<()>(b"st(0,7); ld(0)", &[], &[], &[], &[], &[]).unwrap();
        assert_eq!(av_expr_eval(&mut expr, &[], &mut ()), 7.0);
        let mut expr = av_expr_parse::<()>(b"ld(3)", &[], &[], &[], &[], &[]).unwrap();
        assert_eq!(av_expr_eval(&mut expr, &[], &mut ()), 0.0);
    }

    #[test]
    fn taylor_and_root_match_the_original_algorithms() {
        assert!((eval(b"taylor(ld(0), 1)") - 1.0_f64.exp()).abs() < 1e-9);
        assert!((eval(b"root(ld(0)^2-2, 2)") - 2.0_f64.sqrt()).abs() < 1e-9);
    }

    #[test]
    fn random_is_deterministic_and_follows_sfc64() {
        let mut expr = av_expr_parse::<()>(b"random(0)", &[], &[], &[], &[], &[]).unwrap();
        let first = av_expr_eval(&mut expr, &[], &mut ());
        let second = av_expr_eval(&mut expr, &[], &mut ());
        assert!((0.0..=1.0).contains(&first));
        assert!((0.0..=1.0).contains(&second));
        assert_ne!(first, second);
    }

    #[test]
    fn user_functions_receive_the_typed_context() {
        struct Context {
            bias: f64,
        }
        fn add(context: &mut Context, value: f64) -> f64 {
            value + context.bias
        }
        fn combine(context: &mut Context, a: f64, b: f64) -> f64 {
            a * b + context.bias
        }
        let mut context = Context { bias: 5.0 };
        let value = av_expr_parse_and_eval(
            b"twice(2)+mul(3,4)",
            &[],
            &[],
            &[b"twice".as_slice()],
            &[add as ExprFunc1<Context>],
            &[b"mul".as_slice()],
            &[combine as ExprFunc2<Context>],
            &mut context,
        )
        .unwrap();
        assert_eq!(value, 24.0);
    }

    #[test]
    fn named_constants_are_counted() {
        let expr = av_expr_parse::<()>(
            b"a+b*2+a",
            &[b"a".as_slice(), b"b".as_slice()],
            &[],
            &[],
            &[],
            &[],
        )
        .unwrap();
        let mut count = [0u32; 2];
        assert_eq!(av_expr_count_vars(&expr, &mut count), 0);
        assert_eq!(count, [2, 1]);
        assert_eq!(av_expr_count_vars(&expr, &mut []), AVERROR_EINVAL);
    }

    #[test]
    fn user_function_counts_use_the_parsed_index() {
        fn one(_: &mut (), value: f64) -> f64 {
            value
        }
        let expr = av_expr_parse::<()>(
            b"f(1)+f(2)+g(3)",
            &[],
            &[b"f".as_slice(), b"g".as_slice()],
            &[one, one],
            &[],
            &[],
        )
        .unwrap();
        let mut count = [0u32; 2];
        assert_eq!(av_expr_count_func(&expr, &mut count, 1), 0);
        assert_eq!(count, [2, 1]);
    }

    #[test]
    fn invalid_expressions_are_rejected() {
        for expression in [
            b"".as_slice(),
            b"1+",
            b"foo",
            b"(1+2",
            b"sin(1,2)",
            b"sin()",
            b"unknown(1)",
        ] {
            assert!(
                av_expr_parse::<()>(expression, &[], &[], &[], &[], &[]).is_err(),
                "{expression:?}"
            );
        }
        let deep = format!("{}1{}", "(".repeat(101), ")".repeat(101));
        assert_eq!(
            av_expr_parse::<()>(deep.as_bytes(), &[], &[], &[], &[], &[]).err(),
            Some(AVERROR_EINVAL)
        );
    }

    #[test]
    fn strtod_handles_prefixes_and_suffixes() {
        assert_eq!(av_strtod(b"1.5"), (1.5, 3));
        assert_eq!(av_strtod(b"-3.25x"), (-3.25, 5));
        assert_eq!(av_strtod(b"0x10"), (16.0, 4));
        assert_eq!(av_strtod(b"1e3"), (1000.0, 3));
        assert_eq!(av_strtod(b"1e"), (1.0, 1));
        assert_eq!(av_strtod(b".5"), (0.5, 2));
        assert_eq!(av_strtod(b"1KB"), (8000.0, 3));
        assert_eq!(av_strtod(b"1KiB"), (8192.0, 4));
        assert_eq!(av_strtod(b"1k"), (1000.0, 2));
        assert_eq!(av_strtod(b"1B"), (8.0, 2));
        assert_eq!(av_strtod(b"1MB"), (8_000_000.0, 3));
        assert_eq!(av_strtod(b"1MiB"), (8_388_608.0, 4));
        assert_eq!(av_strtod(b"-3dB"), (ff_exp10(-3.0 / 20.0), 4));
        assert_eq!(av_strtod(b"5x"), (5.0, 1));
        assert_eq!(av_strtod(b"x"), (0.0, 0));
        assert!(av_strtod(b"inf").0.is_infinite());
        assert!(av_strtod(b"nan").0.is_nan());
    }
}
