import katex from "katex";

import { splitMathText } from "../math";

const KATEX_OPTIONS = {
  output: "htmlAndMathml" as const,
  throwOnError: true,
  strict: "ignore" as const,
  trust: false,
  maxExpand: 1000,
  maxSize: 20,
};

/**
 * Renders bounded, explicit LaTeX delimiters in model text.
 *
 * KaTeX receives only the delimited formula with `trust: false`; the returned
 * HTML is KaTeX's own escaped markup, including accessible MathML. Invalid or
 * unsupported formulas fall back to the original literal text.
 */
export function MathText({
  text,
  inline = false,
}: {
  text: string;
  inline?: boolean;
}) {
  const segments = splitMathText(text);

  const content = segments.map((segment, index) => {
    if (segment.kind === "text") {
      return <span key={index}>{segment.value}</span>;
    }

    let html: string;
    try {
      html = katex.renderToString(segment.value, {
        ...KATEX_OPTIONS,
        displayMode: segment.display,
      });
    } catch {
      return <span key={index}>{segment.raw}</span>;
    }

    if (segment.display) {
      return (
        <span
          key={index}
          className="math-block"
          dangerouslySetInnerHTML={{ __html: html }}
        />
      );
    }

    return (
      <span
        key={index}
        className="math-inline"
        dangerouslySetInnerHTML={{ __html: html }}
      />
    );
  });

  if (inline) {
    return <span className="math-text">{content}</span>;
  }
  return <div className="math-text">{content}</div>;
}
