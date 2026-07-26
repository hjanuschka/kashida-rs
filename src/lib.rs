//! Kashida insertion-point selection for Arabic justification.
//!
//! This crate answers one question: *given an Arabic word, where should it be
//! elongated?* It implements the classic connection-priority scheme that
//! Internet Explorer 5.5/6.0 documented and that desktop layout engines
//! (Word, InDesign, LibreOffice, DirectWrite) follow -- one elongation point
//! per word, chosen by letter class, with ligatures protected. It is kept
//! dependency-free so the decision function can be reused and cross-checked
//! against other implementations.
//!
//! It deliberately does **not** shape or render: feed the returned position
//! back into your text as U+0640 ARABIC TATWEEL characters (or feed it to
//! your shaper) and let the font draw the stretch.
//!
//! ```
//! // "كتب" elongates before its final letter:
//! let analysis = kashida_rs::analyze_word("كتب");
//! assert_eq!(analysis.winner, Some(2));
//! assert_eq!(kashida_rs::elongate("كتب", 3), "كتـــب");
//! ```
//!
//! The priority scheme (lower wins; ties go to the end of the word):
//!
//! 1. a tatweel the author already wrote,
//! 2. after seen/sad in initial or medial form,
//! 3. before final teh marbuta, heh, dal,
//! 4. before final alef, tah, lam, kaf, gaf,
//! 5. before a *medial* beh-shaped letter followed by reh/yeh,
//! 6. before final waw, ain, qaf, feh,
//! 7. before the final form of any other connecting letter,
//! 8. as a last resort, before a medial letter (a word whose joins all
//!    precede medial letters still elongates).
//!
//! Letter classes are Unicode joining groups, so Persian/Urdu/Sindhi
//! derivatives classify with their base letter. Joins inside the lam-alef
//! ligature and the lam-lam-heh of the word Allah are never candidates.
//! Positions are indices of Unicode scalar values (`char` positions, as from
//! `word.chars()`); the tatweels are inserted *before* the returned index.
//!
//! Scope: the Arabic script blocks (U+0600-06FF, U+0750-077F, U+08A0-08FF).

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod joining_data;

/// How a character joins to its neighbors (Unicode `Joining_Type`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoiningType {
    /// Connects on both sides (most Arabic letters).
    Dual,
    /// Connects only to the preceding letter (alef, dal, reh, waw, ...).
    Right,
    /// Connects only to the following letter.
    Left,
    /// Forces joining on both sides (tatweel, ZWJ).
    Causing,
    /// Combining marks: invisible to joining.
    Transparent,
    /// Does not join.
    NonJoining,
}

/// The letter-shape class of a character (Unicode `Joining_Group`), reduced
/// to the classes the priority scheme distinguishes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum JoiningGroup {
    Seen,
    Sad,
    TehMarbuta,
    Heh,
    Dal,
    Alef,
    Tah,
    Lam,
    Kaf,
    Gaf,
    Waw,
    Ain,
    Qaf,
    AfricanQaf,
    Feh,
    AfricanFeh,
    Reh,
    Yeh,
    FarsiYeh,
    YehBarree,
    BurushaskiYehBarree,
    YehWithTail,
    Beh,
    Noon,
    AfricanNoon,
    Nya,
    /// Any other joining group.
    Other,
}

/// Why a join between two connected letters is not an elongation candidate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exclusion {
    /// Lam followed by an alef-family letter: the mandatory lam-alef
    /// ligature must not be pulled apart.
    LamAlef,
    /// Inside lam-lam-heh (the word Allah, also with prefixes): fonts draw
    /// it as a single ligature carrying its own marks.
    LamLamHeh,
}

/// A join between two connected letters -- a candidate elongation point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Join {
    /// Char index of the letter following the join. Tatweels are inserted
    /// before this index.
    pub index: usize,
    /// Char index of the letter preceding the join.
    pub prev_index: usize,
    /// Priority (1 = best, 8 = last resort), or `None` when the join is not
    /// an eligible elongation point.
    pub priority: Option<u8>,
}

/// A join that was rejected outright, with the reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExcludedJoin {
    /// Char index of the letter following the join.
    pub index: usize,
    /// Char index of the letter preceding the join.
    pub prev_index: usize,
    /// Why the join must not be elongated.
    pub reason: Exclusion,
}

/// The full trace of analyzing one word.
#[derive(Debug, Clone, Default)]
pub struct WordAnalysis {
    /// Every join between connected letters, with its priority.
    pub joins: Vec<Join>,
    /// Joins rejected to protect ligatures.
    pub excluded: Vec<ExcludedJoin>,
    /// The chosen elongation point: insert tatweels before this char index.
    /// `None` if the word has no valid elongation point.
    pub winner: Option<usize>,
}

