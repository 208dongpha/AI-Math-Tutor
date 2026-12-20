//! Deterministic mathematical expression normalization and checking.
//!
//! M2 parses learner notation behind an explicit lexical allowlist, evaluates
//! expressions with `exmex` 0.21 and compares values numerically at seeded
//! sample points. `Verified` is numerical evidence, not a symbolic proof.

use std::fmt;

use exmex::{Differentiate, Express, FlatEx};
use serde::Serialize;
use thiserror::Error;

/// Maximum accepted expression length in Unicode scalar values.
pub const MAX_EXPRESSION_LENGTH: usize = 512;
/// Maximum accepted parenthesis nesting depth.
pub const MAX_NESTING_DEPTH: usize = 32;
/// Functions the M2 grammar can expose to an exercise.
pub const SUPPORTED_FUNCTIONS: [&str; 6] = ["sqrt", "sin", "cos", "tan", "exp", "ln"];
/// Number of candidate sample points drawn from a seeded interval.
pub const SAMPLE_COUNT: usize = 20;
/// Minimum valid expected samples required for a `Verified` verdict.
pub const MIN_VALID_SAMPLES: usize = 8;
/// Uncalibrated absolute tolerance approved for M2.
pub const DEFAULT_ABSOLUTE_TOLERANCE: f64 = 1e-6;
/// Uncalibrated relative tolerance approved for M2.
pub const DEFAULT_RELATIVE_TOLERANCE: f64 = 1e-6;

/// Identifiers reserved by the pinned `exmex` operator set or M2 functions.
const RESERVED_IDENTIFIERS: [&str; 39] = [
    "atan2", "min", "max", "abs", "signum", "sin", "cos", "tan", "asin", "acos", "atan", "sinh",
    "cosh", "tanh", "asinh", "acosh", "atanh", "floor", "round", "ceil", "trunc", "fract", "exp",
    "sqrt", "cbrt", "ln", "log2", "log10", "log", "PI", "I?", "E", "e", "TAU", "I,", "pi", "tau",
    "true", "false",
];

/// Structured parser/input failure. Learner input never causes a panic.
#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize)]
#[serde(tag = "kind", content = "detail", rename_all = "camelCase")]
pub enum MathInputError {
    /// Input exceeds [`MAX_EXPRESSION_LENGTH`] Unicode scalar values.
    #[error("expression exceeds the {MAX_EXPRESSION_LENGTH}-character limit")]
    InputTooLong,
    /// Parentheses exceed [`MAX_NESTING_DEPTH`] levels.
    #[error("parentheses exceed the {MAX_NESTING_DEPTH}-level nesting limit")]
    NestingTooDeep,
    /// Identifier, function, constant or symbol outside the grammar allowlist.
    #[error("unsupported symbol: {0}")]
    UnsupportedSymbol(String),
    /// Malformed expression syntax.
    #[error("malformed syntax: {0}")]
    MalformedSyntax(String),
    /// Exercise interval is non-finite, empty or reversed.
    #[error("invalid interval")]
    InvalidInterval,
    /// Grammar declaration is empty or contains an unsupported declaration.
    #[error("invalid grammar: {0}")]
    InvalidGrammar(String),
}

/// Explicit expression grammar boundary for one exercise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpressionGrammar {
    /// Exercise-declared variable names accepted as identifiers.
    pub variables: Vec<String>,
    /// Exercise-approved subset of [`SUPPORTED_FUNCTIONS`].
    pub allowed_functions: Vec<String>,
}

impl ExpressionGrammar {
    /// Builds a grammar from declared variables and allowed functions.
    pub fn new(variables: Vec<String>, allowed_functions: Vec<String>) -> Self {
        Self {
            variables,
            allowed_functions,
        }
    }

    /// Builds a single-variable exercise grammar.
    pub fn single<I>(variable: impl Into<String>, allowed_functions: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<String>,
    {
        Self {
            variables: vec![variable.into()],
            allowed_functions: allowed_functions.into_iter().map(Into::into).collect(),
        }
    }

    /// Validates the explicit allowlist declarations.
    pub fn validate(&self) -> Result<(), MathInputError> {
        if self.variables.is_empty() {
            return Err(MathInputError::InvalidGrammar(
                "at least one variable is required".to_string(),
            ));
        }
        let mut seen_variables: Vec<&str> = Vec::with_capacity(self.variables.len());
        for variable in &self.variables {
            if !is_valid_identifier(variable)
                || SUPPORTED_FUNCTIONS.contains(&variable.as_str())
                || RESERVED_IDENTIFIERS.contains(&variable.as_str())
            {
                return Err(MathInputError::InvalidGrammar(format!(
                    "unsupported variable name: {variable}"
                )));
            }
            if seen_variables.contains(&variable.as_str()) {
                return Err(MathInputError::InvalidGrammar(format!(
                    "duplicate variable name: {variable}"
                )));
            }
            seen_variables.push(variable);
        }
        for function in &self.allowed_functions {
            if !SUPPORTED_FUNCTIONS.contains(&function.as_str()) {
                return Err(MathInputError::InvalidGrammar(format!(
                    "unsupported function name: {function}"
                )));
            }
        }
        Ok(())
    }
}

/// Canonical text of a validated expression. It does not imply correctness.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedExpression {
    text: String,
}

impl NormalizedExpression {
    /// Returns the normalized expression text passed to `exmex`.
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// Consumes the wrapper and returns the normalized text.
    pub fn into_string(self) -> String {
        self.text
    }
}

impl fmt::Display for NormalizedExpression {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.text)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Number(String),
    Variable(String),
    Function(String),
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    OpenParen,
    CloseParen,
}

impl Token {
    fn is_binary_operator(&self) -> bool {
        matches!(
            self,
            Self::Plus | Self::Minus | Self::Star | Self::Slash | Self::Caret
        )
    }
}

/// Normalizes learner notation behind the explicit grammar boundary.
///
/// Enforces the input-length and nesting limits before parsing, validates every
/// identifier against the allowlist, inserts implicit multiplication only at
/// unambiguous token boundaries, converts decimal commas between digits and
/// accepts `**` as an alias for `^`.
pub fn normalize_expression(
    input: &str,
    grammar: &ExpressionGrammar,
) -> Result<NormalizedExpression, MathInputError> {
    grammar.validate()?;
    if input.chars().count() > MAX_EXPRESSION_LENGTH {
        return Err(MathInputError::InputTooLong);
    }
    let tokens = lex(input, grammar)?;
    if tokens.is_empty() {
        return Err(MathInputError::MalformedSyntax(
            "expression is empty".to_string(),
        ));
    }
    let tokens = insert_implicit_multiplication(tokens);
    validate_token_sequence(&tokens)?;
    let text = render_tokens(&tokens);
    validate_with_parser(&text, grammar)?;
    Ok(NormalizedExpression { text })
}

