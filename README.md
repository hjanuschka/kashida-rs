# kashida-rs

Kashida insertion-point selection for Arabic justification: given a word,
where should it be elongated?

A standalone, dependency-free implementation of the classic
connection-priority scheme that Internet Explorer 5.5/6.0 documented and that
desktop layout engines (Word, InDesign, LibreOffice, DirectWrite) follow.
It exists as a separate crate so the *decision function* can be reused,
reviewed and cross-checked against other implementations.

It deliberately does **not** shape or render. Feed the returned position back
into your text as U+0640 ARABIC TATWEEL (see `elongate`) -- or hand it to your
shaper -- and let the font draw the stretch.

```rust
let analysis = kashida_rs::analyze_word("كتب");
assert_eq!(analysis.winner, Some(2));           // insert before char index 2
assert_eq!(kashida_rs::elongate("كتب", 3), "كتـــب");
```

```text
$ cargo run --example inspect -- بانه
word: بانه
  ب ~ ا  priority 4
  ن ~ ه  priority 3  <- chosen
  => insert before char index 3: بانـــه
```

## The algorithm

One elongation point per word -- calligraphers elongate a word once, not at
every join. Candidates are the joins between connected letters; the winner is
picked by priority (lower wins, ties go to the end of the word):

1. a tatweel the author already wrote,
2. after seen/sad in initial or medial form,
3. before final teh marbuta, heh, dal,
4. before final alef, tah, lam, kaf, gaf,
5. before a *medial* beh-shaped letter followed by reh/yeh,
6. before final waw, ain, qaf, feh,
7. before the final form of any other connecting letter,
8. as a last resort, before a medial letter -- a word whose joins all
   precede medial letters still elongates (DirectWrite-verified).

Letter classes are Unicode joining groups (embedded table generated from ICU),
so Persian/Urdu/Sindhi derivatives classify with their base letters. Combining
marks are joining-transparent: vowelled text elongates with each mark staying
on its base. Joins inside the lam-alef ligature and the lam-lam-heh of the
word Allah are never candidates -- elongating there tears apart ligatures
that carry their own marks.

Positions are indices of Unicode scalar values (as from `str::chars()`);
tatweels are inserted *before* the returned index. Scope: the Arabic script
blocks (U+0600-06FF, U+0750-077F, U+08A0-08FF).

The test corpus includes words whose expected positions were cross-checked
against DirectWrite's justification output.

## What this crate is not

- It does not decide *how many* tatweels to insert (that depends on the line,
  the font's tatweel advance, and the kashida/space ratio).
- It does not know whether a *font* can take the stretch (calligraphic
  Nastaliq-style faces should not be elongated this way).
- It is not a shaper.

## License

MIT or Apache-2.0, at your option.
