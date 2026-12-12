//! Regression tests for print-loop accelerations: static list shapes, interned
//! renderer tokens + bitmask-gated style rules, within-face `FaceMemo`, and
//! cross-candidate `ParseMemo` + per-ability bind caching.
use crate::engine::Engine;
use crate::print_reuse::Saved;
use crate::print_trace;
use crate::render::FaceMemo;
use crate::rtoken::RToken;
use crate::style::{broken_rules, broken_rules_rtokens, mark_flags, word_flags};
use crate::tokens::{self, Names, Token};

fn engine() -> &'static Engine {
    crate::test_support::engine()
}

#[test]
fn guarded_trigger_prints_current_operands_at_resolution() {
    let engine = engine();
    let name = "Test Elk";
    let types = ["Legendary".into(), "Creature".into()];
    let text = "When Test Elk enters, create a Treasure token if an opponent controls more lands than you. If an opponent has more life than you, you gain 4 life. If an opponent has more cards in hand than you, draw a card.";
    let parsed = engine.parse_types(name, text, &types).unwrap();
    assert_eq!(parsed.readings.len(), 1);
    let original = &parsed.readings[0];
    let trail = engine
        .trail_of_types(name, &types, original, text)
        .unwrap()
        .unwrap();
    assert_eq!(
        engine
            .print_trail_types(name, &types, original, &trail)
            .unwrap()
            .as_deref(),
        Some(text)
    );
    let mut edited = original.clone();
    edited[0]["args"]["body"]["instructions"][1]["args"]["then"]["instructions"][0]["args"]["operation"]
        ["args"]["amount"]["args"] = crate::model::value::node!(7);
    let printed = engine.render(name, &edited, &types, 1).unwrap();
    assert_eq!(printed.len(), 1);
    assert!(printed[0].contains("gain 7 life"), "{printed:?}");
    let reparsed = engine.parse_types(name, &printed[0], &types).unwrap();
    assert_eq!(
        reparsed.readings,
        vec![crate::engine::canonical_abilities(&edited).unwrap()]
    );
    assert!(reparsed.readings[0][0]["args"]["intervening_if"].is_null());
    let replayed = engine
        .print_trail_types(name, &types, &edited, &trail)
        .unwrap()
        .unwrap();
    assert_eq!(replayed, text.replace("gain 4 life", "gain 7 life"));
}

#[test]
fn source_guarded_sentences_preserve_resolution_edits_and_explicit_wording() {
    use crate::engine::{PrintedPowerToughness, empty_card_characteristics};
    use crate::model::mtg_types::{CardType, SuperType};
    let engine = engine();
    let name = "Beza, the Bounding Spring";
    let text = "When Beza enters, create a Treasure token if an opponent controls more lands than you. You gain 4 life if an opponent has more life than you. Create two 1/1 blue Fish creature tokens if an opponent controls more creatures than you. Draw a card if an opponent has more cards in hand than you.";
    let mut characteristics = empty_card_characteristics();
    characteristics.card_types.push(CardType::Creature);
    characteristics.supertypes.push(SuperType::Legendary);
    let source = engine
        .card_input_context(name, text, &characteristics, PrintedPowerToughness::Absent)
        .unwrap();
    let parse = |text| {
        engine
            .parse_card_with_source(name, text, &source)
            .unwrap()
            .readings
    };
    let original = parse(text);
    assert_eq!(original.len(), 1);
    let print = |reading, key: &[String]| {
        engine
            .print_card_keyed_with_source(name, reading, &source, key)
            .unwrap()
            .unwrap()
    };
    assert_eq!(print(&original[0], &[]), text);
    let mut edited = original[0].clone();
    edited.abilities[0]["args"]["body"]["instructions"][1]["args"]["then"]["instructions"][0]["args"]
        ["operation"]["args"]["amount"]["args"] = crate::model::value::node!(7);
    let printed = print(&edited, &[]);
    assert_eq!(printed, text.replace("gain 4", "gain 7"));
    assert_eq!(parse(&printed), std::slice::from_ref(&edited));

    let alternate = text.replace(
        "You gain 4 life if an opponent has more life than you.",
        "If an opponent has more life than you, you gain 4 life.",
    );
    assert_eq!(parse(&alternate), original);
    let key = engine
        .card_key_of_with_source(name, &original[0], &source, &alternate, false)
        .unwrap()
        .unwrap();
    assert!(!key.is_empty());
    let keyed = print(&original[0], &key);
    assert!(keyed.contains("If an opponent has more life than you, you gain 4 life."));
    assert_eq!(parse(&keyed), original);
    let trail = engine
        .card_key_of_with_source(name, &original[0], &source, &alternate, true)
        .unwrap()
        .unwrap();
    assert_eq!(
        engine
            .print_card_trail_with_source(name, &original[0], &source, &trail)
            .unwrap(),
        Some(alternate)
    );
}

