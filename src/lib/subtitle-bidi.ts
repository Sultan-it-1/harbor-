/**
 * Arabic subtitle lines that start with a Latin word ("iPhone الجديد.") get a left-to-right
 * paragraph from the browser's text layout (dir="auto": direction = first strong letter), so the
 * final "." or "!" is drawn on the wrong side. A right-to-left mark at the start of such a line
 * fixes it.
 *
 * The same rule as the Android app (android/.../SubtitleBidi.kt): each line is decided on its
 * own, by UTF-16 unit, and only a line that has Arabic in it and whose first strong letter is
 * left-to-right gets the mark.
 */

export const RLM = "\u200F";
const RLM_CODE = 0x200f;

function isArabic(c: number): boolean {
  return (
    (c >= 0x0600 && c <= 0x06ff) ||
    (c >= 0x0750 && c <= 0x077f) ||
    (c >= 0x08a0 && c <= 0x08ff) ||
    (c >= 0xfb50 && c <= 0xfdff) ||
    (c >= 0xfe70 && c <= 0xfeff)
  );
}

// ─── Bidi class of one UTF-16 unit (what Java's Character.getDirectionality says) ───────────
// Reduced to what the rule needs: 1 = strong left-to-right (L), -1 = strong right-to-left
// (R, AL), 0 = anything else (digits, punctuation, spaces, marks, symbols, controls).

const UNASSIGNED = /\p{Cn}/u;
const LETTER = /\p{L}/u;
const SPACING_MARK = /\p{Mc}/u;
const MARK = /\p{M}/u;
const NUMBER = /\p{N}/u;
const DECIMAL_DIGIT = /\p{Nd}/u;
const FORMAT = /\p{Cf}/u;
const PRIVATE_USE = /\p{Co}/u;
const PUNCTUATION = /\p{P}/u;
const COMMON_SCRIPT = /[\p{Script=Common}\p{Script=Inherited}]/u;

type Range = readonly [number, number];

const inRanges = (c: number, ranges: readonly Range[]): boolean => {
  for (const [lo, hi] of ranges) if (c >= lo && c <= hi) return true;
  return false;
};

// The right-to-left blocks of the Basic Multilingual Plane: Hebrew, Arabic, Syriac, Thaana,
// NKo, Samaritan, Mandaic, the Arabic supplements and presentation forms.
const RTL_BLOCKS: readonly Range[] = [
  [0x0590, 0x08ff],
  [0xfb1d, 0xfdff],
  [0xfe70, 0xfeff],
];

// Not strong in those blocks: Arabic number signs, comma, percent and separators, ornate
// parentheses and other neutral signs, NKo punctuation, the Hebrew alternative plus sign.
const RTL_BLOCK_NEUTRAL: readonly Range[] = [
  [0x0606, 0x0607],
  [0x0609, 0x060a],
  [0x060c, 0x060c],
  [0x060e, 0x060f],
  [0x066a, 0x066c],
  [0x06de, 0x06de],
  [0x06e9, 0x06e9],
  [0x07f6, 0x07f9],
  [0xfb29, 0xfb29],
  [0xfd3e, 0xfd4f],
  [0xfdcf, 0xfdcf],
  [0xfdfd, 0xfdff],
];

// Modifier letters that are neutral, not left-to-right.
const NEUTRAL_LETTERS: readonly Range[] = [
  [0x02b9, 0x02ba],
  [0x02c6, 0x02cf],
  [0x02ec, 0x02ec],
  [0x0374, 0x0374],
  [0x2e2f, 0x2e2f],
  [0xa67f, 0xa67f],
  [0xa717, 0xa71f],
  [0xa788, 0xa788],
];

// Numbers that are not left-to-right: European digits (also full-width, superscript and
// subscript), fractions, and the circled / parenthesized / dingbat numbers.
const NEUTRAL_NUMBERS: readonly Range[] = [
  [0x0030, 0x0039],
  [0x00b2, 0x00b3],
  [0x00b9, 0x00b9],
  [0x00bc, 0x00be],
  [0x0c78, 0x0c7e],
  [0x17f0, 0x17f9],
  [0x2070, 0x2089],
  [0x2150, 0x215f],
  [0x2189, 0x2189],
  [0x2460, 0x249b],
  [0x24ea, 0x24ff],
  [0x2776, 0x2793],
  [0x2cfd, 0x2cfd],
  [0x3251, 0x325f],
  [0x32b1, 0x32bf],
  [0xff10, 0xff19],
];