fn is_valid_identifier(name: &str) -> bool {
    let mut characters = name.chars();
    let Some(first) = characters.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    characters.all(|character| character.is_ascii_alphanumeric() || character == '_')
}

fn lex(input: &str, grammar: &ExpressionGrammar) -> Result<Vec<Token>, MathInputError> {
    let characters: Vec<char> = input.chars().collect();
    let mut tokens = Vec::new();
    let mut index = 0;
    let mut depth = 0usize;
    while index < characters.len() {
        let character = characters[index];
        if character.is_whitespace() {
            index += 1;
            continue;
        }
        if character.is_ascii_digit() || character == '.' || character == ',' {
            let (token, next) = lex_number(&characters, index)?;
            tokens.push(Token::Number(token));
            index = next;
            continue;
        }
        if character.is_ascii_alphabetic() {
            let start = index;
            index += 1;
            while index < characters.len()
                && (characters[index].is_ascii_alphanumeric() || characters[index] == '_')
            {
                index += 1;
            }
            let identifier: String = characters[start..index].iter().collect();
            if grammar.variables.contains(&identifier) {
                tokens.push(Token::Variable(identifier));
            } else if grammar.allowed_functions.contains(&identifier) {
                tokens.push(Token::Function(identifier));
            } else {
                return Err(MathInputError::UnsupportedSymbol(identifier));
            }
            continue;
        }
        match character {
            '(' => {
                depth += 1;
                if depth > MAX_NESTING_DEPTH {
                    return Err(MathInputError::NestingTooDeep);
                }
                tokens.push(Token::OpenParen);
                index += 1;
            }
            ')' => {
                if depth == 0 {
                    return Err(MathInputError::MalformedSyntax(
                        "unmatched closing parenthesis".to_string(),
                    ));
                }
                depth -= 1;
                tokens.push(Token::CloseParen);
                index += 1;
            }
            '+' => {
                tokens.push(Token::Plus);
                index += 1;
            }
            '-' => {
                tokens.push(Token::Minus);
                index += 1;
            }
            '*' => {
                if characters.get(index + 1) == Some(&'*') {
                    tokens.push(Token::Caret);
                    index += 2;
                } else {
                    tokens.push(Token::Star);
                    index += 1;
                }
            }
            '/' => {
                tokens.push(Token::Slash);
                index += 1;
            }
            '^' => {
                tokens.push(Token::Caret);
                index += 1;
            }
            ',' => {
                return Err(MathInputError::MalformedSyntax(
                    "a comma is only allowed as a decimal separator between digits".to_string(),
                ));
            }
            other => {
                return Err(MathInputError::UnsupportedSymbol(other.to_string()));
            }
        }
    }
    if depth != 0 {
        return Err(MathInputError::MalformedSyntax(
            "unclosed parenthesis".to_string(),
        ));
    }
    Ok(tokens)
}

fn lex_number(characters: &[char], start: usize) -> Result<(String, usize), MathInputError> {
    let mut text = String::new();
    let mut index = start;
    if characters[index] == ',' {
        return Err(MathInputError::MalformedSyntax(
            "a comma is only allowed as a decimal separator between digits".to_string(),
        ));
    }
    if characters[index] == '.' {
        let has_digit_after = characters.get(index + 1).is_some_and(char::is_ascii_digit);
        if !has_digit_after {
            return Err(MathInputError::MalformedSyntax(
                "invalid numeric literal".to_string(),
            ));
        }
        text.push('0');
        text.push('.');
        index += 1;
        while index < characters.len() && characters[index].is_ascii_digit() {
            text.push(characters[index]);
            index += 1;
        }
    } else {
        while index < characters.len() && characters[index].is_ascii_digit() {
            text.push(characters[index]);
            index += 1;
        }
        if let Some(separator) = characters.get(index).copied()
            && (separator == '.' || separator == ',')
        {
            let has_digit_after = characters.get(index + 1).is_some_and(char::is_ascii_digit);
            if !has_digit_after {
                return Err(MathInputError::MalformedSyntax(
                    "invalid numeric literal".to_string(),
                ));
            }
            text.push('.');
            index += 1;
            while index < characters.len() && characters[index].is_ascii_digit() {
                text.push(characters[index]);
                index += 1;
            }
        }
    }
    if let Some(next) = characters.get(index)
        && (*next == '.' || *next == ',')
    {
        return Err(MathInputError::MalformedSyntax(
            "invalid numeric literal".to_string(),
        ));
    }
    Ok((text, index))
}

fn needs_implicit_multiplication(previous: &Token, next: &Token) -> bool {
    match previous {
        Token::Number(_) | Token::Variable(_) => {
            matches!(
                next,
                Token::Variable(_) | Token::Function(_) | Token::OpenParen
            )
        }
        Token::CloseParen => {
            matches!(
                next,
                Token::Variable(_) | Token::Function(_) | Token::OpenParen | Token::Number(_)
            )
        }
        _ => false,
    }
}

fn insert_implicit_multiplication(tokens: Vec<Token>) -> Vec<Token> {
    let mut output = Vec::with_capacity(tokens.len().saturating_mul(2));
    for token in tokens {
        if let Some(previous) = output.last()
            && needs_implicit_multiplication(previous, &token)
        {
            output.push(Token::Star);
        }
        output.push(token);
    }
    output
}

fn validate_token_sequence(tokens: &[Token]) -> Result<(), MathInputError> {
    let mut expect_operand = true;
    for (index, token) in tokens.iter().enumerate() {
        if expect_operand {
            match token {
                Token::Number(_) | Token::Variable(_) => expect_operand = false,
                Token::Function(name) => {
                    if !matches!(tokens.get(index + 1), Some(Token::OpenParen)) {
                        return Err(MathInputError::MalformedSyntax(format!(
                            "function {name} must be followed by parentheses"
                        )));
                    }
                }
                Token::OpenParen => {
                    if matches!(tokens.get(index + 1), Some(Token::CloseParen)) {
                        return Err(MathInputError::MalformedSyntax(
                            "empty parentheses".to_string(),
                        ));
                    }
                }
                Token::Plus | Token::Minus => {}
                _ => {
                    return Err(MathInputError::MalformedSyntax(
                        "unexpected operator or closing parenthesis".to_string(),
                    ));
                }
            }
        } else if token.is_binary_operator() {
            expect_operand = true;
        } else if matches!(token, Token::CloseParen) {
            // Closing a parenthesized operand keeps the operand expectation.
        } else {
            return Err(MathInputError::MalformedSyntax(
                "missing operator between operands".to_string(),
            ));
        }
    }
    if expect_operand {
        return Err(MathInputError::MalformedSyntax(
            "expression is incomplete".to_string(),
        ));
    }
    Ok(())
}

