use super::*;
use crate::model::value::node;
use std::io::Cursor;

fn case() -> Case {
    crate::model::value::from_value(
        node!({"name": "Example", "text": "Draw a card.", "default":true}),
    )
    .unwrap()
}

fn identity() -> Identity {
    Identity {
        schema: SCHEMA_VERSION,
        executable: [1; 32],
        grammar: [2; 32],
    }
}

fn prior_result(case: &Case, mode: bool, value: &str) -> Reuse<'static> {
    let key = Sha256::digest(serde_json::to_vec(&(case, mode)).unwrap()).into();
    let mut observation = Observation(Some(Sha256::new()));
    observation.add(value).unwrap();
    let pass = Pass {
        readings: 1,
        observation: observation.finish().unwrap(),
        trace: None,
    };
    Reuse {
        previous: Some(Receipt {
            input: identity(),
            passes: [(key, pass)].into_iter().collect(),
        }),
        changes: None,
        exact: true,
        shadow: false,
        traces: false,
        recorder: None,
        unavailable: None,
    }
}

#[test]
fn reuse_is_specific_to_assertions_and_effective_mode() {
    let mut case = case();
    let reuse = prior_result(&case, true, "original");
    let reused = reuse.check(&case, true, |_| panic!("unchanged case was checked again"));
    assert_eq!(reused.result, Ok(1));
    assert!(matches!(reused.decision, Decision::Reused));

    let different_mode = reuse.check(&case, false, |_| Ok(2));
    assert_eq!(different_mode.result, Ok(2));
    assert!(matches!(different_mode.decision, Decision::Rerun(_)));

    case.expected = Some(node!([]));
    let different_assertion = reuse.check(&case, true, |_| Err("new failure".into()));
    assert_eq!(different_assertion.result, Err("new failure".into()));
    assert!(matches!(different_assertion.decision, Decision::Rerun(_)));
}

#[test]
fn shadow_reruns_and_detects_a_changed_observation_with_the_same_count() {
    let case = case();
    let mut reuse = prior_result(&case, true, "original");
    reuse.shadow = true;
    let same = reuse.check(&case, true, |observed| {
        observed.add("original")?;
        Ok(1)
    });
    assert!(matches!(same.decision, Decision::Confirmed));
    let changed = reuse.check(&case, true, |observed| {
        observed.add("changed")?;
        Ok(1)
    });
    assert!(matches!(changed.decision, Decision::Contradicted));
    assert!(reuse.finish(&[changed], &[&case]).is_err());
}

#[test]
fn changed_evaluator_cannot_carry_a_pass() {
    let case = case();
    let mut reuse = prior_result(&case, true, "original");
    reuse.unavailable = Some("evaluator or schema changed");
    let changed = reuse.check(&case, true, |_| Ok(2));
    assert_eq!(changed.result, Ok(2));
    assert!(matches!(
        changed.decision,
        Decision::Rerun("evaluator or schema changed")
    ));
}

#[test]
fn receipt_reader_requires_bounded_terminated_records() {
    let mut bytes = Vec::new();
    let mut reader = Cursor::new(vec![b' '; MAX_LINE + 1]);
    assert!(read_entry(&mut reader, &mut bytes).is_err());
    let mut reader = Cursor::new(br#"{"kind":"complete","passed":1}"#);
    assert!(read_entry(&mut reader, &mut bytes).is_err());
    let mut reader = Cursor::new(b"{\"kind\":\"complete\",\"passed\":1}\n");
    assert!(matches!(
        read_entry(&mut reader, &mut bytes),
        Ok(Some(Entry::Complete { passed: 1 }))
    ));
}

#[test]
fn receipt_requires_a_successful_footer_and_no_trailing_data() {
    let path = std::env::temp_dir().join(format!(
        "oracle-family-receipt-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
    ));
    let mut recorder = Recorder::create(path.to_str().unwrap(), identity()).unwrap();
    let pass = Pass {
        readings: 1,
        observation: [3; 32],
        trace: None,
    };
    recorder
        .write(&Entry::Passed { key: [4; 32], pass })
        .unwrap();
    recorder.stream.flush().unwrap();
    assert!(Receipt::load(path.to_str().unwrap()).is_err());
    recorder.write(&Entry::Complete { passed: 1 }).unwrap();
    recorder.stream.flush().unwrap();
    let receipt = Receipt::load(path.to_str().unwrap()).unwrap();
    assert_eq!(receipt.input, identity());
    assert_eq!(receipt.passes[&[4; 32]].readings, 1);
    recorder.write(&Entry::Complete { passed: 1 }).unwrap();
    recorder.stream.flush().unwrap();
    assert!(Receipt::load(path.to_str().unwrap()).is_err());
    drop(recorder);
    std::fs::remove_file(path).unwrap();
}