#[test]
fn guarded_token_requirements_preserve_complete_readings() {
    let engine = engine();
    let suffix = "If an opponent has more life than you, you gain 4 life. If an opponent has more cards in hand than you, draw a card.";
    let postposed = format!(
        "When this creature enters, create a Treasure token if an opponent controls more lands than you. {suffix}"
    );
    let intervening = format!(
        "When this creature enters, if an opponent controls more lands than you, create a Treasure token. {suffix}"
    );
    let with_trailing = format!("{postposed} Nonsense outside the grammar.");
    for text in [&postposed, &intervening, &with_trailing] {
        let normal = engine.parse("Guarded test", text);
        let diagnostic = engine.inspect("Guarded test", text).result;
        match (normal, diagnostic) {
            (Ok(normal), Ok(diagnostic)) => assert_eq!(normal.readings, diagnostic.readings),
            (Err(_), Err(_)) => assert_eq!(text, &with_trailing),
            (actual, expected) => panic!("guarded parse disagrees: {actual:?} vs {expected:?}"),
        }
    }
    let normal = engine.parse("Guarded test", &postposed).unwrap();
    let earlier = engine.parse("Guarded test", &intervening).unwrap();
    assert!(normal.readings[0][0]["args"]["intervening_if"].is_null());
    assert!(!earlier.readings[0][0]["args"]["intervening_if"].is_null());
    assert!(engine.parse("Guarded test", &with_trailing).is_err());
}

#[test]
fn print_index_preserves_spliced_list_matches_with_fixed_ends() {
    use crate::grammar::Rule;
    use crate::heads::{Net, Values};
    use crate::model::ir_schema::Ty;
    use crate::model::value::{Value, node};
    use crate::pattern::{Item, Pattern};

    let first = node!({"kind":"If","args":{}});
    let last = node!({"kind":"Effect","args":{}});
    let pattern = Pattern::Object(vec![(
        "instructions".into(),
        Pattern::List(vec![
            Item::One(Pattern::Value(first.clone())),
            Item::Splice("middle".into(), Ty::Named("Instruction".into())),
            Item::One(Pattern::Object(vec![
                ("kind".into(), Pattern::Value(node!("Effect"))),
                ("args".into(), Pattern::Value(node!({}))),
            ])),
        ]),
    )]);
    let net = Net::build(&[Rule {
        name: "list".into(),
        alternatives: Vec::new(),
        sem: Some(pattern),
        ty: None,
        prefer: Vec::new(),
    }]);
    let mut values = Values::default();
    for (list, fits) in [
        (node!([first, last]), true),
        (node!([first, Value::Null, last]), true),
        (node!([last, last]), false),
        (node!([first, first]), false),
        (node!([first]), false),
        (Value::Null, false),
    ] {
        let (_, reach) = values.id(&net, &node!({"instructions":list}));
        assert_eq!(net.reaches(&reach, 0), fits, "{list}");
    }
}

