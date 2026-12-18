//! Deterministic mathematical expression normalization and checking.
//!
//! M2 parses learner notation behind an explicit lexical allowlist, evaluates
//! expressions with `exmex` 0.21 and compares values numerically at seeded
//! sample points. `Verified` is numerical evidence, not a symbolic proof.

use std::fmt;

use exmex::{Differentiate, Express, FlatEx};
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
#[derive(Debug, Clone, PartialEq, Eq, Error)]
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NumericEvidence {
    /// Count of valid, in-tolerance sample points.
    pub valid_points: usize,
}

/// Observation at a counterexample point; non-finite values become `Undefined`.
#[derive(Debug, Clone, Copy, PartialEq)]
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
#[derive(Debug, Clone, PartialEq)]
pub struct Counterexample {
    /// Sample point inside the interval.
    pub x: f64,
    /// Finite expected value at the sample.
    pub expected: f64,
    /// Finite learner value or an explicit undefined observation, never `NaN`.
    pub actual: ObservedValue,
}

/// Structured reason a check could not reach `Verified` or `Incorrect`.
#[derive(Debug, Clone, PartialEq, Eq)]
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

    let mut valid_points = 0usize;
    for point in sample_points(context.interval, context.seed) {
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
        valid_points += 1;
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
    }
    if !has_sufficient_domain(valid_points) {
        return Err(UnverifiedReason::InsufficientDomain { valid_points });
    }
    Ok(DerivativeVerdict::Verified {
        evidence: NumericEvidence { valid_points },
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