const NO_PRIORITY: u8 = u8::MAX;

fn lookup(cp: char) -> Option<(JoiningType, JoiningGroup, bool)> {
    let cp = cp as u32;
    joining_data::JOINING_DATA
        .binary_search_by_key(&cp, |&(c, _, _, _)| c)
        .ok()
        .map(|i| {
            let (_, t, g, a) = joining_data::JOINING_DATA[i];
            (t, g, a)
        })
}

fn joining_type(c: char) -> JoiningType {
    lookup(c).map_or(JoiningType::NonJoining, |(t, _, _)| t)
}

fn joining_group(c: char) -> JoiningGroup {
    lookup(c).map_or(JoiningGroup::Other, |(_, g, _)| g)
}

fn is_tatweel_script(c: char) -> bool {
    c == '\u{0640}' || lookup(c).is_some_and(|(_, _, arabic)| arabic)
}

fn joins_forward(c: char) -> bool {
    matches!(
        joining_type(c),
        JoiningType::Dual | JoiningType::Left | JoiningType::Causing
    )
}

fn joins_backward(c: char) -> bool {
    matches!(
        joining_type(c),
        JoiningType::Dual | JoiningType::Right | JoiningType::Causing
    )
}

fn is_transparent(c: char) -> bool {
    joining_type(c) == JoiningType::Transparent
}

fn is_lam_alef(prev: char, cur: char) -> bool {
    joining_group(prev) == JoiningGroup::Lam && joining_group(cur) == JoiningGroup::Alef
}

fn is_inside_lam_lam_heh(chars: &[char], bases: &[usize], b: usize) -> bool {
    use JoiningGroup::*;
    if joining_group(chars[bases[b - 1]]) != Lam {
        return false;
    }
    match joining_group(chars[bases[b]]) {
        Lam => b + 1 < bases.len() && joining_group(chars[bases[b + 1]]) == Heh,
        Heh => b >= 2 && joining_group(chars[bases[b - 2]]) == Lam,
        _ => false,
    }
}

fn ends_connected_sequence(chars: &[char], offset: usize) -> bool {
    if !joins_forward(chars[offset]) {
        return true;
    }
    for &c in &chars[offset + 1..] {
        if is_transparent(c) {
            continue;
        }
        return !is_tatweel_script(c) || !joins_backward(c);
    }
    true
}

fn join_priority(chars: &[char], join: &Join) -> u8 {
    use JoiningGroup::*;
    let prev = chars[join.prev_index];
    let next = chars[join.index];
    if prev == '\u{0640}' || next == '\u{0640}' {
        return 1;
    }
    if matches!(joining_group(prev), Seen | Sad) {
        return 2;
    }
    // The tabled rules below rank joins before a letter's final form. A join
    // before a medial letter is the last resort (8): DirectWrite and Internet
    // Explorer still elongate a word whose only joins precede medial letters
    // (hilal-like words, where the one free join sits before the lam of a
    // lam-alef ligature) rather than leaving it unstretched.
    if !ends_connected_sequence(chars, join.index) {
        return 8;
    }
    match joining_group(next) {
        TehMarbuta | Heh | Dal => 3,
        Alef | Tah | Lam | Kaf | Gaf => 4,
        Waw | Ain | Qaf | AfricanQaf | Feh | AfricanFeh => 6,
        _ => 7,
    }
}

fn is_beh_shaped(c: char) -> bool {
    use JoiningGroup::*;
    matches!(
        joining_group(c),
        Beh | Noon | AfricanNoon | Nya | Yeh | FarsiYeh
    )
}

fn is_reh_or_yeh(c: char) -> bool {
    use JoiningGroup::*;
    matches!(
        joining_group(c),
        Reh | Yeh | FarsiYeh | YehBarree | BurushaskiYehBarree | YehWithTail
    )
}