fn to_rtokens(engine: &Engine, tokens: &[Token]) -> (Vec<RToken>, Vec<String>, u64) {
    let table = &engine.grammar.word_table;
    let mut dyn_words = Vec::new();
    let mut rtoks = Vec::with_capacity(tokens.len());
    let mut flags = 0u64;
    for tok in tokens {
        match tok {
            Token::Word(w) | Token::MeldName(w) => {
                if let Some(&id) = table.ids.get(w.as_str()) {
                    flags |= table.word_flags[id as usize];
                    rtoks.push(RToken::Word(id));
                } else {
                    flags |= word_flags(w);
                    let id = dyn_words.len() as u32;
                    dyn_words.push(w.clone());
                    rtoks.push(RToken::Dynamic(id));
                }
            }
            Token::Number(n) | Token::Grouped(n) => rtoks.push(RToken::Number(*n)),
            Token::Mark(c) => {
                flags |= mark_flags(*c);
                rtoks.push(RToken::Mark(*c));
            }
            Token::SelfName(idx) => {
                flags |= crate::style::F_SELF_NAME;
                rtoks.push(RToken::SelfName(*idx));
            }
            Token::Newline => rtoks.push(RToken::Newline),
        }
    }
    (rtoks, dyn_words, flags)
}

#[test]
fn rtoken_style_rules_match_token_style_rules() {
    let eng = engine();
    let cases = [
        (
            "Grizzly Bears",
            &["Creature"][..],
            "Whenever Grizzly Bears attacks, draw a card and lose 1 life.",
        ),
        (
            "Grizzly Bears",
            &["Creature"],
            "Put two +1/+1 counter on target creature. Target creatures gets +1/+1 until end of turn.",
        ),
        (
            "Grizzly Bears",
            &["Creature"],
            "You may have until end of turn target creature gain flying.",
        ),
        (
            "Grizzly Bears",
            &["Creature"],
            "You may target creature gets +2/-0 until end of turn.",
        ),
        (
            "Grizzly Bears",
            &["Creature"],
            "Cast this creature from your hand. Grizzly Bears has flying until end of turn.",
        ),
        (
            "Sword of Test",
            &["Artifact", "Equipment"],
            "Enchanted creature gets +1/+1 and has flying.",
        ),
        (
            "Aura of Test",
            &["Enchantment", "Aura"],
            "Equipped permanent gets +2/+2.",
        ),
        (
            "Test Mage",
            &["Creature"],
            "Sacrifice this creature: This creature deals 2 damage to them.",
        ),
        (
            "Test Mage",
            &["Creature"],
            "Add {G}{G}. Spend this mana only to cast creature spells or activate abilities.",
        ),
        (
            "Test Mage",
            &["Creature"],
            "Target player reveals a card or permanent card, where X is its owner's life total.",
        ),
        (
            "Test Mage",
            &["Creature"],
            "If it was kicked, target attacking creature gains \"When this dies, draw a card.\"",
        ),
    ];
    for (name, raw_types, text) in cases {
        let names = Names::of(name);
        let tokens = tokens::tokenize(text, &names, &eng.grammar.vocabulary).unwrap();
        let types: Vec<String> = raw_types.iter().map(|s| (*s).to_string()).collect();
        let (rtoks, dyn_words, flags) = to_rtokens(eng, &tokens);
        let expected = broken_rules(&tokens, &types);
        let actual =
            broken_rules_rtokens(&rtoks, flags, &types, &eng.grammar.word_table, &dyn_words);
        assert!(
            (expected - actual).abs() < 1e-4,
            "broken_rules mismatch for {text:?}: expected={expected} actual={actual}"
        );
    }
}

