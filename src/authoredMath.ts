import { splitMathText } from "./math";

type MathToken =
  | { kind: "number"; value: string }
  | { kind: "identifier"; value: string }
  | { kind: "function"; value: string }
  | { kind: "operator"; value: string }
  | { kind: "lparen" }
  | { kind: "rparen" }
  | { kind: "comma" }
  | { kind: "prime" };

type MathNode =
  | { kind: "number"; value: string }
  | { kind: "identifier"; value: string; primes: number }
  | { kind: "function"; name: string; argument: MathNode | null }
  | { kind: "group"; inner: MathNode; primes: number }
  | { kind: "tuple"; items: MathNode[] }
  | { kind: "unary"; op: string; operand: MathNode }
  | { kind: "power"; base: MathNode; exponent: MathNode }
  | {
      kind: "binary";
      op: string;
      left: MathNode;
      right: MathNode;
      implicit: boolean;
    };

const FUNCTIONS = new Set(["sin", "cos", "tan", "exp", "ln", "log", "sqrt"]);
const OPERATORS = new Set(["+", "-", "*", "/", "^", "=", ">", "<"]);
const LATEX_FUNCTIONS: Record<string, string> = {
  sin: "\\sin",
  cos: "\\cos",
  tan: "\\tan",
  exp: "\\exp",
  ln: "\\ln",
  log: "\\log",
  sqrt: "\\sqrt",
};

function isDigit(value: string | undefined): boolean {
  return value !== undefined && value >= "0" && value <= "9";
}

function isLower(value: string | undefined): boolean {
  return value !== undefined && value >= "a" && value <= "z";
}

function isUnicodeWordCharacter(value: string | undefined): boolean {
  return value !== undefined && /[\p{L}\p{M}]/u.test(value);
}

function lexMath(source: string, start: number): {
  tokens: MathToken[];
  end: number;
  hasStrong: boolean;
} | null {
  const tokens: MathToken[] = [];
  let index = start;
  let lastTokenEnd = start;
  let parenDepth = 0;

  while (index < source.length) {
    const character = source[index];
    if (character === undefined) {
      break;
    }
    if (/\s/.test(character)) {
      index += 1;
      continue;
    }
    if (isDigit(character)) {
      let end = index + 1;
      while (isDigit(source[end])) {
        end += 1;
      }
      if (source[end] === "." && isDigit(source[end + 1])) {
        end += 2;
        while (isDigit(source[end])) {
          end += 1;
        }
      }
      tokens.push({ kind: "number", value: source.slice(index, end) });
      index = end;
      lastTokenEnd = end;
      continue;
    }
    if (isLower(character)) {
      let end = index + 1;
      while (isLower(source[end])) {
        end += 1;
      }
      const word = source.slice(index, end);
      const previous = tokens[tokens.length - 1];
      const adjacentToNumber = index === lastTokenEnd && previous?.kind === "number";
      if (FUNCTIONS.has(word)) {
        tokens.push({ kind: "function", value: word });
      } else if (word === "dy" || word === "dx") {
        tokens.push({ kind: "identifier", value: word });
      } else if (word.length === 1) {
        tokens.push({ kind: "identifier", value: word });
      } else if (adjacentToNumber && /^[a-z]{2,3}$/.test(word)) {
        for (const letter of word) {
          tokens.push({ kind: "identifier", value: letter });
        }
      } else {
        break;
      }
      index = end;
      lastTokenEnd = end;
      continue;
    }
    if (character === "'") {
      if (tokens.length === 0) {
        break;
      }
      tokens.push({ kind: "prime" });
      index += 1;
      lastTokenEnd = index;
      continue;
    }
    if (character === "(") {
      tokens.push({ kind: "lparen" });
      parenDepth += 1;
      index += 1;
      lastTokenEnd = index;
      continue;
    }
    if (character === ")") {
      if (parenDepth === 0) {
        break;
      }
      tokens.push({ kind: "rparen" });
      parenDepth -= 1;
      index += 1;
      lastTokenEnd = index;
      continue;
    }
    if (character === ",") {
      if (parenDepth === 0) {
        break;
      }
      tokens.push({ kind: "comma" });
      index += 1;
      lastTokenEnd = index;
      continue;
    }
    if (OPERATORS.has(character)) {
      tokens.push({ kind: "operator", value: character });
      index += 1;
      lastTokenEnd = index;
      continue;
    }
    break;
  }

  if (tokens.length === 0 || parenDepth !== 0) {
    return null;
  }
  const hasStrong =
    tokens.some((token) => token.kind !== "identifier") ||
    tokens.length > 1 ||
    (tokens[0]?.kind === "identifier" && tokens[0].value !== "a");
  return { tokens, end: lastTokenEnd, hasStrong };
}