fn render_tokens(tokens: &[Token]) -> String {
    let mut output = String::new();
    for (index, token) in tokens.iter().enumerate() {
        if let Some(previous) = index.checked_sub(1).and_then(|i| tokens.get(i)) {
            let no_space = matches!(
                (previous, token),
                (Token::OpenParen, _)
                    | (_, Token::CloseParen)
                    | (Token::Function(_), Token::OpenParen)
            );
            if !no_space {
                output.push(' ');
            }
        }
        match token {
            Token::Number(text) | Token::Variable(text) | Token::Function(text) => {
                output.push_str(text);
            }
            Token::Plus => output.push('+'),
            Token::Minus => output.push('-'),
            Token::Star => output.push('*'),
            Token::Slash => output.push('/'),
            Token::Caret => output.push('^'),
            Token::OpenParen => output.push('('),
            Token::CloseParen => output.push(')'),
        }
    }
    output
}

fn validate_with_parser(text: &str, grammar: &ExpressionGrammar) -> Result<(), MathInputError> {
    let expression = FlatEx::<f64>::parse(text)
        .map_err(|_| MathInputError::MalformedSyntax("parser rejected expression".to_string()))?;
    for variable in expression.var_names() {
        if !grammar.variables.contains(variable) {
            return Err(MathInputError::UnsupportedSymbol(variable.clone()));
        }
    }
    Ok(())
}

/// Finite interval on which candidate sample points are drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Interval {
    /// Finite lower bound, excluded from sampling.
    pub lower: f64,
    /// Finite upper bound, excluded from sampling.
    pub upper: f64,
}

impl Interval {
    /// Creates an interval without trusting it yet; validation is explicit.
    pub fn new(lower: f64, upper: f64) -> Self {
        Self { lower, upper }
    }

    /// Validates that the interval is finite, ordered and has interior points.
    pub fn validate(&self) -> Result<(), MathInputError> {
        if !self.lower.is_finite() || !self.upper.is_finite() || self.lower >= self.upper {
            return Err(MathInputError::InvalidInterval);
        }
        let width = self.upper - self.lower;
        if !width.is_finite() {
            return Err(MathInputError::InvalidInterval);
        }
        let midpoint = self.lower + width / 2.0;
        if !(midpoint > self.lower && midpoint < self.upper) {
            return Err(MathInputError::InvalidInterval);
        }
        Ok(())
    }
}

/// Exercise-approved variable, functions, interval and deterministic seed.
#[derive(Debug, Clone, PartialEq)]
pub struct MathContext {
    /// The single exercise variable, for example `x`.
    pub variable: String,
    /// Approved subset of [`SUPPORTED_FUNCTIONS`].
    pub allowed_functions: Vec<String>,
    /// Finite sampling interval; endpoints are excluded.
    pub interval: Interval,
    /// Seed for the stable deterministic sample generator.
    pub seed: u64,
}

impl MathContext {
    /// Builds a context for one exercise variable.
    pub fn new<I>(
        variable: impl Into<String>,
        allowed_functions: I,
        interval: Interval,
        seed: u64,
    ) -> Self
    where
        I: IntoIterator,
        I::Item: Into<String>,
    {
        Self {
            variable: variable.into(),
            allowed_functions: allowed_functions.into_iter().map(Into::into).collect(),
            interval,
            seed,
        }
    }

    /// Builds the explicit grammar matching this context.
    pub fn grammar(&self) -> ExpressionGrammar {
        ExpressionGrammar::single(self.variable.clone(), self.allowed_functions.clone())
    }

    /// Validates variable/function declarations and interval bounds.
    pub fn validate(&self) -> Result<(), MathInputError> {
        self.grammar().validate()?;
        self.interval.validate()
    }
}

/// Finite numeric evidence for a `Verified` result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NumericEvidence {
    /// Count of valid, in-tolerance sample points.
    pub valid_points: usize,
}

/// Observation at a counterexample point; non-finite values become `Undefined`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum ObservedValue {
    /// A finite numeric value.
    Finite(f64),
    /// The expression was undefined, non-finite or failed to evaluate there.
    Undefined,
}

impl ObservedValue {
    /// Returns the finite value when present; `Undefined` maps to `None`.
    pub fn as_finite(self) -> Option<f64> {
        match self {
            Self::Finite(value) => Some(value),
            Self::Undefined => None,
        }
    }
}

/// Finite evidence pointing at a sampled mismatch.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Counterexample {
    /// Sample point inside the interval.
    pub x: f64,
    /// Finite expected value at the sample.
    pub expected: f64,
    /// Finite learner value or an explicit undefined observation, never `NaN`.
    pub actual: ObservedValue,
}

/// Structured reason a check could not reach `Verified` or `Incorrect`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "detail", rename_all = "camelCase")]
pub enum UnverifiedReason {
    /// Input normalization/parsing or context validation failed.
    Input(MathInputError),
    /// `exmex` could not differentiate the expression.
    UnsupportedDifferentiation(String),
    /// Fewer than the required valid samples remained.
    InsufficientDomain {
        /// Number of valid expected samples found.
        valid_points: usize,
    },
}

impl From<MathInputError> for UnverifiedReason {
    fn from(error: MathInputError) -> Self {
        Self::Input(error)
    }
}

/// Result of a derivative submission check.
///
/// `Verified` means a numerical match on seeded sample points, not a proof.
#[derive(Debug, Clone, PartialEq)]
pub enum DerivativeVerdict {
    /// Numerically matched at the required number of valid samples.
    Verified {
        /// Numeric sample evidence.
        evidence: NumericEvidence,
    },
    /// A valid sample had a finite learner mismatch or undefined learner value.
    Incorrect {
        /// Counterexample with finite `x` and `expected`, and explicit actual state.
        evidence: Counterexample,
    },
    /// Input, differentiation or domain coverage prevented a verdict.
    Unverified {
        /// Structured reason for the lack of verdict.
        reason: UnverifiedReason,
    },
}