#[test]
fn guided_unification_matches_unguided_on_parsed_cards() {
    let eng = engine();
    let cards = [
        (
            "Test Dual",
            "Flying\nWhen Test Dual enters, draw a card, then discard a card.\n{T}: Add {G}.",
        ),
        (
            "Test Modal",
            "Choose one —\n• Draw two cards.\n• Target creature gets +2/+2 until end of turn.",
        ),
    ];
    for (name, text) in cards {
        let parsed = eng.parse(name, text).unwrap();
        let abilities = &parsed.readings[0];
        let mut stack = vec![abilities];
        let mut values = Vec::new();
        while let Some(v) = stack.pop() {
            if v.is_array() {
                values.push(v);
            }
            match v {
                crate::model::value::Value::Array(items) => stack.extend(items),
                crate::model::value::Value::Object(map) => stack.extend(map.values()),
                _ => {}
            }
        }
        for value in values {
            let mut reaches = crate::heads::Values::default();
            let (_, reach) = reaches.id(&eng.grammar.net, value);
            for rule in 0..eng.grammar.rules.len() as u32 {
                if !eng.grammar.net.reaches(&reach, rule)
                    || eng.grammar.rules[rule as usize].sem.is_none()
                {
                    continue;
                }
                for native in [false, true] {
                    let unguided = eng.grammar.print_unify(rule, value, native);
                    let guided = eng.grammar.print_unify_guided(rule, value, native);
                    assert!(
                        guided.len() <= unguided.len(),
                        "guided returned extra bindings for rule {} native={native}",
                        eng.grammar.rules[rule as usize].name
                    );
                    if guided.len() < unguided.len() {
                        // Every pruned binding must have at least one unrenderable child hole.
                        let def = &eng.grammar.rules[rule as usize];
                        let style = crate::style::Model::default();
                        let mut renderer =
                            crate::render::Renderer::new(&eng.grammar, &style, 8, vec![])
                                .with_literal_inverses(native);
                        for bindings in &unguided {
                            let all_children_render = def.alternatives.iter().any(|alt| {
                                alt.syms.iter().zip(&alt.holes).all(|(sym, hole)| {
                                    let (crate::grammar::Sym::Rule(child), Some(h)) = (sym, hole)
                                    else {
                                        return true;
                                    };
                                    bindings
                                        .get(h)
                                        .is_some_and(|v| !renderer.render(*child, v).is_empty())
                                })
                            });
                            if all_children_render {
                                assert!(
                                    !guided.is_empty(),
                                    "guided pruned a renderable binding for rule {} native={native}",
                                    def.name
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn face_memo_and_parse_memo_match_cold_prints_and_traces() {
    let eng = engine();
    let cards = [
        (
            "Memo Rider",
            vec!["Creature".to_string(), "Human".to_string()],
            "Flying\nWhen Memo Rider enters, target player draws a card.\n{1}{U}: Memo Rider gets +1/+0 until end of turn.",
        ),
        (
            "Memo Spell",
            vec!["Sorcery".to_string()],
            "Target creature gets +2/+2 until end of turn. Draw a card.",
        ),
    ];
    for (name, types, text) in cards {
        let parsed = eng.parse(name, text).unwrap();
        let abilities = &parsed.readings[0];

        let ((cold_def, cold_prods, cold_key, cold_narrow, cold_full), cold_trace) =
            print_trace::record(|| {
                let def = eng.print_keyed(name, abilities, &types, &[]).unwrap();
                let prods = eng.productions_of(name, abilities, &types).unwrap();
                let key = eng.derivation_of(name, abilities, text).unwrap().unwrap();
                let trimmed = Engine::trim_key(&key, &prods);
                let narrow = eng
                    .print_keyed_narrow(name, abilities, &types, &trimmed)
                    .unwrap();
                let full = eng.print_keyed(name, abilities, &types, &key).unwrap();
                (def, prods, key, narrow, full)
            });

        let ((memo_def, memo_prods, memo_key, memo_narrow, memo_full), memo_trace) =
            print_trace::record(|| {
                let mut memo = FaceMemo::new();
                let def = eng
                    .print_keyed_memo(&mut memo, name, abilities, &types, &[])
                    .unwrap();
                let prods = eng
                    .productions_of_memo(&mut memo, name, abilities, &types)
                    .unwrap();
                let key = eng.derivation_of(name, abilities, text).unwrap().unwrap();
                let trimmed = Engine::trim_key(&key, &prods);
                let narrow = eng
                    .print_keyed_narrow_memo(&mut memo, name, abilities, &types, &trimmed)
                    .unwrap();
                let full = eng
                    .print_keyed_memo(&mut memo, name, abilities, &types, &key)
                    .unwrap();
                (def, prods, key, narrow, full)
            });

        assert_eq!(cold_def, memo_def, "{name} default");
        assert_eq!(cold_prods, memo_prods, "{name} productions");
        assert_eq!(cold_key, memo_key, "{name} key");
        assert_eq!(cold_narrow, memo_narrow, "{name} narrow");
        assert_eq!(cold_full, memo_full, "{name} full");

        let cold_saved = Saved::from_trace(&cold_trace);
        let memo_saved = Saved::from_trace(&memo_trace);
        assert_eq!(cold_saved.rules, memo_saved.rules, "{name} trace rules");
        assert_eq!(
            cold_saved.prefixes, memo_saved.prefixes,
            "{name} trace prefixes"
        );
        assert_eq!(
            cold_saved.features, memo_saved.features,
            "{name} trace features"
        );
        assert_eq!(cold_saved.words, memo_saved.words, "{name} trace words");
        assert_eq!(cold_saved.pairs, memo_saved.pairs, "{name} trace pairs");
        assert_eq!(
            cold_saved.vocabulary, memo_saved.vocabulary,
            "{name} trace vocabulary"
        );
    }
}

#[cfg(feature = "cli")]
#[test]
fn audit_default_print_memo_matches_cold_round_trip() {
    let eng = engine();
    let name = "Memo Audit";
    let types = vec!["Creature".to_string()];
    let text = "Flying\nWhen Memo Audit enters, draw a card.\n{2}: Memo Audit gets +1/+1 until end of turn.";
    let parsed = eng.parse(name, text).unwrap();
    let abilities = &parsed.readings[0];
    let ((cold_def, cold_rt), cold_trace) = print_trace::record(|| {
        let def = eng.print_keyed(name, abilities, &types, &[]).unwrap();
        let rt = eng.round_trip(name, abilities, &types, 8).unwrap();
        (def, rt)
    });
    let ((memo_def, memo_rt), memo_trace) = print_trace::record(|| {
        let mut memo = FaceMemo::new();
        eng.audit_default_print_memo(&mut memo, name, abilities, &types, 8)
            .unwrap()
    });
    assert_eq!(cold_def, memo_def);
    assert_eq!(cold_rt, memo_rt);
    assert_eq!(cold_trace.depth, memo_trace.depth);
    assert!(
        memo_trace.steps <= cold_trace.steps.saturating_mul(2).max(100),
        "memo inflated parse steps: cold={} memo={}",
        cold_trace.steps,
        memo_trace.steps
    );
}

#[test]
fn independent_form_product_preserves_order_and_stops_at_the_requested_prefix() {
    fn product(axes: &[Vec<u8>], limit: usize) -> Vec<Vec<u8>> {
        let mut rows = Vec::new();
        crate::bind::combinations(axes, limit, |row| {
            rows.push(row.iter().map(|&&n| n).collect());
        });
        rows
    }

    assert_eq!(product(&[], 1), vec![Vec::<u8>::new()]);
    assert!(product(&[vec![1], vec![]], 64).is_empty());
    assert!(product(&[vec![1]], 0).is_empty());
    assert_eq!(
        product(&[vec![1, 2], vec![3, 4], vec![5]], 3),
        vec![vec![1, 3, 5], vec![1, 4, 5], vec![2, 3, 5]]
    );
    let rows = product(&vec![vec![0, 1]; 100], 64);
    assert_eq!(rows.len(), 64);
    assert_eq!(rows[63][..94], [0; 94]);
    assert_eq!(rows[63][94..], [1; 6]);
}

#[test]
fn borrowed_splices_preserve_empty_splits_repeated_holes_and_values() {
    use crate::model::ir_schema::Ty;
    use crate::model::value::node;
    use crate::pattern::{Bindings, Item, Pattern};

    let splice = |name: &str| Item::Splice(name.into(), Ty::Named("Instruction".into()));
    let list = node!([{"kind":"First"},{"kind":"Second"}]);
    let pattern = Pattern::List(vec![splice("left"), splice("right")]);
    let choices = pattern.unify(&list, Bindings::new());
    assert_eq!(choices.len(), 3);
    for (i, binding) in choices.iter().enumerate() {
        assert_eq!(binding.splice_len("left"), i);
        assert_eq!(binding.splice_len("right"), 2 - i);
        assert_eq!(pattern.fill(binding, 0).unwrap(), list);
    }
    let same = Pattern::List(vec![splice("side"), splice("side")]);
    assert!(same.unify(&list, Bindings::new()).is_empty());
    let repeated = node!([{"kind":"First"},{"kind":"First"}]);
    assert_eq!(same.unify(&repeated, Bindings::new()).len(), 1);
    let whole = Pattern::List(vec![splice("all")]);
    let result = whole.unify(&list, Bindings::new());
    assert!(std::ptr::eq(result[0].get("all").unwrap(), &list));
}

#[test]
fn independent_spell_conditions_keep_paragraphs_and_current_operands() {
    use crate::engine::{PrintedPowerToughness, empty_card_characteristics};
    use crate::model::mtg_types::CardType;

    let engine = engine();
    let name = "Conditional Spell";
    let text = "If an opponent has more life than you, you gain 4 life.\nIf an opponent controls more creatures than you, create two 1/1 white Human creature tokens.\nIf an opponent has more cards in hand than you, draw a card.";
    let mut characteristics = empty_card_characteristics();
    characteristics.card_types.push(CardType::Sorcery);
    let context = engine
        .card_input_context(name, text, &characteristics, PrintedPowerToughness::Absent)
        .unwrap();
    let parse = |s| {
        engine
            .parse_card_with_source(name, s, &context)
            .unwrap()
            .readings
    };
    let mut reading = parse(text).remove(0);
    assert_eq!(
        engine
            .print_card_keyed_with_source(name, &reading, &context, &[])
            .unwrap()
            .as_deref(),
        Some(text)
    );
    reading.abilities[0]["args"]["body"]["instructions"][0]["args"]["then"]["instructions"][0]["args"]
        ["operation"]["args"]["amount"]["args"] = crate::model::value::node!(7);
    let printed = engine
        .print_card_keyed_with_source(name, &reading, &context, &[])
        .unwrap()
        .unwrap();
    assert_eq!(printed, text.replace("gain 4", "gain 7"));
    assert_eq!(parse(&printed), vec![reading]);
}

#[test]
fn beam_producer_cache_retains_trace_mode_order_and_tree_counts() {
    let e = engine();
    let name = "Test Elk";
    let types = ["Legendary".to_owned(), "Creature".to_owned()];
    let text = "When Test Elk enters, create a Treasure token if an opponent controls more lands than you. If an opponent has more life than you, you gain 4 life. If an opponent has more cards in hand than you, draw a card.";
    let reading = e
        .parse_types(name, text, &types)
        .unwrap()
        .readings
        .remove(0);
    let render = || e.enumerated(name, &reading, &types, 8, &[]).unwrap();
    let (raw, _) = print_trace::record(render);
    let cached = render();
    assert_eq!(raw.texts, cached.texts);
    assert_eq!(raw.cut, cached.cut);
    assert_eq!(
        raw.trees.iter().map(Vec::len).collect::<Vec<_>>(),
        cached.trees.iter().map(Vec::len).collect::<Vec<_>>()
    );
    assert!(cached.work.branch_nodes < raw.work.branch_nodes);
}