class MathParser {
  private index = 0;

  constructor(private readonly tokens: MathToken[]) {}

  parse(): MathNode | null {
    const node = this.parseRelation();
    if (node === null || this.index !== this.tokens.length) {
      return null;
    }
    return node;
  }

  private peek(): MathToken | undefined {
    return this.tokens[this.index];
  }

  private peekOperator(): string | undefined {
    const token = this.peek();
    return token?.kind === "operator" ? token.value : undefined;
  }

  private consumePrimes(): number {
    let count = 0;
    while (this.peek()?.kind === "prime") {
      this.index += 1;
      count += 1;
    }
    return count;
  }

  private startsPrimary(): boolean {
    const token = this.peek();
    return (
      token?.kind === "number" ||
      token?.kind === "identifier" ||
      token?.kind === "function" ||
      token?.kind === "lparen"
    );
  }

  private parseRelation(): MathNode | null {
    let left = this.parseAddSub();
    if (left === null) {
      return null;
    }
    while (true) {
      const op = this.peekOperator();
      if (op !== "=" && op !== ">" && op !== "<") {
        break;
      }
      this.index += 1;
      const right = this.parseAddSub();
      if (right === null) {
        return null;
      }
      left = { kind: "binary", op, left, right, implicit: false };
    }
    return left;
  }

  private parseAddSub(): MathNode | null {
    let left = this.parseMulDiv();
    if (left === null) {
      return null;
    }
    while (true) {
      const op = this.peekOperator();
      if (op !== "+" && op !== "-") {
        break;
      }
      this.index += 1;
      const right = this.parseMulDiv();
      if (right === null) {
        return null;
      }
      left = { kind: "binary", op, left, right, implicit: false };
    }
    return left;
  }

  private parseMulDiv(): MathNode | null {
    let left = this.parseUnary();
    if (left === null) {
      return null;
    }
    while (true) {
      const op = this.peekOperator();
      if (op === "*" || op === "/") {
        this.index += 1;
        const right = this.parseUnary();
        if (right === null) {
          return null;
        }
        left = { kind: "binary", op, left, right, implicit: false };
        continue;
      }
      if (this.startsPrimary()) {
        const right = this.parseUnary();
        if (right === null) {
          return null;
        }
        left = { kind: "binary", op: "*", left, right, implicit: true };
        continue;
      }
      break;
    }
    return left;
  }

  private parseUnary(): MathNode | null {
    const op = this.peekOperator();
    if (op === "-" || op === "+") {
      this.index += 1;
      const operand = this.parseUnary();
      return operand === null ? null : { kind: "unary", op, operand };
    }
    return this.parsePower();
  }

  private parsePower(): MathNode | null {
    const base = this.parsePrimary();
    if (base === null) {
      return null;
    }
    if (this.peekOperator() === "^") {
      this.index += 1;
      const exponent = this.parseUnary();
      if (exponent === null) {
        return null;
      }
      return { kind: "power", base, exponent };
    }
    return base;
  }

  private parsePrimary(): MathNode | null {
    const token = this.peek();
    if (token === undefined) {
      return null;
    }
    if (token.kind === "number") {
      this.index += 1;
      return { kind: "number", value: token.value };
    }
    if (token.kind === "identifier") {
      this.index += 1;
      return {
        kind: "identifier",
        value: token.value,
        primes: this.consumePrimes(),
      };
    }
    if (token.kind === "function") {
      this.index += 1;
      if (this.peek()?.kind === "lparen") {
        const argument = this.parseGroup();
        if (argument === null) {
          return null;
        }
        return { kind: "function", name: token.value, argument };
      }
      return { kind: "identifier", value: token.value, primes: 0 };
    }
    if (token.kind === "lparen") {
      return this.parseGroup();
    }
    return null;
  }

  private parseGroup(): MathNode | null {
    if (this.peek()?.kind !== "lparen") {
      return null;
    }
    this.index += 1;
    const inner = this.parseExpression();
    if (inner === null || this.peek()?.kind !== "rparen") {
      return null;
    }
    this.index += 1;
    return { kind: "group", inner, primes: this.consumePrimes() };
  }