/// Numerical result of comparing two expressions on M2's seeded sample points.
///
/// `Equivalent` means numerical agreement, not symbolic identity.
#[derive(Debug, Clone, PartialEq)]
pub enum ExpressionVerdict {
    /// Both expressions matched at the required number of valid samples.
    Equivalent {
        /// Count of distinct finite interior samples used as evidence.
        evidence: NumericEvidence,
    },
    /// A finite template value had a finite mismatch or undefined learner value.
    Different {
        /// Sample point with the template value and observed learner value.
        evidence: Counterexample,
    },
    /// Input or domain coverage prevented a numerical comparison.
    Unverified {
        /// Structured reason for the lack of comparison.
        reason: UnverifiedReason,
    },
}

#[derive(Debug, Clone)]
struct ParsedExpression {
    _normalized: NormalizedExpression,
    expression: FlatEx<f64>,
}

impl ParsedExpression {
    fn parse(input: &str, grammar: &ExpressionGrammar) -> Result<Self, MathInputError> {
        let normalized = normalize_expression(input, grammar)?;
        let expression = FlatEx::<f64>::parse(normalized.as_str()).map_err(|_| {
            MathInputError::MalformedSyntax("parser rejected expression".to_string())
        })?;
        Ok(Self {
            _normalized: normalized,
            expression,
        })
    }

    fn evaluate_at(&self, variable: &str, value: f64) -> Option<f64> {
        evaluate_expression(&self.expression, variable, value)
    }

    fn differentiate(&self, variable: &str) -> Result<FlatEx<f64>, UnverifiedReason> {
        differentiate_expression(&self.expression, variable)
    }
}

fn evaluate_expression(expression: &FlatEx<f64>, variable: &str, value: f64) -> Option<f64> {
    let names = expression.var_names();
    let result = if names.is_empty() {
        expression.eval(&[])
    } else if names.len() == 1 && names[0] == variable {
        expression.eval(&[value])
    } else {
        return None;
    };
    result.ok().filter(|observed| observed.is_finite())
}

fn differentiate_expression(
    expression: &FlatEx<f64>,
    variable: &str,
) -> Result<FlatEx<f64>, UnverifiedReason> {
    let names = expression.var_names();
    if names.is_empty() {
        return FlatEx::<f64>::parse("0").map_err(|_| {
            UnverifiedReason::UnsupportedDifferentiation(
                "could not construct the zero derivative".to_string(),
            )
        });
    }
    if names.len() == 1 && names[0] == variable {
        return expression
            .clone()
            .partial(0)
            .map_err(|error| UnverifiedReason::UnsupportedDifferentiation(error.to_string()));
    }
    Err(UnverifiedReason::UnsupportedDifferentiation(
        "expression contains an undeclared variable".to_string(),
    ))
}

struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut value = self.state;
        value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        value ^ (value >> 31)
    }
}

fn sample_points(interval: Interval, seed: u64) -> Vec<f64> {
    const TWO_POW_53: f64 = 9_007_199_254_740_992.0;
    let mut rng = SplitMix64::new(seed);
    let width = interval.upper - interval.lower;
    (0..SAMPLE_COUNT)
        .map(|_| {
            let unit = ((rng.next_u64() >> 11) as f64 + 0.5) / TWO_POW_53;
            let point = interval.lower + unit * width;
            if point.is_finite() && point > interval.lower && point < interval.upper {
                point
            } else {
                interval.lower + width / 2.0
            }
        })
        .collect()
}

fn within_tolerance(expected: f64, actual: f64) -> bool {
    let allowed =
        DEFAULT_ABSOLUTE_TOLERANCE + DEFAULT_RELATIVE_TOLERANCE * expected.abs().max(actual.abs());
    (expected - actual).abs() <= allowed
}

fn has_sufficient_domain(valid_points: usize) -> bool {
    valid_points >= MIN_VALID_SAMPLES
}

fn is_interior_coordinate(point: f64, interval: Interval) -> bool {
    point.is_finite() && point > interval.lower && point < interval.upper
}

fn push_distinct_coordinate(coordinates: &mut Vec<f64>, point: f64) {
    if !coordinates.contains(&point) {
        coordinates.push(point);
    }
}

/// Checks a derivative submission numerically on seeded sample points.
///
/// The exercise function and its `exmex` derivative determine valid samples.
/// Any finite expected point with a mismatch or undefined learner value returns
/// `Incorrect`; fewer than eight valid expectation points returns `Unverified`.
pub fn check_derivative(function: &str, answer: &str, context: &MathContext) -> DerivativeVerdict {
    match check_derivative_inner(function, answer, context) {
        Ok(verdict) => verdict,
        Err(reason) => DerivativeVerdict::Unverified { reason },
    }
}

fn check_derivative_inner(
    function: &str,
    answer: &str,
    context: &MathContext,
) -> Result<DerivativeVerdict, UnverifiedReason> {
    context.validate()?;
    let grammar = context.grammar();
    let function_expression = ParsedExpression::parse(function, &grammar)?;
    let answer_expression = ParsedExpression::parse(answer, &grammar)?;
    let derivative_expression = function_expression.differentiate(&context.variable)?;

    let mut valid_points = Vec::new();
    for point in sample_points(context.interval, context.seed) {
        if !is_interior_coordinate(point, context.interval) {
            continue;
        }
        if function_expression
            .evaluate_at(&context.variable, point)
            .is_none()
        {
            continue;
        }
        let Some(expected) = evaluate_expression(&derivative_expression, &context.variable, point)
        else {
            continue;
        };
        let actual = match answer_expression.evaluate_at(&context.variable, point) {
            Some(value) => ObservedValue::Finite(value),
            None => ObservedValue::Undefined,
        };
        let matches = match actual {
            ObservedValue::Finite(value) => within_tolerance(expected, value),
            ObservedValue::Undefined => false,
        };
        if !matches {
            return Ok(DerivativeVerdict::Incorrect {
                evidence: Counterexample {
                    x: point,
                    expected,
                    actual,
                },
            });
        }
        push_distinct_coordinate(&mut valid_points, point);
    }
    let valid_points = valid_points.len();
    if !has_sufficient_domain(valid_points) {
        return Err(UnverifiedReason::InsufficientDomain { valid_points });
    }
    Ok(DerivativeVerdict::Verified {
        evidence: NumericEvidence { valid_points },
    })
}