/// Analyzes one word (no whitespace) and returns every join, every excluded
/// join, and the chosen elongation point.
pub fn analyze_word(word: &str) -> WordAnalysis {
    let chars: Vec<char> = word.chars().collect();
    let bases: Vec<usize> = (0..chars.len())
        .filter(|&i| !is_transparent(chars[i]))
        .collect();

    let mut analysis = WordAnalysis::default();
    for b in 1..bases.len() {
        let (pi, ci) = (bases[b - 1], bases[b]);
        let (p, c) = (chars[pi], chars[ci]);
        if !(is_tatweel_script(p) && is_tatweel_script(c) && joins_forward(p) && joins_backward(c))
        {
            continue;
        }
        if is_lam_alef(p, c) {
            analysis.excluded.push(ExcludedJoin {
                index: ci,
                prev_index: pi,
                reason: Exclusion::LamAlef,
            });
            continue;
        }
        if is_inside_lam_lam_heh(&chars, &bases, b) {
            analysis.excluded.push(ExcludedJoin {
                index: ci,
                prev_index: pi,
                reason: Exclusion::LamLamHeh,
            });
            continue;
        }
        analysis.joins.push(Join {
            index: ci,
            prev_index: pi,
            priority: None,
        });
    }

    let mut priorities = vec![NO_PRIORITY; analysis.joins.len()];
    for k in 0..analysis.joins.len() {
        priorities[k] = join_priority(&chars, &analysis.joins[k]);
        // Priority 5: a reh/yeh connected to a *medial* beh-shaped letter
        // elongates before the beh, so this rule ranks the preceding join.
        if k > 0
            && analysis.joins[k - 1].index == analysis.joins[k].prev_index
            && is_beh_shaped(chars[analysis.joins[k].prev_index])
            && is_reh_or_yeh(chars[analysis.joins[k].index])
        {
            priorities[k - 1] = priorities[k - 1].min(5);
        }
    }

    let mut best = NO_PRIORITY;
    for (k, join) in analysis.joins.iter_mut().enumerate() {
        join.priority = (priorities[k] != NO_PRIORITY).then_some(priorities[k]);
        // `<=` so equal priorities resolve to the join closest to the end of
        // the word.
        if priorities[k] < NO_PRIORITY && priorities[k] <= best {
            best = priorities[k];
            analysis.winner = Some(join.index);
        }
    }
    analysis
}

/// The chosen elongation point of `word`: insert tatweels before this char
/// index. `None` if the word has no valid elongation point.
pub fn kashida_position(word: &str) -> Option<usize> {
    analyze_word(word).winner
}

/// Returns `word` with `count` tatweels (U+0640) inserted at its elongation
/// point, or unchanged when the word has none.
pub fn elongate(word: &str, count: usize) -> String {
    match kashida_position(word) {
        None => word.to_string(),
        Some(pos) => {
            let mut out = String::with_capacity(word.len() + 2 * count);
            for (i, c) in word.chars().enumerate() {
                if i == pos {
                    for _ in 0..count {
                        out.push('\u{0640}');
                    }
                }
                out.push(c);
            }
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[track_caller]
    fn expect(word: &str, winner: Option<usize>) {
        assert_eq!(analyze_word(word).winner, winner, "word: {word}");
    }

    #[test]
    fn corpus() {
        expect("سلسبيل", Some(3)); // salsabil: after the second seen
        expect("مسلم", Some(2)); // muslim: after the seen
        expect("كتب", Some(2)); // kataba: before the final beh
        expect("بسم", Some(2)); // bism: after the seen
        expect("حح", Some(1)); // before the final hah
        expect("عربي", Some(3)); // tie of 7s resolves toward the end
        expect("بريد", Some(3)); // barid: before the dal
        expect("مدرسة", Some(4)); // madrasa: before the teh marbuta
    }

    #[test]
    fn medial_join_is_last_resort() {
        // DirectWrite-verified: hilal's only free join precedes the medial
        // lam of its lam-alef ligature, and the word still elongates there.
        expect("هلال", Some(1));
    }

    #[test]
    fn ligatures_are_protected() {
        expect("الله", None); // Allah: lam-lam-heh ligature
        let a = analyze_word("الله");
        assert_eq!(a.excluded.len(), 2);
        assert!(a
            .excluded
            .iter()
            .all(|e| e.reason == Exclusion::LamLamHeh));
    }

    #[test]
    fn author_tatweel_wins_and_extends_toward_end() {
        expect("كـتاب", Some(2)); // extend the author's stroke
        expect("سحـح", Some(3)); // p1 beats the seen; closest to end
    }

    #[test]
    fn zwnj_does_not_block_the_word() {
        expect("متن\u{200C}زا", Some(2)); // before the noon, ZWNJ intact
    }

    #[test]
    fn directwrite_verified_finals() {
        // Cross-checked against DirectWrite justification (Tahoma): the
        // control word stretches before the mid-word alef, heh attracts the
        // stretch as a priority-3 final, hah does not.
        expect("بانع", Some(1)); // control: alef (4) beats final ain (6)
        expect("بانه", Some(3)); // heh is priority 3
        expect("بانح", Some(1)); // hah is not; alef wins
    }

    #[test]
    fn vowelled_text_elongates() {
        expect("كَتَبَ", Some(4)); // marks stay on their bases
    }

    #[test]
    fn no_elongation_targets() {
        expect("درد", None); // non-joining letters
        expect("١٢٣٤٥", None); // digits
        expect("hello", None); // not Arabic
    }

    #[test]
    fn elongate_inserts_at_winner() {
        assert_eq!(elongate("كتب", 3), "كتـــب");
        assert_eq!(elongate("درد", 5), "درد");
    }
}