// Symbols, punctuation and marks that are left-to-right all the same (most are neutral): the
// signs of Indic scripts, Tibetan and Balinese, Indic dandas, APL signs, braille, the
// parenthesized and circled Latin letters, and the enclosed and compatibility signs of East
// Asian scripts.
const LTR_OTHER: readonly Range[] = [
  [0x0482, 0x0482],
  [0x0964, 0x0965],
  [0x09fa, 0x09fa],
  [0x0b70, 0x0b70],
  [0x0c7f, 0x0c7f],
  [0x0cbf, 0x0cbf],
  [0x0cc6, 0x0cc6],
  [0x0d4f, 0x0d4f],
  [0x0d79, 0x0d79],
  [0x0f01, 0x0f03],
  [0x0f13, 0x0f13],
  [0x0f15, 0x0f17],
  [0x0f1a, 0x0f1f],
  [0x0f34, 0x0f34],
  [0x0f36, 0x0f36],
  [0x0f38, 0x0f38],
  [0x0fbe, 0x0fc5],
  [0x0fc7, 0x0fcc],
  [0x0fce, 0x0fcf],
  [0x0fd5, 0x0fd8],
  [0x109e, 0x109f],
  [0x10fb, 0x10fb],
  [0x166d, 0x166d],
  [0x16eb, 0x16ed],
  [0x1735, 0x1736],
  [0x1b61, 0x1b6a],
  [0x1b74, 0x1b7c],
  [0x1cd3, 0x1cd3],
  [0x214f, 0x214f],
  [0x2336, 0x237a],
  [0x2395, 0x2395],
  [0x249c, 0x24e9],
  [0x26ac, 0x26ac],
  [0x2800, 0x28ff],
  [0x3190, 0x3191],
  [0x3196, 0x319f],
  [0x3200, 0x321c],
  [0x322a, 0x324f],
  [0x3260, 0x327b],
  [0x327f, 0x327f],
  [0x328a, 0x32b0],
  [0x32c0, 0x32cb],
  [0x32d0, 0x3376],
  [0x337b, 0x33dd],
  [0x33e0, 0x33fe],
  [0xa789, 0xa78a],
  [0xa836, 0xa837],
  [0xa92e, 0xa92e],
  [0xaa77, 0xaa79],
  [0xab5b, 0xab5b],
];

// Punctuation of a script that is neutral all the same (script punctuation is otherwise
// left-to-right: Thai, Ethiopic, Khmer, Myanmar...).
const NEUTRAL_SCRIPT_PUNCTUATION: readonly Range[] = [
  [0x058a, 0x058a],
  [0x0f3a, 0x0f3d],
  [0x1400, 0x1400],
  [0x169b, 0x169c],
  [0x1800, 0x180a],
  [0x1944, 0x1945],
  [0x2cf9, 0x2cfc],
  [0x2cfe, 0x2cff],
  [0xa60d, 0xa60f],
  [0xa673, 0xa673],
  [0xa67e, 0xa67e],
  [0xa874, 0xa877],
];

export function strongDir(c: number): 1 | -1 | 0 {
  if (c === 0x200e) return 1; // left-to-right mark
  if (c === RLM_CODE || c === 0x061c) return -1; // right-to-left mark, Arabic letter mark
  // Half of a character outside the Basic Multilingual Plane: L, as Java says for a lone
  // UTF-16 unit.
  if (c >= 0xd800 && c <= 0xdfff) return 1;
  const ch = String.fromCharCode(c);
  if (UNASSIGNED.test(ch)) return 0;
  if (inRanges(c, RTL_BLOCKS)) {
    if (MARK.test(ch)) return 0;
    // NKo digits are right-to-left; Arabic-Indic digits are not strong.
    if (DECIMAL_DIGIT.test(ch)) return c >= 0x07c0 && c <= 0x07c9 ? -1 : 0;
    if (FORMAT.test(ch)) return c === 0x070f ? -1 : 0;
    if (inRanges(c, RTL_BLOCK_NEUTRAL)) return 0;
    return -1;
  }
  if (LETTER.test(ch)) return inRanges(c, NEUTRAL_LETTERS) ? 0 : 1;
  if (SPACING_MARK.test(ch)) return 1;
  if (NUMBER.test(ch)) return inRanges(c, NEUTRAL_NUMBERS) ? 0 : 1;
  if (PRIVATE_USE.test(ch)) return 1;
  if (inRanges(c, LTR_OTHER)) return 1;
  if (PUNCTUATION.test(ch)) {
    if (COMMON_SCRIPT.test(ch) || inRanges(c, NEUTRAL_SCRIPT_PUNCTUATION)) return 0;
    return 1;
  }
  return 0;
}

/** Line-start offsets (into `s`, in UTF-16 units) where an RLM must go. */
export function insertionPoints(s: string): number[] {
  const out: number[] = [];
  let start = 0;
  while (start <= s.length) {
    let end = start;
    while (end < s.length && s.charCodeAt(end) !== 0x0a) end++;
    let firstStrong = 0;
    let hasArabic = false;
    for (let i = start; i < end; i++) {
      const c = s.charCodeAt(i);
      if (firstStrong === 0) firstStrong = strongDir(c);
      if (isArabic(c)) hasArabic = true;
      if (firstStrong !== 0 && hasArabic) break;
    }
    if (hasArabic && firstStrong === 1 && (start >= s.length || s.charCodeAt(start) !== RLM_CODE)) {
      out.push(start);
    }
    start = end + 1;
  }
  return out;
}

/** `text` with an RLM before every Arabic line that starts with Latin. */
export function fixSubtitleBidi(text: string): string {
  if (!text) return text;
  const points = insertionPoints(text);
  if (points.length === 0) return text;
  let out = text;
  for (let k = points.length - 1; k >= 0; k--) {
    const i = points[k];
    out = out.slice(0, i) + RLM + out.slice(i);
  }
  return out;
}