/// Compares two expressions numerically on the context's seeded interval.
///
/// This is expression-to-expression equivalence using M2's shared sample
/// generator, distinct interior-coordinate counting, tolerance policy and
/// domain rule: at least eight distinct interior points where the expected
/// template expression is finite must all match; an undefined or mismatched
/// learner value at such a point returns `Different`, and fewer than eight
/// valid expected points returns `Unverified` rather than a vacuous match.
pub fn check_expression_equivalence(
    expected: &str,
    actual: &str,
    context: &MathContext,
) -> ExpressionVerdict {
    match check_expression_equivalence_inner(expected, actual, context) {
        Ok(verdict) => verdict,
        Err(reason) => ExpressionVerdict::Unverified { reason },
    }
}

fn check_expression_equivalence_inner(
    expected: &str,
    actual: &str,
    context: &MathContext,
) -> Result<ExpressionVerdict, UnverifiedReason> {
    context.validate()?;
    let grammar = context.grammar();
    let expected_expression = ParsedExpression::parse(expected, &grammar)?;
    let actual_expression = ParsedExpression::parse(actual, &grammar)?;

    let mut valid_points = Vec::new();
    for point in sample_points(context.interval, context.seed) {
        if !is_interior_coordinate(point, context.interval) {
            continue;
        }
        let Some(expected_value) = expected_expression.evaluate_at(&context.variable, point) else {
            continue;
        };
        let observed = match actual_expression.evaluate_at(&context.variable, point) {
            Some(value) => ObservedValue::Finite(value),
            None => ObservedValue::Undefined,
        };
        let matches = match observed {
            ObservedValue::Finite(value) => within_tolerance(expected_value, value),
            ObservedValue::Undefined => false,
        };
        if !matches {
            return Ok(ExpressionVerdict::Different {
                evidence: Counterexample {
                    x: point,
                    expected: expected_value,
                    actual: observed,
                },
            });
        }
        push_distinct_coordinate(&mut valid_points, point);
    }

    let valid_points = valid_points.len();
    if !has_sufficient_domain(valid_points) {
        return Err(UnverifiedReason::InsufficientDomain { valid_points });
    }
    Ok(ExpressionVerdict::Equivalent {
        evidence: NumericEvidence { valid_points },
    })
}

/// Which part of a guided decomposition a verdict refers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DecompositionStage {
    /// Exercise/context declaration or exercise-domain coverage.
    Exercise,
    /// Recomposition (`u*v`, `u/v` or `outer(inner(x))`) versus exercise.
    Recomposition,
    /// Submitted derivative of the first component (`u'`).
    UDerivative,
    /// Submitted derivative of the second component (`v'`).
    VDerivative,
    /// Submitted outer derivative `h'(t)` evaluated at `t = g(x)`.
    OuterDerivative,
    /// Submitted inner derivative `g'(x)`.
    InnerDerivative,
    /// Submitted final rule result.
    Result,
}

/// Learner decomposition inputs for guided checking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decomposition {
    /// Product decomposition `function = u * v` and its derivative steps.
    Product {
        /// First factor `u`.
        u: String,
        /// Second factor `v`.
        v: String,
        /// Submitted `u'`.
        u_prime: String,
        /// Submitted `v'`.
        v_prime: String,
        /// Submitted product-rule result.
        result: String,
    },
    /// Quotient decomposition `function = u / v` and its derivative steps.
    Quotient {
        /// Numerator `u`.
        u: String,
        /// Denominator `v`.
        v: String,
        /// Submitted `u'`.
        u_prime: String,
        /// Submitted `v'`.
        v_prime: String,
        /// Submitted quotient-rule result.
        result: String,
    },
    /// Composition decomposition `function = outer(inner(x))`.
    Composition {
        /// Declared input variable of the outer function, for example `t`.
        outer_variable: String,
        /// Outer function `h(t)`.
        outer: String,
        /// Inner function `g(x)`.
        inner: String,
        /// Submitted `h'(t)`.
        outer_prime: String,
        /// Submitted `g'(x)`.
        inner_prime: String,
        /// Submitted chain-rule result.
        result: String,
    },
}

impl Decomposition {
    /// Builds a product decomposition.
    pub fn product(
        u: impl Into<String>,
        v: impl Into<String>,
        u_prime: impl Into<String>,
        v_prime: impl Into<String>,
        result: impl Into<String>,
    ) -> Self {
        Self::Product {
            u: u.into(),
            v: v.into(),
            u_prime: u_prime.into(),
            v_prime: v_prime.into(),
            result: result.into(),
        }
    }

    /// Builds a quotient decomposition.
    pub fn quotient(
        u: impl Into<String>,
        v: impl Into<String>,
        u_prime: impl Into<String>,
        v_prime: impl Into<String>,
        result: impl Into<String>,
    ) -> Self {
        Self::Quotient {
            u: u.into(),
            v: v.into(),
            u_prime: u_prime.into(),
            v_prime: v_prime.into(),
            result: result.into(),
        }
    }

    /// Builds a composition decomposition with a declared outer variable.
    pub fn composition(
        outer_variable: impl Into<String>,
        outer: impl Into<String>,
        inner: impl Into<String>,
        outer_prime: impl Into<String>,
        inner_prime: impl Into<String>,
        result: impl Into<String>,
    ) -> Self {
        Self::Composition {
            outer_variable: outer_variable.into(),
            outer: outer.into(),
            inner: inner.into(),
            outer_prime: outer_prime.into(),
            inner_prime: inner_prime.into(),
            result: result.into(),
        }
    }
}

/// Result of a guided decomposition check.
///
/// `Verified` is numerical evidence over seeded samples, not a proof.
#[derive(Debug, Clone, PartialEq)]
pub enum DecompositionVerdict {
    /// All checked stages matched numerically.
    Verified {
        /// Conservative count of valid samples shared across checked stages.
        evidence: NumericEvidence,
    },
    /// A sampled mismatch or undefined learner value at the given stage.
    Incorrect {
        /// Stage where the check stopped.
        stage: DecompositionStage,
        /// Counterexample with explicit finite/undefined actual state.
        evidence: Counterexample,
    },
    /// Invalid input, unsupported differentiation or inadequate coverage.
    Unverified {
        /// Stage associated with the failure.
        stage: DecompositionStage,
        /// Structured reason for the lack of verdict.
        reason: UnverifiedReason,
    },
}

enum DecompositionFailure {
    Incorrect {
        stage: DecompositionStage,
        evidence: Counterexample,
    },
    Unverified {
        stage: DecompositionStage,
        reason: UnverifiedReason,
    },
}

type DecompositionResult<T> = Result<T, DecompositionFailure>;

