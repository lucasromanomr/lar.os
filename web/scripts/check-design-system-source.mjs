import { parseSync } from "vite";

// CSS named colours (transparent and currentColor are allowed). Ignore identifiers
// such as --red, quoted text, and SVG fragments in url(#gradient).
const names = `aliceblue antiquewhite aqua aquamarine azure beige bisque black blanchedalmond blue
blueviolet brown burlywood cadetblue chartreuse chocolate coral cornflowerblue cornsilk crimson cyan
darkblue darkcyan darkgoldenrod darkgr[ae]y darkgreen darkkhaki darkmagenta darkolivegreen darkorange
darkorchid darkred darksalmon darkseagreen darkslateblue darkslategr[ae]y darkturquoise darkviolet
deeppink deepskyblue dimgr[ae]y dodgerblue firebrick floralwhite forestgreen fuchsia gainsboro ghostwhite
gold goldenrod gr[ae]y green greenyellow honeydew hotpink indianred indigo ivory khaki lavender
lavenderblush lawngreen lemonchiffon lightblue lightcoral lightcyan lightgoldenrodyellow lightgr[ae]y
lightgreen lightpink lightsalmon lightseagreen lightskyblue lightslategr[ae]y lightsteelblue lightyellow
lime limegreen linen magenta maroon mediumaquamarine mediumblue mediumorchid mediumpurple mediumseagreen
mediumslateblue mediumspringgreen mediumturquoise mediumvioletred midnightblue mintcream mistyrose
moccasin navajowhite navy oldlace olive olivedrab orange orangered orchid palegoldenrod palegreen
paleturquoise palevioletred papayawhip peachpuff peru pink plum powderblue purple rebeccapurple red
rosybrown royalblue saddlebrown salmon sandybrown seagreen seashell sienna silver skyblue slateblue
slategr[ae]y snow springgreen steelblue tan teal thistle tomato turquoise violet wheat white whitesmoke
yellow yellowgreen`;
const named = new RegExp(`(?<![\\w-])(?:${names.split(/\s+/).join("|")})(?![\\w-])`, "i");
const literal = /#[\da-f]{3,8}\b|(?<![\w-])(?:rgba?|hsla?|hwb|(?:ok)?l(?:ab|ch)|color|device-cmyk)\(/i;
const paint = /(?:color|background|border|outline|shadow|gradient|stroke|fill|^--)/i;

export function literalColor(property, value) {
  const clean = value.replace(/url\((?:[^)]+)\)|"[^"]*"|'[^']*'/gi, "");
  return literal.test(clean) || (paint.test(property) && named.test(clean));
}

export function tokenUses(value) {
  return Array.from(value.matchAll(/\bvar\(\s*(--[\w-]+)\s*(?=[,)])/gi), (match) => match[1]);
}

function visit(node, inspect) {
  if (!node || typeof node !== "object") return;
  if (node.type) inspect(node);
  for (const child of Object.values(node)) {
    if (Array.isArray(child)) child.forEach((item) => visit(item, inspect));
    else if (child?.type) visit(child, inspect);
  }
}

function values(node) {
  if (node?.type === "JSXExpressionContainer") return values(node.expression);
  if (node?.type === "ConditionalExpression") return [...values(node.consequent), ...values(node.alternate)];
  if (node?.type === "Literal") return [String(node.value)];
  if (node?.type === "TemplateLiteral") return node.quasis.map((part) => part.value.raw);
  return [];
}

/** Inspect static JSX and style object values without matching comments or user-facing text. */
export function inspectSource(file, code) {
  const definitions = new Set();
  const uses = [];
  const issues = [];
  const line = (node) => code.slice(0, node.start).split("\n").length;
  const { program, errors } = parseSync(file, code);
  if (errors.length) throw new Error(`${file}: ${errors[0].message}`);
  visit(program, (node) => {
    if (file.startsWith("src/apps/") && node.type === "JSXOpeningElement" && ["input", "textarea", "select"].includes(node.name.name)) {
      const hidden = node.attributes.some((a) => a.name?.name === "hidden" && (a.value === null || a.value?.expression?.value === true));
      const kind = node.attributes.find((a) => a.name?.name === "type")?.value?.value;
      if (!hidden && !["hidden", "range"].includes(kind)) {
        issues.push(`${file}:${line(node)}: use an @/design field instead of <${node.name.name}>`);
      }
    }
    if (file.startsWith("src/apps/") && node.type === "ImportDeclaration" && /^@\/design\/(components|layouts|tokens)\//.test(node.source.value)) {
      issues.push(`${file}:${line(node)}: import from the public @/design entry point`);
    }
    if (node.type === "CallExpression" && node.callee.property?.name === "setProperty") {
      const name = node.arguments[0]?.value;
      if (name?.startsWith("--")) definitions.add(name);
    }
    if (node.type === "Literal" || node.type === "TemplateElement") {
      const text = node.type === "Literal" ? node.value : node.value.raw;
      if (typeof text === "string" && text.includes("var(")) {
        for (const name of tokenUses(text)) uses.push({ file, line: line(node), name });
      }
    }
    const jsx = node.type === "JSXAttribute";
    if (!jsx && node.type !== "Property") return;
    const prop = jsx ? node.name.name : node.key.name ?? node.key.value;
    if (typeof prop !== "string") return;
    if (prop.startsWith("--")) definitions.add(prop);
    for (const value of values(node.value)) {
      let reason;
      if (paint.test(prop) && literalColor(prop, value)) reason = "use a DS color token";
      if (/^border.*radius$/i.test(prop) && !/^0(px)?$/.test(value)) reason = "apply a continuous corner in the stylesheet";
      if (/^(?:padding|margin|gap|rowGap|columnGap)/.test(prop) && /(?:^|\s)-?(?:\d*\.)?\d+(?:r?em|px|pt|$)/.test(value) && !/^0(px)?$/.test(value)) {
        reason = "use a DS spacing token";
      }
      if (reason) issues.push(`${file}:${line(node)}: ${reason} in ${prop}: ${value}`);
    }
  });
  return { definitions, uses, issues };
}