  private parseExpression(): MathNode | null {
    const first = this.parseRelation();
    if (first === null) {
      return null;
    }
    if (this.peek()?.kind !== "comma") {
      return first;
    }
    const items = [first];
    while (this.peek()?.kind === "comma") {
      this.index += 1;
      const next = this.parseRelation();
      if (next === null) {
        return null;
      }
      items.push(next);
    }
    return { kind: "tuple", items };
  }
}

function renderImplicit(left: MathNode, right: MathNode): string {
  const leftLatex = renderMathNode(left);
  const rightLatex = renderMathNode(right);
  if (right.kind === "function") {
    return `${leftLatex} ${rightLatex}`;
  }
  return `${leftLatex}${rightLatex}`;
}

function fractionPart(node: MathNode): string {
  if (node.kind === "group") {
    return renderMathNode(node.inner);
  }
  if (
    node.kind === "binary" &&
    node.op !== "*" &&
    node.op !== "/"
  ) {
    return `(${renderMathNode(node)})`;
  }
  return renderMathNode(node);
}

function powerBase(node: MathNode): string {
  const latex = renderMathNode(node);
  if (
    node.kind === "binary" ||
    node.kind === "unary" ||
    node.kind === "tuple"
  ) {
    return `(${latex})`;
  }
  return latex;
}

function renderMathNode(node: MathNode): string {
  switch (node.kind) {
    case "number":
      return node.value;
    case "identifier":
      return `${node.value}${"'".repeat(node.primes)}`;
    case "group":
      return `(${renderMathNode(node.inner)})${"'".repeat(node.primes)}`;
    case "tuple":
      return node.items.map(renderMathNode).join(", ");
    case "function": {
      const command = LATEX_FUNCTIONS[node.name] ?? `\\${node.name}`;
      if (node.argument === null) {
        return command;
      }
      if (node.name === "sqrt" && node.argument.kind === "group") {
        return `\\sqrt{${renderMathNode(node.argument.inner)}}`;
      }
      return `${command}${renderMathNode(node.argument)}`;
    }
    case "unary":
      return `${node.op}${renderMathNode(node.operand)}`;
    case "power":
      return `${powerBase(node.base)}^{${renderMathNode(node.exponent)}}`;
    case "binary":
      if (node.op === "/") {
        return `\\frac{${fractionPart(node.left)}}{${fractionPart(node.right)}}`;
      }
      if (node.op === "*") {
        return node.implicit
          ? renderImplicit(node.left, node.right)
          : `${renderMathNode(node.left)} \\cdot ${renderMathNode(node.right)}`;
      }
      return `${renderMathNode(node.left)} ${node.op} ${renderMathNode(node.right)}`;
  }
}

function canStartMath(text: string, index: number): boolean {
  const character = text[index];
  if (character === undefined) {
    return false;
  }
  const previous = index > 0 ? text[index - 1] : undefined;
  if (isLower(character)) {
    return !isLower(previous) && !isUnicodeWordCharacter(previous) && previous !== "'";
  }
  if (isDigit(character)) {
    return (
      !isLower(previous) &&
      !isUnicodeWordCharacter(previous) &&
      previous !== "'"
    );
  }
  return character === "(" || character === "-";
}

function formatAuthoredText(text: string): string {
  let output = "";
  let index = 0;
  while (index < text.length) {
    const character = text[index];
    if (character === undefined) {
      break;
    }
    if (canStartMath(text, index)) {
      const lexed = lexMath(text, index);
      if (lexed !== null && lexed.hasStrong) {
        const parsed = new MathParser(lexed.tokens).parse();
        // Do not cut a math token out of a non-ASCII word such as "hàm" or
        // "và" where an ASCII letter is followed by a Vietnamese diacritic.
        if (parsed !== null && !isUnicodeWordCharacter(text[lexed.end])) {
          output += `\\(${renderMathNode(parsed)}\\)`;
          index = lexed.end;
          continue;
        }
      }
    }
    output += character;
    index += 1;
  }
  return output;
}

/**
 * Converts raw authored prose containing ASCII math into explicit `\(...\)`
 * delimiters for KaTeX without mutating authored storage, grading or hint
 * validation inputs. Existing explicit delimiters are preserved.
 */
export function formatAuthoredMath(input: string): string {
  if (input.length === 0) {
    return input;
  }
  return splitMathText(input)
    .map((segment) =>
      segment.kind === "math" ? segment.raw : formatAuthoredText(segment.value),
    )
    .join("");
}