fn unverified<T>(stage: DecompositionStage, reason: UnverifiedReason) -> DecompositionResult<T> {
    Err(DecompositionFailure::Unverified { stage, reason })
}

fn incorrect<T>(stage: DecompositionStage, evidence: Counterexample) -> DecompositionResult<T> {
    Err(DecompositionFailure::Incorrect { stage, evidence })
}

fn parse_component(
    input: &str,
    grammar: &ExpressionGrammar,
    stage: DecompositionStage,
) -> DecompositionResult<ParsedExpression> {
    ParsedExpression::parse(input, grammar).map_err(|error| DecompositionFailure::Unverified {
        stage,
        reason: UnverifiedReason::Input(error),
    })
}

fn differentiate_component(
    expression: &ParsedExpression,
    variable: &str,
    stage: DecompositionStage,
) -> DecompositionResult<FlatEx<f64>> {
    expression
        .differentiate(variable)
        .map_err(|reason| DecompositionFailure::Unverified { stage, reason })
}

fn finite_product(left: Option<f64>, right: Option<f64>) -> Option<f64> {
    let (Some(left), Some(right)) = (left, right) else {
        return None;
    };
    let product = left * right;
    product.is_finite().then_some(product)
}

fn finite_sum(left: Option<f64>, right: Option<f64>) -> Option<f64> {
    let (Some(left), Some(right)) = (left, right) else {
        return None;
    };
    let sum = left + right;
    sum.is_finite().then_some(sum)
}

fn check_stage(
    stage: DecompositionStage,
    points: &[f64],
    expected: impl Fn(f64) -> Option<f64>,
    actual: impl Fn(f64) -> Option<f64>,
) -> DecompositionResult<usize> {
    let mut matched = 0usize;
    for &point in points {
        let Some(expected_value) = expected(point).filter(|value| value.is_finite()) else {
            continue;
        };
        let observed = match actual(point).filter(|value| value.is_finite()) {
            Some(value) => ObservedValue::Finite(value),
            None => ObservedValue::Undefined,
        };
        let matches = match observed {
            ObservedValue::Finite(value) => within_tolerance(expected_value, value),
            ObservedValue::Undefined => false,
        };
        if !matches {
            return incorrect(
                stage,
                Counterexample {
                    x: point,
                    expected: expected_value,
                    actual: observed,
                },
            );
        }
        matched += 1;
    }
    if matched < MIN_VALID_SAMPLES {
        return unverified(
            stage,
            UnverifiedReason::InsufficientDomain {
                valid_points: matched,
            },
        );
    }
    Ok(matched)
}

fn exercise_valid_points(
    exercise: &ParsedExpression,
    exercise_derivative: &FlatEx<f64>,
    context: &MathContext,
) -> Vec<f64> {
    let mut points = Vec::new();
    for point in sample_points(context.interval, context.seed) {
        if !is_interior_coordinate(point, context.interval) {
            continue;
        }
        if exercise.evaluate_at(&context.variable, point).is_some()
            && evaluate_expression(exercise_derivative, &context.variable, point).is_some()
        {
            push_distinct_coordinate(&mut points, point);
        }
    }
    points
}

fn check_quotient_recomposition(
    exercise: &ParsedExpression,
    u: &ParsedExpression,
    v: &ParsedExpression,
    variable: &str,
    points: &[f64],
) -> DecompositionResult<usize> {
    let mut observations = Vec::with_capacity(points.len());
    let mut defined_count = 0usize;
    for &point in points {
        let Some(expected) = exercise.evaluate_at(variable, point) else {
            continue;
        };
        let quotient = match (
            u.evaluate_at(variable, point),
            v.evaluate_at(variable, point),
        ) {
            (Some(u_value), Some(v_value)) if v_value != 0.0 => {
                let value = u_value / v_value;
                value.is_finite().then_some(value)
            }
            _ => None,
        };
        if quotient.is_some() {
            defined_count += 1;
        }
        observations.push((point, expected, quotient));
    }
    if defined_count == 0 {
        return unverified(
            DecompositionStage::Recomposition,
            UnverifiedReason::InsufficientDomain { valid_points: 0 },
        );
    }
    let mut matched = 0usize;
    for (point, expected, quotient) in observations {
        let observed = match quotient {
            Some(value) => ObservedValue::Finite(value),
            None => ObservedValue::Undefined,
        };
        let matches = match observed {
            ObservedValue::Finite(value) => within_tolerance(expected, value),
            ObservedValue::Undefined => false,
        };
        if !matches {
            return incorrect(
                DecompositionStage::Recomposition,
                Counterexample {
                    x: point,
                    expected,
                    actual: observed,
                },
            );
        }
        matched += 1;
    }
    if matched < MIN_VALID_SAMPLES {
        return unverified(
            DecompositionStage::Recomposition,
            UnverifiedReason::InsufficientDomain {
                valid_points: matched,
            },
        );
    }
    Ok(matched)
}

/// Checks a guided product, quotient or composition decomposition numerically.
///
/// Each stage uses the approved seed, interval, tolerance and finite-value
/// policy. `Verified` means numerical match on seeded samples, not a proof.
pub fn check_decomposition(
    function: &str,
    decomposition: &Decomposition,
    context: &MathContext,
) -> DecompositionVerdict {
    match check_decomposition_inner(function, decomposition, context) {
        Ok(evidence) => DecompositionVerdict::Verified { evidence },
        Err(DecompositionFailure::Incorrect { stage, evidence }) => {
            DecompositionVerdict::Incorrect { stage, evidence }
        }
        Err(DecompositionFailure::Unverified { stage, reason }) => {
            DecompositionVerdict::Unverified { stage, reason }
        }
    }
}

fn check_decomposition_inner(
    function: &str,
    decomposition: &Decomposition,
    context: &MathContext,
) -> DecompositionResult<NumericEvidence> {
    context
        .validate()
        .map_err(|error| DecompositionFailure::Unverified {
            stage: DecompositionStage::Exercise,
            reason: UnverifiedReason::Input(error),
        })?;
    let grammar = context.grammar();
    let exercise = parse_component(function, &grammar, DecompositionStage::Exercise)?;
    let exercise_derivative =
        differentiate_component(&exercise, &context.variable, DecompositionStage::Exercise)?;
    let points = exercise_valid_points(&exercise, &exercise_derivative, context);
    if points.len() < MIN_VALID_SAMPLES {
        return unverified(
            DecompositionStage::Exercise,
            UnverifiedReason::InsufficientDomain {
                valid_points: points.len(),
            },
        );
    }
    let environment = DecompositionCheckEnv {
        exercise: &exercise,
        exercise_derivative: &exercise_derivative,
        points: &points,
        context,
        grammar: &grammar,
    };
    match decomposition {
        Decomposition::Product {
            u,
            v,
            u_prime,
            v_prime,
            result,
        } => check_product_decomposition(
            &environment,
            &ProductQuotientParts {
                u,
                v,
                u_prime,
                v_prime,
                result,
            },
        ),
        Decomposition::Quotient {
            u,
            v,
            u_prime,
            v_prime,
            result,
        } => check_quotient_decomposition(
            &environment,
            &ProductQuotientParts {
                u,
                v,
                u_prime,
                v_prime,
                result,
            },
        ),
        Decomposition::Composition {
            outer_variable,
            outer,
            inner,
            outer_prime,
            inner_prime,
            result,
        } => check_composition_decomposition(
            &environment,
            &CompositionParts {
                outer_variable,
                outer,
                inner,
                outer_prime,
                inner_prime,
                result,
            },
        ),
    }
}

struct DecompositionCheckEnv<'a> {
    exercise: &'a ParsedExpression,
    exercise_derivative: &'a FlatEx<f64>,
    points: &'a [f64],
    context: &'a MathContext,
    grammar: &'a ExpressionGrammar,
}

fn check_result_against_exercise_derivative(
    environment: &DecompositionCheckEnv<'_>,
    result_expression: &ParsedExpression,
) -> DecompositionResult<usize> {
    let variable = &environment.context.variable;
    check_stage(
        DecompositionStage::Result,
        environment.points,
        |point| evaluate_expression(environment.exercise_derivative, variable, point),
        |point| result_expression.evaluate_at(variable, point),
    )
}

struct ProductQuotientParts<'a> {
    u: &'a str,
    v: &'a str,
    u_prime: &'a str,
    v_prime: &'a str,
    result: &'a str,
}

struct CompositionParts<'a> {
    outer_variable: &'a str,
    outer: &'a str,
    inner: &'a str,
    outer_prime: &'a str,
    inner_prime: &'a str,
    result: &'a str,
}

fn check_product_decomposition(
    environment: &DecompositionCheckEnv<'_>,
    parts: &ProductQuotientParts<'_>,
) -> DecompositionResult<NumericEvidence> {
    let context = environment.context;
    let u_expression = parse_component(
        parts.u,
        environment.grammar,
        DecompositionStage::Recomposition,
    )?;
    let v_expression = parse_component(
        parts.v,
        environment.grammar,
        DecompositionStage::Recomposition,
    )?;
    let u_prime_expression = parse_component(
        parts.u_prime,
        environment.grammar,
        DecompositionStage::UDerivative,
    )?;
    let v_prime_expression = parse_component(
        parts.v_prime,
        environment.grammar,
        DecompositionStage::VDerivative,
    )?;
    let result_expression = parse_component(
        parts.result,
        environment.grammar,
        DecompositionStage::Result,
    )?;
    let u_derivative = differentiate_component(
        &u_expression,
        &context.variable,
        DecompositionStage::UDerivative,
    )?;
    let v_derivative = differentiate_component(
        &v_expression,
        &context.variable,
        DecompositionStage::VDerivative,
    )?;

    let recomposition = check_stage(
        DecompositionStage::Recomposition,
        environment.points,
        |point| environment.exercise.evaluate_at(&context.variable, point),
        |point| {
            finite_product(
                u_expression.evaluate_at(&context.variable, point),
                v_expression.evaluate_at(&context.variable, point),
            )
        },
    )?;
    let u_stage = check_stage(
        DecompositionStage::UDerivative,
        environment.points,
        |point| {
            u_expression
                .evaluate_at(&context.variable, point)
                .and_then(|_| evaluate_expression(&u_derivative, &context.variable, point))
        },
        |point| u_prime_expression.evaluate_at(&context.variable, point),
    )?;
    let v_stage = check_stage(
        DecompositionStage::VDerivative,
        environment.points,
        |point| {
            v_expression
                .evaluate_at(&context.variable, point)
                .and_then(|_| evaluate_expression(&v_derivative, &context.variable, point))
        },
        |point| v_prime_expression.evaluate_at(&context.variable, point),
    )?;
    let exercise_result_stage =
        check_result_against_exercise_derivative(environment, &result_expression)?;
    let rule_result_stage = check_stage(
        DecompositionStage::Result,
        environment.points,
        |point| {
            let u_value = u_expression.evaluate_at(&context.variable, point);
            let v_value = v_expression.evaluate_at(&context.variable, point);
            let u_derivative_value = evaluate_expression(&u_derivative, &context.variable, point);
            let v_derivative_value = evaluate_expression(&v_derivative, &context.variable, point);
            finite_sum(
                finite_product(u_derivative_value, v_value),
                finite_product(u_value, v_derivative_value),
            )
        },
        |point| result_expression.evaluate_at(&context.variable, point),
    )?;
    Ok(NumericEvidence {
        valid_points: recomposition
            .min(u_stage)
            .min(v_stage)
            .min(exercise_result_stage)
            .min(rule_result_stage),
    })
}

fn check_quotient_decomposition(
    environment: &DecompositionCheckEnv<'_>,
    parts: &ProductQuotientParts<'_>,
) -> DecompositionResult<NumericEvidence> {
    let context = environment.context;
    let u_expression = parse_component(
        parts.u,
        environment.grammar,
        DecompositionStage::Recomposition,
    )?;
    let v_expression = parse_component(
        parts.v,
        environment.grammar,
        DecompositionStage::Recomposition,
    )?;
    let u_prime_expression = parse_component(
        parts.u_prime,
        environment.grammar,
        DecompositionStage::UDerivative,
    )?;
    let v_prime_expression = parse_component(
        parts.v_prime,
        environment.grammar,
        DecompositionStage::VDerivative,
    )?;
    let result_expression = parse_component(
        parts.result,
        environment.grammar,
        DecompositionStage::Result,
    )?;
    let u_derivative = differentiate_component(
        &u_expression,
        &context.variable,
        DecompositionStage::UDerivative,
    )?;
    let v_derivative = differentiate_component(
        &v_expression,
        &context.variable,
        DecompositionStage::VDerivative,
    )?;

    let recomposition = check_quotient_recomposition(
        environment.exercise,
        &u_expression,
        &v_expression,
        &context.variable,
        environment.points,
    )?;
    let u_stage = check_stage(
        DecompositionStage::UDerivative,
        environment.points,
        |point| {
            u_expression
                .evaluate_at(&context.variable, point)
                .and_then(|_| evaluate_expression(&u_derivative, &context.variable, point))
        },
        |point| u_prime_expression.evaluate_at(&context.variable, point),
    )?;
    let v_stage = check_stage(
        DecompositionStage::VDerivative,
        environment.points,
        |point| {
            v_expression
                .evaluate_at(&context.variable, point)
                .and_then(|_| evaluate_expression(&v_derivative, &context.variable, point))
        },
        |point| v_prime_expression.evaluate_at(&context.variable, point),
    )?;
    let exercise_result_stage =
        check_result_against_exercise_derivative(environment, &result_expression)?;
    let rule_result_stage = check_stage(
        DecompositionStage::Result,
        environment.points,
        |point| {
            let u_value = u_expression.evaluate_at(&context.variable, point)?;
            let v_value = v_expression.evaluate_at(&context.variable, point)?;
            if v_value == 0.0 {
                return None;
            }
            let u_derivative_value = evaluate_expression(&u_derivative, &context.variable, point)?;
            let v_derivative_value = evaluate_expression(&v_derivative, &context.variable, point)?;
            let numerator = u_derivative_value * v_value - u_value * v_derivative_value;
            let denominator = v_value * v_value;
            if !numerator.is_finite() || !denominator.is_finite() || denominator == 0.0 {
                return None;
            }
            let value = numerator / denominator;
            value.is_finite().then_some(value)
        },
        |point| result_expression.evaluate_at(&context.variable, point),
    )?;
    Ok(NumericEvidence {
        valid_points: recomposition
            .min(u_stage)
            .min(v_stage)
            .min(exercise_result_stage)
            .min(rule_result_stage),
    })
}

fn check_composition_decomposition(
    environment: &DecompositionCheckEnv<'_>,
    parts: &CompositionParts<'_>,
) -> DecompositionResult<NumericEvidence> {
    let context = environment.context;
    let outer_grammar =
        ExpressionGrammar::single(parts.outer_variable, context.allowed_functions.clone());
    let inner_expression = parse_component(
        parts.inner,
        environment.grammar,
        DecompositionStage::Recomposition,
    )?;
    let outer_expression =
        ParsedExpression::parse(parts.outer, &outer_grammar).map_err(|error| {
            DecompositionFailure::Unverified {
                stage: DecompositionStage::Recomposition,
                reason: UnverifiedReason::Input(error),
            }
        })?;
    let outer_prime_expression = ParsedExpression::parse(parts.outer_prime, &outer_grammar)
        .map_err(|error| DecompositionFailure::Unverified {
            stage: DecompositionStage::OuterDerivative,
            reason: UnverifiedReason::Input(error),
        })?;
    let inner_prime_expression = parse_component(
        parts.inner_prime,
        environment.grammar,
        DecompositionStage::InnerDerivative,
    )?;
    let result_expression = parse_component(
        parts.result,
        environment.grammar,
        DecompositionStage::Result,
    )?;
    let outer_derivative = differentiate_component(
        &outer_expression,
        parts.outer_variable,
        DecompositionStage::OuterDerivative,
    )?;
    let inner_derivative = differentiate_component(
        &inner_expression,
        &context.variable,
        DecompositionStage::InnerDerivative,
    )?;

    let recomposition = check_stage(
        DecompositionStage::Recomposition,
        environment.points,
        |point| environment.exercise.evaluate_at(&context.variable, point),
        |point| {
            let inner_value = inner_expression.evaluate_at(&context.variable, point)?;
            outer_expression.evaluate_at(parts.outer_variable, inner_value)
        },
    )?;
    let outer_stage = check_stage(
        DecompositionStage::OuterDerivative,
        environment.points,
        |point| {
            let inner_value = inner_expression.evaluate_at(&context.variable, point)?;
            evaluate_expression(&outer_derivative, parts.outer_variable, inner_value)
        },
        |point| {
            let inner_value = inner_expression.evaluate_at(&context.variable, point)?;
            outer_prime_expression.evaluate_at(parts.outer_variable, inner_value)
        },
    )?;
    let inner_stage = check_stage(
        DecompositionStage::InnerDerivative,
        environment.points,
        |point| {
            inner_expression
                .evaluate_at(&context.variable, point)
                .and_then(|_| evaluate_expression(&inner_derivative, &context.variable, point))
        },
        |point| inner_prime_expression.evaluate_at(&context.variable, point),
    )?;
    let exercise_result_stage =
        check_result_against_exercise_derivative(environment, &result_expression)?;
    let rule_result_stage = check_stage(
        DecompositionStage::Result,
        environment.points,
        |point| {
            let inner_value = inner_expression.evaluate_at(&context.variable, point)?;
            let outer_derivative_value =
                evaluate_expression(&outer_derivative, parts.outer_variable, inner_value)?;
            let inner_derivative_value =
                evaluate_expression(&inner_derivative, &context.variable, point)?;
            finite_product(Some(outer_derivative_value), Some(inner_derivative_value))
        },
        |point| result_expression.evaluate_at(&context.variable, point),
    )?;
    Ok(NumericEvidence {
        valid_points: recomposition
            .min(outer_stage)
            .min(inner_stage)
            .min(exercise_result_stage)
            .min(rule_result_stage),
    })
}

#[cfg(test)]
mod tests {
    use super::{Interval, MIN_VALID_SAMPLES, SAMPLE_COUNT, has_sufficient_domain, sample_points};

    #[test]
    fn sampling_is_stable_and_stays_inside_the_open_interval() {
        let interval = Interval::new(-1.0, 1.0);
        let first = sample_points(interval, 42);
        let second = sample_points(interval, 42);
        assert_eq!(first, second);
        assert_eq!(first.len(), SAMPLE_COUNT);
        assert_eq!(first[0], 0.483_129_757_543_646_84);
        assert!(first.iter().all(|x| *x > -1.0 && *x < 1.0));
        assert_outside_endpoints(&sample_points(Interval::new(2.0, 5.0), 7), 2.0, 5.0);
        assert_ne!(first, sample_points(interval, 43));
    }

    #[test]
    fn minimum_valid_sample_threshold_is_inclusive() {
        assert!(!has_sufficient_domain(MIN_VALID_SAMPLES - 1));
        assert!(has_sufficient_domain(MIN_VALID_SAMPLES));
    }

    fn assert_outside_endpoints(points: &[f64], lower: f64, upper: f64) {
        assert!(points.iter().all(|x| *x > lower && *x < upper));
    }
}
